// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! What the nine keys, the grouped keys and 双拼 read: each scheme's own keys, readings taken off the bar or typed
//! as letters, and what the bar shows of them.

use super::keys::boxes::{tap, touches_at};
use super::spelling_index::INITIALS;
use super::*;
use std::collections::BTreeSet;

const SCHEMES: [&str; 5] = ["ZIRANMA", "MICROSOFT", "XIAOHE", "SHOUDAO", "LUAN17"];

fn scheme(name: &str) -> &'static ShuangpinScheme {
    ShuangpinScheme::named(name).unwrap()
}

fn u(t: &str) -> Vec<u16> {
    t.encode_utf16().collect()
}

fn spelt(id: i32) -> &'static str {
    syllables().spelling(id)
}

// the syllables of the edges from the start that [keep]: `jin~` fuzzy, `ju!` a typo, `ni…` still growing, `nin?` a slip
fn marked(g: &SyllableGraph, keep: impl Fn(usize) -> bool) -> BTreeSet<String> {
    let marks = [(flags::FUZZY, '~'), (flags::TYPO, '!'), (flags::COMPLETION, '…'), (flags::NEIGHBOUR, '?')];
    let mut out = BTreeSet::new();
    for e in g.edges(0).filter(|&e| keep(e)) {
        let m = g.matches(e);
        for (&s, of) in m.syllables.iter().zip(&m.flags) {
            let marks = marks.iter().filter(|(f, _)| of & f != 0).map(|(_, c)| c);
            out.insert(spelt(s).chars().chain(marks.copied()).collect());
        }
    }
    out
}

fn of_kind(s: &dyn Segmenter, typed: &str, kind: Kind) -> BTreeSet<String> {
    let g = s.segment(typed);
    let to = if kind == Kind::Initial && !typed.ends_with('\'') { 1 } else { g.end() };
    marked(&g, |e| g.kind(e) == kind && g.to(e) == to)
}

fn set(of: &[&str]) -> BTreeSet<String> {
    of.iter().map(|s| s.to_string()).collect()
}

#[track_caller]
fn has(read: &BTreeSet<String>, all: &[&str]) {
    assert!(set(all).is_subset(read), "{all:?} of {read:?}");
}

// whether [e] is 简拼 in the middle: a key read alone where it and the next make a syllable
fn abbrev(g: &SyllableGraph, e: usize) -> bool {
    let m = g.matches(e);
    !m.flags.is_empty() && m.flags.iter().all(|f| f & super::flags::ABBREV != 0)
}

fn sp_read(s: &ShuangpinSegmenter, typed: &str) -> BTreeSet<String> {
    let g = s.segment(typed);
    marked(&g, |e| !abbrev(&g, e))
}

fn full(name: &str) -> ShuangpinSegmenter<'static> {
    ShuangpinSegmenter::new(scheme(name), &[], true, true)
}

fn grouped(name: &str, l: &NineKeyLetters, fuzzy: &[Fuzzy]) -> GroupedShuangpinSegmenter<'static> {
    GroupedShuangpinSegmenter::new(scheme(name), l, fuzzy, true)
}

// taken off the bar or typed as letters themselves (连按, a glide): the fuzzy pairs are read on, priced fuzzy
// @Uat("PY-163", "T9-74", "T9-75", "T9-76")
#[test]
fn a_taken_or_fixed_reading_reads_the_fuzzy_pairs_on() {
    let t9 = |fuzzy: &[Fuzzy]| T9Segmenter::new(fuzzy, false, NineKeyLetters::standard(), false);
    let (ing, ln, off) = (t9(&[Fuzzy::InIng]), t9(&[Fuzzy::LN]), t9(&[]));
    assert_eq!(of_kind(&ing, "jing'", Kind::Syllable), set(&["jing", "jin~"]));
    let g14 = T9Segmenter::new(&[Fuzzy::LN], false, NineKeyLetters::g14(), false);
    assert_eq!(of_kind(&g14, "ni'", Kind::Syllable), set(&["ni", "li~"]));
    // u and v share a key: only a taken reading tells them apart
    has(&of_kind(&t9(&[Fuzzy::VU]), "lv'", Kind::Syllable), &["lv", "lu~"]);
    has(&of_kind(&ln, "n'", Kind::Initial), &["ni…", "li~…"]);
    has(&of_kind(&ing, "JING", Kind::Syllable), &["jing", "jin~"]);
    has(&of_kind(&ln, "NI", Kind::Syllable), &["ni", "li~"]);
    // fitting only a fuzzy spelling, it stays fuzzy
    let jin = of_kind(&ing, "JIN", Kind::Syllable);
    has(&jin, &["jin", "jing~"]);
    assert!(!jin.contains("jing"));
    let z = of_kind(&t9(&[Fuzzy::ZZh]), "Z6", Kind::Initial);
    // a z key stands for zh too, as z does in full pinyin
    has(&z, &["zi…", "zhi…"]);
    // NI goes on as nian and, by its n spelling, lian
    has(&of_kind(&ln, "NI", Kind::Extended), &["nian…", "lian~…"]);
    // N45 with the 5 tapped towards 6 is N46: nin, and by its n spelling lin, each a slip
    let slipping = T9Segmenter::new(&[Fuzzy::LN], false, NineKeyLetters::standard(), true);
    let five = touches_at(3, 2, tap(&[(u("456"), 0.0, 2.2)], b'5' as u16, 0.45, 0.0));
    let g = slipping.segment_touched(&u("N45"), None, Some(&five));
    has(&marked(&g, |e| g.to(e) == 3 && g.is_slip(e)), &["nin?", "lin~?"]);
    // with all off, themselves alone
    assert_eq!(of_kind(&off, "jing'", Kind::Syllable), set(&["jing"]));
    assert!(of_kind(&off, "n'", Kind::Initial).iter().all(|s| s.starts_with('n')));
    assert_eq!(of_kind(&off, "JING", Kind::Syllable), set(&["jing"]));
    assert_eq!(of_kind(&off, "NI", Kind::Syllable), set(&["ni"]));
}

// @Uat("SP-64")
#[test]
fn a_taken_syllable_or_initial_reads_its_fuzzy_partner() {
    let read = |fuzzy: &[Fuzzy], typed, kind| of_kind(&grouped("ZIRANMA", NineKeyLetters::g18(), fuzzy), typed, kind);
    assert_eq!(read(&[Fuzzy::InIng], "jing'", Kind::Syllable), set(&["jing", "jin~"]));
    assert_eq!(read(&[], "jing'", Kind::Syllable), set(&["jing"]));
    has(&read(&[Fuzzy::LN], "n'", Kind::Initial), &["ni…", "li~…"]);
    let off = read(&[], "n'", Kind::Initial);
    assert!(!off.is_empty() && off.iter().all(|s| !s.starts_with('l')), "{off:?}");
}

// the bar with 编码行显示双拼按键 shows what the code row shows once taken: a syllable its code, an initial its key
// @Uat("SP-65")
#[test]
fn a_bar_offered_syllable_or_initial_shows_as_the_keys_the_code_shows_taken() {
    let boards = [NineKeyLetters::g18(), NineKeyLetters::g14(), NineKeyLetters::nine_sp()];
    let shown = |s: &GroupedShuangpinSegmenter, t: &str| s.keys_offered(&u(t)).map(|k| String::from_utf16(&k).unwrap());
    for (name, board, offered, keys) in [
        ("ZIRANMA", 1, "sha", Some("ua")),
        ("ZIRANMA", 1, "sh", Some("u")),
        ("ZIRANMA", 0, "zh", Some("v")),
        ("ZIRANMA", 0, "ch", Some("i")),
        ("ZIRANMA", 0, "c", Some("c")),
        ("ZIRANMA", 2, "jing", Some("jy")),
        ("XIAOHE", 0, "jing", Some("jk")),
        ("XIAOHE", 0, "zhong", Some("vs")),
        ("ZIRANMA", 0, "ang", Some("ah")),
        ("XIAOHE", 0, "an", Some("an")),
        ("MICROSOFT", 0, "xing", Some("x;")),
        ("ZIRANMA", 0, "xyz", None),
    ] {
        assert_eq!(shown(&grouped(name, boards[board], &[]), offered).as_deref(), keys, "{name} {offered}");
    }
    for name in SCHEMES {
        for l in boards {
            let s = grouped(name, l, &[]);
            let mut seen = 0;
            // m, n: initials too, offered as such
            for id in (0..syllables().count() as i32).filter(|&id| !INITIALS.contains(&spelt(id))) {
                let Some(code) = scheme(name).encode(id) else { continue };
                if code.encode_utf16().all(|c| l.is_code(l.key(c))) {
                    assert_eq!(shown(&s, spelt(id)).as_ref(), Some(&code), "{name} {}", spelt(id));
                    seen += 1;
                }
            }
            assert!(seen > 300, "{name} {seen}");
            for initial in INITIALS {
                let Some(key) = shown(&s, initial) else { continue };
                assert!(scheme(name).initials_on(key.parse().unwrap()).contains(&initial), "{name} {initial} {key}");
            }
        }
    }
}

// @Uat("SP-74", "SP-77")
#[test]
fn every_syllable_typed_in_every_scheme_reads_back() {
    for name in SCHEMES {
        let (scheme, s) = (scheme(name), full(name));
        let mut typed = 0;
        for id in 0..syllables().count() as i32 {
            let Some(code) = scheme.encode(id) else { continue };
            typed += 1;
            assert_eq!(code.len(), 2);
            let g = s.segment(&code);
            let whole: Vec<usize> = g.edges(0).filter(|&e| !abbrev(&g, e)).collect();
            assert_eq!((whole.len(), g.kind(whole[0])), (1, Kind::Syllable), "{name} {code}");
            let m = g.matches(whole[0]);
            let i = m.index_of(id);
            assert!(i >= 0 && m.flags[i as usize] == 0, "{name} {code} for {}", spelt(id));
        }
        // m, n, ng, hng and the 26 letters have no code
        assert_eq!(typed, syllables().count() - 4 - 26, "{name}");
    }
}

// @Uat("SP-75")
#[test]
fn every_syllable_typed_in_every_scheme_reads_back_on_both_keyboards() {
    for name in SCHEMES {
        for l in [NineKeyLetters::g18(), NineKeyLetters::nine_sp()] {
            let s = grouped(name, l, &[]);
            for id in 0..syllables().count() as i32 {
                let Some(code) = scheme(name).encode(id) else { continue };
                let typed: Vec<u16> = code.encode_utf16().map(|c| l.key(c)).collect();
                let g = s.segment_touched(&typed, None, None);
                let e = g.edges(0).find(|&e| g.kind(e) == Kind::Syllable && g.to(e) == 2).expect("a pair");
                let i = g.matches(e).index_of(id);
                assert!(i >= 0 && g.matches(e).flags[i as usize] == 0, "{name} {code} for {} {}", spelt(id), l.tag());
            }
        }
    }
}

// a layout's own groups may have a letter on more than one key: each key reads
// @Uat("SP-109")
#[test]
fn every_syllable_typed_in_every_scheme_reads_back_on_a_layouts_own_groups_by_each_key_of_a_letter() {
    let xiaohe17 = "qw er ty u i op as d fg h jk l z xc vb n m";
    let twice = "qw er ty ui op as df gh jkl; zx cv bn m; hv";
    // a, e and o alone by one key, each still read
    let ao = "ao eu i dhtns fg cr l py qj kx bm wvz";
    let three = &["ZIRANMA", "XIAOHE", "SHOUDAO"][..];
    for (groups, schemes) in [(xiaohe17, three), (twice, &SCHEMES[..4]), (ao, three)] {
        let l = NineKeyLetters::custom(&groups.split(' ').collect::<Vec<_>>());
        for &name in schemes {
            assert!(scheme(name).fits(&l), "{name} {groups}");
            let s = grouped(name, &l, &[]);
            for id in 0..syllables().count() as i32 {
                let Some(code) = scheme(name).encode(id) else { continue };
                let ways = l.typings(&u(&code));
                assert!(!ways.is_empty(), "{name} {code}");
                for typed in ways {
                    let g = s.segment_touched(&typed, None, None);
                    let e = g.edges(0).find(|&e| g.kind(e) == Kind::Syllable && g.to(e) == 2).expect("a pair");
                    let i = g.matches(e).index_of(id);
                    assert!(i >= 0 && g.matches(e).flags[i as usize] == 0, "{name} {code} for {}", spelt(id));
                }
            }
            for vowel in ["a", "e", "o"] {
                let alone = sp_read(&full(name), vowel).contains(vowel);
                for k in l.keys_of(u(vowel)[0]) {
                    let g = s.segment_touched(&[k], None, None);
                    let read = marked(&g, |e| g.kind(e) == Kind::Syllable);
                    assert!(!alone || read.contains(vowel), "{name} {vowel} {read:?}");
                }
            }
        }
    }
}

// @Uat("SP-110")
#[test]
fn a_scheme_fits_the_keys_that_have_all_of_its_own() {
    let own = |groups: &str| NineKeyLetters::custom(&groups.split(' ').collect::<Vec<_>>());
    let whole = own("qw er ty u i op as d fg h jk l z xc vb n m");
    let semicolon = own("qw er ty u i op as d fg h jk l; z xc vb n m");
    let no_v = own("qw er ty u i op as d fg h jk l; z xc b n m");
    let eight = own("qwe rty uiop asd fghj kl;z xcvb nm");
    let seven = own("qwert yuiop asd fghj kl;z xcvb nm");
    for name in SCHEMES {
        let types = name == "MICROSOFT";
        assert_eq!(scheme(name).fits(&whole), !types, "{name}");
        assert_eq!(scheme(name).fits(NineKeyLetters::g14()), !types, "{name}");
        assert!(scheme(name).fits(&semicolon) && scheme(name).fits(NineKeyLetters::g18()), "{name}");
        assert!(!scheme(name).fits(&no_v), "{name}");
        assert!(scheme(name).fits(&eight) && !scheme(name).fits(&seven), "{name}");
    }
}

// @Uat("ST-96")
#[test]
fn no_slip_is_read_not_even_u_typed_with_the_key_of_u() {
    for name in SCHEMES {
        for l in [NineKeyLetters::g18(), NineKeyLetters::g14(), NineKeyLetters::nine_sp()] {
            let s = grouped(name, l, &[]);
            let letters = (b'a'..=b'z').chain(*b";");
            let keys: BTreeSet<u16> = letters.map(|c| l.key(c as u16)).filter(|&k| l.is_code(k)).collect();
            for &a in &keys {
                for &b in &keys {
                    let g = s.segment_touched(&[a, b], None, None);
                    let read = marked(&g, |_| true);
                    assert!(read.iter().all(|r| !r.contains('!')), "{name} {} {read:?}", l.tag());
                }
            }
        }
    }
    has(&sp_read(&full("XIAOHE"), "jv"), &["ju!"]);
}

// @Uat("PY-176", "SP-87")
#[test]
fn the_chaizi_marker_is_a_u_at_the_start_alone() {
    let l = NineKeyLetters::g18();
    let s = grouped("ZIRANMA", l, &[]);
    let nq = [l.key(b'n' as u16), l.key(b'q' as u16)];
    let read = |first: u16| {
        let g = s.segment_touched(&[first, nq[0], nq[1]], None, None);
        (marked(&g, |_| true), g.edges(0).map(|e| g.kind(e)).collect::<Vec<_>>())
    };
    assert_eq!(read(CHAIZI), (set(&["U"]), vec![Kind::Syllable]));
    assert!(!read(CAPITAL_U).0.contains("U"));
}

// @Uat("SP-74")
#[test]
fn shoudaos_keys() {
    let s = full("SHOUDAO");
    for (code, read) in [
        // en and ia share k: both read, the sentence picks
        ("dk", &["den", "dia"][..]),
        ("jk", &["jia"]),
        ("lb", &["lve"]),
        ("nb", &["nve"]),
        // ue's l is lai's: lüe and nüe not read there too, as lue and nue
        ("ll", &["lai"]),
        ("nl", &["nai"]),
        ("lv", &["lv"]),
        ("xl", &["xue"]),
        ("ev", &["shui"]),
        ("ix", &["chuang"]),
        ("vh", &["zhong"]),
        ("kg", &["kuai"]),
        ("mg", &["ming"]),
        ("xp", &["xiao"]),
        // with no initial: as written, an and ao also as 手心 and 万象 take them
        ("aa", &["a"]),
        ("ai", &["ai"]),
        ("an", &["an"]),
        ("aj", &["an"]),
        ("ay", &["ang"]),
        ("ao", &["ao"]),
        ("ad", &["ao"]),
        ("ue", &["e"]),
        ("ui", &["ei"]),
        ("en", &["en"]),
        ("uf", &["eng"]),
        ("er", &["er"]),
        ("oo", &["o"]),
        ("ou", &["ou"]),
    ] {
        assert_eq!(sp_read(&s, code), set(read), "{code}");
    }
    let scheme = scheme("SHOUDAO");
    for (syllable, code) in [("an", "an"), ("ao", "ao"), ("ang", "ay"), ("e", "ue"), ("den", "dk"), ("dia", "dk")] {
        assert_eq!(scheme.encode(syllables().id(syllable)).as_deref(), Some(code));
    }
    // e is sh: alone it starts a syllable, never is e
    let e = sp_read(&s, "e");
    assert!(!e.contains("e") && e.contains("shi…"), "{e:?}");
    assert!(scheme.types_initial('e'));
    assert_eq!(scheme.initials_on('e'), ["sh"]);
}

// @Uat("SP-77")
#[test]
fn luan17s_keys() {
    let s = full("LUAN17");
    // 你好中国天爱 as its tutorials type them
    for (code, syllable) in
        [("nj", "ni"), ("hb", "hao"), ("zt", "zhong"), ("gm", "guo"), ("tq", "tian"), ("ql", "ai"), ("js", "jin")]
    {
        has(&sp_read(&s, code), &[syllable]);
    }
    // a key two initials, two or three finals: hh each that is a syllable (pia is none here), the sentence picks
    assert_eq!(sp_read(&s, "hh"), set(&["hua", "pa", "ha"]));
    assert_eq!(sp_read(&s, "zt"), set(&["zhong"]));
    has(&sp_read(&s, "lx"), &["lv"]);
    has(&sp_read(&s, "ll"), &["lve"]);
    // q is q and no initial at once
    has(&sp_read(&s, "qh"), &["a", "qia"]);
    for (syllable, code) in [("a", "qh"), ("an", "qn"), ("chui", "cc"), ("cu", "fd"), ("ze", "ww"), ("ju", "jd")] {
        assert_eq!(scheme("LUAN17").encode(syllables().id(syllable)).as_deref(), Some(code));
    }
}

// @Uat("SP-79")
#[test]
fn a_letter_another_initial_took_is_no_longer_its_own() {
    // 乱序17's c, z and s are ch, zh and sh alone; c is on f, z on w, s on m
    let luan = scheme("LUAN17");
    assert_eq!(["c", "z", "s"].map(|i| luan.initial_keys(i)), ["f", "w", "m"]);
    assert_eq!(luan.initials_on('c'), ["ch"]);
    assert!(luan.initials_on('f').contains(&"c"));
    // a letter nothing took is still its own too (k on j, k itself on k)
    assert_eq!(luan.initial_keys("k"), "jk");
    let s = full("LUAN17");
    for typed in ["c", "ch", "cs"] {
        let read = sp_read(&s, typed);
        assert!(read.iter().all(|r| !r.starts_with('c') || r.starts_with("ch")), "{typed} {read:?}");
    }
    has(&sp_read(&s, "fh"), &["ca"]);
    // the others: every one-letter initial is its letter, as libime reads them
    for name in &SCHEMES[..4] {
        for initial in INITIALS.iter().filter(|i| i.len() == 1) {
            assert!(scheme(name).initial_keys(initial).contains(initial), "{name} {initial}");
        }
    }
    assert_eq!(scheme("XIAOHE").initial_keys("zh"), "v");
    assert_eq!(scheme("ZIRANMA").initial_keys("sh"), "u");
}

// @Uat("T9-120")
#[test]
fn luan17s_taken_z_c_and_s_read_their_h_too_but_not_with_a_final_after() {
    let s = full("LUAN17");
    let read = |typed: &str, initial: &str| {
        let pins = [Pin { at: 0, keys: 1, spelling: u(initial) }];
        marked(&s.segment_pinned(&u(typed), None, &pins), |_| true)
    };
    for (z, key) in [("z", "w"), ("c", "f"), ("s", "m")] {
        has(&read(key, z), &[&format!("{z}a…"), &format!("{z}ha…")]);
    }
    // a on h
    let bound = read("wh", "z");
    assert!(bound.contains("za") && !bound.iter().any(|x| x.starts_with("zh")), "{bound:?}");
}

// @Uat("PY-367")
#[test]
fn a_z_c_or_s_key_mid_input_stands_for_zh_ch_or_sh_too_as_an_initial() {
    let keyed = |board: &NineKeyLetters, typed: &str| -> String {
        String::from_utf16(&u(typed).iter().map(|&c| board.key(c)).collect::<Vec<_>>()).unwrap()
    };
    let (g18, g14, nine) = (NineKeyLetters::g18(), NineKeyLetters::g14(), NineKeyLetters::standard());
    for (board, typed, want) in [
        (&g18, "zg", "zhong…"),
        (&g18, "zd", "zhi…"),
        (&g18, "sj", "shi…"),
        (&g18, "cf", "chi…"),
        (&g14, "zd", "zhi…"),
        (&nine, "sj", "shi…"),
        (&nine, "cx", "chu…"),
    ] {
        let s = T9Segmenter::new(&[], false, board, false);
        has(&of_kind(&s, &keyed(board, typed), Kind::Initial), &[want]);
    }
    // the 14 keys' s types a too: 对啊心疼 would read 对手心疼
    let s = T9Segmenter::new(&[], false, g14, false);
    assert!(!of_kind(&s, &keyed(g14, "sj"), Kind::Initial).contains("shou…"));
}
