// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! A syllable tapped in the code line: its characters and readings listed, and it alone changed.

use crate::boards::{code, codes, first, nine, nine_on, on, plain, scheme, shuangpin};
use crate::typist::{Learner, Lexicon, Typist, bar, lexicon, shown};
use youmo_engine::phrase::{CustomPhrases, PhraseBook};
use youmo_engine::pinyin::{GROUP_SYMBOLS, NineKeyLetters, PinyinSegmenter, ShuangpinSegmenter, ZhuyinKeys};
use youmo_engine::session::{Action, Keys, Session, Snapshot};
use youmo_engine::text::lossy;

fn words() -> Lexicon {
    lexicon(
        &[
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
        ],
        &[("你好", "吗", -0.5)],
    )
}

fn nine_keys() -> Typist {
    on(words(), nine(), |p| {
        p.spell = true;
        p.prediction = false;
    })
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
    assert_eq!(listed(&tapped), ("hao".into(), strings(&["好", "号"]), strings(&["hao", "gao", "gan", "han"])));
    assert_eq!((code(&tapped), tapped.cursor), (code(&typed), 4));
    // each of the others too, the last at its end
    assert_eq!(listed(&s.mark(0)).1, ["你", "泥"]);
    let last = s.mark(9);
    assert_eq!((listed(&last), last.cursor), (("ma".into(), strings(&["吗", "妈"]), strings(&["ma", "na"])), 9));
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
        assert_eq!(listed(&tapped).1, ["好", "号"], "{name}");
        let other = bar(&tapped).into_iter().nth(1);
        if let Some(other) = other {
            let taken = s.bar(&tapped, &other);
            assert_eq!(code(&taken), format!("ni {other}'ma"), "{name}");
            assert_eq!(code(&s.backspace()), "ni hao ma", "{name}");
            s.mark(4);
        }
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

// whatever is typed and picked before: a syllable changed and Backspace leave all as it was, and changing one leaves
// the rest of the code line as it was
// @Uat("PY-421")
type Board = (&'static str, fn() -> Keys<'static>, Option<&'static NineKeyLetters>, String);

fn boards() -> [Board; 9] {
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

struct Random(u64);

impl Random {
    fn below(&mut self, n: usize) -> usize {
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
    assert_eq!(code(&s.backspace()), "ni hao ma");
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
    let mut s = on(words(), nine_on(ZhuyinKeys::nine()), |p| {
        p.spell = true;
        p.prediction = false;
    });
    let group = |c: char| GROUP_SYMBOLS.iter().position(|g| g.contains(c)).unwrap();
    let key = |c: char| if c == 'ˇ' { ZhuyinKeys::tone_code(3) } else { ZhuyinKeys::group_code(group(c)) };
    let keys: Vec<u16> = "ㄋㄧˇㄏㄠˇㄇㄚ".chars().map(key).collect();
    s.keys(&lossy(&keys));
    s.mark(0);
    let chosen = s.take("泥");
    let row = code(&chosen);
    assert!(row.starts_with("泥 "), "{row}");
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
    let page = s.keys("3264");
    s.bar(&page, "fang");
    s.keys("26");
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
fn a_separator_typed_after_a_change_stays_when_the_reading_is_given_back() {
    let mut s = nine_keys();
    s.keys("6442662");
    let tapped = s.mark(8);
    s.bar(&tapped, "na");
    assert_eq!(code(&s.key('\'')), "ni hao na'");
    assert_eq!([code(&s.backspace()), code(&s.backspace())], ["ni hao ma'", "ni hao ma"]);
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
    assert_eq!(code(&s.backspace()), "ni 号 ma");
}

#[test]
fn a_separator_typed_beside_a_reading_s_own_is_the_one_left() {
    let mut s = nine_keys();
    let page = s.keys("64");
    s.bar(&page, "ni");
    s.keys("2'");
    s.cursor(4);
    s.backspace();
    s.end();
    assert_eq!(code(&s.backspace()), "ni'");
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
    assert_eq!(code(&s.backspace()), "ni hao na");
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
        assert_eq!(l.rows(), ["qp:ni||你(ni)|A|4".into(), format!("qp:ma|{chosen}|吗(ma)|A|4")]);
    }
}

#[test]
fn a_separator_typed_where_a_reading_edited_was_shows() {
    let mut s = nine_keys();
    let page = s.keys("64426");
    s.bar(&page, "ni");
    s.cursor(2);
    s.backspace();
    s.backspace();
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
    assert_eq!([code(&s.backspace()), code(&s.backspace())], ["ni hao na'", "ni hao ma'"]);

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
    let ni = "qp:ni||你(ni)|C|5";
    // a character of no reading is offered alone at the end only
    for (keys, phrase, chosen, rest, rows) in [
        ("nihao", "hao,2=囍", "囍", None, vec!["qp:ni||你(ni)|C|1"]),
        ("nihao", "hao,2=那", "那", None, vec![ni]),
        ("nihaoma", "hao,2=那", "那", Some("吗"), vec![ni, "qp:ma|那|吗(ma)|A|5"]),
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
    assert_eq!(l.rows(), ["qp:hao|v|号(hao)|A|4"]);
}

#[test]
fn a_character_chosen_under_a_piece_picked_costs_no_backspace_of_its_own() {
    let mut s = nine_keys();
    s.keys("6442662");
    let tapped = s.mark(1);
    s.bar(&tapped, "mi");
    s.mark(1);
    s.take("米");
    assert_eq!(code(&s.take("米")), "米hao ma");
    assert_eq!(code(&s.backspace()), "ni hao ma");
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
