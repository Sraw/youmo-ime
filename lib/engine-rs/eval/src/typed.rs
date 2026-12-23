// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! A full-pinyin set typed otherwise by its exact readings (samples with none left out): on the nine, 14 and 18 keys,
//! in 双拼, in zhuyin, and with slips.

use crate::sets::{Read, Sample, exact_reading, pick};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Mutex;
use youmo_board::im_keyboards::own_keyboard;
use youmo_engine::pinyin::{
    Fuzzy, NineKeyLetters, ShuangpinScheme, Zhuyin, ZhuyinKeys, key_neighbours, scheme_file, split_spelling, syllables,
};
use youmo_engine::reading::ToneMark;

/// The nine-key segmenters measured: `t9`, `g14`, `g18` read 简拼 where no longer syllable starts, their `-strict` only
/// where nothing else is read.
pub const T9_SCHEMES: [&str; 6] = ["t9", "t9-strict", "g14", "g14-strict", "g18", "g18-strict"];

/// [T9_SCHEMES]' keys, or a layout's own groups (`qw,er,…-strict`).
pub fn t9_letters(scheme: &str) -> Option<&'static NineKeyLetters> {
    match scheme.trim_end_matches("-strict") {
        "t9" => Some(NineKeyLetters::standard()),
        "g14" => Some(NineKeyLetters::g14()),
        "g18" => Some(NineKeyLetters::g18()),
        groups => own_groups(groups),
    }
}

/// A layout's own groups, a comma between keys (`qw,er,ty,…`); None for one key or none.
fn own_groups(groups: &str) -> Option<&'static NineKeyLetters> {
    static MADE: Mutex<BTreeMap<String, &'static NineKeyLetters>> = Mutex::new(BTreeMap::new());
    let keys: Vec<&str> = groups.split(',').collect();
    if keys.len() < 2 || !NineKeyLetters::fits(&keys) {
        return None;
    }
    let mut made = MADE.lock().expect("no thread panicked in here");
    Some(made.entry(groups.into()).or_insert_with(|| Box::leak(Box::new(NineKeyLetters::custom(&keys)))))
}

/// `t9 --keys`.
pub fn t9_keys(name: &str) -> Option<&'static NineKeyLetters> {
    Some(match name {
        "nine" => NineKeyLetters::standard(),
        "14" => NineKeyLetters::g14(),
        "18" => NineKeyLetters::g18(),
        groups => return own_groups(groups),
    })
}

fn char_of(unit: u16) -> char {
    char::from_u32(unit as u32).unwrap_or_default()
}

fn unit(c: char) -> u16 {
    c as u32 as u16
}

fn latin(syllable: i32) -> bool {
    syllables().spelling(syllable).starts_with(|c: char| c.is_ascii_uppercase())
}

/// [samples] typed on [keys], each letter's key once (连按 off, or a pause before each press: 744 for shi), or with
/// [by_letters] as 连按 spells a letter: its key as many times as its place on it, quickly.
pub fn on_nine_keys(samples: &[Sample], by_letters: bool, keys: &NineKeyLetters) -> Vec<Sample> {
    samples.iter().filter_map(|s| Some(s.typed(press(&letters(s)?, by_letters, keys)?))).collect()
}

/// The letters of [sample]'s reading, if it has one without Latin letters.
pub fn letters(sample: &Sample) -> Option<String> {
    let reading = exact_reading(sample, |s| !latin(s))?;
    Some(reading.iter().map(|r| syllables().spelling(r.syllable)).collect())
}

/// [letters] as the keys pressed for them, None where one is on no key.
pub fn press(letters: &str, by_letters: bool, keys: &NineKeyLetters) -> Option<String> {
    let press = |c: char| {
        let key = *keys.keys_of(unit(c)).first()?;
        // a letter's first press on the key the last letter ended on comes after a pause: a key again
        let later = keys.letters(key).iter().position(|&l| l == unit(c)).is_some_and(|at| at > 0);
        Some(if by_letters && later { c.to_ascii_uppercase() } else { char_of(key) })
    };
    letters.chars().map(press).collect()
}

/// The 双拼 schemes by the sets' names, and the app's names of them.
pub const SHUANGPIN: [(&str, &str); 5] =
    [("ziranma", "ZIRANMA"), ("ms", "MICROSOFT"), ("xiaohe", "XIAOHE"), ("shoudao", "SHOUDAO"), ("luan17", "LUAN17")];

/// The app's scheme of that [name], or a user's of the file of that name (`mine.youmosp`).
pub fn shuangpin(name: &str) -> Option<&'static ShuangpinScheme> {
    if let Some((_, scheme)) = SHUANGPIN.iter().find(|s| s.0 == name) {
        return ShuangpinScheme::named(scheme);
    }
    let bytes = std::fs::read(name).ok().filter(|_| name.contains('.'))?;
    Some(Box::leak(Box::new(scheme_file::read(&bytes).ok()?.keys.scheme())))
}

/// The grouped keyboards 双拼 is typed on, `shuangpin --keys`.
pub const SHUANGPIN_KEYS: [&str; 3] = ["18", "14", "nine"];

pub fn shuangpin_keys(name: &str) -> Option<&'static NineKeyLetters> {
    Some(match name {
        "18" => NineKeyLetters::g18(),
        "14" => NineKeyLetters::g14(),
        "nine" => NineKeyLetters::nine_sp(),
        groups => return own_groups(groups),
    })
}

/// Why [scheme] is not typed on [keys], if the app offers none such.
pub fn not_offered(scheme: &str, keys: &str) -> Option<String> {
    let in_app = SHUANGPIN.iter().find(|s| s.0 == scheme)?.1;
    if own_keyboard(in_app) {
        Some(format!("{scheme} is typed on its own keyboard alone, as the app offers no other"))
    } else if !shuangpin(scheme)?.fits(shuangpin_keys(keys)?) {
        Some(format!("{scheme} is not typed on {keys}: a key it types is missing, or they are too few"))
    } else {
        None
    }
}

pub fn grouped_scheme(name: &str) -> Option<(&'static ShuangpinScheme, &'static NineKeyLetters)> {
    let (s, k) = name.rsplit_once('-')?;
    if not_offered(s, k).is_some() { None } else { Some((shuangpin(s)?, shuangpin_keys(k)?)) }
}

/// [samples] typed in [scheme], on [keys] if given; there a sample with a Latin letter is left out.
pub fn in_shuangpin(samples: &[Sample], scheme: &ShuangpinScheme, keys: Option<&NineKeyLetters>) -> Vec<Sample> {
    // a Latin letter as itself; none for 嗯 and the like, which it has no keys for
    let code = |s: i32| scheme.encode(s).or_else(|| latin(s).then(|| syllables().spelling(s).to_string()));
    let typed = |s: &Sample| {
        let reading = exact_reading(s, |r| code(r).is_some())?;
        let input: String = reading.iter().filter_map(|r| code(r.syllable)).collect();
        let Some(keys) = keys else { return Some(s.typed(input)) };
        let typed: Vec<u16> = input.chars().map(|c| keys.key(unit(c))).collect();
        // a key the keyboard has not (the 14 keys' ;, 微软's ing) is no sample of it, as a Latin letter is not
        let on_it = typed.iter().all(|&c| keys.is_code(c));
        on_it.then(|| s.typed(typed.iter().map(|&c| char_of(c)).collect::<String>()))
    };
    samples.iter().filter_map(typed).collect()
}

/// `zhuyin --keys`, and the schemes (`zy9`, `zy`) of a set typed on them.
pub fn zhuyin_keys(name: &str) -> Option<&'static NineKeyLetters> {
    Some(match name {
        "nine" | "zy9" => ZhuyinKeys::nine(),
        "full" | "zy" => ZhuyinKeys::dachen(),
        _ => return None,
    })
}

pub const ZHUYIN_SCHEMES: [&str; 2] = ["zy9", "zy"];

pub fn in_zhuyin(samples: &[Sample], keys: &NineKeyLetters, tones: Option<&Tones>) -> Vec<Sample> {
    let typed = |s: &Sample| {
        let reading: Vec<i32> = exact_reading(s, |r| !latin(r))?.iter().map(|r| r.syllable).collect();
        let toned = tones.and_then(|t| t.of(&s.expected, &reading));
        let mut input = String::new();
        for (k, &syllable) in reading.iter().enumerate() {
            for &c in Zhuyin::of(syllable)? {
                let key = if keys == ZhuyinKeys::dachen() {
                    ZhuyinKeys::symbol_code(c)
                } else {
                    keys.keys_of(c).first().copied()
                };
                input.push(char_of(key?));
            }
            if let Some(&tone) = toned.as_ref().map(|t| &t[k]).filter(|t| **t > 0) {
                input.push(char_of(ZhuyinKeys::tone_code(tone)));
            }
        }
        Some(s.typed(input))
    };
    samples.iter().filter_map(typed).collect()
}

/// Each character's and word's tones from local copies of pinyin-data's lists, for typing a set's tones only.
pub struct Tones {
    // a character's syllable's tones, the most common first
    by_char: HashMap<(char, i32), i32>,
    by_phrase: HashMap<String, Vec<(i32, i32)>>,
}

impl Tones {
    pub fn of_lists(chars: &str, phrases: &str) -> Tones {
        let before = |line: &'_ str| line.split('#').next().unwrap_or_default().trim().to_string();
        let mut by_char = HashMap::new();
        for line in chars.lines().map(before) {
            let Some((c, readings)) = line.strip_prefix("U+").and_then(|l| l.split_once(':')) else { continue };
            let Some(c) = u32::from_str_radix(c, 16).ok().and_then(char::from_u32) else { continue };
            for (spelling, tone) in readings.split(',').filter_map(|r| ToneMark::parse(r.trim())) {
                let id = syllables().id(&spelling);
                if id >= 0 {
                    by_char.entry((c, id)).or_insert(tone);
                }
            }
        }
        let phrase = |line: &str| {
            let (text, readings) = line.split_once(':').filter(|_| !line.starts_with('#'))?;
            let read = |r: &str| ToneMark::parse(r).map(|(s, t)| (syllables().id(&s), t)).filter(|r| r.0 >= 0);
            let readings = before(readings).split_whitespace().map(read).collect::<Option<Vec<_>>>()?;
            Some((text.trim().to_string(), readings))
        };
        Tones { by_char, by_phrase: phrases.lines().filter_map(phrase).collect() }
    }

    /// The tone of each character of [text] read as [syllables] (1 to 5), 0 for one not known; None if they are not one
    /// a character.
    fn of(&self, text: &str, syllables: &[i32]) -> Option<Vec<i32>> {
        let chars: Vec<char> = text.chars().collect();
        if chars.len() != syllables.len() {
            return None;
        }
        let phrase = self.by_phrase.get(text).filter(|p| p.iter().map(|r| r.0).eq(syllables.iter().copied()));
        if let Some(p) = phrase {
            return Some(p.iter().map(|r| r.1).collect());
        }
        let tone = |(c, s): (&char, &i32)| self.by_char.get(&(*c, *s)).copied().unwrap_or(0);
        Some(chars.iter().zip(syllables).map(tone).collect())
    }
}

/// [samples] with one syllable mixed up (a fuzzy pair) or slipped (gn for ng, on for ong, v for ü), or one key slipped,
/// chosen by hash so the set is the same every run.
pub fn slips(samples: &[Sample]) -> Vec<Sample> {
    let mut out = Distinct::default();
    for sample in samples {
        if let Some(reading) = exact_reading(sample, |_| true) {
            for (kind, slip) in slip_kinds(&TYPOS) {
                let changed = changes(&reading, |i, f, _| slip.of(i, f));
                if changed.is_empty() {
                    continue;
                }
                let (i, spelling) = &changed[pick(&format!("{}{kind}", sample.expected), changed.len())];
                let keys: Vec<char> = sample.input.chars().collect();
                let at = reading[*i];
                let part = |keys: &[char]| keys.iter().collect::<String>();
                let input = part(&keys[..at.at]) + spelling + &part(&keys[at.at + at.length..]);
                out.add(Sample { tag: kind, ..sample.typed(input) });
            }
        }
        // any letter may slip; last, so where one matches a syllable slip, that one stays
        out.add_all(key_slip(sample));
    }
    out.samples
}

/// [samples] typed in [scheme], each with one syllable mixed up or slipped, or one key slipped.
pub fn shuangpin_slips(samples: &[Sample], scheme: &ShuangpinScheme) -> Vec<Sample> {
    let mut out = Distinct::default();
    let encode = |spelling: &str| Some(syllables().id(spelling)).filter(|&id| id >= 0).and_then(|id| scheme.encode(id));
    for sample in samples {
        let Some(reading) = exact_reading(sample, |s| scheme.encode(s).is_some()) else { continue };
        let codes: Vec<String> = reading.iter().filter_map(|r| scheme.encode(r.syllable)).collect();
        for (kind, slip) in slip_kinds(&["v"]) {
            let changed = changes(&reading, |i, f, at| {
                let spelling = slip.of(i, f)?;
                let code = match slip {
                    Slip::Fuzzy(_) => encode(&spelling)?,
                    // ü's own key for the u these initials spell it as, as the segmenter reads it with typos
                    Slip::Typo(_) => {
                        let own = encode(&format!("l{}", &spelling[i.len()..]))?;
                        let code = encode(&format!("{i}{f}"))?;
                        code.chars().take(1).chain(own.chars().skip(1)).collect()
                    }
                };
                (code != codes[at]).then_some(code)
            });
            if changed.is_empty() {
                continue;
            }
            let (i, code) = &changed[pick(&format!("{}{kind}", sample.expected), changed.len())];
            let mut typed = codes.clone();
            typed[*i] = code.clone();
            out.add(Sample { tag: kind, ..sample.typed(typed.concat()) });
        }
        out.add_all(key_slip(&sample.typed(codes.concat())));
    }
    out.samples
}

#[derive(Default)]
struct Distinct {
    inputs: HashSet<String>,
    samples: Vec<Sample>,
}

impl Distinct {
    fn add(&mut self, sample: Sample) {
        if self.inputs.insert(sample.input.clone()) {
            self.samples.push(sample);
        }
    }

    fn add_all(&mut self, samples: Option<Sample>) {
        samples.into_iter().for_each(|s| self.add(s));
    }
}

#[derive(Clone, Copy)]
enum Slip {
    Fuzzy(Fuzzy),
    Typo(&'static str),
}

const TYPOS: [&str; 3] = ["gn", "on", "v"];

fn slip_kinds(typos: &[&'static str]) -> Vec<(String, Slip)> {
    let fuzzy = Fuzzy::ALL.iter().map(|f| (format!("fuzzy-{}", f.name().to_lowercase()), Slip::Fuzzy(*f)));
    fuzzy.chain(typos.iter().map(|t| (format!("typo-{t}"), Slip::Typo(t)))).collect()
}

impl Slip {
    /// [init][fin] slipped so, if it can be.
    fn of(self, init: &str, fin: &str) -> Option<String> {
        match self {
            // typed with the pair's other initial or final, if that is a syllable
            Slip::Fuzzy(rule) => {
                let spelling = if rule.on_initial() {
                    format!("{}{fin}", rule.partner(init)?)
                } else {
                    format!("{init}{}", rule.partner(fin).filter(|_| rule.applies_after(init))?)
                };
                (syllables().id(&spelling) >= 0).then_some(spelling)
            }
            Slip::Typo("gn") => fin.strip_suffix("ng").map(|f| format!("{init}{f}gn")),
            Slip::Typo("on") => fin.ends_with("ong").then(|| format!("{init}{}", &fin[..fin.len() - 1])),
            Slip::Typo(_) => {
                let u = fin.strip_prefix('u').filter(|_| matches!(init, "j" | "q" | "x" | "y"))?;
                Some(format!("{init}v{u}"))
            }
        }
    }
}

/// The syllables of [reading] that [slip] changes, by their index.
fn changes(reading: &[Read], slip: impl Fn(&str, &str, usize) -> Option<String>) -> Vec<(usize, String)> {
    let changed = |(i, r): (usize, &Read)| {
        let (init, fin) = split_spelling(syllables().spelling(r.syllable))?;
        Some((i, slip(init, fin, i)?))
    };
    reading.iter().enumerate().filter_map(changed).collect()
}

fn key_slip(sample: &Sample) -> Option<Sample> {
    let mut keys: Vec<char> = sample.input.chars().collect();
    let letters: Vec<usize> = (0..keys.len()).filter(|&i| !key_neighbours(unit(keys[i])).is_empty()).collect();
    if letters.is_empty() {
        return None;
    }
    let at = letters[pick(&format!("{}key", sample.expected), letters.len())];
    let around = key_neighbours(unit(keys[at]));
    keys[at] = around[pick(&format!("{}key{at}", sample.expected), around.len())] as char;
    Some(Sample { tag: "key".into(), ..sample.typed(keys.iter().collect::<String>()) })
}
