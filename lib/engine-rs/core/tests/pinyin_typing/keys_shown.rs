// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! 双拼's code line as the keys pressed: on 26 keys the keys themselves, on the grouped keyboards the scheme's letters
//! each key was read as.

use crate::boards::{code, codes, first, keyed, on, plain, scheme, shuangpin};
use crate::touches;
use crate::typist::{Lexicon, Typist, lexicon, shown, strings};
use youmo_engine::pinyin::{Corrections, Fuzzy, GroupedShuangpinSegmenter, NineKeyLetters, ShuangpinSegmenter};
use youmo_engine::session::{Action, Keys, Snapshot};
use youmo_engine::text::lossy;

type Board = Option<&'static NineKeyLetters>;

fn words() -> Lexicon {
    let words = [
        ("你", -2.0, "ni"),
        ("好", -2.5, "hao"),
        ("你好", -2.5, "ni hao"),
        ("中", -2.5, "zhong"),
        ("国", -2.5, "guo"),
        ("中国", -2.5, "zhong guo"),
        ("星", -3.0, "xing"),
        ("知", -3.0, "zhi"),
        ("他", -2.5, "ta"),
        ("们", -3.0, "men"),
        ("词", -3.0, "ci"),
        ("西", -2.0, "xi"),
        ("句", -3.0, "ju"),
        ("杀", -2.5, "sha"),
    ];
    lexicon(&words, &[])
}

fn session(words: Lexicon, keys: Keys<'static>, keys_shown: bool) -> Typist {
    on(words, keys, |p| {
        p.spell = true;
        p.keys_shown = keys_shown;
        p.prediction = false;
    })
}

fn grouped() -> [(&'static str, Board); 3] {
    [
        ("18 keys", Some(NineKeyLetters::g18())),
        ("14 keys", Some(NineKeyLetters::g14())),
        ("nine keys", Some(NineKeyLetters::nine_sp())),
    ]
}

fn boards() -> Vec<(&'static str, Board)> {
    [("26 keys", None)].into_iter().chain(grouped()).collect()
}

/// Someone on [scheme]'s [board], and what is shown of [typed].
fn typed(board: Board, scheme: &str, typed: &str, keys_shown: bool) -> (Typist, Snapshot) {
    let mut s = session(words(), shuangpin(scheme, board, &[]), keys_shown);
    let shown = s.keys(&codes(board, typed));
    (s, shown)
}

fn ziranma(board: Board, keys: &str) -> (Typist, Snapshot) {
    typed(board, "ZIRANMA", keys, true)
}

// @Uat("SP-60", "SP-75")
#[test]
fn each_keyboard_shows_the_schemes_keys_and_pinyin_with_the_switch_off() {
    for (name, board) in boards() {
        let rows = [
            ("ZIRANMA", "nihk", true, "ni hk"),
            ("XIAOHE", "nihc", true, "ni hc"),
            ("SHOUDAO", "nihd", true, "ni hd"),
            // zh's key v, not zhong
            ("ZIRANMA", "vsgo", true, "vs go"),
            ("ZIRANMA", "nihk", false, "ni hao"),
        ];
        for (scheme, keys, on, want) in rows {
            assert_eq!(code(&typed(board, scheme, keys, on).1), want, "{name} {scheme} {keys}");
        }
        assert_eq!(first(&typed(board, "SHOUDAO", "nihd", true).1), "你好", "{name}");
    }
    // 微软's ing is ;, on the 18 keys' L and the nine keys' 1; it has no 14 keys
    for (name, board) in [boards()[0], boards()[1], boards()[3]] {
        assert_eq!(code(&typed(board, "MICROSOFT", "x;", true).1), "x;", "{name}");
    }
}

// what a screen reader says: a key's letter as one, the rest as they show
fn said(s: &Snapshot) -> Vec<String> {
    let bar = strings(&s.syllables);
    bar.into_iter().map(|t| if t.chars().all(char::is_uppercase) { format!("字母 {t}") } else { t }).collect()
}

// how the bar shows what it says as [offered]
fn shows(s: &Snapshot, offered: &str) -> String {
    let at = strings(&s.syllables_said).iter().position(|t| t == offered).expect("offered");
    lossy(&s.syllables[at])
}

// each offered one as it shows once taken, its pinyin said
// @Uat("SP-65")
#[test]
fn the_bar_shows_the_keys_the_code_shows_and_takes_as_with_the_switch_off() {
    for (name, board) in grouped() {
        let (mut s, on) = ziranma(board, "uani");
        let (mut off, pinyin) = typed(board, "ZIRANMA", "uani", false);
        assert_eq!(strings(&on.syllables_said), said(&pinyin), "{name}");
        assert_eq!([shows(&on, "sha"), shows(&on, "sh")], ["ua", "u"], "{name}");
        let (_, xing) = typed(board, "XIAOHE", "xkni", true);
        assert_eq!([shows(&xing, "xing"), shows(&xing, "x")], ["xk", "x"], "{name}");
        assert_eq!(strings(&pinyin.syllables_said), said(&pinyin), "{name}");
        assert_eq!([shows(&pinyin, "sha"), shows(&pinyin, "sh")], ["sha", "sh"], "{name}");

        let (took, as_pinyin) = (s.bar(&on, "sha"), off.bar(&pinyin, "sha"));
        assert_eq!(shown(&took), shown(&as_pinyin), "{name}");
        assert_eq!(first(&took), "杀你", "{name}");
        assert!(code(&took).starts_with("ua"), "{name} {}", code(&took));
        assert_eq!(strings(&took.syllables_said), said(&as_pinyin), "{name}");
    }
}

// @Uat("SP-60")
#[test]
fn initials_a_pick_and_separators_show_as_keys_too() {
    for (name, board) in boards() {
        assert_eq!(code(&ziranma(board, "vsg").1), "vs g", "{name}");
        assert_eq!(code(&ziranma(board, "ni'hk").1), "ni'hk", "{name}");
        let (mut s, _) = ziranma(board, "nihk");
        assert_eq!(code(&s.take("你")), "你hk", "{name}");
    }
}

fn before(s: &Snapshot) -> String {
    let code = code(s);
    if s.cursor < 0 { code } else { code[..s.cursor as usize].to_string() }
}

// @Uat("SP-60")
#[test]
fn the_cursor_is_among_the_keys_shown() {
    for (name, board) in boards() {
        let (mut s, _) = ziranma(board, "nihk");
        assert_eq!(before(&s.step(-1)), "ni h", "{name}");
        assert_eq!(s.cursor(1).cursor, 1, "{name}");
    }
}

// vsgo with zhong taken off the bar, ni before it first where [ni]
fn zhong_taken(board: Board, ni: bool) -> Typist {
    let (mut s, mut shown) = ziranma(board, if ni { "nivsgo" } else { "vsgo" });
    if ni {
        shown = s.bar(&shown, "ni");
    }
    s.bar(&shown, "zhong");
    s
}

// it shows fewer letters than its keys: the cursor stops only where the code line can show it
// @Uat("SP-60")
#[test]
fn the_cursor_never_stops_inside_a_taken_syllable() {
    for (name, board) in grouped() {
        let mut s = zhong_taken(board, false);
        let back: Vec<String> = (0..6).map(|_| before(&s.step(-1))).collect();
        assert_eq!(back, ["vs'g", "vs'", "vs", "", "", ""], "{name}");
        assert_eq!(before(&s.step(1)), "vs", "{name}: a step from the start");
        let (mut s, vs) = ziranma(board, "vs");
        s.bar(&vs, "zh");
        assert_eq!(before(&s.step(-1)), "", "{name}: before zh");
        // a tap between v and s, then a key, or Backspace: zhong kept
        let mut s = zhong_taken(board, false);
        s.cursor(1);
        let typed = code(&s.keys(&codes(board, "n")));
        assert!(typed.ends_with("vs'go"), "{name} {typed}");
        let mut s = zhong_taken(board, false);
        s.cursor(1);
        assert_eq!(code(&s.backspace()), "vs'go", "{name}");
    }
}

// no zhon is left of it: its keys, one deleted by the next
// @Uat("SP-60")
#[test]
fn a_backspace_after_a_taken_syllable_gives_its_keys_back() {
    for (name, board) in grouped() {
        let mut s = zhong_taken(board, true);
        for _ in 0..3 {
            s.step(-1);
        }
        assert_eq!((before(&s.backspace()).as_str(), s.s.keys_pressed().len()), ("ni'vs", 6), "{name}");
        s.backspace();
        assert_eq!(s.s.keys_pressed().len(), 5, "{name}");
    }
}

// @Uat("SP-60")
#[test]
fn backspace_leaves_the_rest_as_keys() {
    for (name, board) in boards() {
        let (mut s, _) = ziranma(board, "nihk");
        assert_eq!(code(&s.backspace()), "ni h", "{name}");
        let (mut s, _) = ziranma(board, "nihk");
        s.step(-1);
        let middle = code(&s.backspace());
        assert!(middle.starts_with("ni "), "{name} {middle}");
    }
    // the last taken given back first: the keys again
    assert_eq!(code(&zhong_taken(Some(NineKeyLetters::g18()), false).backspace()), "vs go");
}

// 自然码's v for u is a typo read as ju, not a slip
// @Uat("SP-60")
#[test]
fn a_u_typed_as_umlaut_shows_the_key_pressed() {
    let (_, shown) = ziranma(None, "jv");
    assert_eq!((first(&shown), code(&shown)), ("句".into(), "jv".into()));
}

// @Uat("SP-60")
#[test]
fn a_grouped_key_shows_the_letter_read_not_the_group() {
    let g18 = Some(NineKeyLetters::g18());
    for (keys, taken, want) in [("ci", "c", "ci"), ("vs", "zh", "vs"), ("vsgo", "zhong", "vs'go")] {
        let (mut s, shown) = ziranma(g18, keys);
        assert_eq!(code(&s.bar(&shown, taken)), want, "{taken} taken");
    }
    // ZX UI read as zhi by z for zh: the letters pressed, neither zhi's v nor the keys' first letters zu
    let g14 = Some(NineKeyLetters::g14());
    let zhi = lexicon(&[("知", -3.0, "zhi")], &[]);
    let fuzzy = session(zhi, shuangpin("ZIRANMA", g14, &[Fuzzy::ZZh]), true).keys(&codes(g14, "zi"));
    assert_eq!((first(&fuzzy), code(&fuzzy)), ("知".into(), "zi".into()));
}

// as the pinyin does
// @Uat("SP-60")
#[test]
fn a_slipped_key_shows_as_the_key_meant() {
    let xiaohe = scheme("XIAOHE");
    // tq (tiu spells nothing) with q tapped by a
    let letters = ShuangpinSegmenter::new(xiaohe, &[], true, true).with_neighbours(true);
    let ta = session(words(), plain(letters), true).touched("tq", &touches::letters().taps("tq", 1, 0.3, 0.45));
    assert_eq!((first(&ta), code(&ta)), ("他".into(), "ta".into()));
    // BN F with BN tapped toward M
    let g18 = NineKeyLetters::g18();
    let keys = codes(Some(g18), "bf");
    let eighteen = GroupedShuangpinSegmenter::new(xiaohe, g18, &[], true).with_neighbours(true);
    let men = session(words(), keyed(eighteen), true).touched(&keys, &touches::eighteen().taps(&keys, 0, 0.45, 0.0));
    assert_eq!((first(&men), code(&men)), ("们".into(), "mf".into()));
}

// @Uat("SP-127")
#[test]
fn a_key_pressed_twice_shows_once() {
    const TWICE: Corrections = Corrections { twice: true, missed: false, swapped: false };
    let letters = ShuangpinSegmenter::new(scheme("XIAOHE"), &[], true, true).with_corrections(TWICE);
    let all = session(words(), plain(letters), true).keys("nihhc");
    assert_eq!((first(&all), code(&all)), ("你好".into(), "ni hc".into()));
    let g18 = NineKeyLetters::g18();
    let keys = codes(Some(g18), "niihc");
    let eighteen = GroupedShuangpinSegmenter::new(scheme("XIAOHE"), g18, &[], true).with_corrections(TWICE);
    let all = session(words(), keyed(eighteen), true).keys(&keys);
    assert_eq!((first(&all), code(&all)), ("你好".into(), "ni hc".into()));
}

// on the grouped keyboards the letters read
// @Uat("SP-60")
#[test]
fn enter_puts_in_the_keys_shown() {
    for (name, board) in boards() {
        let (mut s, _) = ziranma(board, "nihk");
        assert_eq!(lossy(&s.act(Action::CommitRaw).commit), "nihk", "{name}");
    }
}
