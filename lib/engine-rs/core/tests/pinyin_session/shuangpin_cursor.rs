// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! 双拼's cursor within the pinyin its keys are shown as: after a syllable's first key it is after the initial.

use crate::touch::Board;
use crate::typist::{Learner, Lexicon, Typist, agree, bar, lexicon, shown};
use youmo_engine::pinyin::scheme_file::{self, SchemeKeys};
use youmo_engine::pinyin::{
    Fuzzy, GroupedShuangpinSegmenter, NineKeyLetters, ShuangpinScheme, ShuangpinSegmenter, split_spelling, syllables,
};
use youmo_engine::session::{Action, Keys, Snapshot};
use youmo_engine::text::lossy;

const SCHEMES: [&str; 5] = ["ZIRANMA", "MICROSOFT", "XIAOHE", "SHOUDAO", "LUAN17"];

fn scheme(name: &str) -> &'static ShuangpinScheme {
    ShuangpinScheme::named(name).unwrap()
}

/// A word for each syllable of an initial and a final.
fn every_syllable() -> Lexicon {
    let all = (0..syllables().count() as i32).map(|id| syllables().spelling(id));
    let words: Vec<(String, &str)> =
        all.filter(|s| split_spelling(s).is_some()).map(|s| (format!("〈{s}〉"), s)).collect();
    lexicon(&words.iter().map(|(w, s)| (w.as_str(), -3.0, *s)).collect::<Vec<_>>(), &[])
}

fn letters(l: &Learner, name: &str, fuzzy: &[Fuzzy], keys_shown: bool) -> Typist {
    let keys = ShuangpinSegmenter::new(scheme(name), fuzzy, true, true).with_neighbours(true);
    l.letters(|p| {
        p.segmenter = if name == "LUAN17" { Keys::Pinned(Box::new(keys)) } else { Keys::Plain(Box::new(keys)) };
        p.spell = true;
        p.keys_shown = keys_shown;
    })
}

fn grouped(l: &Learner, name: &str, on: &NineKeyLetters) -> Typist {
    l.letters(|p| {
        p.segmenter = Keys::Keyed(Box::new(GroupedShuangpinSegmenter::new(scheme(name), on, &[], true)));
        p.spell = true;
    })
}

/// The preedit with the cursor drawn in it.
fn drawn(s: &Snapshot) -> String {
    let mut text = lossy(&s.preedit);
    text.insert(if s.cursor < 0 { text.len() } else { s.cursor as usize }, '|');
    text
}

/// What each step left from the end shows, till one shows nothing new.
fn steps(s: &mut Typist) -> Vec<String> {
    let mut out = vec![drawn(&s.act(Action::Step(i32::MAX)))];
    loop {
        let next = drawn(&s.act(Action::Step(-1)));
        if out.last() == Some(&next) {
            return out;
        }
        out.push(next);
    }
}

fn typed(name: &str, keys: &str) -> Typist {
    let mut s = letters(&Learner::new(every_syllable()), name, &[], false);
    s.keys(keys);
    s
}

// @Uat("SP-130")
#[test]
fn after_the_first_key_the_cursor_is_after_the_initial_whatever_two_keys_type() {
    let l = Learner::new(every_syllable());
    let keys = || ('a'..='z').chain([';']);
    for name in SCHEMES {
        let ni = scheme(name).encode(syllables().id("ni")).unwrap();
        let mut read = std::collections::BTreeSet::new();
        let mut rows = Vec::new();
        for (a, b) in keys().flat_map(|a| keys().map(move |b| (a, b))) {
            let mut s = letters(&l, name, &[], false);
            let all = lossy(&s.keys(&format!("{ni}{a}{b}")).preedit);
            let Some(syllable) = all.strip_prefix("ni ").filter(|s| syllables().id(s) >= 0) else { continue };
            let (initial, _) = split_spelling(syllable).unwrap();
            let first = if initial.is_empty() { usize::from(syllable.starts_with(a)) } else { initial.len() };
            // a doubled a, e, o is one letter: no place between its keys
            let want = if first == syllable.len() { "ni| ".into() } else { format!("ni {}|", &syllable[..first]) };
            let got = drawn(&s.act(Action::Step(-1)));
            rows.push((format!("{name} {a}{b}"), got, want + &syllable[first % syllable.len()..]));
            read.insert(syllable.to_string());
        }
        assert!(read.len() > 300, "{name} {}", read.len());
        agree(rows);
    }
}

// @Uat("SP-130")
#[test]
fn a_step_stops_after_each_key_where_the_pinyin_has_a_place_of_its_own_for_it() {
    let rows: [(&str, &str, &[&str]); 15] = [
        ("XIAOHE", "uhuh", &["shang shang|", "shang sh|ang", "shang| shang", "sh|ang shang", "|shang shang"]),
        ("XIAOHE", "hcxl", &["hao xiang|", "hao x|iang", "hao| xiang", "h|ao xiang", "|hao xiang"]),
        // the vowel is the first key: its letter
        ("XIAOHE", "ahni", &["ang ni|", "ang n|i", "ang| ni", "a|ng ni", "|ang ni"]),
        ("ZIRANMA", "anob", &["an ou|", "an o|u", "an| ou", "a|n ou", "|an ou"]),
        ("XIAOHE", "niaa", &["ni a|", "ni| a", "n|i a", "|ni a"]),
        // a key for no initial has no letter: after it is before the syllable, at the start drawn there already
        ("MICROSOFT", "nioh", &["ni ang|", "ni |ang", "ni| ang", "n|i ang", "|ni ang"]),
        ("MICROSOFT", "ojni", &["an ni|", "an n|i", "an| ni", "|an ni"]),
        ("MICROSOFT", "nioe", &["ni e|", "ni |e", "ni| e", "n|i e", "|ni e"]),
        ("MICROSOFT", "y;or", &["ying er|", "ying |er", "ying| er", "y|ing er", "|ying er"]),
        ("SHOUDAO", "niue", &["ni e|", "ni |e", "ni| e", "n|i e", "|ni e"]),
        ("ZIRANMA", "nvlt", &["nv lve|", "nv l|ve", "nv| lve", "n|v lve", "|nv lve"]),
        // a syllable of one key, a separator
        ("XIAOHE", "uhg", &["shang g|", "shang| g", "sh|ang g", "|shang g"]),
        ("XIAOHE", "uh'vs", &["shang'zhong|", "shang'zh|ong", "shang'|zhong", "shang|'zhong", "sh|ang'zhong"]),
        ("XIAOHE", "uh'", &["shang'|", "shang|'", "sh|ang'", "|shang'"]),
        // v for ü after j: a misspelling
        ("ZIRANMA", "jvig", &["ju cheng|", "ju ch|eng", "ju| cheng", "j|u cheng", "|ju cheng"]),
    ];
    agree(rows.map(|(name, keys, want)| {
        let got = steps(&mut typed(name, keys));
        (format!("{name} {keys}"), got[..want.len()].to_vec(), want.iter().map(|s| s.to_string()).collect())
    }));
}

// @Uat("SP-130")
#[test]
fn a_tap_goes_between_the_keys_or_to_the_nearer_end_of_what_one_key_shows() {
    let taps = |name: &str, keys: &str| -> Vec<String> {
        let mut s = typed(name, keys);
        let length = s.act(Action::Step(i32::MAX)).preedit.len();
        let places: Vec<String> = (0..=length as i32).map(|at| drawn(&s.act(Action::Cursor(at)))).collect();
        // a tap changing the syllable alone puts it there too, and one where the cursor is stays
        for (at, there) in places.iter().enumerate() {
            let mut s = typed(name, keys);
            assert_eq!(&drawn(&s.act(Action::Tap(at as i32))), there, "{name} {keys} {at}");
            let now = drawn(&s.act(Action::Cursor(there.find('|').unwrap() as i32)));
            if !there.contains(" |") {
                assert_eq!(&now, there, "{name} {keys} {at}");
            }
        }
        places
    };
    let shang = ["|shang ni", "|shang ni", "sh|ang ni", "sh|ang ni", "shang| ni", "shang| ni", "shang| ni"];
    assert_eq!(taps("XIAOHE", "uhni")[..7], shang);
    // right before a syllable is before its key for no initial, not after it
    let ang = ["|ni ang", "n|i ang", "ni| ang", "ni| ang", "ni |ang", "ni ang|", "ni ang|"];
    assert_eq!(taps("MICROSOFT", "nioh"), ang);
}

// @Uat("SP-130")
#[test]
fn keys_and_backspaces_at_the_cursor_change_the_key_it_is_after() {
    let mut s = typed("XIAOHE", "uhuh");
    assert_eq!(drawn(&s.act(Action::Step(-1))), "shang sh|ang");
    s.act(Action::Backspace);
    assert_eq!(drawn(&s.key('v')), "shang zh|ang");
    // the final's key, from before it
    s.key('s');
    assert_eq!(drawn(&s.act(Action::Step(i32::MAX))), "shang zhong h|");
    s.act(Action::Backspace);
    let picked = s.act(Action::Cursor(8));
    assert_eq!((drawn(&picked).as_str(), shown(&picked)[0].as_str()), ("shang zh|ong", "〈shang〉〈zhong〉"));
    assert_eq!(lossy(&s.act(Action::Select(0)).commit), "〈shang〉〈zhong〉");
    let mut s = typed("MICROSOFT", "nioj");
    assert_eq!(drawn(&s.act(Action::Step(-1))), "ni |an");
    s.act(Action::Backspace);
    assert_eq!(drawn(&s.key('w')), "ni w|an");
}

#[test]
fn a_piece_picked_before_moves_the_places_on() {
    let mut s = typed("XIAOHE", "niuhvs");
    let page = shown(&s.act(Action::Step(i32::MAX)));
    let ni = page.iter().position(|c| c == "〈ni〉").expect("a character");
    s.act(Action::Select(ni as i32));
    let want =
        ["〈ni〉shang zhong|", "〈ni〉shang zh|ong", "〈ni〉shang| zhong", "〈ni〉sh|ang zhong", "〈ni〉|shang zhong"];
    let mut got = vec![drawn_wide(&s.act(Action::Step(i32::MAX)))];
    got.extend((0..4).map(|_| drawn_wide(&s.act(Action::Step(-1)))));
    assert_eq!(got, want);
}

fn drawn_wide(s: &Snapshot) -> String {
    let at = if s.cursor < 0 { s.preedit.len() } else { s.cursor as usize };
    format!("{}|{}", lossy(&s.preedit[..at]), lossy(&s.preedit[at..]))
}

#[test]
fn a_fuzzy_or_slipped_key_is_after_the_initial_shown() {
    // only the syllable meant has a word
    let one = |syllable: &str| Learner::new(lexicon(&[("字", -2.0, syllable)], &[]));
    let rows = [
        ("ZIRANMA", "zh", Fuzzy::ZZh, "zhang", "zh|ang"),
        ("ZIRANMA", "vh", Fuzzy::ZZh, "zang", "z|ang"),
        ("XIAOHE", "aj", Fuzzy::AnAng, "ang", "a|ng"),
        ("XIAOHE", "ld", Fuzzy::LN, "nai", "n|ai"),
    ];
    agree(rows.map(|(name, keys, fuzzy, meant, want)| {
        let mut s = letters(&one(meant), name, &[fuzzy], false);
        s.keys(keys);
        (format!("{name} {keys}"), drawn(&s.act(Action::Step(-1))), want.to_string())
    }));
    // 小鹤 sh by a's edge: ang, its a the key meant
    let mut s = letters(&one("ang"), "XIAOHE", &[], false);
    let at = Board::letters().tap('s' as u16, -0.48, 0.0);
    s.act(Action::Key { char: 's' as u16, glided: false, at: f32::NAN, touch: Some(at), caps_lock: false });
    assert_eq!(drawn(&s.key('h')), "ang|");
    assert_eq!(drawn(&s.act(Action::Step(-1))), "a|ng");
}

// @Uat("SP-127")
#[test]
fn a_key_pressed_twice_is_before_the_cursor_with_its_own() {
    let nowhere = (usize::MAX, 0.0, 0.0);
    for (typed, keys_shown, want) in [("hhc", false, "h|ao"), ("hcc", false, "h|ao"), ("hhc", true, "h|c")] {
        let mut s = letters(&Learner::new(lexicon(&[("好", -2.0, "hao")], &[])), "XIAOHE", &[], keys_shown);
        Board::letters().type_slipped(&mut s, &typed.encode_utf16().collect::<Vec<_>>(), nowhere);
        assert_eq!(drawn(&s.act(Action::Step(-1))), want, "{typed}");
    }
}

// @Uat("SP-127")
#[test]
fn keys_and_backspaces_after_the_first_key_go_before_one_pressed_twice() {
    let nowhere = (usize::MAX, 0.0, 0.0);
    for (typed, at, back, put) in [("hcc", "h|ao", "cc", "hmcc"), ("hhc", "h|ao", "hc", "hhmc")] {
        for (action, want) in [(Action::Backspace, back), (Action::key('m' as u16), put)] {
            let mut s = letters(&Learner::new(lexicon(&[("好", -2.0, "hao")], &[])), "XIAOHE", &[], false);
            Board::letters().type_slipped(&mut s, &typed.encode_utf16().collect::<Vec<_>>(), nowhere);
            assert_eq!(drawn(&s.act(Action::Step(-1))), at, "{typed}");
            s.act(action);
            assert_eq!(lossy(&s.act(Action::CommitRaw).commit), want, "{typed}");
        }
    }
}

#[test]
fn shown_as_its_keys_the_cursor_is_between_them() {
    for (name, keys, want) in [("XIAOHE", "uh", "u|h"), ("MICROSOFT", "oj", "o|j")] {
        let mut s = letters(&Learner::new(every_syllable()), name, &[], true);
        s.keys(keys);
        assert_eq!(drawn(&s.act(Action::Step(-1))), want);
    }
}

/// The 18, 14 and nine keys, and a layout's own 17.
fn boards() -> [NineKeyLetters; 4] {
    let own = ["q", "we", "rt", "y", "u", "io", "p", "a", "sd", "fg", "hjk", "l", "z", "xc", "v", "bn", "m"];
    [NineKeyLetters::g18(), NineKeyLetters::g14(), NineKeyLetters::nine_sp()]
        .map(Clone::clone)
        .into_iter()
        .chain([NineKeyLetters::custom(&own)])
        .collect::<Vec<_>>()
        .try_into()
        .unwrap()
}

// @Uat("SP-130")
#[test]
fn every_syllable_of_every_scheme_on_every_keyboard_has_its_first_key_after_its_initial() {
    let boards: Vec<Option<NineKeyLetters>> = boards().into_iter().map(Some).chain([None]).collect();
    let all: Vec<&str> = (0..syllables().count() as i32).map(|id| syllables().spelling(id)).collect();
    let mut rows = Vec::new();
    for spelling in all {
        let Some((initial, _)) = split_spelling(spelling) else { continue };
        // the keys of a grouped keyboard type others too: this one has the only word
        let l = Learner::new(lexicon(&[("字", -2.0, spelling)], &[]));
        for (on, name) in boards.iter().flat_map(|on| SCHEMES.map(|name| (on, name))) {
            if on.as_ref().is_some_and(|on| name == "LUAN17" || !scheme(name).fits(on)) {
                continue;
            }
            let Some(code) = scheme(name).encode(syllables().id(spelling)) else { continue };
            let mut s = on.as_ref().map_or_else(|| letters(&l, name, &[], false), |on| grouped(&l, name, on));
            for c in code.repeat(2).chars() {
                s.act(Action::key(on.as_ref().map_or(c as u16, |on| on.key(c as u16))));
            }
            let first = if initial.is_empty() { usize::from(spelling.starts_with(&code[..1])) } else { initial.len() };
            let want = if first == spelling.len() {
                format!("{spelling}| {spelling}")
            } else {
                format!("{spelling} {}|{}", &spelling[..first], &spelling[first..])
            };
            let keyboard = on.as_ref().map_or_else(String::new, NineKeyLetters::tag);
            rows.push((format!("{name} {code} {keyboard}"), drawn(&s.act(Action::Step(-1))), want));
        }
    }
    assert!(rows.len() > 6000, "{}", rows.len());
    agree(rows);
}

#[test]
fn an_initial_or_a_syllable_taken_off_the_bar_keeps_a_place_for_each_letter() {
    let g18 = NineKeyLetters::g18();
    let mut s = grouped(&Learner::new(every_syllable()), "XIAOHE", g18);
    let page = "uh".chars().map(|c| s.act(Action::key(g18.key(c as u16)))).last().unwrap();
    let sh = bar(&page).iter().position(|b| b == "sh").expect("an initial");
    let taken = drawn(&s.act(Action::Syllable { index: sh as i32, of: -1 }));
    let rest = taken.strip_prefix("sh").and_then(|r| r.strip_suffix('|')).unwrap().to_string();
    let want = [format!("sh{rest}|"), format!("sh|{rest}"), format!("s|h{rest}"), format!("|sh{rest}")];
    assert_eq!(steps(&mut s), want);
}

#[test]
fn on_luan17_a_syllable_taken_off_the_bar_is_cut_as_typed() {
    let mut s = letters(&Learner::new(every_syllable()), "LUAN17", &[], false);
    let page = s.keys("sn");
    let other = bar(&page).iter().position(|b| b == "shan").expect("a syllable");
    s.act(Action::Syllable { index: other as i32, of: -1 });
    assert_eq!(steps(&mut s), ["shan|", "sh|an", "|shan"]);
}

/// A user's own scheme: its name, its keys and its keys for no initial.
struct Own {
    name: String,
    keys: String,
    zero: &'static str,
    scheme: &'static ShuangpinScheme,
}

impl Own {
    /// Whether [key] before a syllable of [vowel] is the vowel's: then it shows its letter, else nothing.
    fn types_vowel(&self, key: char, vowel: char) -> bool {
        let moved = self.zero.contains('*')
            && !self.zero.contains(key)
            && self.keys.split(' ').any(|k| k == format!("{vowel}={key}"));
        key == vowel || moved
    }
}

/// A scheme as someone may write one: initials and finals on any keys, two finals on one, a final on a sign, syllables
/// with no initial typed one way or another, some syllables with keys of their own.
fn made_up(seed: u64) -> Own {
    let mut state = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1;
    let mut below = |n: usize| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        ((state >> 11) % n as u64) as usize
    };
    let all = (0..syllables().count() as i32).map(|id| syllables().spelling(id));
    let split: Vec<(&str, &str)> = all.filter_map(split_spelling).collect();
    let parts = |of: fn(&(&'static str, &'static str)) -> &'static str| -> std::collections::BTreeSet<&str> {
        split.iter().map(of).filter(|p| !p.is_empty()).collect()
    };
    let letter = |at: usize| char::from(b'a' + at as u8);
    let mut keys = Vec::new();
    for initial in parts(|s| s.0) {
        // zh, ch and sh on any key, a vowel's too; another is seldom moved
        if initial.len() > 1 || below(8) == 0 {
            keys.push(format!("{initial}={}", letter(below(26))));
        }
    }
    for fin in parts(|s| s.1) {
        if fin.len() > 1 || below(6) == 0 {
            let key = if seed % 3 == 0 && below(12) == 0 { [';', '/'][below(2)] } else { letter(below(26)) };
            keys.push(format!("{fin}={key}"));
        }
    }
    let zero = ["*", "o", "o*", "e", "v", "a*", ";"][below(7)];
    let mut alone = Vec::new();
    for _ in 0..below(12) {
        let (initial, fin) = split[below(split.len())];
        alone.push(format!("{initial}{fin}={}{}", letter(below(26)), letter(below(26))));
    }
    let (keys, alone) = (keys.join(" "), alone.join(" "));
    let made = ShuangpinScheme::new(&keys, zero, &alone).unwrap_or_else(|e| panic!("{e}"));
    Own { name: format!("{seed}: {keys} | {zero} | {alone}"), keys, zero, scheme: Box::leak(Box::new(made)) }
}

const SEEDS: u64 = 1;

// @Uat("SP-130")
#[test]
fn on_a_scheme_of_the_users_own_the_cursor_is_after_the_initial_and_keys_go_in_there() {
    let ready = scheme_file::ready_made().map(|(id, name)| {
        let scheme = &*Box::leak(Box::new(SchemeKeys::ready(id).unwrap().scheme()));
        // none of them moves a, e or o
        Own { name: name.into(), keys: String::new(), zero: "", scheme }
    });
    let schemes: Vec<Own> = ready.chain((1..=SEEDS).map(made_up)).collect();
    let boards: Vec<Option<NineKeyLetters>> = boards().into_iter().map(Some).chain([None]).collect();
    let (mut rows, mut read) = (Vec::new(), 0);
    for id in 0..syllables().count() as i32 {
        let spelling = syllables().spelling(id);
        let Some((initial, _)) = split_spelling(spelling) else { continue };
        let l = Learner::new(lexicon(&[("字", -2.0, spelling)], &[]));
        for (at, own) in schemes.iter().enumerate() {
            let scheme = own.scheme;
            let Some(code) = scheme.encode(id) else { continue };
            // the ready-made on every keyboard, the made up on one each by turns, 26 keys always
            let on = boards.iter().enumerate().filter(|(b, _)| at < 6 || *b == 4 || (at + id as usize) % 4 == *b);
            for on in on.map(|(_, on)| on).filter(|on| on.as_ref().is_none_or(|on| scheme.fits(on))) {
                let keys: Vec<u16> =
                    code.repeat(2).chars().map(|c| on.as_ref().map_or(c as u16, |on| on.key(c as u16))).collect();
                let mut s = l.letters(|p| {
                    p.segmenter = match on {
                        Some(on) => Keys::Keyed(Box::new(GroupedShuangpinSegmenter::new(scheme, on, &[], true))),
                        None => Keys::Plain(Box::new(ShuangpinSegmenter::new(scheme, &[], true, true))),
                    };
                    p.spell = true;
                });
                let type_ = |s: &mut Typist, keys: &[u16]| {
                    s.act(Action::Reset);
                    keys.iter().for_each(|&c| drop(s.act(Action::key(c))));
                    s.act(Action::Step(0))
                };
                let raw = |s: &mut Typist| lossy(&s.act(Action::CommitRaw).commit);
                // another reading of the same keys
                if lossy(&type_(&mut s, &keys).preedit) != format!("{spelling} {spelling}") {
                    continue;
                }
                read += 1;
                let why =
                    || format!("{} {code} {}", own.name, on.as_ref().map_or_else(String::new, NineKeyLetters::tag));
                let stepped = drawn(&s.act(Action::Step(-1)));
                let first = if !initial.is_empty() {
                    initial.len()
                } else {
                    // the vowel's own key types its letter; a key for no initial shows none
                    usize::from(own.types_vowel(code.chars().next().unwrap(), spelling.chars().next().unwrap()))
                };
                let want = if first == spelling.len() {
                    format!("{spelling}| {spelling}")
                } else {
                    format!("{spelling} {}|{}", &spelling[..first], &spelling[first..])
                };
                rows.push((why(), stepped, want));
                // a sign first is punctuation: the keys left cannot be typed anew
                if first == spelling.len() || !code.chars().all(|c| c.is_ascii_lowercase()) {
                    continue;
                }
                s.act(Action::Backspace);
                let deleted = raw(&mut s);
                type_(&mut s, &[keys[0], keys[1], keys[3]]);
                rows.push((format!("{} deleted", why()), deleted, raw(&mut s)));
                type_(&mut s, &keys);
                s.act(Action::Step(-1));
                let other = on.as_ref().map_or(u16::from(b'x'), |on| on.key(u16::from(b'x')));
                s.act(Action::key(other));
                let typed = raw(&mut s);
                type_(&mut s, &[keys[0], keys[1], keys[2], other, keys[3]]);
                rows.push((format!("{} typed", why()), typed, raw(&mut s)));
            }
        }
    }
    assert!(read > 5000, "{read}");
    agree(rows);
}
