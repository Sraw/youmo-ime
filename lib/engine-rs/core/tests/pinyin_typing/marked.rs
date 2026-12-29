// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! A syllable tapped in the code line: its characters and readings listed, and it alone changed.

use crate::boards::{code, codes, first, nine, nine_on, on, plain, scheme, shuangpin};
use crate::typist::{Learner, Lexicon, Typist, bar, lexicon, shown};
use youmo_engine::learn::Row;
use youmo_engine::phrase::{CustomPhrases, PhraseBook};
use youmo_engine::pinyin::{
    Fuzzy, GROUP_SYMBOLS, NineKeyLetters, PinyinSegmenter, ShuangpinSegmenter, T9Segmenter, ZhuyinKeys,
};
use youmo_engine::session::{Action, Keys, PinyinParts, Session, Snapshot};
use youmo_engine::text::{lossy, u16s};

fn words() -> Lexicon {
    lexicon(&words_listed(), &[("你好", "吗", -0.5)])
}

fn words_listed() -> Vec<(&'static str, f32, &'static str)> {
    vec![
        ("你", -2.0, "ni"),
        ("米", -3.0, "mi"),
        ("泥", -4.0, "ni"),
        ("好", -2.5, "hao"),
        ("号", -3.0, "hao"),
        ("高", -3.0, "gao"),
        ("搞", -3.5, "gao"),
        ("干", -3.5, "gan"),
        ("韩", -4.0, "han"),
        ("哈", -4.0, "ha"),
        ("哦", -4.0, "o"),
        ("吗", -3.0, "ma"),
        ("妈", -3.5, "ma"),
        ("那", -3.5, "na"),
        ("你好", -3.0, "ni hao"),
        ("号码", -3.5, "hao ma"),
        ("方", -3.0, "fang"),
        ("案", -3.0, "an"),
        ("按", -3.5, "an"),
        ("反", -3.0, "fan"),
        ("感", -3.2, "gan"),
    ]
}

fn nine_keys() -> Typist {
    on(words(), nine(), |p| {
        p.spell = true;
        p.prediction = false;
    })
}

// 注音's nine keys, and [typed] as they send it
fn zhuyin_nine(typed: &str) -> (Typist, Vec<u16>) {
    let s = on(words(), nine_on(ZhuyinKeys::nine()), |p| {
        p.spell = true;
        p.prediction = false;
    });
    let group = |c: char| GROUP_SYMBOLS.iter().position(|g| g.contains(c)).unwrap();
    let key = |c: char| if c == 'ˇ' { ZhuyinKeys::tone_code(3) } else { ZhuyinKeys::group_code(group(c)) };
    (s, typed.chars().map(key).collect())
}

fn full() -> Typist {
    on(words(), plain(PinyinSegmenter::new()), |p| p.prediction = false)
}

// what is listed for the syllable: its place in the code line, the characters, the readings
fn listed(s: &Snapshot) -> (String, Vec<String>, Vec<String>) {
    let (a, b) = s.preedit_syllables[usize::try_from(s.syllable_listed).expect("a syllable listed")];
    (String::from_utf16_lossy(&s.preedit[a as usize..=b as usize]), shown(s), bar(s))
}

fn strings(all: &[&str]) -> Vec<String> {
    all.iter().map(|s| s.to_string()).collect()
}

// @Uat("PY-420")
#[test]
fn a_tap_lists_the_syllable_it_falls_in_and_puts_the_cursor_there() {
    let mut s = nine_keys();
    let typed = s.keys("6442662");
    assert_eq!((code(&typed), first(&typed), typed.syllable_listed), ("ni hao ma".into(), "你好吗".into(), -1));
    let tapped = s.mark(4);
    let each = strings(&["好", "高", "号", "感", "干"]);
    assert_eq!(listed(&tapped), ("hao".into(), each, strings(&["hao", "gao", "gan", "han"])));
    assert_eq!((code(&tapped), tapped.cursor), (code(&typed), 4));
    // each of the others too, the last at its end
    assert_eq!(listed(&s.mark(0)).1, ["你", "米", "泥"]);
    let last = s.mark(9);
    assert_eq!((listed(&last), last.cursor), (("ma".into(), strings(&["吗", "妈", "那"]), strings(&["ma", "na"])), 9));
}

// @Uat("PY-420")
#[test]
fn a_tap_on_the_cursor_or_the_end_is_the_whole_sentence_again() {
    let mut s = nine_keys();
    let typed = s.keys("6442662");
    for back in [|s: &mut Typist| s.mark(4), |s: &mut Typist| s.end()] {
        s.mark(4);
        let whole = back(&mut s);
        assert_eq!((shown(&whole), bar(&whole)), (shown(&typed), bar(&typed)));
        assert_eq!((whole.cursor, whole.syllable_listed), (-1, -1));
    }
}

#[test]
fn a_tap_elsewhere_in_the_syllable_moves_the_cursor_and_keeps_it_listed() {
    let mut s = nine_keys();
    s.keys("6442662");
    let there = s.mark(4);
    let elsewhere = s.mark(5);
    assert_eq!(listed(&elsewhere), listed(&there));
    assert_eq!((there.cursor, elsewhere.cursor), (4, 5));
    assert_eq!(code(&s.backspace()), "ni h o ma");
}

// @Uat("PY-421")
#[test]
fn a_reading_changes_its_own_syllable_alone() {
    let mut s = nine_keys();
    s.keys("6442662");
    let tapped = s.mark(4);
    let gao = s.bar(&tapped, "gao");
    assert_eq!((code(&gao), gao.syllable_listed, gao.cursor), ("ni gao'ma".into(), -1, -1));
    assert_eq!(first(&gao), "你高吗");
    // it may be changed again, on the same keys
    let again = s.mark(4);
    assert_eq!(listed(&again), ("gao".into(), strings(&["高", "搞"]), strings(&["gao", "hao", "gan", "han"])));
    let han = s.bar(&again, "han");
    assert_eq!((code(&han), first(&han)), ("ni han'ma".into(), "你韩吗".into()));
    assert_eq!([code(&s.backspace()), code(&s.backspace())], ["ni gao'ma", "ni hao ma"]);
    assert_eq!(code(&s.backspace()), "ni hao m");
}

// @Uat("PY-420")
#[test]
fn a_character_changes_its_own_syllable_alone() {
    let mut s = nine_keys();
    s.keys("6442662");
    s.mark(4);
    s.take("号");
    let chosen = s.end();
    assert_eq!((code(&chosen), first(&chosen)), ("ni 号 ma".into(), "你号码".into()));
    assert!(shown(&chosen).iter().all(|c| c.chars().count() < 2 || c.contains('号')), "{:?}", shown(&chosen));
    let back = s.backspace();
    assert_eq!((code(&back), first(&back)), ("ni hao ma".into(), "你好吗".into()));
    s.mark(4);
    s.take("号");
    assert_eq!(s.raw(), "ni号ma");
}

#[test]
fn a_word_with_the_character_in_its_place_still_stands() {
    let mut s = full();
    s.keys("nihaoma");
    s.mark(4);
    s.take("好");
    let chosen = s.end();
    assert_eq!((code(&chosen), first(&chosen)), ("ni 好 ma".into(), "你好吗".into()));
    assert_eq!(s.first(), "你好吗");
    assert_eq!(code(&s.keys("ni")), "ni");
}

#[test]
fn the_syllables_beside_it_keep_their_bounds() {
    let mut s = full();
    let typed = s.keys("fangan");
    assert_eq!(code(&typed), "fang an");
    let tapped = s.mark(6);
    assert_eq!(listed(&tapped), ("an".into(), strings(&["案", "按"]), vec![]));
    s.take("按");
    let chosen = s.end();
    assert_eq!((code(&chosen), first(&chosen)), ("fang 按".into(), "方按".into()));
    // typed on: a new syllable
    assert_eq!(code(&s.keys("ma")), "fang 按 ma");
}

#[test]
fn typing_and_backspace_at_the_tap_are_as_before_and_list_the_whole_again() {
    let mut s = full();
    s.keys("nihoma");
    s.mark(4);
    let typed = s.key('a');
    assert_eq!((code(&typed), typed.cursor, typed.syllable_listed), ("ni hao ma".into(), 5, -1));
    s.mark(5);
    let deleted = s.backspace();
    assert_eq!((deleted.cursor, deleted.syllable_listed), (4, -1));
    assert_eq!(String::from_utf16_lossy(&deleted.preedit).replace(' ', ""), "nihoma");
}

// @Uat("PY-421")
#[test]
fn backspace_right_after_a_chosen_character_takes_it_back_and_deletes_nothing() {
    let mut s = nine_keys();
    s.keys("6442662");
    s.mark(4);
    s.take("号");
    s.keys("62");
    s.mark(3);
    let back = s.backspace();
    assert!(code(&back).starts_with("ni hao "), "{}", code(&back));
    assert_eq!(s.s.keys_held(), 9);
}

#[test]
fn keys_typed_on_read_the_last_syllable_again() {
    let mut s = nine_keys();
    s.keys("6442646");
    s.mark(4);
    let tapped = s.act(Action::Step(0));
    assert_eq!(tapped.syllable_listed, -1);
    let mut s = nine_keys();
    s.keys("644264");
    let tapped = s.mark(1);
    s.bar(&tapped, "mi");
    // 426 whole once its last key is typed
    assert_eq!(code(&s.keys("26")).split(' ').next(), Some("mi'hao"));
}

#[test]
fn a_piece_picked_stands_and_the_rest_is_changed_after_it() {
    let mut s = nine_keys();
    s.keys("6442662");
    s.take("你");
    let tapped = s.mark(6);
    assert_eq!(listed(&tapped).0, "ma");
    let na = s.bar(&tapped, "na");
    assert_eq!((code(&na), first(&na)), ("你hao na".into(), "好那".into()));
    s.mark(2);
    s.take("号");
    assert_eq!(code(&s.end()), "你号 na");
    assert_eq!([code(&s.backspace()), code(&s.backspace())], ["你hao na", "你hao ma"]);
    assert_eq!(s.s.picks_held(), 1);
}

#[test]
fn every_grouped_keyboard_changes_one_syllable() {
    let fourteen = NineKeyLetters::g14();
    let eighteen = NineKeyLetters::g18();
    for (name, keys, typed) in [
        ("14", nine_on(fourteen), codes(Some(fourteen), "nihaoma")),
        ("18", nine_on(eighteen), codes(Some(eighteen), "nihaoma")),
        ("xiaohe 18", shuangpin("XIAOHE", Some(eighteen), &[]), codes(Some(eighteen), "nihcma")),
    ] {
        let mut s = on(words(), keys, |p| {
            p.spell = true;
            p.prediction = false;
        });
        let row = s.keys(&typed);
        assert_eq!(code(&row), "ni hao ma", "{name}");
        let tapped = s.mark(4);
        assert_eq!(listed(&tapped).1[0], "好", "{name}");
        assert!(shown(&tapped).contains(&"号".into()), "{name}: {:?}", shown(&tapped));
        let other = bar(&tapped).into_iter().nth(1).unwrap_or_else(|| panic!("{name}: one reading"));
        let taken = s.bar(&tapped, &other);
        assert_eq!(code(&taken), format!("ni {other}'ma"), "{name}");
        assert_eq!(code(&s.backspace()), "ni hao ma", "{name}");
        s.mark(4);
        s.take("号");
        let chosen = s.end();
        assert_eq!((code(&chosen), first(&chosen)), ("ni 号 ma".into(), "你号码".into()), "{name}");
        assert_eq!(code(&s.backspace()), "ni hao ma", "{name}");
    }
}

// whether every key shown is of a syllable: these few words have none for some
fn read_whole(s: &Snapshot) -> bool {
    let covered = |i: usize| s.preedit_syllables.iter().any(|&(a, b)| (a..=b).contains(&(i as i32)));
    let symbol = |c: u16| (0x3100..0x3130).contains(&c);
    let read = |(i, &c): (usize, &u16)| c == b'\'' as u16 || c == b' ' as u16 || c > 127 && !symbol(c) || covered(i);
    s.preedit.iter().enumerate().all(read)
}

pub type Board = (&'static str, fn() -> Keys<'static>, Option<&'static NineKeyLetters>, String);

pub fn boards() -> [Board; 9] {
    // 注音's groups, and its third tone; more of the groups than of the tone
    let groups: Vec<u16> = (0..9).chain(0..9).map(ZhuyinKeys::group_code).chain([ZhuyinKeys::tone_code(3)]).collect();
    let groups = lossy(&groups);
    [
        ("26", || plain(PinyinSegmenter::new()), None, "nihaomgfzy".into()),
        ("9", nine, None, "2466423".into()),
        ("14", || nine_on(NineKeyLetters::g14()), Some(NineKeyLetters::g14()), "nihaomgfzy".into()),
        ("18", || nine_on(NineKeyLetters::g18()), Some(NineKeyLetters::g18()), "nihaomgfzy".into()),
        (
            "luan17",
            || Keys::Pinned(Box::new(ShuangpinSegmenter::new(scheme("LUAN17"), &[], true, true))),
            None,
            "njhbmhqh".into(),
        ),
        ("zhuyin 9", || nine_on(ZhuyinKeys::nine()), None, groups),
        ("xiaohe 26", || shuangpin("XIAOHE", None, &[]), None, "nihcmaghfj".into()),
        (
            "xiaohe 18",
            || shuangpin("XIAOHE", Some(NineKeyLetters::g18()), &[]),
            Some(NineKeyLetters::g18()),
            "nihcmaghfj".into(),
        ),
        (
            "xiaohe 9",
            || shuangpin("XIAOHE", Some(NineKeyLetters::nine_sp()), &[]),
            Some(NineKeyLetters::nine_sp()),
            "nihcmaghfj".into(),
        ),
    ]
}

pub struct Random(pub u64);

impl Random {
    pub fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 20) as usize % n
    }
}

#[test]
fn no_key_is_lost_or_doubled() {
    for (name, keys, letters, alphabet) in boards() {
        for (seed, taps) in (0..150u64).flat_map(|seed| [(seed, false), (seed, true)]) {
            let mut random = Random(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1);
            let mut s = on(words(), keys(), |p| {
                p.spell = name != "26";
                p.prediction = false;
            });
            // a letter taken stands for its key
            let keyed = if name == "9" { Some(NineKeyLetters::standard()) } else { letters };
            let key = |c: u16| match keyed {
                Some(l) if (b'a' as u16..=b'z' as u16).contains(&c) => l.key(c),
                _ => c,
            };
            // a tone is filed as no key
            let keyed_only = |c: &char| ZhuyinKeys::tone_of(*c as u16) == 0;
            let alphabet: Vec<char> = alphabet.chars().filter(keyed_only).chain(['\'']).collect();
            // an edit within a reading taken leaves its spelling for keys, taps or none
            let spelt = matches!(name, "zhuyin 9" | "xiaohe 18" | "xiaohe 9");
            let pressed = |s: &Typist| s.s.keys_pressed().into_iter().map(key).collect::<Vec<u16>>();
            let mut page = s.home();
            let mut said: Vec<String> = Vec::new();
            for _ in 0..40 {
                let was = pressed(&s);
                let (action, change) = match random.below(10) {
                    0..4 => {
                        let c = alphabet[random.below(alphabet.len())];
                        let typed = codes(letters, &c.to_string());
                        // nor is a separator
                        (Action::key(typed.encode_utf16().next().unwrap()), i32::from(c != '\''))
                    }
                    4..6 => (Action::Backspace, -1),
                    6..8 => {
                        let at = random.below(page.preedit.len() + 1) as i32;
                        (if taps { Action::Tap(at) } else { Action::Cursor(at) }, 0)
                    }
                    8 if !page.syllables.is_empty() => {
                        let index = random.below(page.syllables.len()) as i32;
                        (Action::Syllable { index, of: page.syllables_id }, 0)
                    }
                    _ if !page.candidates.is_empty() => {
                        (Action::Pick(random.below(page.candidates.len().min(5)) as i32), 0)
                    }
                    _ => continue,
                };
                said.push(match &action {
                    Action::Key { char, .. } => format!("{char}"),
                    a => format!("{a:?}"),
                });
                page = s.act(action);
                let now = pressed(&s);
                assert!(s.s.keys_match_input(), "{name} {seed} taps {taps}: {} after {said:?}", code(&page));
                if !page.commit.is_empty() || page.predicting {
                    said.clear();
                    continue;
                }
                let (long, short) = if now.len() > was.len() { (&now, &was) } else { (&was, &now) };
                let mut rest = long.iter();
                // 乱序17's letter taken is its key's other one
                let within = name == "luan17" || short.iter().all(|k| rest.any(|l| l == k));
                let by = now.len() as i32 - was.len() as i32;
                assert!(
                    spelt || within && (by == change || by == 0 && (change < 0 || was.is_empty())),
                    "{name} {seed} taps {taps}: {:?} then {:?}, {} after {said:?}",
                    was,
                    now,
                    code(&page)
                );
            }
        }
    }
}

// whatever is typed and picked before: a syllable changed and Backspace leave all as it was, and changing one leaves
// the rest of the code line as it was
// @Uat("PY-421")
#[test]
fn a_change_is_one_syllables_and_one_backspace_takes_it_back_on_every_keyboard() {
    let mut changed = 0;
    for (name, keys, letters, alphabet) in boards() {
        for seed in 0..60u64 {
            let mut random = Random(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1);
            let mut next = |n: usize| random.below(n);
            let mut s = on(words(), keys(), |p| {
                p.spell = name != "26";
                p.prediction = false;
            });
            for step in 0..40 {
                let c = alphabet.chars().nth(next(alphabet.chars().count())).unwrap();
                let typed = codes(letters, &c.to_string());
                let page = match next(12) {
                    0 => s.backspace(),
                    1 if step > 4 => s.act(Action::Pick(1)),
                    2 => s.step(-1),
                    _ => {
                        s.end();
                        s.keys(&typed)
                    }
                };
                let at = |s: &Snapshot| (code(s), shown(s), s.cursor, s.syllables.clone());
                if page.preedit.is_empty() || page.predicting {
                    continue;
                }
                let before = s.end();
                // what is read as nothing is read again as it may
                if !read_whole(&before) {
                    continue;
                }
                let tapped = s.mark(next(before.preedit.len() + 1) as i32);
                let Some(&(a, b)) = usize::try_from(tapped.syllable_listed).ok().map(|i| &tapped.preedit_syllables[i])
                else {
                    s.end();
                    continue;
                };
                assert_eq!(code(&tapped), code(&before), "{name} {seed}");
                let count = before.preedit_syllables.len();
                let keys_held = s.s.keys_held();
                let after = if !tapped.syllables.is_empty() && next(2) == 0 {
                    let index = next(tapped.syllables.len()) as i32;
                    s.act(Action::Syllable { index, of: tapped.syllables_id })
                } else if tapped.candidates.is_empty() {
                    s.end();
                    continue;
                } else if count == 1 {
                    // a lone syllable's pick is the pick it always was
                    continue;
                } else {
                    s.act(Action::Pick(next(tapped.candidates.len()) as i32))
                };
                assert!(after.commit.is_empty(), "{name} {seed}");
                // its own reading, listed alone
                if after.syllable_listed >= 0 {
                    assert_eq!(
                        (code(&after), after.syllable_listed),
                        (code(&tapped), tapped.syllable_listed),
                        "{name}"
                    );
                    s.end();
                    continue;
                }
                // what it was already
                if at(&after) == at(&before) {
                    continue;
                }
                let letters_of = |x: &[u16]| lossy(x).replace(['\'', ' '], "");
                let (was, now) = (&before.preedit, letters_of(&after.preedit));
                let (head, tail) = (letters_of(&was[..a as usize]), letters_of(&was[b as usize + 1..]));
                assert!(
                    !read_whole(&after) || now.starts_with(&head) && now.ends_with(&tail),
                    "{name} {seed}: {} {now}",
                    lossy(was)
                );
                if next(2) == 0 {
                    let back = s.backspace();
                    assert_eq!(at(&back), at(&before), "{name} {seed}: after {}", code(&after));
                    assert_eq!(s.s.keys_held(), keys_held, "{name} {seed}");
                }
                changed += 1;
            }
            // nothing left that Backspace cannot take away
            s.end();
            let mut left = 400;
            while s.s.keys_held() > 0 {
                s.backspace();
                left -= 1;
                assert!(left > 0, "{name} {seed}");
            }
        }
    }
    assert!(changed > 1500, "{changed}");
}

// where a word picked and the pinyin after it meet, the tap is the word's, as before
#[test]
fn a_tap_where_a_pick_ends_goes_back_to_the_pick() {
    let mut s = nine_keys();
    s.keys("6442662");
    s.take("你");
    let back = s.mark(1);
    assert_eq!((code(&back), back.cursor, back.syllable_listed), ("你hao ma".into(), 1, -1));
    assert_eq!(first(&back), "你");
    assert_eq!(listed(&s.mark(2)).0, "hao");
}

#[test]
fn backspace_after_a_piece_is_picked_takes_no_change_under_it_back() {
    let mut s = nine_keys();
    s.keys("6442662");
    let tapped = s.mark(1);
    s.bar(&tapped, "mi");
    s.take("米");
    assert_eq!([code(&s.backspace()), code(&s.backspace())], ["mi'hao ma", "ni hao ma"]);
    assert_eq!(s.s.keys_held(), 7);

    let mut s = nine_keys();
    s.keys("6442662");
    s.mark(4);
    s.take("号");
    s.take("你");
    assert_eq!(code(&s.backspace()), "你号 m");
}

#[test]
fn a_reading_taken_again_leaves_the_keys_after_it() {
    let eighteen = NineKeyLetters::g18();
    let keys = |typed: &str| codes(Some(eighteen), typed);
    for (then, held) in [("", 2), ("m", 3)] {
        let mut s = on(words(), nine_on(eighteen), |p| {
            p.spell = true;
            p.prediction = false;
        });
        s.keys(&keys("ha"));
        let home = s.home();
        s.bar(&home, "h");
        s.backspace();
        if !then.is_empty() {
            s.keys(&keys(then));
        }
        assert_eq!(s.s.keys_held(), held);
        for _ in 0..2 {
            let tapped = s.mark(0);
            if bar(&tapped).iter().any(|r| r == "h") {
                s.bar(&tapped, "h");
            }
            let letters = code(&s.end()).replace(['\'', ' '], "");
            assert!(letters.starts_with('h') && letters.len() == held, "{letters}");
        }
    }
}

#[test]
fn a_custom_phrase_of_one_character_stands_in_the_sentence() {
    let mut s = on(words(), plain(PinyinSegmenter::new()), |p| {
        p.prediction = false;
        let own = CustomPhrases::parse("hao,2=囍");
        p.phrase_book = PhraseBook::new(own, CustomPhrases::empty(), Box::new(|_| Ok(())));
    });
    s.keys("nihaoma");
    s.mark(4);
    let chosen = s.take("囍");
    assert_eq!((code(&chosen), first(&chosen)), ("ni 囍 ma".into(), "你囍吗".into()));
    assert_eq!(listed(&s.mark(4)).0, "囍");
    s.end();
    assert_eq!(lossy(&s.act(Action::Pick(0)).commit), "你囍吗");
}

#[test]
fn a_key_typed_and_deleted_after_a_change_is_all_that_goes() {
    let mut s = nine_keys();
    s.keys("6442662");
    s.mark(4);
    s.take("号");
    s.keys("6");
    s.backspace();
    assert_eq!(code(&s.backspace()), "ni 号 m");
}

#[test]
fn a_chosen_character_shows_no_tone_of_its_syllable() {
    let (mut s, keys) = zhuyin_nine("ㄋㄧˇㄏㄠˇㄇㄚ");
    s.keys(&lossy(&keys));
    s.mark(0);
    let chosen = s.take("泥");
    let row = code(&chosen);
    assert!(row.starts_with("泥 "), "{row}");
}

// @Uat("T9-118")
#[test]
fn a_backspace_after_a_chosen_character_leaves_the_tone_typed_after_it() {
    for (typed, back) in [("ㄋㄧˇㄏㄠˇ", 0), ("ㄋㄧˇㄏㄠˇㄇ", 1)] {
        let (mut s, keys) = zhuyin_nine(typed);
        let whole = lossy(&keys[..6]);
        s.keys(&whole);
        let home = s.end();
        let row = code(&home);
        let second = home.preedit_syllables[1].0;
        s.mark(second + 1);
        let c = s.take("好");
        assert!(code(&c).ends_with('好'), "{}", code(&c));
        // a key typed and deleted: the choice is no more the last thing done
        for &k in &keys[6..] {
            s.key(char::from_u32(k as u32).unwrap());
        }
        for _ in 0..back {
            assert!(code(&s.backspace()).ends_with('好'));
        }
        assert_eq!(code(&s.backspace()), row, "{typed}");
        assert_eq!(code(&s.backspace()), row.strip_suffix('ˇ').unwrap(), "{typed}");
    }
}

// @Uat("PY-427")
#[test]
fn a_change_after_a_piece_picked_leaves_what_was_chosen_under_it() {
    for reading in [false, true] {
        let mut s = nine_keys();
        s.keys("6442662");
        s.mark(1);
        s.take("泥");
        assert_eq!(code(&s.take("泥")), "泥hao ma");
        let tapped = s.mark(2);
        if reading {
            s.bar(&tapped, "gao");
        } else {
            s.take("号");
        }
        s.keys("2");
        // the piece gone back to and taken back
        s.cursor(1);
        let back = code(&s.backspace());
        assert!(back.starts_with("泥 "), "{back}");
    }
}

#[test]
fn a_character_after_letters_that_read_as_nothing_is_chosen() {
    let mut s = full();
    let typed = code(&s.keys("vvhao"));
    let at = typed.find("hao").unwrap() as i32;
    s.mark(at + 1);
    let chosen = s.take("号");
    assert_eq!(code(&chosen), typed.replace("hao", "号"));
}

#[test]
fn readings_offered_before_a_change_taken_back_are_not_taken_after_it() {
    let mut s = nine_keys();
    s.keys("6442662");
    let old = s.mark(4);
    let mut seen = vec![old.syllables_id, s.bar(&old, "gao").syllables_id];
    for _ in 0..3 {
        seen.push(s.mark(1).syllables_id);
        let back = s.end();
        seen.push(back.syllables_id);
    }
    let back = s.backspace();
    assert!(!seen.contains(&back.syllables_id), "{} in {seen:?}", back.syllables_id);
}

#[test]
fn a_key_ends_the_input_where_it_does_with_the_cursor_there_alone() {
    // ; is a final of 微软's after an initial, and ends the input elsewhere
    let answers = |tap: bool| {
        let ends = |at: i32| {
            let mut s = on(words(), shuangpin("MICROSOFT", None, &[]), |p| p.prediction = false);
            s.keys("nihkma");
            if tap {
                s.mark(at)
            } else {
                s.cursor(at)
            };
            s.s.ends_input(b';' as u16)
        };
        (0..10).map(ends).collect::<Vec<_>>()
    };
    assert!(answers(false).contains(&true) && answers(false).contains(&false));
    assert_eq!(answers(true), answers(false));
}

#[test]
fn the_words_kept_from_key_to_key_with_characters_chosen_are_those_looked_up_anew() {
    for (name, keys, letters, alphabet) in boards() {
        for seed in 0..40u64 {
            let mut random = Random(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1);
            let typist = || {
                on(words(), keys(), |p| {
                    p.spell = name != "26";
                    p.prediction = false;
                })
            };
            let (mut kept, mut anew) = (typist(), typist());
            anew.s.set_keeps_readings(false);
            let alphabet = format!("{alphabet}'");
            let mut page = kept.home();
            for n in 0..40 {
                let action = match random.below(8) {
                    0..4 => {
                        let c = alphabet.chars().nth(random.below(alphabet.chars().count())).unwrap();
                        Action::key(codes(letters, &c.to_string()).encode_utf16().next().unwrap())
                    }
                    4 => Action::Backspace,
                    5 => Action::Tap(random.below(page.preedit.len() + 1) as i32),
                    _ if page.syllable_listed >= 0 && !page.candidates.is_empty() => {
                        Action::Pick(random.below(page.candidates.len().min(5)) as i32)
                    }
                    _ => Action::Step(i32::MAX),
                };
                anew.s.forget_words();
                page = kept.act(action.clone());
                assert_eq!(page, anew.act(action), "{name} {seed} act {n}");
            }
        }
    }
}

#[test]
fn a_reading_taken_is_one_syllable_with_its_separator_deleted_too() {
    // fang 26, never fan gan, whatever word that is: a syllable changed never cuts the keys of one taken
    let some = [("方", -3.0, "fang"), ("案", -5.0, "an"), ("反感", -0.5, "fan gan")];
    let mut s = on(lexicon(&some, &[]), nine(), |p| {
        p.spell = true;
        p.prediction = false;
    });
    let page = s.keys("3264'26");
    s.bar(&page, "fang");
    s.cursor(5);
    s.backspace();
    assert_eq!(code(&s.end()), "fang an");
    let tapped = s.mark(1);
    assert_eq!(code(&s.bar(&tapped, "dang")), "dang'an");
    assert_eq!((lossy(&s.s.keys_pressed()).as_str(), s.s.keys_match_input()), ("326426", true));
    assert_eq!(code(&s.backspace()), "fang an");
}

// as where the syllable taken is the only one
// @Uat("PY-424")
#[test]
fn a_separator_typed_after_a_change_is_deleted_before_the_reading_is_given_back() {
    let mut s = nine_keys();
    s.keys("6442662");
    let tapped = s.mark(8);
    s.bar(&tapped, "na");
    assert_eq!(code(&s.key('\'')), "ni hao na'");
    let back = [s.backspace(), s.backspace(), s.backspace()].map(|p| code(&p));
    assert_eq!(back, ["ni hao na", "ni hao ma", "ni hao m"]);
}

// @Uat("PY-425")
#[test]
fn what_is_chosen_or_taken_already_costs_no_backspace_again() {
    let mut s = nine_keys();
    s.keys("6442662");
    for _ in 0..2 {
        let tapped = s.mark(4);
        assert_eq!(code(&s.bar(&tapped, "gao")), "ni gao'ma");
    }
    s.end();
    assert_eq!(code(&s.backspace()), "ni hao ma");
    for _ in 0..2 {
        s.mark(4);
        assert_eq!(code(&s.take("号")), "ni 号 ma");
    }
    assert_eq!(code(&s.backspace()), "ni hao ma");
}

#[test]
fn a_reading_given_back_leaves_a_character_chosen_after_it() {
    let mut s = nine_keys();
    s.keys("6442662");
    s.mark(4);
    let chosen = s.take("号");
    s.bar(&chosen, "ni");
    s.take("你");
    assert_eq!([code(&s.backspace()), code(&s.backspace())], ["ni'号 ma", "ni 号 ma"]);
}

#[test]
fn a_separator_typed_beside_a_reading_s_own_is_the_one_left() {
    let mut s = nine_keys();
    let page = s.keys("64");
    s.bar(&page, "ni");
    s.keys("2'");
    s.cursor(4);
    s.backspace();
    assert_eq!(code(&s.end()), "ni'");
    let typed = [s.backspace(), s.backspace()];
    assert_eq!([code(&typed[0]), code(&typed[1])], ["ni", "ni"]);
    assert!(bar(&typed[0]).is_empty() && bar(&typed[1]).contains(&"mi".into()));
}

#[test]
fn a_reading_taken_moves_with_the_keys_typed_before_it() {
    let mut s = nine_keys();
    let page = s.keys("64");
    s.bar(&page, "ni");
    s.cursor(0);
    s.keys("22");
    s.backspace();
    let row = code(&s.end());
    assert_eq!(code(&s.key('\'')), format!("{row}'"));
}

#[test]
fn a_reading_taken_moves_with_one_taken_or_given_back_before_it() {
    // a separator typed after it is told from its own only where it stands
    let changed = || {
        let mut s = nine_keys();
        s.keys("6442662");
        let tapped = s.mark(8);
        let na = s.bar(&tapped, "na");
        (s, na)
    };
    let (mut s, _) = changed();
    for reading in ["gao", "han"] {
        let tapped = s.mark(4);
        s.bar(&tapped, reading);
    }
    assert_eq!(code(&s.end()), "ni han'na");
    assert_eq!(code(&s.key('\'')), "ni han'na'");

    let (mut s, na) = changed();
    s.bar(&na, "ni");
    assert_eq!(code(&s.key('\'')), "ni'hao na'");

    let (mut s, na) = changed();
    s.bar(&na, "ni");
    s.take("你");
    assert_eq!(code(&s.backspace()), "ni'hao na");
    assert_eq!(code(&s.backspace()), "ni hao na");
    assert_eq!(s.s.syllables_taken(), [("na".into(), true)]);
    assert_eq!(code(&s.key('\'')), "ni hao na'");
}

#[test]
fn the_words_beside_a_phrase_s_character_are_learned_with_their_readings_and_it_is_not() {
    for (phrase, chosen) in [("hao,2=囍", "囍"), ("hao,2=那", "那")] {
        let l = Learner::new(words());
        let mut s = l.letters(|p| {
            let own = CustomPhrases::parse(phrase);
            p.phrase_book = PhraseBook::new(own, CustomPhrases::empty(), Box::new(|_| Ok(())));
        });
        s.keys("nihaoma");
        s.mark(4);
        s.take(chosen);
        assert_eq!(lossy(&s.act(Action::Pick(0)).commit), format!("你{chosen}吗"));
        assert_eq!(l.rows(), ["qp:ni||你(ni)|A|6".into(), format!("qp:ma|{chosen}|吗(ma)|A|6")]);
    }
}

#[test]
fn the_words_beside_a_phrase_s_character_count_as_used_and_follow_only_what_they_stand_after() {
    // (what is picked, the words used, which follow which, 吗好's row or 吗号's): a run corrected is one word
    for (picked, words_used, follow, run) in [
        ("你囍吗好", &["你", "吗", "好"][..], &["吗-好", "囍-吗"][..], "qp:mahao|囍|吗好(ma hao)|A|2"),
        ("你囍吗号", &["你", "吗号"], &["吗-号", "囍-吗"], "qp:mahao|囍|吗号(ma hao)|B*|2"),
    ] {
        let l = Learner::new(words());
        let mut s = l.letters(|p| {
            let own = CustomPhrases::parse("hao,2=囍");
            p.phrase_book = PhraseBook::new(own, CustomPhrases::empty(), Box::new(|_| Ok(())));
        });
        s.keys("nihaomahao");
        s.mark(4);
        s.take("囍");
        assert_eq!(lossy(&s.take(picked).commit), picked);
        assert!(l.rows().iter().any(|r| r == run), "{:?}", l.rows());
        let log = l.log.lock().unwrap();
        let mut uses: Vec<_> = log.state().word_uses.keys().map(|t| lossy(t)).collect();
        let mut pairs: Vec<_> = log.state().pairs.keys().map(|k| lossy(&k.prev) + "-" + &lossy(&k.next)).collect();
        uses.sort();
        pairs.sort();
        assert_eq!(
            (uses, pairs),
            (words_used.iter().map(ToString::to_string).collect(), follow.iter().map(ToString::to_string).collect()),
            "{picked}"
        );
        drop(log);
        let last = l.commits().pop().unwrap();
        assert!(l.log.lock().unwrap().undo(last.seq));
        let log = l.log.lock().unwrap();
        assert!(log.state().word_uses.is_empty() && log.state().pairs.is_empty(), "taken back whole");
    }
}

#[test]
fn a_separator_typed_where_a_reading_edited_was_shows() {
    let mut s = nine_keys();
    let page = s.keys("64426");
    s.bar(&page, "ni");
    for _ in 0..2 {
        s.cursor(1);
        s.backspace();
    }
    s.keys("64");
    s.end();
    s.backspace();
    s.backspace();
    assert_eq!(code(&s.key('\'')), "ni'h'");
}

// @Uat("PY-424")
#[test]
fn one_backspace_takes_back_the_character_and_the_next_its_reading() {
    let mut s = nine_keys();
    s.keys("6442662");
    let tapped = s.mark(8);
    s.bar(&tapped, "na");
    s.mark(8);
    s.take("那");
    s.key('\'');
    let back = [s.backspace(), s.backspace(), s.backspace()].map(|p| code(&p));
    assert_eq!(back, ["ni hao 那", "ni hao na", "ni hao ma"]);

    let mut s = nine_keys();
    s.keys("6442662");
    let tapped = s.mark(4);
    s.bar(&tapped, "gao");
    s.mark(4);
    s.take("高");
    s.keys("2");
    s.backspace();
    assert_eq!([code(&s.backspace()), code(&s.backspace())], ["ni gao'ma", "ni hao ma"]);
}

#[test]
fn a_phrase_s_character_picked_as_a_piece_is_not_learned_either() {
    let ni = "qp:ni||你(ni)|C|7";
    // a character of no reading is offered alone at the end only
    for (keys, phrase, chosen, rest, rows) in [
        ("nihao", "hao,2=囍", "囍", None, vec!["qp:ni||你(ni)|C|3"]),
        ("nihao", "hao,2=那", "那", None, vec![ni]),
        ("nihaoma", "hao,2=那", "那", Some("吗"), vec![ni, "qp:ma|那|吗(ma)|A|7"]),
    ] {
        let l = Learner::new(words());
        let mut s = l.letters(|p| {
            let own = CustomPhrases::parse(phrase);
            p.phrase_book = PhraseBook::new(own, CustomPhrases::empty(), Box::new(|_| Ok(())));
        });
        s.keys(keys);
        s.mark(4);
        s.take(chosen);
        s.take("你");
        let mut last = s.take(chosen);
        if let Some(rest) = rest {
            last = s.take(rest);
        }
        assert_eq!(lossy(&last.commit), format!("你{chosen}{}", rest.unwrap_or_default()));
        assert_eq!(l.rows(), rows, "{keys} {chosen}");
    }
}

#[test]
fn a_character_chosen_after_letters_that_read_as_nothing_is_learned_alone() {
    let l = Learner::new(words());
    let mut s = l.letters(|_| ());
    let typed = code(&s.keys("vvhao"));
    s.mark(typed.find("hao").unwrap() as i32 + 1);
    s.take("号");
    assert_eq!(lossy(&s.act(Action::Pick(0)).commit), "vv号");
    assert_eq!(l.rows(), ["qp:hao|v|号(hao)|A*|6"]);
}

#[test]
fn a_character_chosen_under_a_piece_picked_goes_after_the_piece() {
    let mut s = nine_keys();
    s.keys("6442662");
    let tapped = s.mark(1);
    s.bar(&tapped, "mi");
    s.mark(1);
    s.take("米");
    assert_eq!(code(&s.take("米")), "米hao ma");
    let back = [s.backspace(), s.backspace(), s.backspace()].map(|p| code(&p));
    assert_eq!(back, ["米'hao ma", "mi'hao ma", "ni hao ma"]);
}

// each way of changing what is typed through the code line, on [keys]' session: what it is then, and what stood first
type Way = (&'static str, fn(&mut Typist), &'static str, &'static str);

fn read_as(s: &mut Typist, at: i32, reading: &str) {
    let tapped = s.mark(at);
    s.bar(&tapped, reading);
}

fn chosen(s: &mut Typist, at: i32, character: &str) {
    s.mark(at);
    s.take(character);
}

// the last commit's row for all of it: its text, whether corrected, and what was first
fn whole_row(l: &Learner) -> (String, bool, String) {
    let commit = l.commits().pop().expect("a commit");
    let row = commit.rows.iter().find(|r| r.whole()).expect("a whole row");
    (lossy(&row.words.text), row.corrected(), lossy(&row.shown))
}

// what each way commits is recorded against what stood first, and is first itself from the second time on
fn recorded_as_corrected(open: fn(&Learner) -> Typist, keys: &str, ways: &[Way]) {
    let mut wrong = Vec::new();
    for &(why, way, want, stood) in ways {
        let l = Learner::new(words());
        for (time, then) in [(1, "你好吗"), (2, want)] {
            let mut s = open(&l);
            way(&mut s);
            while s.s.keys_held() > 0 {
                s.act(Action::Pick(0));
            }
            let row = whole_row(&l);
            let shown = if row.2.is_empty() { stood } else { &row.2 };
            if (row.0.as_str(), row.1, shown) != (want, want != stood, stood) {
                wrong.push(format!("{why}, {time}: {row:?}, {:?}", l.rows()));
            }
            let first = first(&open(&l).keys(keys));
            if first != then {
                wrong.push(format!("{why}, {time}: {first} first after it"));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

// @Uat("T9-119")
#[test]
fn a_correction_on_the_nine_keys_is_recorded_against_what_stood_first() {
    fn open(l: &Learner) -> Typist {
        l.nine_keys(|_| ())
    }
    let ways: [Way; 19] = [
        (
            "from the left",
            |s| {
                let page = s.keys("6442662");
                let page = s.bar(&page, "ni");
                s.bar(&page, "gao");
            },
            "你高吗",
            "你好吗",
        ),
        (
            "from the left after a piece picked",
            |s| {
                s.keys("6442662");
                let page = s.take("你");
                s.bar(&page, "gao");
            },
            "你高吗",
            "",
        ),
        (
            "from the left, more keys after it",
            |s| {
                let page = s.keys("64426");
                let page = s.bar(&page, "ni");
                s.bar(&page, "gao");
                s.keys("62");
            },
            "你高吗",
            "你好吗",
        ),
        (
            "from the left, as it stood, before the rest is typed",
            |s| {
                let page = s.keys("64");
                s.bar(&page, "ni");
                s.keys("42662");
            },
            "你好吗",
            "你好吗",
        ),
        (
            "a reading",
            |s| {
                s.keys("6442662");
                read_as(s, 4, "gao");
            },
            "你高吗",
            "你好吗",
        ),
        (
            "a character",
            |s| {
                s.keys("6442662");
                chosen(s, 4, "号");
            },
            "你号码",
            "你好吗",
        ),
        (
            "a reading and its character",
            |s| {
                s.keys("6442662");
                read_as(s, 4, "gao");
                chosen(s, 4, "搞");
            },
            "你搞吗",
            "你好吗",
        ),
        (
            "two syllables",
            |s| {
                s.keys("6442662");
                read_as(s, 4, "gao");
                chosen(s, 8, "妈");
            },
            "你高妈",
            "你好吗",
        ),
        (
            "the left's before it",
            |s| {
                let page = s.keys("6442662");
                s.bar(&page, "mi");
                read_as(s, 4, "gao");
            },
            "米高吗",
            "你好吗",
        ),
        (
            "the left's after it",
            |s| {
                s.keys("6442662");
                read_as(s, 4, "gao");
                let page = s.end();
                s.bar(&page, "mi");
            },
            "米高吗",
            "你好吗",
        ),
        (
            "the left's after a character",
            |s| {
                s.keys("6442662");
                chosen(s, 4, "号");
                let page = s.end();
                s.bar(&page, "mi");
            },
            "米号码",
            "你好吗",
        ),
        (
            "the left's alone, the character back to what it was",
            |s| {
                let page = s.keys("6442662");
                s.bar(&page, "mi");
                chosen(s, 4, "号");
                chosen(s, 4, "好");
            },
            "米好吗",
            "你好吗",
        ),
        (
            "more keys after it",
            |s| {
                s.keys("64426");
                read_as(s, 4, "gao");
                s.keys("62");
            },
            "你高吗",
            "你好吗",
        ),
        (
            "picked in pieces after it",
            |s| {
                s.keys("6442662");
                read_as(s, 4, "gao");
                s.take("你");
            },
            "你高吗",
            "",
        ),
        (
            "a piece picked before it",
            |s| {
                s.keys("6442662");
                s.take("你");
                read_as(s, 2, "gao");
            },
            "你高吗",
            "",
        ),
        (
            "taken back",
            |s| {
                s.keys("6442662");
                read_as(s, 4, "gao");
                chosen(s, 8, "妈");
                s.backspace();
                s.backspace();
            },
            "你好吗",
            "你好吗",
        ),
        (
            "taken back after more keys",
            |s| {
                s.keys("64426");
                read_as(s, 4, "gao");
                s.keys("6");
                s.backspace();
                s.backspace();
                s.keys("62");
            },
            "你好吗",
            "你好吗",
        ),
        (
            "back to what it was",
            |s| {
                s.keys("6442662");
                read_as(s, 4, "gao");
                read_as(s, 4, "hao");
            },
            "你好吗",
            "你好吗",
        ),
        (
            "the left's and it back to what they were",
            |s| {
                let page = s.keys("6442662");
                s.bar(&page, "mi");
                read_as(s, 4, "gao");
                read_as(s, 4, "hao");
                read_as(s, 1, "ni");
            },
            "你好吗",
            "你好吗",
        ),
    ];
    recorded_as_corrected(open, "6442662", &ways);
}

// @Uat("PY-428")
#[test]
fn a_character_chosen_on_letter_keys_is_recorded_against_what_stood_first() {
    let ways: [Way; 6] = [
        (
            "a character",
            |s| {
                s.keys("nihaoma");
                chosen(s, 4, "号");
            },
            "你号码",
            "你好吗",
        ),
        (
            "two",
            |s| {
                s.keys("nihaoma");
                chosen(s, 4, "号");
                chosen(s, 1, "泥");
            },
            "泥号码",
            "你好吗",
        ),
        (
            "more keys after it",
            |s| {
                s.keys("nihao");
                chosen(s, 4, "号");
                s.keys("ma");
            },
            "你号码",
            "你好码",
        ),
        (
            "a piece picked before it",
            |s| {
                s.keys("nihaoma");
                s.take("你");
                chosen(s, 6, "妈");
            },
            "你好妈",
            "",
        ),
        (
            "taken back",
            |s| {
                s.keys("nihaoma");
                chosen(s, 4, "号");
                s.backspace();
            },
            "你好吗",
            "你好吗",
        ),
        (
            "typed again where it was",
            |s| {
                s.keys("nihao");
                chosen(s, 4, "号");
                s.keys("m");
                for _ in 0..5 {
                    s.backspace();
                }
                s.keys("haoma");
            },
            "你好吗",
            "你好吗",
        ),
    ];
    recorded_as_corrected(|l| l.letters(|_| ()), "nihaoma", &ways);
    recorded_as_corrected(
        |l| l.ziranma(|_| ()),
        "nihkma",
        &[(
            "a character",
            |s| {
                s.keys("nihkma");
                chosen(s, 4, "号");
            },
            "你号码",
            "你好吗",
        )],
    );
}

fn learning_on(l: &Learner, name: &str, keys: Keys<'static>) -> Typist {
    let mut p = PinyinParts::new(l.lexicon.data, l.lexicon.index, keys);
    p.spell = name != "26";
    p.prediction = false;
    p.learn_to = l.learn_to(if name.contains("xiaohe") { "sp:Xiaohe" } else { "qp" });
    l.typist(p)
}

// the last syllable changed, then more typed: what goes on from it on some keyboards and not on others
#[test]
fn every_keyboard_records_a_correction_typed_on_after() {
    for (name, keys, letters, _) in boards() {
        let typed = match name {
            "26" | "14" | "18" => ["nihao", "ma"],
            "9" => ["64426", "62"],
            "zhuyin 9" => ["ㄋㄧㄏㄠ", "ㄇㄚ"],
            "luan17" => ["njhb", "mh"],
            _ => ["nihc", "ma"],
        };
        let group = |c: char| GROUP_SYMBOLS.iter().position(|g| g.contains(c)).unwrap();
        let typed = typed.map(|t| match name {
            "zhuyin 9" => t.chars().map(|c| ZhuyinKeys::group_code(group(c))).collect(),
            "luan17" => t.encode_utf16().collect(),
            _ => codes(letters, t).encode_utf16().collect::<Vec<u16>>(),
        });
        for by_reading in [false, true] {
            let l = Learner::new(words());
            let mut s = learning_on(&l, name, keys());
            let mut page = s.home();
            for &c in &typed[0] {
                page = s.act(Action::key(c));
            }
            let stood = first(&page);
            let tapped = s.mark(code(&page).chars().count() as i32 - 1);
            let index = 1;
            if by_reading {
                if tapped.syllables.len() < 2 {
                    continue;
                }
                s.act(Action::Syllable { index, of: tapped.syllables_id });
            } else {
                s.act(Action::Pick(index));
            }
            for &c in &typed[1] {
                page = s.act(Action::key(c));
            }
            let shown = code(&page);
            while s.s.keys_held() > 0 {
                s.act(Action::Pick(0));
            }
            let row = whole_row(&l);
            assert!(row.1 && row.2.starts_with(&stood), "{name} {by_reading}: {stood}, {shown}, {row:?}");
        }
    }
}

// changed, changed back and taken back at random: what is committed is corrected where it is not what stood first
// @Uat("T9-119")
#[test]
fn whatever_is_changed_is_recorded_against_what_stood_first() {
    let (mut corrected, mut same) = (0, 0);
    for (name, keys, letters, alphabet) in boards() {
        // a tone deleted is no key fewer
        let alphabet: Vec<char> = alphabet.chars().filter(|&c| ZhuyinKeys::tone_of(c as u16) == 0).collect();
        for seed in 0..400u64 {
            let mut random = Random(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1);
            let l = Learner::new(words());
            let mut s = learning_on(&l, name, keys());
            let mut page = s.home();
            for _ in 0..4 + random.below(5) {
                let c = alphabet[random.below(alphabet.len())];
                page = s.act(Action::key(codes(letters, &c.to_string()).encode_utf16().next().unwrap()));
            }
            // letters read as nothing: the runs beside them have rows of their own
            if page.candidates.is_empty() || !first(&page).chars().all(|c| c > '\u{3000}') {
                continue;
            }
            let (stood, pressed) = (first(&page), s.s.keys_pressed());
            let mut said = vec![code(&page)];
            let mut pieces = false;
            for _ in 0..1 + random.below(8) {
                let action = match random.below(8) {
                    0..4 => Action::Tap(random.below(page.preedit.len() + 1) as i32),
                    4 => Action::Backspace,
                    5 | 6 if !page.syllables.is_empty() => Action::Syllable {
                        index: random.below(page.syllables.len().min(4)) as i32,
                        of: page.syllables_id,
                    },
                    _ if page.syllable_listed >= 0 && !page.candidates.is_empty() => {
                        Action::Pick(random.below(page.candidates.len().min(3)) as i32)
                    }
                    _ => continue,
                };
                // a key's own letter is typed, not read otherwise
                let letter = |t: &str| t.starts_with(|c: char| c.is_ascii_uppercase());
                if matches!(action, Action::Syllable { index, .. } if letter(&bar(&page)[index as usize])) {
                    continue;
                }
                said.push(format!("{action:?}"));
                page = s.act(action);
                said.push(code(&page));
                pieces |= s.s.picks_held() > 0;
            }
            let whole = s.end();
            if s.s.keys_pressed() != pressed || s.s.picks_held() > 0 || whole.candidates.is_empty() {
                continue;
            }
            let picked = lossy(&s.act(Action::Pick(0)).commit);
            if picked.is_empty() || l.commits().is_empty() {
                continue;
            }
            let row = whole_row(&l);
            if row.0 != picked {
                continue;
            }
            assert_eq!(row.1, picked != stood, "{name} {seed}: {stood}, {said:?}, {row:?}");
            let untold = |r: &&Row| r.corrected() && r.shown.is_empty();
            let commit = l.commits().pop().expect("a commit");
            assert_eq!(commit.rows.iter().find(untold), None, "{name} {seed}: {said:?}");
            // what comes after a piece gone back to is read anew, and what stood there is not kept
            assert!(pieces || row.2 == stood, "{name} {seed}: {stood}, {said:?}, {row:?}");
            *(if row.1 { &mut corrected } else { &mut same }) += 1;
        }
    }
    assert!(corrected > 150 && same > 150, "{corrected} corrected, {same} not");
}

// nothing is held any more, but the letters are still the reading's
#[test]
fn a_reading_edited_within_is_recorded_as_one_taken_as_it_comes() {
    let l = Learner::new(words());
    let mut s = l.nine_keys(|_| ());
    s.keys("426");
    read_as(&mut s, 1, "gan");
    s.cursor(1);
    s.backspace();
    s.end();
    s.keys("62");
    s.act(Action::Pick(0));
    assert_eq!(whole_row(&l), ("案吗".into(), true, "好吗".into()));
}

#[test]
fn a_reading_edited_within_is_corrected_with_another_syllable_still_held() {
    let l = Learner::new(words());
    let mut s = l.nine_keys(|_| ());
    let page = s.keys("6442662");
    s.bar(&page, "mi");
    chosen(&mut s, 7, "妈");
    s.cursor(1);
    s.key('4');
    s.end();
    s.act(Action::Pick(0));
    let row = whole_row(&l);
    assert!(row.1 && row.0 != row.2, "{row:?}");
}

#[test]
fn a_syllable_edited_after_the_change_counts_as_it_stands_then() {
    let l = Learner::new(words());
    let mut s = l.nine_keys(|_| ());
    s.keys("6442662");
    read_as(&mut s, 1, "mi");
    // 吗's first key taken out and another put at its end
    s.cursor(6);
    s.backspace();
    s.end();
    s.keys("6");
    s.act(Action::Pick(0));
    assert_eq!(whole_row(&l), ("米好案".into(), true, "你好案".into()));
    // what the first input's changes noted is none of the next one's
    s.keys("426");
    let page = s.end();
    s.bar(&page, "gan");
    s.act(Action::Pick(0));
    assert_eq!(whole_row(&l), ("感".into(), true, "好".into()));
}

// a first syllable's keys, the reading and character standing for them, the word and the reading of its rest
const TYPED_ON: [(&str, &str, &str, &str); 29] = [
    ("shi", "是", "时间", "jian"),
    ("shen", "身", "什么", "me"),
    ("zhong", "中", "中国", "guo"),
    ("xian", "先", "现在", "zai"),
    ("mei", "每", "没有", "you"),
    ("jin", "近", "今天", "tian"),
    ("ke", "可", "可以", "yi"),
    ("zhi", "之", "知道", "dao"),
    ("dian", "点", "电话", "hua"),
    ("xue", "学", "学校", "xiao"),
    ("gong", "共", "公司", "si"),
    ("shou", "手", "手机", "ji"),
    ("da", "大", "大家", "jia"),
    ("sheng", "生", "生日", "ri"),
    ("jia", "家", "加油", "you"),
    ("hao", "好", "好的", "de"),
    ("bei", "被", "北京", "jing"),
    ("ming", "名", "明天", "tian"),
    ("wan", "万", "晚上", "shang"),
    ("chi", "吃", "吃饭", "fan"),
    ("kan", "看", "看到", "dao"),
    ("shui", "水", "水果", "guo"),
    ("peng", "碰", "朋友", "you"),
    ("lao", "老", "老师", "shi"),
    ("qi", "其", "汽车", "che"),
    ("huo", "或", "火车", "che"),
    ("fei", "非", "飞机", "ji"),
    ("ji", "及", "机会", "hui"),
    ("jie", "节", "结果", "guo"),
];

fn nine_digits(letters: &str) -> String {
    let keys = ["abc", "def", "ghi", "jkl", "mno", "pqrs", "tuv", "wxyz"];
    letters.chars().map(|c| (keys.iter().position(|k| k.contains(c)).unwrap() + 2).to_string()).collect()
}

#[test]
fn a_reading_taken_as_it_stood_then_typed_on_corrects_nothing() {
    for (read, character, word, rest) in TYPED_ON {
        let whole = format!("{read} {rest}");
        let l = Learner::new(lexicon(&[(character, -2.0, read), (word, -2.5, &whole)], &[]));
        for from_the_left in [true, false] {
            let mut s = l.nine_keys(|_| ());
            let page = s.keys(&nine_digits(read));
            assert_eq!(first(&page), character);
            if from_the_left {
                s.bar(&page, read);
            } else {
                read_as(&mut s, 1, read);
                s.end();
            }
            assert_eq!(first(&s.keys(&nine_digits(rest))), word, "{whole}");
            s.act(Action::Pick(0));
            assert_eq!(whole_row(&l), (word.into(), false, word.into()), "{whole}");
        }
    }
}

#[test]
fn a_word_accepted_after_its_reading_is_taken_as_it_stood_stays_first() {
    let words = [("是", -2.0, "shi"), ("时间", -2.5, "shi jian"), ("事件", -4.0, "shi jian")];
    let l = Learner::new(lexicon(&words, &[]));
    let open = || l.nine_keys(|p| p.prediction = false);
    let correct = || {
        let mut s = open();
        s.keys("7445426");
        s.take("事件");
    };
    // used more, so that only two corrections in a row put the other first
    for _ in 0..3 {
        let mut s = open();
        s.keys("7445426");
        s.take("时间");
    }
    correct();
    let mut s = open();
    let page = s.keys("744");
    s.bar(&page, "shi");
    s.keys("5426");
    s.take("时间");
    correct();
    assert_eq!(first(&open().keys("7445426")), "时间");
    correct();
    assert_eq!(first(&open().keys("7445426")), "事件");
}

#[test]
fn a_reading_that_did_not_stand_is_a_correction_beside_one_that_did() {
    let more = [("你", -2.0, "ni"), ("米", -3.0, "mi"), ("是", -2.0, "shi"), ("时间", -2.5, "shi jian")];
    let typed = |readings: &[&str]| {
        let l = Learner::new(lexicon(&more, &[]));
        let mut s = l.nine_keys(|_| ());
        let page = s.keys("64");
        let mut page = s.bar(&page, readings[0]);
        for r in &readings[1..] {
            read_as(&mut s, 1, r);
            page = s.end();
        }
        assert_eq!(page.syllable_listed, -1);
        let page = s.keys("744");
        s.bar(&page, "shi");
        s.keys("5426");
        s.act(Action::Pick(0));
        let commit = l.commits().pop().unwrap();
        let time = commit.rows.iter().find(|r| !r.whole() && lossy(&r.words.text) == "时间").expect("a row of its own");
        assert!(!time.corrected(), "{readings:?}: {}", lossy(&time.shown));
        whole_row(&l)
    };
    assert_eq!(typed(&["mi"]), ("米时间".into(), true, "你时间".into()));
    assert_eq!(typed(&["ni"]), ("你时间".into(), false, "你时间".into()));
    assert_eq!(typed(&["mi", "ni"]), ("你时间".into(), false, "你时间".into()));
}

// keys, a reading taken off the left, more keys, the first picked: a correction only where taking it changed what stood
#[test]
fn a_reading_taken_that_changed_nothing_corrects_nothing_on_any_keyboard() {
    let fuzzy = || {
        let fuzzies = [Fuzzy::SSh, Fuzzy::CCh, Fuzzy::ZZh];
        Keys::Keyed(Box::new(T9Segmenter::new(&fuzzies, false, NineKeyLetters::standard(), false)))
    };
    let mut lexicon_words = words_listed();
    lexicon_words.extend([
        ("是", -2.5, "shi"),
        ("四", -2.4, "si"),
        ("晒", -4.0, "shai"),
        ("时间", -2.5, "shi jian"),
        ("四季", -2.6, "si ji"),
        ("节", -3.0, "jie"),
        ("接话", -4.0, "jie hua"),
        ("和", -2.2, "he"),
        ("个", -2.2, "ge"),
    ]);
    let lexicon = lexicon(&lexicon_words, &[]);
    let boards = boards().into_iter().chain([("9 fuzzy", fuzzy as fn() -> Keys<'static>, None, "2466423754".into())]);
    for (name, keys, letters, alphabet) in boards.filter(|b| !b.0.ends_with("26")) {
        let alphabet: Vec<char> = alphabet.chars().collect();
        let (mut unchanged, mut changed) = (0, 0);
        for seed in 0..300u64 {
            let mut random = Random(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ 0x1234 | 1);
            let l = Learner::new(lexicon);
            let mut s = learning_on(&l, name, keys());
            let typed = |s: &mut Typist, random: &mut Random, most: usize| {
                let mut page = s.end();
                for _ in 0..1 + random.below(most) {
                    let c = alphabet[random.below(alphabet.len())].to_string();
                    page = s.act(Action::key(codes(letters, &c).encode_utf16().next().unwrap()));
                }
                page
            };
            let page = typed(&mut s, &mut random, 5);
            // letters read as nothing are one run, whose bounds a reading taken in it moves
            let whole = |s: &Snapshot| !s.candidates.is_empty() && first(s).chars().all(|c| c > '\u{3000}');
            if page.syllables.is_empty() || !whole(&page) {
                continue;
            }
            let stood = (first(&page), code(&page).replace(['\'', ' '], ""));
            let index = if random.below(2) == 0 { 0 } else { random.below(page.syllables.len()) };
            let reading = bar(&page)[index].clone();
            let page = s.act(Action::Syllable { index: index as i32, of: page.syllables_id });
            let taken = (first(&page), code(&page).replace(['\'', ' '], ""));
            if typed(&mut s, &mut random, 4).candidates.is_empty() {
                continue;
            }
            s.act(Action::Pick(0));
            if s.s.keys_held() > 0 || l.commits().is_empty() {
                continue;
            }
            let row = whole_row(&l);
            let said = format!("{name} {seed}: {stood:?}, {reading} taken: {taken:?}, {row:?}");
            let first_other = stood.0.chars().zip(taken.0.chars()).position(|(a, b)| a != b);
            if stood == taken {
                assert!(!row.1, "{said}");
                unchanged += 1;
            } else if let Some(at) = first_other
                && !reading.starts_with(|c: char| c.is_ascii_uppercase())
                && row.0.chars().take(at + 1).eq(taken.0.chars().take(at + 1))
            {
                assert!(row.1, "{said}");
                changed += 1;
            }
        }
        assert!(unchanged > 20 && changed > 15, "{name}: {unchanged} unchanged, {changed} changed");
    }
}

#[test]
fn no_word_is_a_correction_of_nothing() {
    let mut words_said = 0;
    for (name, keys, letters, alphabet) in boards() {
        let alphabet: Vec<char> = alphabet.chars().collect();
        for seed in 0..200u64 {
            let mut random = Random(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ 0x55 | 1);
            let l = Learner::new(words());
            let mut s = learning_on(&l, name, keys());
            let mut page = s.home();
            for _ in 0..60 {
                let action = match random.below(20) {
                    0..9 => {
                        let c = alphabet[random.below(alphabet.len())].to_string();
                        Action::key(codes(letters, &c).encode_utf16().next().unwrap())
                    }
                    9..13 => Action::Tap(random.below(page.preedit.len() + 1) as i32),
                    13..15 => Action::Backspace,
                    15..18 if !page.syllables.is_empty() => {
                        Action::Syllable { index: random.below(page.syllables.len()) as i32, of: page.syllables_id }
                    }
                    18.. if !page.candidates.is_empty() => {
                        Action::Pick(random.below(page.candidates.len().min(4)) as i32)
                    }
                    _ => continue,
                };
                page = s.act(action);
            }
            for r in l.commits().iter().flat_map(|c| &c.rows).filter(|r| r.flags & Row::LEVELS == Row::WORD) {
                words_said += 1;
                let same = r.shown.is_empty() || r.shown == r.words.text;
                assert!(!(r.corrected() && same), "{name} {seed}: {:?}", l.rows());
            }
        }
    }
    assert!(words_said > 1000, "{words_said}");
}

// each place is told once, whatever lies over it
// 奇 is the same by either reading, and the word it was in is no more
#[test]
fn a_reading_taken_that_changed_only_the_characters_beside_it_is_a_correction() {
    let words =
        [("奇里", -1.5, "pi li"), ("奇", -2.0, "pi/qi"), ("己", -2.0, "ji"), ("里", -4.0, "li"), ("吗", -3.0, "ma")];
    let l = Learner::new(lexicon(&words, &[]));
    let mut s = l.nine_keys(|_| ());
    let page = s.keys("745462");
    assert_eq!(first(&page), "奇里吗");
    assert_eq!(first(&s.bar(&page, "qi")), "奇己吗");
    s.keys("62");
    s.act(Action::Pick(0));
    assert_eq!(whole_row(&l), ("奇己吗吗".into(), true, "奇里吗吗".into()));
}

// 哈 over 42 and 哦 over 6 are one piece once a reading is taken over all of 426, though its 哈 is the same
#[test]
fn what_stood_under_a_longer_reading_taken_is_kept_whole() {
    let words = [("哈", -3.0, "ha/hao"), ("哦", -3.0, "o"), ("哈哦", -1.5, "ha o"), ("吗", -3.0, "ma")];
    let l = Learner::new(lexicon(&words, &[]));
    let mut s = l.nine_keys(|_| ());
    let page = s.keys("426");
    assert_eq!(first(&page), "哈哦");
    let page = s.bar(&page, "hao");
    assert_eq!(first(&page), "哈");
    assert_eq!(first(&s.keys("62")), "哈吗");
    s.act(Action::Pick(0));
    assert_eq!(whole_row(&l), ("哈吗".into(), true, "哈哦吗".into()));
}

#[test]
fn what_stood_first_is_put_together_once() {
    let shown = |name: &str, way: fn(&mut Typist)| {
        let keys = boards().into_iter().find(|b| b.0 == name).expect("a board").1();
        let l = Learner::new(words());
        let mut s = learning_on(&l, name, keys);
        way(&mut s);
        s.end();
        s.act(Action::Pick(0));
        whole_row(&l)
    };
    // a reading taken, then a key put in within the syllable before it
    let over = shown("luan17", |s| {
        let page = s.keys("hhh");
        s.act(Action::Syllable { index: 1, of: page.syllables_id });
        s.cursor(2);
        s.keys("h");
    });
    // a key's reading of a syllable, a separator after it, made its initial, and the next one changed
    let alone = shown("zhuyin 9", |s| {
        s.act(Action::key(63655));
        let page = s.act(Action::key(63654));
        s.bar(&page, "ㄢ");
        read_as(s, 0, "ㄓ");
        let page = s.mark(2);
        s.act(Action::Syllable { index: 2, of: page.syllables_id });
    });
    assert_eq!(over, ("hh哈".into(), true, "哈好".into()));
    assert_eq!(alone, ("ㄓㄐ".into(), true, "案高".into()));
}

#[test]
fn a_reading_given_back_moves_what_stood_after_it() {
    let l = Learner::new(words());
    let mut s = l.nine_keys(|_| ());
    s.keys("6442662");
    chosen(&mut s, 4, "号");
    let page = s.end();
    s.bar(&page, "mi");
    s.backspace();
    s.end();
    s.act(Action::Pick(0));
    assert_eq!(whole_row(&l), ("你号码".into(), true, "你好吗".into()));
}

// the decoder's own first is what it made of the keys alone
#[test]
fn the_first_of_what_a_change_left_is_not_the_decoders_own() {
    let own = |way: fn(&mut Typist)| {
        let l = Learner::new(words());
        let mut s = l.nine_keys(|_| ());
        way(&mut s);
        s.act(Action::Pick(0));
        let commit = l.commits().pop().expect("a commit");
        commit.rows.iter().map(|r| (r.corrected(), r.own_first())).filter(|r| r.0).collect::<Vec<_>>()
    };
    let changed: [fn(&mut Typist); 2] = [
        |s| {
            let page = s.keys("6442662");
            let page = s.bar(&page, "ni");
            s.bar(&page, "gao");
        },
        |s| {
            s.keys("6442662");
            read_as(s, 4, "gao");
        },
    ];
    for way in changed {
        let rows = own(way);
        assert!(!rows.is_empty() && rows.iter().all(|r| !r.1), "{rows:?}");
    }
}

#[test]
fn the_word_corrected_alone_is_the_one_recorded_so() {
    let l = Learner::new(words());
    let mut s = l.nine_keys(|_| ());
    s.keys("6442662");
    read_as(&mut s, 4, "gao");
    s.act(Action::Pick(0));
    let kind = l.nine_kind();
    let row = |keys: &str, prev: &str, words: &str, how: &str| format!("{kind}:{keys}|{prev}|{words}|{how}");
    assert_eq!(
        l.rows(),
        [
            row("6442662", "", "你高吗(ni gao ma)", "H*|3"),
            row("64", "", "你(ni)", "H|4"),
            row("426", "你", "高(gao)", "H*|4"),
            row("62", "高", "吗(ma)", "H|4"),
        ]
    );
}

#[test]
fn a_run_beside_a_phrase_s_character_is_recorded_against_what_stood_first() {
    let l = Learner::new(words());
    let mut s = l.letters(|p| {
        let own = CustomPhrases::parse("hao,2=囍");
        p.phrase_book = PhraseBook::new(own, CustomPhrases::empty(), Box::new(|_| Ok(())));
    });
    s.keys("nihaomahao");
    chosen(&mut s, 4, "囍");
    let row = code(&s.end());
    chosen(&mut s, row.find("ma").unwrap() as i32 - 1, "妈");
    assert_eq!(lossy(&s.act(Action::Pick(0)).commit), "你囍妈好");
    assert!(l.rows().iter().any(|r| r == "qp:mahao|囍|妈好(ma hao)|A*|2"), "{:?}", l.rows());
}

// a key that showed nothing as it was typed has a backspace of its own
#[test]
fn every_backspace_changes_what_is_shown() {
    let mut idle = Vec::new();
    let mut pressed = 0;
    for (name, keys, letters, alphabet) in boards() {
        let alphabet: Vec<char> = alphabet.chars().chain(['\'']).collect();
        for seed in 0..200u64 {
            let mut random = Random(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1);
            let mut s = on(words(), keys(), |p| {
                p.spell = name != "26";
                p.prediction = false;
            });
            let mut page = s.home();
            let mut said: Vec<String> = Vec::new();
            for _ in 0..60 {
                let action = match random.below(12) {
                    0..4 => {
                        let c = alphabet[random.below(alphabet.len())];
                        Action::key(codes(letters, &c.to_string()).encode_utf16().next().unwrap())
                    }
                    4..6 => Action::Backspace,
                    6..8 => Action::Tap(random.below(page.preedit.len() + 1) as i32),
                    8 => Action::Step(i32::MAX),
                    9 | 10 if !page.syllables.is_empty() => {
                        let index = random.below(page.syllables.len()) as i32;
                        Action::Syllable { index, of: page.syllables_id }
                    }
                    _ if !page.candidates.is_empty() => Action::Pick(random.below(page.candidates.len().min(5)) as i32),
                    _ => continue,
                };
                let keys = s.s.keys_pressed();
                let before = page;
                let back = action == Action::Backspace;
                said.push(match &action {
                    Action::Key { char, .. } => format!("key {char:x}"),
                    Action::Syllable { index, .. } => format!("take {}", lossy(&before.syllables[*index as usize])),
                    a => format!("{a:?}"),
                });
                page = s.act(action);
                said.push(format!("[{}]", code(&page)));
                if page.preedit.is_empty() {
                    said.clear();
                }
                let texts = |p: &Snapshot| p.candidates.iter().map(|c| lossy(c)).collect::<Vec<_>>();
                let at = |p: &Snapshot| (code(p), p.cursor, texts(p), p.total, bar(p), p.syllable_listed);
                if back && !before.preedit.is_empty() && before.cursor != 0 {
                    pressed += 1;
                    if at(&before) == at(&page) && keys == s.s.keys_pressed() {
                        idle.push(format!("{name} {seed}: {}", said[said.len().saturating_sub(24)..].join(" ")));
                    }
                }
            }
        }
    }
    assert!(
        idle.is_empty() && pressed > 1000,
        "{} of {pressed}:\n{}",
        idle.len(),
        idle[..idle.len().min(12)].join("\n")
    );
}

// the row with gao taken for the hao of ni hao ma, the cursor then at the row's place [at]
fn gao_taken(at: i32) -> (Typist, Snapshot) {
    let mut s = nine_keys();
    let typed = s.keys("6442662");
    read_as(&mut s, 4, "gao");
    // tapped again: no more the last thing done
    s.mark(4);
    assert_eq!(code(&s.cursor(at)), "ni gao'ma");
    (s, typed)
}

// @Uat("T9-121")
#[test]
fn backspace_at_a_reading_taken_or_its_separator_gives_every_reading_back() {
    // past the separator put in after it, and before that
    for at in [7, 6] {
        let (mut s, typed) = gao_taken(at);
        let back = s.backspace();
        assert_eq!((code(&back), back.cursor, first(&back)), (code(&typed), 6, first(&typed)), "{at}");
        assert_eq!(s.s.keys_pressed(), u16s("6442662"), "{at}");
        let all = nine_keys_at_hao();
        assert_eq!(listed(&s.mark(4)), listed(&all), "{at}");
        s.cursor(6);
        assert_eq!(code(&s.backspace()), "ni ha ma", "{at}: then a key");
    }
}

fn nine_keys_at_hao() -> Snapshot {
    let mut s = nine_keys();
    s.keys("6442662");
    s.mark(4)
}

// @Uat("T9-122")
#[test]
fn a_separator_pressed_beside_a_reading_taken_goes_alone() {
    let (mut s, typed) = gao_taken(7);
    // the one put in is the user's from here on
    s.key('\'');
    assert_eq!(code(&s.backspace()), "ni gao ma");
    assert_eq!(code(&s.backspace()), code(&typed));
    // the reading before it, and it stays
    let (mut s, _) = gao_taken(7);
    s.key('\'');
    s.cursor(6);
    let back = s.backspace();
    assert_eq!((code(&back), back.cursor), ("ni hao'ma".into(), 6));
    // pressed before the reading was taken
    let mut s = nine_keys();
    s.keys("64426'62");
    read_as(&mut s, 4, "gao");
    s.cursor(7);
    assert_eq!([code(&s.backspace()), code(&s.backspace())], ["ni gao ma", "ni hao ma"]);
}

// the reading before a 分词 deleted is one syllable still, however the next is taken
// @Uat("T9-122")
#[test]
fn a_reading_after_a_separator_deleted_does_not_run_into_the_one_before() {
    let some = [("西", -3.0, "xi"), ("安", -3.0, "an"), ("先", -2.0, "xian"), ("你", -2.0, "ni"), ("好", -2.0, "hao")];
    let row = |typed: &str, first: &str, then: &str, second: &str| {
        let mut s = on(lexicon(&some, &[]), nine(), |p| {
            p.spell = true;
            p.prediction = false;
        });
        let page = s.keys(typed);
        s.bar(&page, first);
        s.key('\'');
        assert_eq!(code(&s.backspace()), first);
        let page = s.keys(then);
        s.bar(&page, second)
    };
    let hao = row("64", "ni", "426", "hao");
    assert_eq!((code(&hao), first(&hao)), ("ni hao".into(), "你好".into()));
    let an = row("94", "xi", "26", "an");
    assert_eq!((code(&an), first(&an)), ("xi an".into(), "西安".into()));

    // both taken, 分词 pressed between them
    let mut s = nine_keys();
    let page = s.keys("64426");
    let ni = s.bar(&page, "ni");
    assert_eq!(code(&s.bar(&ni, "hao")), "ni'hao");
    s.cursor(3);
    s.key('\'');
    let back = s.backspace();
    assert_eq!((code(&back), first(&back)), ("ni hao".into(), "你好".into()));
    assert_eq!(s.s.syllables_taken(), [("ni".into(), true), ("hao".into(), true)]);
    // pressed again it is the user's again, from before it too
    for at in [3, 2] {
        s.cursor(at);
        assert_eq!(code(&s.key('\'')), "ni'hao", "{at}");
        assert_eq!(code(&s.backspace()), "ni hao", "{at}");
    }
    let back = s.backspace();
    assert_eq!((code(&back), s.s.syllables_taken()), ("ni hao".into(), vec![("hao".into(), true)]));
}

#[test]
fn a_key_typed_after_a_reading_taken_is_apart_from_it() {
    // before its own separator, and before one pressed ahead of it
    for typed in ["6426", "64'26"] {
        let mut s = nine_keys();
        let page = s.keys(typed);
        s.bar(&page, "ni");
        s.cursor(2);
        s.keys("426");
        let mut page = s.end();
        assert_eq!(s.s.syllables_taken(), [("ni".into(), true)], "{typed}");
        while !bar(&page).contains(&"hao".into()) {
            page = s.step(-1);
        }
        let hao = s.bar(&page, "hao");
        assert_eq!(s.s.syllables_taken(), [("ni".into(), true), ("hao".into(), true)], "{typed}: {}", code(&hao));
        assert!(first(&hao).starts_with("你好"), "{typed}: {}", first(&hao));
    }
}

#[test]
fn a_reading_taken_right_after_a_separator_pressed_is_undone_first() {
    let mut s = nine_keys();
    let page = s.keys("64'");
    let taken = s.bar(&page, "mi");
    assert_eq!(code(&taken), "mi'");
    let back = s.backspace();
    assert_eq!((code(&back), bar(&back)), (code(&page), bar(&page)));
}

#[test]
fn a_backspace_within_a_reading_taken_deletes_a_letter() {
    let (mut s, _) = gao_taken(5);
    assert_eq!(code(&s.backspace()), "ni g o'ma");
    // no reading any more: letters
    s.cursor(6);
    assert_eq!(code(&s.backspace()), "ni g'ma");
}

// @Uat("T9-123")
#[test]
fn a_reading_given_back_in_the_middle_leaves_the_rest_as_it_was() {
    let mut s = nine_keys();
    s.keys("6442662");
    read_as(&mut s, 8, "na");
    read_as(&mut s, 4, "gao");
    chosen(&mut s, 0, "泥");
    chosen(&mut s, 3, "搞");
    let row = s.end();
    assert_eq!(code(&row), "泥 搞'na");
    s.cursor(3);
    // the character first, then its reading
    let character = s.backspace();
    assert_eq!((code(&character), first(&character)), ("泥 gao'na".into(), "泥高那".into()));
    let reading = s.backspace();
    assert_eq!((code(&reading), first(&reading), reading.cursor), ("泥 hao na".into(), "泥好那".into(), 5));
    // the other reading taken still goes back as itself
    s.end();
    assert_eq!(code(&s.backspace()), "泥 hao ma");
}

// @Uat("T9-123")
#[test]
fn a_word_picked_over_a_reading_taken_is_undone_before_it() {
    let mut s = nine_keys();
    let page = s.keys("6442662");
    let taken = s.bar(&page, "ni");
    let you = s.take("你");
    assert_eq!(code(&s.take("好")), "你好ma");
    let ni = [("ni".to_string(), true)];
    let back = s.backspace();
    assert_eq!((code(&back), shown(&back), s.s.syllables_taken()), (code(&you), shown(&you), ni.to_vec()));
    let back = s.backspace();
    assert_eq!((code(&back), shown(&back), s.s.syllables_taken()), (code(&taken), shown(&taken), ni.to_vec()));
    let back = s.backspace();
    assert_eq!((code(&back), bar(&back), s.s.syllables_taken()), (code(&page), bar(&page), vec![]));

    let mut s = nine_keys();
    let page = s.keys("6442662");
    s.bar(&page, "mi");
    s.take("米");
    assert_eq!(code(&s.backspace()), "mi'hao ma");
    assert_eq!(s.s.syllables_taken(), [("mi".into(), true)]);
    assert_eq!(code(&s.backspace()), code(&page));
}

#[test]
fn a_reading_given_back_after_a_piece_picked_leaves_the_piece() {
    let mut s = nine_keys();
    s.keys("6442662");
    read_as(&mut s, 4, "gao");
    s.take("你");
    s.cursor(4);
    let back = s.backspace();
    assert_eq!((code(&back), back.cursor), ("你hao ma".into(), 4));
}

#[test]
fn a_tone_after_a_reading_given_back_stays() {
    let (mut s, keys) = zhuyin_nine("ㄋㄧˇㄏㄠˇ");
    keys.into_iter().for_each(|c| {
        s.act(Action::key(c));
    });
    let typed = s.end();
    let tapped = s.mark(0);
    let other = s.act(Action::Syllable { index: 1, of: tapped.syllables_id });
    s.mark(4);
    // before the tone, after the syllable's two symbols
    s.cursor(2);
    let back = s.backspace();
    assert_ne!(code(&other), code(&typed));
    assert_eq!((code(&back), back.cursor, s.s.keys_held()), (code(&typed), 2, 6));
}

// @Uat("T9-121")
#[test]
fn a_reading_taken_is_given_back_on_every_keyboard() {
    for ((name, keys, letters, _), past) in boards().into_iter().flat_map(|b| [(b.clone(), 0), (b, 1)]) {
        let typed = match name {
            "26" | "xiaohe 26" => continue,
            "9" => "6442662".into(),
            "luan17" => "njhhmh".into(),
            "zhuyin 9" => lossy(&zhuyin_nine("ㄋㄧㄏㄠㄇㄚ").1),
            n if n.starts_with("xiaohe") => codes(letters, "nihcma"),
            _ => codes(letters, "nihaoma"),
        };
        // what else 18 keys and 乱序17 read there
        let words =
            [&words_listed()[..], &[("海", -4.0, "hai"), ("怕", -4.0, "pa"), ("花", -4.0, "hua"), ("后", -4.0, "hou")]]
                .concat();
        let mut s = on(lexicon(&words, &[("你好", "吗", -0.5)]), keys(), |p| {
            p.spell = true;
            p.prediction = false;
        });
        let typed = s.keys(&typed);
        let held = s.s.keys_held();
        let (from, to) = typed.preedit_syllables[1];
        let mut taken = s.mark(from);
        // one taken, then the next in its place
        for index in 1..taken.syllables.len().min(3) as i32 {
            s.act(Action::Syllable { index, of: taken.syllables_id });
            taken = s.mark(from);
        }
        assert_ne!(code(&taken), code(&typed), "{name}");
        s.cursor(taken.preedit_syllables[1].1 + 1 + past);
        let back = s.backspace();
        assert_eq!((code(&back), back.cursor, first(&back)), (code(&typed), to + 1, first(&typed)), "{name} {past}");
        assert_eq!((s.s.keys_held(), s.s.keys_match_input()), (held, true), "{name} {past}");
        s.backspace();
        assert_eq!(s.s.keys_held(), held - 1, "{name} {past}");
    }
}

// @Uat("T9-114")
#[test]
fn a_letter_taken_is_given_back_with_the_cursor_after_it() {
    let mut s = nine_keys();
    let page = s.keys("223");
    let page = s.bar(&page, "字母 A");
    s.bar(&page, "字母 B");
    s.keys("6");
    let taken = code(&s.cursor(1));
    let back = s.backspace();
    assert!(code(&back) != taken && bar(&back).contains(&"C".into()), "{}", code(&back));
    assert_eq!((back.cursor, s.s.keys_held()), (1, 4));
    s.backspace();
    assert_eq!(s.s.keys_held(), 3);
}

#[test]
fn a_reading_given_back_is_not_learned_as_taken() {
    let l = Learner::new(words());
    let nine = || {
        let kind = l.nine_kind();
        let to = l.learn_to(&kind);
        l.nine_keys(move |p| p.learn_to = to)
    };
    let mut s = nine();
    let typed = bar(&s.keys("426"));
    s.keys("62");
    read_as(&mut s, 0, "gan");
    s.mark(0);
    s.cursor(3);
    assert_eq!(code(&s.backspace()), "hao ma");
    s.end();
    s.act(Action::Pick(0));
    assert_eq!(whole_row(&l), ("号码".into(), false, "号码".into()));
    assert_eq!(bar(&nine().keys("426")), typed);
}

// typed, tapped, taken, picked, moved, deleted at random: every Backspace from there on takes a key or something done
// to the keys, one reading taken at most, those left apart from the next, and in the end nothing is left
#[test]
fn backspaces_always_end_at_nothing() {
    let mut given = 0;
    for (name, keys, letters, alphabet) in boards() {
        let alphabet: Vec<char> = alphabet.chars().chain(['\'']).collect();
        for seed in 0..200u64 {
            let mut random = Random(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ 0x99 | 1);
            let mut s = on(words(), keys(), |p| {
                p.spell = name != "26";
                p.prediction = false;
            });
            let mut page = s.home();
            let mut done = 0;
            for _ in 0..50 {
                let action = match random.below(12) {
                    0..4 => {
                        let c = alphabet[random.below(alphabet.len())];
                        Action::key(codes(letters, &c.to_string()).encode_utf16().next().unwrap())
                    }
                    4 => Action::Backspace,
                    5 | 6 => Action::Tap(random.below(page.preedit.len() + 1) as i32),
                    7 => Action::Cursor(random.below(page.preedit.len() + 1) as i32),
                    8..11 if !page.syllables.is_empty() => {
                        let index = random.below(page.syllables.len()) as i32;
                        Action::Syllable { index, of: page.syllables_id }
                    }
                    // a character in place, or a piece
                    _ if !page.candidates.is_empty() => Action::Pick(random.below(page.candidates.len().min(5)) as i32),
                    _ => continue,
                };
                done += 1;
                page = s.act(action);
                assert!(s.s.keys_match_input(), "{name} {seed}: {}", code(&page));
                let taken = s.s.syllables_taken();
                assert!(taken.iter().all(|t| t.1), "{name} {seed}: {} {taken:?}", code(&page));
            }
            let mut left = done * 2 + 2;
            while !page.preedit.is_empty() {
                if page.cursor == 0 || random.below(3) == 0 {
                    page = s.cursor(1 + random.below(page.preedit.len()) as i32);
                }
                if page.cursor == 0 {
                    page = s.end();
                }
                let (row, held) = (code(&page), s.s.keys_held());
                let (taken, picked) = (s.s.syllables_taken(), s.s.pieces_picked());
                page = s.backspace();
                let now = s.s.syllables_taken();
                let said = || format!("{name} {seed}: {row} {taken:?} -> {} {now:?}", code(&page));
                assert!(now.iter().all(|t| t.1), "{}", said());
                assert!(taken.iter().filter(|t| !now.contains(t)).count() <= 1, "{}", said());
                assert!(now == taken || s.s.pieces_picked() == picked, "{}", said());
                given += usize::from(s.s.keys_held() == held && code(&page) != row);
                assert!(s.s.keys_match_input(), "{name} {seed}: {row}");
                left -= 1;
                assert!(left > 0, "{name} {seed}: {row}");
            }
            assert_eq!(s.s.keys_held(), 0, "{name} {seed}");
        }
    }
    assert!(given > 500, "{given}");
}
