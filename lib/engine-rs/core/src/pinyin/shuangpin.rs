// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! 双拼 (`ShuangpinScheme.kt`, `ShuangpinSegmenter.kt`): a key for each initial and final, so every syllable is
//! two keys.

use super::corrections::{Corrections, Reads, SHUANGPIN, Shorts, corrected, one_short};
use super::flags::{ABBREV, COMPLETION, NEIGHBOUR, TYPO};
use super::graph::{GraphEdges, Kind, Matches, SEPARATOR, SyllableGraph};
use super::keyed::{Keyed, Pin};
use super::keys::{Slip as Read, SlipCost, Slips, Touch};
use super::latin::{LatinSource, letter_matches, marked};
use super::nine_keys::NineKeyLetters;
use super::spelling_index::{INITIALS, SyllableMatches, U_IS_V, finals_after, keep_best, split, variants, z_reads_zh};
use super::{Fuzzy, Segmenter, Typed, syllables};
use crate::text::lossy;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::{Arc, OnceLock};

/// A 双拼 scheme: [keys] as `zh=v ai=d ...`, unlisted one-letter parts typed as themselves. [zero] (libime's
/// notation) says how initial-less syllables are typed: its letters stand for "no initial" (`o` in 微软: `oj`
/// an), `*` puts the final's first letter there (小鹤: `aa`, `ah`). [alone] writes whole syllables' two keys out
/// (`an=an an=aj`, the first the taught one), before what the rest types them by.
#[derive(Debug)]
pub struct ShuangpinScheme {
    initials: HashMap<String, String>,
    finals: HashMap<String, String>,
    alone: Vec<(String, Vec<String>)>,
    pub(crate) zero_keys: String,
    /// Initial-less syllables led by the final's first letter (`*`).
    pub(crate) lead_vowel: bool,
}

pub(crate) fn finals_in_order() -> &'static [&'static str] {
    static F: OnceLock<Vec<&'static str>> = OnceLock::new();
    F.get_or_init(|| {
        let s = syllables();
        let all: BTreeSet<&str> =
            (0..s.count() as i32).filter_map(|id| split(s.spelling(id)).map(|(_, f)| f)).collect();
        all.into_iter().collect()
    })
}

/// Lower-case ASCII and punctuation (微软 types ing with `;`).
fn is_key(c: char) -> bool {
    ('!'..='~').contains(&c) && !c.is_ascii_uppercase() && c as u32 != SEPARATOR as u32
}

impl ShuangpinScheme {
    pub fn new(keys: &str, zero: &str, alone_syllables: &str) -> Result<Self, String> {
        let mut initials: HashMap<String, String> = HashMap::new();
        let mut finals: HashMap<String, String> = HashMap::new();
        for entry in keys.split(' ').filter(|e| !e.is_empty()) {
            let (part, key) = entry.split_once('=').unwrap_or((entry, ""));
            let mut chars = key.chars();
            let ok = matches!((chars.next(), chars.next()), (Some(c), None) if is_key(c));
            if !ok {
                return Err(format!("bad key in {entry}"));
            }
            let into = if INITIALS.contains(&part) {
                &mut initials
            } else if finals_in_order().contains(&part) {
                &mut finals
            } else {
                return Err(format!("no initial or final in {entry}"));
            };
            into.entry(part.to_string()).or_default().push_str(key);
        }
        let zero_keys = zero.replace('*', "");
        if !zero_keys.chars().all(is_key) {
            return Err(format!("bad zero keys {zero}"));
        }
        let mut alone: Vec<(String, Vec<String>)> = Vec::new();
        for entry in alone_syllables.split(' ').filter(|e| !e.is_empty()) {
            let (syllable, code) = entry.split_once('=').unwrap_or((entry, ""));
            if code.chars().count() != 2 || !code.chars().all(is_key) {
                return Err(format!("bad code in {entry}"));
            }
            if syllables().id(syllable) < 0 || split(syllable).is_none() {
                return Err(format!("no syllable in {entry}"));
            }
            match alone.iter_mut().find(|(s, _)| s == syllable) {
                Some((_, codes)) => codes.push(code.to_string()),
                None => alone.push((syllable.to_string(), vec![code.to_string()])),
            }
        }
        Ok(ShuangpinScheme { initials, finals, alone, zero_keys, lead_vowel: zero.contains('*') })
    }

    /// A built-in scheme by its Kotlin name (`ZIRANMA`, `MICROSOFT`, `XIAOHE`, `SHOUDAO`, `LUAN17`), or a user's
    /// [loaded](super::own_schemes::OwnSchemes::load) one by its id.
    pub fn named(name: &str) -> Option<&'static ShuangpinScheme> {
        let own = || super::own_schemes::by_id(name);
        Self::built_in().iter().find(|(n, _)| *n == name).map(|(_, s)| s).or_else(own)
    }

    fn built_in() -> &'static [(&'static str, ShuangpinScheme)] {
        static ALL: OnceLock<Vec<(&str, ShuangpinScheme)>> = OnceLock::new();
        ALL.get_or_init(|| {
            BUILT_IN
                .iter()
                .map(|(n, k, z, s)| (*n, ShuangpinScheme::new(k, z, s).expect("a built-in scheme")))
                .collect()
        })
    }

    pub(crate) fn is_built_in(scheme: *const ShuangpinScheme) -> bool {
        Self::built_in().iter().any(|(_, s)| std::ptr::eq(s, scheme))
    }

    /// 乱序17: a key of its 17 is several initials, so its syllables are taken off a bar.
    pub fn is_luan17(&self) -> bool {
        ShuangpinScheme::named("LUAN17").is_some_and(|l| std::ptr::eq(l, self))
    }

    /// A letter, or another key the scheme uses (`;` in 微软).
    pub fn types(&self, c: u16) -> bool {
        let Some(c) = char::from_u32(c as u32).filter(char::is_ascii) else { return false };
        c.is_ascii_lowercase()
            || self.zero_keys.contains(c)
            || self.initials.values().any(|k| k.contains(c))
            || self.finals.values().any(|k| k.contains(c))
            || self.alone.iter().any(|(_, codes)| codes.iter().any(|code| code.contains(c)))
    }

    /// Whether every key the scheme types is on [letters]' keys.
    pub fn fits(&self, letters: &NineKeyLetters) -> bool {
        letters.types_all(self.types(u16::from(b';')))
    }

    /// In the order a user would reach for them.
    pub(crate) fn codes(&self, init: &str, fin: &str) -> Vec<String> {
        let final_keys = self.final_keys(fin);
        let mut codes = self.alone_codes(init, fin).to_vec();
        if !init.is_empty() {
            for i in self.initial_keys(init).chars() {
                for f in final_keys.chars() {
                    codes.push(format!("{i}{f}"));
                }
            }
            return codes;
        }
        if self.lead_vowel {
            let leads = if fin.len() == 1 { final_keys.clone() } else { self.final_keys(&fin[..1]) };
            for l in leads.chars() {
                for f in final_keys.chars() {
                    codes.push(format!("{l}{f}"));
                }
            }
        }
        for z in self.zero_keys.chars() {
            for f in final_keys.chars() {
                codes.push(format!("{z}{f}"));
            }
        }
        codes
    }

    fn alone_codes(&self, init: &str, fin: &str) -> &[String] {
        let written = |s: &str| s.strip_prefix(init) == Some(fin);
        self.alone.iter().find(|(s, _)| written(s)).map_or(&[], |(_, codes)| codes)
    }

    /// None if not initial plus final (Latin letters, 嗯); the scheme's taught way where several work.
    pub fn encode(&self, syllable: i32) -> Option<String> {
        let (init, fin) = split(syllables().spelling(syllable))?;
        let spelt = (init.is_empty() && fin.len() == 2).then(|| fin.to_string());
        // 小鹤 teaches an, not aj
        if self.lead_vowel && spelt.is_some() && self.alone_codes(init, fin).is_empty() {
            return spelt;
        }
        self.codes(init, fin).into_iter().next().or(spelt)
    }

    /// [`Segmenter::first_key_letters`]: with no initial the vowel where the key types it, else none: a [zero] key
    /// shows no letter of its own.
    pub(crate) fn first_key_letters(&self, keys: &[u16], shown: &[u16]) -> Option<usize> {
        let shown = String::from_utf16(shown).ok().filter(|s| !s.is_empty() && s.is_ascii())?;
        let (init, fin) = split(&shown)?;
        if !init.is_empty() {
            return Some(init.len());
        }
        let (key, vowel) = (char::from_u32(u32::from(*keys.first()?))?, &fin[..1]);
        let leads = self.lead_vowel && !self.zero_keys.contains(key) && self.final_keys(vowel).contains(key);
        Some(usize::from(leads || vowel.starts_with(key)))
    }

    /// Alone it starts a syllable, never is one whole.
    pub fn types_initial(&self, key: char) -> bool {
        self.initials.values().any(|k| k.contains(key))
            || INITIALS.iter().any(|i| i.len() == 1 && i.starts_with(key))
            || key == ';'
                && (self.zero_keys.contains(key)
                    || self.alone.iter().any(|(_, c)| c.iter().any(|c| c.starts_with(key))))
    }

    /// In [INITIALS]' order: 自然码's v types zh, and v itself none.
    pub fn initials_on(&self, key: char) -> Vec<&'static str> {
        INITIALS.iter().copied().filter(|i| self.initial_keys(i).contains(key)).collect()
    }

    pub(crate) fn initial_keys(&self, init: &str) -> String {
        let mapped = self.initials.get(init).map_or("", String::as_str);
        // libime reads a letter as its own initial even when it also types another; not where another initial
        // took it and this one moved (乱序17's c is ch, c itself on f)
        let first = init.chars().next();
        let own = init.len() == 1
            && !mapped.contains(init)
            && (mapped.is_empty() || !self.initials.values().any(|k| first.is_some_and(|c| k.contains(c))));
        if own { format!("{mapped}{init}") } else { mapped.to_string() }
    }

    /// The finals [key] types, in the syllables' order.
    pub fn finals_on(&self, key: char) -> Vec<&'static str> {
        finals_in_order().iter().copied().filter(|f| self.final_keys(f).contains(key)).collect()
    }

    pub(crate) fn final_keys(&self, fin: &str) -> String {
        match self.finals.get(fin) {
            Some(k) => k.clone(),
            None if fin.len() == 1 => fin.to_string(),
            None => String::new(),
        }
    }
}

// name, keys, zero, alone: libime's shuangpindata.h for the first three
pub(crate) const BUILT_IN: [(&str, &str, &str, &str); 5] = [
    (
        "ZIRANMA",
        "zh=v ch=i sh=u ai=l an=j ang=h ao=k ei=z en=f eng=g er=r ia=w ian=m iang=d iao=c ie=x in=n ing=y \
         iong=s iu=q ong=s ou=b ua=w uai=y uan=r uang=d ue=t ui=v un=p uo=o ve=t v=v",
        "o*",
        "",
    ),
    (
        "MICROSOFT",
        "zh=v ch=i sh=u ai=l an=j ang=h ao=k ei=z en=f eng=g er=r ia=w ian=m iang=d iao=c ie=x in=n ing=; \
         iong=s iu=q ong=s ou=b ua=w uai=y uan=r uang=d ue=t ui=v un=p uo=o ve=v v=y",
        "o",
        "",
    ),
    (
        "XIAOHE",
        "zh=v ch=i sh=u ai=d an=j ang=h ao=c ei=w en=f eng=g ia=x ian=m iang=l iao=n ie=p in=b ing=k \
         iong=s iu=q ong=s ou=z ua=x uai=k uan=r uang=l ue=t ui=v un=y uo=o ve=t v=v",
        "*",
        "",
    ),
    // 首道双拼's public key table; an=aj and ao=ad as 手心 and 万象 take them too
    (
        "SHOUDAO",
        "zh=v ch=i sh=e iu=q ua=w ie=r uan=t ang=y ao=d eng=f ing=g uai=g ong=h iong=h an=j en=k ia=k ai=l ue=l \
         un=z iang=x uang=x in=c v=v ui=v ve=b ian=n ei=m ou=s iao=p uo=o",
        "",
        "a=aa ai=ai an=an an=aj ang=ay ao=ao ao=ad e=ue ei=ui en=en eng=uf er=er o=oo ou=ou",
    ),
    // 新17键乱序双拼 as Baidu's custom 双拼 table has it, typed on its own 17 keys; q leads initial-less syllables
    (
        "LUAN17",
        "ch=c c=f k=j p=h r=n sh=s s=m zh=z z=w uang=q ian=q iang=c ui=c ang=z iao=z iong=b ao=b eng=y ing=y \
         ong=t er=t ie=m uo=m uai=x uan=x o=x v=x ai=l ue=l ve=l an=n ei=g un=g en=s in=s ua=h ia=h a=h \
         iu=f ou=f e=w i=j u=d",
        "q",
        "",
    ),
];

const KEYS: usize = 128;

/// No scheme types it, and a 26-key board has it under ⇧ or a long press of u.
pub const CAPITAL_U: u16 = b'U' as u16;

/// The loosest floor that turns no on-target sentence wrong (σ 0.15); over -4 one did in each scheme.
pub const SHUANGPIN_SLIP: SlipCost = SlipCost { sigma_dp: 10.0, floor: -3.75, legal: -2.0, fixed: -2.0 };

/// Cuts 双拼 into the same [SyllableGraph] as [PinyinSegmenter](super::PinyinSegmenter): per position the
/// syllables the next two keys type (with fuzzy partners), else one key as [Kind::Partial] at the end or
/// [Kind::Initial]; a, e, o alone as in libime; upper case as Latin letters. With abbreviations, a key that pairs
/// with the next is also read alone as an initial (flagged [ABBREV]). With typos, `jv` reads ju. With neighbours, a
/// pair also reads with one key slipped, priced by its tap place; a key without one reads no slip, since nearly
/// any two keys make a syllable. Latin words' letters get [Kind::Letter] edges as in full pinyin.
pub struct ShuangpinSegmenter<'l> {
    scheme: &'l ShuangpinScheme,
    neighbours: bool,
    slip_cost: SlipCost,
    corrections: Corrections,
    short: OnceLock<Shorts>,
    latin: Vec<&'l dyn LatinSource>,
    capital_u: bool,
    arena: Arc<[SyllableMatches]>,
    // indices into arena, 0 for none
    pairs: Vec<u32>,
    leads: Vec<u32>,
    // leads flagged ABBREV: read where the key and the next make a syllable
    abbrevs: Vec<u32>,
    vowels: Vec<u32>,
    upper: Vec<u32>,
    initials_alone: bool,
    // with 简拼 every key reads alone, so the keys as typed always read: the cost stays
    unpaired_slips: bool,
    // 乱序17's: what is taken off the bar reads
    taken: Option<TakenSets>,
}

// a letter taken off the bar in the input, the full-width capital: the plain one is Shift's, read as a word's letter
const TAKEN_A: u16 = 0xFF21;

/// The letter (lower case) [c] stands for where it was taken off 乱序17's bar ([`Keyed::letter_taken`]).
pub fn taken_letter(c: u16) -> Option<u16> {
    (TAKEN_A..TAKEN_A + 26).contains(&c).then(|| c - TAKEN_A + b'a' as u16)
}

/// What a syllable or an initial taken reads, with its fuzzy partners; an initial by its final's key too.
#[derive(Default)]
struct TakenSets {
    syllables: HashMap<String, BTreeMap<i32, i32>>,
    initials: HashMap<String, BTreeMap<i32, i32>>,
    with_final: HashMap<(String, u16), BTreeMap<i32, i32>>,
}

struct Slip {
    cost: f32,
    at: usize,
    meant: u16,
    flags: i32,
}

impl<'l> ShuangpinSegmenter<'l> {
    pub fn new(scheme: &'l ShuangpinScheme, fuzzy: &[Fuzzy], typos: bool, abbreviations: bool) -> Self {
        let syl = syllables();
        let mut arena = vec![SyllableMatches::default()];
        let mut add = |m: SyllableMatches| {
            arena.push(m);
            (arena.len() - 1) as u32
        };
        let mut upper = vec![0u32; KEYS];
        let mut table: HashMap<String, BTreeMap<i32, i32>> = HashMap::new();
        let mut spelt: Vec<(String, i32, i32)> = Vec::new();
        let mut aliased: Vec<(String, i32, i32)> = Vec::new();
        let initial_rules: Vec<Fuzzy> = fuzzy.iter().copied().filter(|f| f.on_initial()).collect();
        let mut taken_sets = scheme.is_luan17().then(TakenSets::default);
        for id in 0..syl.count() as i32 {
            let spelling = syl.spelling(id);
            let Some((init, fin)) = split(spelling) else {
                let c = spelling.as_bytes()[0];
                if c.is_ascii_uppercase() {
                    upper[c as usize] = add(single(id));
                }
                continue;
            };
            let final_rules: Vec<Fuzzy> =
                fuzzy.iter().copied().filter(|f| !f.on_initial() && f.applies_after(init)).collect();
            for (i, i_flags) in variants(init, &initial_rules) {
                // with no initial the final is the syllable: ou's partner u is none (uu is shu in 小鹤)
                for (f, f_flags) in finals_after(&i, fin, &final_rules) {
                    let flags = i_flags | f_flags;
                    if let Some(t) = &mut taken_sets {
                        t.keep(scheme, (&i, &f), id, flags);
                    }
                    for code in scheme.codes(&i, &f) {
                        // lue for lve only where no other syllable is typed so (首道's ll is lai, its lüe on b)
                        if f != fin && f_flags == 0 {
                            aliased.push((code, id, flags));
                        } else {
                            keep_best(table.entry(code).or_default(), id, flags);
                        }
                    }
                    if i.is_empty() && f.len() == 2 {
                        spelt.push((f.clone(), id, flags));
                    }
                    if typos && U_IS_V.contains(&i.as_str()) && f.starts_with('u') {
                        for code in scheme.codes(&i, &format!("v{}", &f[1..])) {
                            keep_best(table.entry(code).or_default(), id, flags | TYPO);
                        }
                    }
                }
            }
        }
        if let Some(t) = &mut taken_sets {
            z_reads_zh(&mut t.initials);
        }
        // spelt only where the keys type nothing else exactly
        let taken: HashSet<String> =
            table.iter().filter(|(_, m)| m.values().any(|&f| f == 0)).map(|(c, _)| c.clone()).collect();
        for (code, id, flags) in aliased {
            if !taken.contains(&code) {
                keep_best(table.entry(code).or_default(), id, flags);
            }
        }
        for (code, id, flags) in spelt {
            if scheme.lead_vowel || !taken.contains(&code) {
                keep_best(table.entry(code).or_default(), id, flags);
            }
        }
        let mut pairs = vec![0u32; KEYS * KEYS];
        let mut by_lead: BTreeMap<u8, BTreeMap<i32, i32>> = BTreeMap::new();
        // sorted so the arena's order does not hang on the hash map's
        let mut codes: Vec<(&String, &BTreeMap<i32, i32>)> = table.iter().collect();
        codes.sort();
        for (code, m) in codes {
            let b = code.as_bytes();
            pairs[b[0] as usize * KEYS + b[1] as usize] = add(SyllableMatches::of(m));
            let lead = by_lead.entry(b[0]).or_default();
            for (&s, &f) in m {
                keep_best(lead, s, f | COMPLETION);
            }
        }
        let mut leads = vec![0u32; KEYS];
        let mut abbrevs = vec![0u32; KEYS];
        for (key, m) in &by_lead {
            leads[*key as usize] = add(SyllableMatches::of(m));
            if abbreviations {
                abbrevs[*key as usize] = add(SyllableMatches::of(m).with(ABBREV));
            }
        }
        let mut vowels = vec![0u32; KEYS];
        for vowel in ["a", "e", "o"] {
            for key in scheme.final_keys(vowel).chars() {
                if !scheme.types_initial(key) {
                    vowels[key as usize] = add(single(syl.id(vowel)));
                }
            }
        }
        ShuangpinSegmenter {
            scheme,
            neighbours: false,
            slip_cost: SHUANGPIN_SLIP,
            corrections: Corrections::default(),
            short: OnceLock::new(),
            latin: Vec::new(),
            capital_u: false,
            arena: arena.into(),
            pairs,
            leads,
            abbrevs,
            vowels,
            upper,
            initials_alone: true,
            unpaired_slips: false,
            taken: taken_sets,
        }
    }

    /// 简拼 off: no key reads as an initial alone but the last; and [unpaired_slips], a pair the keys as typed read
    /// nothing from (no syllable, nor a, e, o alone then the next) slips at the cost of the tap alone, so mid-key too.
    /// Once, after [new]: off drops the abbreviations, which a later on cannot bring back.
    pub fn with_initials_alone(mut self, on: bool, unpaired_slips: bool) -> Self {
        self.initials_alone = on;
        self.unpaired_slips = unpaired_slips && !on;
        if !on {
            self.abbrevs.iter_mut().for_each(|a| *a = 0);
        }
        self
    }

    /// Pairs also read with one key slipped onto a tapped neighbour.
    pub fn with_neighbours(mut self, neighbours: bool) -> Self {
        self.neighbours = neighbours;
        self
    }

    /// Keys pressed twice, left out or swapped read too.
    pub fn with_corrections(mut self, corrections: Corrections) -> Self {
        self.corrections = corrections;
        self
    }

    pub fn with_slip_cost(mut self, cost: SlipCost) -> Self {
        self.slip_cost = cost;
        self
    }

    /// Latin words found typed also read as their letters: the dictionary's, the user's.
    pub fn with_latin(mut self, latin: Vec<&'l dyn LatinSource>) -> Self {
        self.latin = latin;
        self
    }

    /// A [CAPITAL_U] starting the input is read (拆字, 笔画查字): the Latin U, the rest as 双拼.
    pub fn with_capital_u(mut self, capital_u: bool) -> Self {
        self.capital_u = capital_u;
        self
    }

    pub fn scheme(&self) -> &ShuangpinScheme {
        self.scheme
    }

    // a syllable taken alone; an initial taken binds the next key as its final where they make one, else is the initial
    fn taken(&self, input: &[u16], pin: &Pin, next: usize, edges: &mut GraphEdges) {
        let Some(t) = &self.taken else { return };
        let spelling = lossy(&pin.spelling);
        // one key too where the other was left out
        let (keys, kind, m) = if pin.keys > 1 || !t.initials.contains_key(&spelling) {
            (pin.keys, Kind::Syllable, t.syllables.get(&spelling))
        } else if let Some(m) = t.with_final.get(&(spelling.clone(), next as u16)) {
            (2, Kind::Syllable, Some(m))
        } else {
            let kind = if pin.at + 1 == input.len() { Kind::Partial } else { Kind::Initial };
            (1, kind, t.initials.get(&spelling))
        };
        if let Some(m) = m {
            edges.add(pin.at, keys, kind, Matches::Own(SyllableMatches::of(m)));
        }
    }

    fn corrected(&self, input: &[u16], at: usize, typed: &Typed, edges: &mut GraphEdges) {
        let set = |i: u32| (i != 0).then(|| &self.arena[i as usize]);
        let exact = |keys: &[u16]| match keys {
            &[a, b] => set(self.pairs[a as usize * KEYS + b as usize]),
            _ => None,
        };
        let short = |keys: &[u16]| {
            let all = || {
                let pair = |(i, &m): (usize, &u32)| Some((vec![(i / KEYS) as u16, (i % KEYS) as u16], set(m)?));
                one_short(self.pairs.iter().enumerate().filter_map(pair))
            };
            self.short.get_or_init(all).get(keys)
        };
        let reads = Reads {
            on: self.corrections,
            costs: SHUANGPIN,
            key: &|c| (c as usize) < KEYS && self.upper[c as usize] == 0,
            exact: &exact,
            short: &short,
            alone: &|_| false,
            pairs: true,
        };
        corrected(input, at, typed, &reads, edges);
    }

    fn walk(&self, input: &[u16], at: usize, edges: &mut GraphEdges, typed: &Typed) {
        let pins = typed.pins;
        let key = input[at] as usize;
        if key >= KEYS {
            return;
        }
        // what is taken next is no key of this one's
        let pinned_next = pins.iter().any(|p| p.at == at + 1);
        let next = if at + 1 < input.len() && !pinned_next { input[at + 1] as usize } else { KEYS };
        if let Some(pin) = pins.iter().find(|p| p.at == at) {
            return self.taken(input, pin, next, edges);
        }
        if self.upper[key] != 0 {
            edges.add(at, 1, Kind::Syllable, Matches::Shared(self.upper[key]));
            return;
        }
        let pair = if next < KEYS { self.pairs[key * KEYS + next] } else { 0 };
        if let Some(t) = typed.touches.filter(|_| self.neighbours)
            && next < KEYS
            && self.upper[next] == 0
        {
            self.slipped(input, at, pair, t, edges);
        }
        self.corrected(input, at, typed, edges);
        if pair != 0 {
            edges.add(at, 2, Kind::Syllable, Matches::Shared(pair));
            if self.abbrevs[key] != 0 {
                edges.add(at, 1, Kind::Initial, Matches::Shared(self.abbrevs[key]));
            }
            return;
        }
        if self.leads[key] != 0 && (self.initials_alone || at + 1 == input.len()) {
            let kind = if at + 1 == input.len() { Kind::Partial } else { Kind::Initial };
            edges.add(at, 1, kind, Matches::Shared(self.leads[key]));
        }
        if self.vowels[key] != 0 {
            edges.add(at, 1, Kind::Syllable, Matches::Shared(self.vowels[key]));
        }
    }

    /// Adds an edge of the syllables the two keys at [at] make with one slipped to a neighbour, those [pair] lacks,
    /// each at its cheapest; ü's typo is not slipped again.
    fn slipped(&self, input: &[u16], at: usize, pair: u32, touches: &[Option<Touch>], edges: &mut GraphEdges) {
        let legal = pair != 0
            || if self.unpaired_slips {
                self.vowels[input[at] as usize] != 0
            } else {
                self.leads[input[at] as usize] != 0 && self.leads[input[at + 1] as usize] != 0
            };
        let pair = (pair != 0).then(|| &self.arena[pair as usize]);
        let mut best: BTreeMap<i32, Slip> = BTreeMap::new();
        for j in 0..2 {
            let Some(touch) = touches.get(at + j).and_then(Option::as_ref) else { continue };
            for near in &touch.near {
                let d = near.char;
                if d as usize >= KEYS || !self.scheme.types(d) {
                    continue;
                }
                let a = if j == 0 { d } else { input[at] } as usize;
                let b = if j == 1 { d } else { input[at + 1] } as usize;
                let m = self.pairs[a * KEYS + b];
                if m == 0 {
                    continue;
                }
                let cost = self.slip_cost.of(touch, near, legal);
                if cost.is_nan() {
                    continue;
                }
                let m = &self.arena[m as usize];
                for i in 0..m.len() {
                    let s = m.syllables[i];
                    if m.flags[i] & TYPO != 0 || pair.is_some_and(|p| p.index_of(s) >= 0) {
                        continue;
                    }
                    if best.get(&s).is_none_or(|old| cost > old.cost) {
                        best.insert(s, Slip { cost, at: j, meant: d, flags: m.flags[i] | NEIGHBOUR });
                    }
                }
            }
        }
        if best.is_empty() {
            return;
        }
        let mut slips = Slips::default();
        let mut m = SyllableMatches::default();
        for (&s, slip) in &best {
            slips.add(slip.cost, slip.at, Read::Key(slip.meant));
            m.syllables.push(s);
            m.flags.push(slip.flags);
        }
        edges.add_with(at, 2, Kind::Syllable, Matches::Own(m), None, Some(slips));
    }
}

fn single(syllable: i32) -> SyllableMatches {
    SyllableMatches { syllables: vec![syllable], flags: vec![0] }
}

impl TakenSets {
    /// Syllable [id], read with [flags] where initial and final are typed.
    fn keep(&mut self, scheme: &ShuangpinScheme, (i, f): (&str, &str), id: i32, flags: i32) {
        let spelt = format!("{i}{f}");
        if syllables().id(&spelt) == id || flags != 0 && syllables().id(&spelt) >= 0 {
            keep_best(self.syllables.entry(spelt).or_default(), id, flags);
        }
        if i.is_empty() {
            return;
        }
        // a final's partner takes nothing from the initial alone
        keep_best(self.initials.entry(i.to_string()).or_default(), id, flags | COMPLETION);
        for key in scheme.final_keys(f).encode_utf16() {
            keep_best(self.with_final.entry((i.to_string(), key)).or_default(), id, flags);
        }
    }
}

impl Keyed for ShuangpinSegmenter<'_> {
    fn letters(&self) -> &NineKeyLetters {
        NineKeyLetters::luan17()
    }

    fn pins(&self) -> bool {
        true
    }

    fn letter_taken(&self, c: u16) -> u16 {
        c - b'A' as u16 + TAKEN_A
    }

    fn is_key(&self, c: u16) -> bool {
        self.letters().is_code(c)
    }

    // in the order printed on the key
    fn initials_of(&self, code: u16) -> Vec<String> {
        let mut out: Vec<String> =
            self.letters().letters(code).iter().map(|&l| String::from_utf16_lossy(&[l])).collect();
        for i in char::from_u32(code as u32).map(|c| self.scheme.initials_on(c)).unwrap_or_default() {
            if !out.iter().any(|o| o == i) {
                out.push(i.to_string());
            }
        }
        out
    }

    fn started(&self, syllable: i32, _keys: usize) -> Vec<u16> {
        split(syllables().spelling(syllable)).map_or_else(Vec::new, |(i, _)| i.encode_utf16().collect())
    }
}

impl Segmenter for ShuangpinSegmenter<'_> {
    fn segment_typed(&self, input: &[u16], typed: &Typed) -> SyllableGraph {
        let letters = if self.latin.is_empty() { None } else { marked(input, &self.latin) };
        let pinned = |at: usize| typed.pins.iter().any(|p| (p.at..p.at + p.keys).contains(&at));
        GraphEdges::build(input, &self.arena, false, true, |at, edges| {
            self.walk(input, at, edges, typed);
            if let Some(l) = &letters
                && l[at]
                && !pinned(at)
            {
                edges.add(at, 1, Kind::Letter, Matches::Static(letter_matches(input[at])));
            }
        })
    }

    fn reads(&self, c: u16) -> bool {
        self.scheme.types(c) || self.capital_u && c == CAPITAL_U
    }

    fn initials_alone(&self) -> bool {
        self.initials_alone
    }

    // 微软 types ing on `;`: a final, read only as a syllable's second key; at a syllable start it is
    // punctuation, as in Microsoft Pinyin (`ni;` is 你；)
    fn reads_after(&self, before: &[u16], c: u16) -> bool {
        // mid-input it ends the input, as any capital does
        if c == CAPITAL_U && self.capital_u {
            return before.is_empty();
        }
        let key = char::from_u32(c as u32).unwrap_or('\0');
        if !self.scheme.types(c) || key.is_ascii_lowercase() || self.scheme.types_initial(key) {
            return true;
        }
        // whole syllables only: `lj;` is lan and `;`, not l alone and `j;`
        let mut typed = before.to_vec();
        typed.push(c);
        let graph = self.segment_touched(&typed, None, None).without_other_readings();
        let end = graph.end();
        end >= 2 && graph.edges(end - 2).any(|e| graph.to(e) == end && graph.kind(e) == Kind::Syllable)
    }

    fn spells_full_pinyin(&self) -> bool {
        false
    }

    fn typed_as(&self, syllable: i32) -> Option<String> {
        self.scheme.encode(syllable)
    }

    fn first_key_letters(&self, keys: &[u16], shown: &[u16]) -> Option<usize> {
        self.scheme.first_key_letters(keys, shown)
    }

    fn as_typed(&self, text: &[u16]) -> Vec<u16> {
        text.iter().map(|&c| taken_letter(c).unwrap_or(c)).collect()
    }

    // 乱序17's 17 keys are labelled by the initials each types (NR: n and r), so a phrase key is typed by those
    fn phrase_ways(&self, c: u16) -> Option<Vec<String>> {
        if !self.scheme.is_luan17() {
            return None;
        }
        // a letter taken off the bar is that one alone
        if let Some(l) = taken_letter(c) {
            return Some(vec![lossy(&[l])]);
        }
        let key = char::from_u32(c as u32).filter(char::is_ascii_lowercase)?;
        let mut ways = vec![key.to_string()];
        for i in self.scheme.initials_on(key) {
            let first = i[..1].to_string();
            if !ways.contains(&first) {
                ways.push(first);
            }
        }
        Some(ways)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn edges(g: &SyllableGraph, at: usize) -> Vec<String> {
        g.edges(at)
            .map(|e| {
                let names: Vec<&str> = g.matches(e).syllables.iter().map(|&s| syllables().spelling(s)).collect();
                format!("{:?}:{}:{}", g.kind(e), g.to(e), names.join(","))
            })
            .collect()
    }

    #[test]
    fn encodes_as_taught() {
        let xiaohe = ShuangpinScheme::named("XIAOHE").unwrap();
        assert_eq!(xiaohe.encode(syllables().id("zhuang")).as_deref(), Some("vl"));
        assert_eq!(xiaohe.encode(syllables().id("an")).as_deref(), Some("an"));
        assert_eq!(xiaohe.encode(syllables().id("a")).as_deref(), Some("aa"));
        let ms = ShuangpinScheme::named("MICROSOFT").unwrap();
        assert_eq!(ms.encode(syllables().id("an")).as_deref(), Some("oj"));
        assert_eq!(ms.encode(syllables().id("ying")).as_deref(), Some("y;"));
        let luan = ShuangpinScheme::named("LUAN17").unwrap();
        assert_eq!(luan.initial_keys("c"), "f");
        assert_eq!(luan.initials_on('c'), vec!["ch"]);
        assert!(ShuangpinScheme::named("NONE").is_none());
    }

    #[test]
    fn luan17_keys_type_a_phrase_key_by_the_initials_on_them() {
        let ways = |name: &str, c: char| {
            let s = ShuangpinSegmenter::new(ShuangpinScheme::named(name).unwrap(), &[], true, true);
            s.phrase_ways(c as u16)
        };
        assert_eq!(ways("LUAN17", 'n'), Some(vec!["n".to_string(), "r".to_string()]));
        assert!(ways("LUAN17", 'w').unwrap().contains(&"z".to_string()));
        assert!(ways("LUAN17", 'f').unwrap().contains(&"c".to_string()));
        assert_eq!(ways("LUAN17", ';'), None);
        // other schemes: a key is the letter typed
        assert_eq!(ways("ZIRANMA", 'v'), None);
    }

    #[test]
    fn cuts_pairs_initials_and_partials() {
        let scheme = ShuangpinScheme::named("XIAOHE").unwrap();
        let s = ShuangpinSegmenter::new(scheme, &[], true, true);
        let g = s.segment_touched(&"nihd".encode_utf16().collect::<Vec<_>>(), None, None);
        assert!(edges(&g, 0).iter().any(|e| e == "Syllable:2:ni"), "{:?}", edges(&g, 0));
        assert!(edges(&g, 2).iter().any(|e| e == "Syllable:4:hai"), "{:?}", edges(&g, 2));
        assert!(g.has_abbreviations());
        let g = s.segment_touched(&"nih".encode_utf16().collect::<Vec<_>>(), None, None);
        assert!(edges(&g, 2).iter().any(|e| e.starts_with("Partial:3:")));
    }

    // @Uat("PY-179")
    #[test]
    fn without_initials_alone_no_key_reads_alone_but_the_last() {
        let scheme = ShuangpinScheme::named("XIAOHE").unwrap();
        let s = ShuangpinSegmenter::new(scheme, &[], true, true).with_initials_alone(false, true);
        assert!(!s.initials_alone());
        let g = s.segment_touched(&"nihd".encode_utf16().collect::<Vec<_>>(), None, None);
        assert!(!g.has_abbreviations());
        // no syllable is spelt by `bh`: b reads alone only at the end
        let g = s.segment_touched(&"bhb".encode_utf16().collect::<Vec<_>>(), None, None);
        assert!(!edges(&g, 0).iter().any(|e| e.starts_with("Initial")), "{:?}", edges(&g, 0));
        assert!(edges(&g, 2).iter().any(|e| e.starts_with("Partial:3:")), "{:?}", edges(&g, 2));
    }

    // the syllables of the slipped edges from [at] to [to], each at its cost
    pub(crate) fn slips_of(g: &SyllableGraph, at: usize, to: usize) -> HashMap<String, f32> {
        let mut out = HashMap::new();
        for e in g.edges(at).filter(|&e| g.to(e) == to && g.is_slip(e)) {
            for (i, &s) in g.matches(e).syllables.iter().enumerate() {
                out.insert(syllables().spelling(s).to_string(), g.slip_cost(e, i));
            }
        }
        out
    }

    fn any_slip(g: &SyllableGraph) -> bool {
        (0..g.edge_count()).any(|e| g.is_slip(e))
    }

    // 小鹤 xo, rm make no
    // syllable, so with 简拼 off and the switch on a tap mid-key reads the key beside it (xp 谢, tm 天)
    // @Uat("SP-92")
    #[test]
    fn unpaired_keys_read_a_mid_key_slip_only_with_the_switch_on_and_initials_alone_off() {
        use crate::pinyin::keys::boxes::{qwerty, tap, touches_at};
        let scheme = ShuangpinScheme::named("XIAOHE").unwrap();
        let sp = |unpaired: bool, alone: bool| {
            ShuangpinSegmenter::new(scheme, &[], true, true).with_neighbours(true).with_initials_alone(alone, unpaired)
        };
        let u = |t: &str| t.encode_utf16().collect::<Vec<_>>();
        let board = qwerty();
        let at = |c: u8, k: usize| touches_at(2, k, tap(&board, c as u16, 0.0, 0.0));
        let (o, r) = (at(b'o', 1), at(b'r', 0));
        let on = sp(true, false);
        let xo = slips_of(&on.segment_touched(&u("xo"), None, Some(&o)), 0, 2);
        assert!(xo.contains_key("xie"), "{xo:?}");
        assert!(slips_of(&on.segment_touched(&u("rm"), None, Some(&r)), 0, 2).contains_key("tian"));
        // mid-key costs the tap alone, the same as a slip that never read as typed
        let touch = o[1].as_ref().unwrap();
        let alone = SHUANGPIN_SLIP.of(touch, touch.near(b'p' as u16).unwrap(), false);
        assert!((xo["xie"] - alone).abs() < 1e-4, "{} {alone}", xo["xie"]);
        assert!(!any_slip(&sp(false, false).segment_touched(&u("xo"), None, Some(&o))));
        // 简拼 on: the switch does nothing
        assert!(!any_slip(&sp(true, true).segment_touched(&u("xo"), None, Some(&o))));
        assert!(!any_slip(&sp(true, true).segment_touched(&u("rm"), None, Some(&r))));
        // a pair as typed (dq diu), or a, e, o alone then the next (ag), keeps the cost: mid-key reads nothing
        assert!(!any_slip(&on.segment_touched(&u("dq"), None, Some(&at(b'q', 1)))));
        assert!(!any_slip(&on.segment_touched(&u("ag"), None, Some(&at(b'g', 1)))));
        // no tap place: nothing
        assert!(!any_slip(&on.segment_touched(&u("xo"), None, None)));
    }

    #[test]
    fn semicolon_is_a_final_after_an_initial() {
        let s = ShuangpinSegmenter::new(ShuangpinScheme::named("MICROSOFT").unwrap(), &[], true, true);
        let u = |t: &str| t.encode_utf16().collect::<Vec<_>>();
        assert!(s.reads_after(&u("y"), b';' as u16));
        assert!(!s.reads_after(&u(""), b';' as u16));
        assert!(!s.reads_after(&u("lj"), b';' as u16));
    }
}
