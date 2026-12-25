// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::dictionary::TableDictionary;
use super::merged::Coded;
use super::rules::code_point_count;
use std::ops::Range;
use std::rc::Rc;

/// Texts of two characters or more under their table code (`CodedWords` of `table/SharedWords.kt`): the user's
/// words as a table types them, none the table has so. Codes in UTF-16 order, as Kotlin's TreeMap keeps them.
/// Flat, some 25 bytes a word: 100 000 imports in maps and vectors of their own were 15 MB.
#[derive(Clone, Debug, Default)]
pub struct CodedWords {
    // by code, those of one code in the order they came
    words: Vec<Word>,
    // each word's code and text after it
    units: Vec<u16>,
    // units of words taken out
    lost: usize,
}

#[derive(Clone, Copy, Debug)]
struct Word {
    at: u32,
    code: u16,
    text: u16,
}

impl CodedWords {
    /// [texts] are told to what it gives, a text twice coded once.
    pub fn new(table: &TableDictionary, texts: impl FnOnce(&mut dyn FnMut(&[u16]))) -> Self {
        let mut all = CodedWords::default();
        if table.rules.is_empty() {
            return all;
        }
        texts(&mut |text| {
            if let Some(code) = code_of(table, text) {
                let word = all.put(&code, text);
                all.words.push(word);
            }
        });
        let (units, words) = (&all.units, std::mem::take(&mut all.words));
        // four keys, which most codes are, compared as one number
        let first = |w: &Word| (0..4).fold(0u64, |k, i| k << 16 | code(units, w).get(i).map_or(0, |&c| c as u64));
        let mut sorted: Vec<(u64, Word)> = words.into_iter().map(|w| (first(&w), w)).collect();
        sorted.sort_unstable_by(|(a, v), (b, w)| {
            a.cmp(b).then_with(|| code(units, v).cmp(code(units, w))).then(v.at.cmp(&w.at))
        });
        let mut kept: Vec<Word> = Vec::with_capacity(sorted.len());
        let mut of_code = 0;
        for (_, w) in sorted {
            if kept.last().is_none_or(|l| code(units, l) != code(units, &w)) {
                of_code = kept.len();
            }
            if !kept[of_code..].iter().any(|k| text(units, k) == text(units, &w)) {
                kept.push(w);
            }
        }
        all.words = kept;
        all.tidy();
        all
    }

    fn put(&mut self, code: &[u16], text: &[u16]) -> Word {
        let at = self.units.len() as u32;
        self.units.extend_from_slice(code);
        self.units.extend_from_slice(text);
        Word { at, code: code.len() as u16, text: text.len() as u16 }
    }

    // the units alone that words read
    fn tidy(&mut self) {
        let mut units = Vec::with_capacity(self.words.iter().map(Word::size).sum());
        for w in &mut self.words {
            let at = units.len() as u32;
            units.extend_from_slice(&self.units[w.at as usize..][..w.size()]);
            w.at = at;
        }
        self.units = units;
        self.lost = 0;
    }

    /// [texts] coded anew where they changed, the same as [new](Self::new) over every text [at] places in order:
    /// those at none dropped, the rest put among their code's by place.
    pub fn recode(&mut self, table: &TableDictionary, texts: &[Vec<u16>], at: impl Fn(&[u16]) -> Option<i32>) {
        let coded: Vec<(Vec<u16>, &Vec<u16>)> = texts.iter().filter_map(|t| Some((code_of(table, t)?, t))).collect();
        // all out first, so each goes back among places that hold
        for (code, text) in &coded {
            if let Some(i) = self.place(code, text) {
                self.lost += self.words.remove(i).size();
            }
        }
        for (code, text) in coded {
            let Some(place) = at(text) else { continue };
            if self.place(&code, text).is_some() {
                continue;
            }
            let of_code = self.exact(&code);
            let i = of_code.clone().find(|&i| at(self.text(i)).is_none_or(|p| p > place)).unwrap_or(of_code.end);
            let word = self.put(&code, text);
            self.words.insert(i, word);
        }
        if self.lost > self.units.len() / 2 {
            self.tidy();
        }
    }

    fn code(&self, i: usize) -> &[u16] {
        code(&self.units, &self.words[i])
    }

    fn text(&self, i: usize) -> &[u16] {
        text(&self.units, &self.words[i])
    }

    fn at(&self, i: usize) -> Coded {
        (self.code(i).to_vec(), self.text(i).to_vec())
    }

    fn place(&self, code: &[u16], text: &[u16]) -> Option<usize> {
        self.exact(code).find(|&i| self.text(i) == text)
    }

    /// `words`: (code, text) under codes starting with [prefix], by code.
    pub fn words(&self, prefix: &[u16]) -> Vec<Coded> {
        self.range(prefix).map(|i| self.at(i)).collect()
    }

    /// Those of [words](Self::words) under codes longer than [prefix], lazily: by length, then code.
    pub fn longer(self: Rc<Self>, prefix: &[u16]) -> impl Iterator<Item = Coded> + use<> {
        let range = self.range(prefix);
        let widest = self.words[range.clone()].iter().map(|w| w.code as usize).max().unwrap_or(0);
        (prefix.len() + 1..=widest).flat_map(move |n| {
            let (of, read) = (self.clone(), self.clone());
            range.clone().filter(move |&i| of.words[i].code as usize == n).map(move |i| read.at(i))
        })
    }

    /// The texts under [code] itself.
    pub fn under(&self, code: &[u16]) -> impl Iterator<Item = &[u16]> + use<'_> {
        self.exact(code).map(|i| self.text(i))
    }

    pub fn has(&self, code: &[u16], text: &[u16]) -> bool {
        self.place(code, text).is_some()
    }

    pub fn leads_anywhere(&self, prefix: &[u16]) -> bool {
        !self.range(prefix).is_empty()
    }

    pub fn size(&self) -> usize {
        self.words.len()
    }

    fn exact(&self, code: &[u16]) -> Range<usize> {
        let from = self.words.partition_point(|w| self::code(&self.units, w) < code);
        from..from + self.words[from..].partition_point(|w| self::code(&self.units, w) == code)
    }

    // codes from [prefix] to [prefix] U+FFFF, as the Kotlin subMap; none for no prefix
    fn range(&self, prefix: &[u16]) -> Range<usize> {
        if prefix.is_empty() {
            return 0..0;
        }
        let mut upper = prefix.to_vec();
        upper.push(0xffff);
        let before = |to: &[u16]| self.words.partition_point(|w| code(&self.units, w) < to);
        before(prefix)..before(&upper)
    }
}

impl PartialEq for CodedWords {
    fn eq(&self, o: &Self) -> bool {
        self.size() == o.size() && (0..self.size()).all(|i| self.code(i) == o.code(i) && self.text(i) == o.text(i))
    }
}

impl Word {
    fn size(&self) -> usize {
        self.code as usize + self.text as usize
    }
}

fn code<'u>(units: &'u [u16], w: &Word) -> &'u [u16] {
    &units[w.at as usize..][..w.code as usize]
}

fn text<'u>(units: &'u [u16], w: &Word) -> &'u [u16] {
    &units[w.at as usize + w.code as usize..][..w.text as usize]
}

// [text]'s code where the table codes it and has it not so
fn code_of(table: &TableDictionary, text: &[u16]) -> Option<Vec<u16>> {
    if table.rules.is_empty() || code_point_count(text) < 2 || text.len() > u16::MAX as usize {
        return None;
    }
    table.encode(text).filter(|c| !table.contains(c, text))
}

/// The words under [prefix], [own]'s, [listed]'s, then [later]'s of a length: those under longer codes read lazily but
/// [own]'s, which a ranking that held them would have all copied for a word learned.
pub fn by_length(
    [own, listed, later]: [Rc<CodedWords>; 3],
    prefix: &[u16],
) -> (Vec<Coded>, Box<dyn Iterator<Item = Coded>>) {
    let mut words = own.words(prefix);
    for c in [&listed, &later] {
        words.extend(c.under(prefix).map(|t| (prefix.to_vec(), t.to_vec())));
    }
    (words, merged(listed.longer(prefix), later.longer(prefix)))
}

// two by code length, [first]'s before [then]'s of its length
pub fn merged<'a>(
    first: impl Iterator<Item = Coded> + 'a,
    then: impl Iterator<Item = Coded> + 'a,
) -> Box<dyn Iterator<Item = Coded> + 'a> {
    let (mut first, mut then) = (first.peekable(), then.peekable());
    Box::new(std::iter::from_fn(move || match (first.peek(), then.peek()) {
        (Some(a), Some(b)) if b.0.len() < a.0.len() => then.next(),
        (Some(_), _) => first.next(),
        _ => then.next(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::CodeTable;
    use crate::data::code_table::tests::{table as table_bytes, utf16};
    use std::collections::HashMap;

    // 甲 戊 己 share aa: their words collide under one code
    fn wubi() -> TableDictionary<'static> {
        let meta =
            "header.键码=abcdefghijklmnopqrstuvwxyz\nheader.码长=4\nrule.e2=p11+p12+p21+p22\nrule.a3=p11+p21+p31+n11\n";
        let rows = [("aaaa", "甲"), ("aabc", "戊"), ("aacd", "己"), ("bbbb", "乙"), ("cccc", "丙"), ("aabb", "甲乙")];
        TableDictionary::new(CodeTable::owning(table_bytes(meta, &rows), false).expect("the table"))
            .expect("its dictionary")
    }

    #[test]
    fn texts_recoded_where_they_changed_are_coded_as_all_of_them_anew() {
        let table = wubi();
        let words = ["戊乙", "己乙", "甲乙", "乙甲", "乙戊", "乙己", "丙甲乙", "丙戊己", "甲", "戊己"].map(utf16);
        // each own text's place, as the model's lowest owned id
        let mut places: HashMap<Vec<u16>, i32> = HashMap::new();
        let mut coded = CodedWords::default();
        let mut seed = 7u32;
        for step in 0..400 {
            let mut changed = Vec::new();
            for _ in 0..1 + step % 3 {
                seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
                let i = (seed >> 16) as usize % words.len();
                let word = words[i].clone();
                // ids are one text's each: no two places alike
                match (seed >> 8) % 3 {
                    0 => places.remove(&word),
                    _ => places.insert(word.clone(), ((seed >> 4) % 50 * 16) as i32 + i as i32),
                };
                changed.push(word);
            }
            coded.recode(&table, &changed, |t| places.get(t).copied());
            let mut all: Vec<(&i32, &Vec<u16>)> = places.iter().map(|(t, p)| (p, t)).collect();
            all.sort();
            let anew = CodedWords::new(&table, |put| all.iter().for_each(|(_, t)| put(t)));
            assert_eq!(coded, anew, "step {step}");
        }
        assert!(coded.size() > 0);
    }

    #[test]
    fn words_read_lazily_are_all_of_them_sorted_by_length() {
        let mut seed = 11u32;
        let mut any = |n: usize| {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            (seed >> 16) as usize % n
        };
        for round in 0..300 {
            let mut words = |n: usize| {
                let mut all = CodedWords::default();
                for i in 0..any(n) {
                    let code: Vec<u16> = (0..1 + any(5)).map(|_| b'a' as u16 + any(2) as u16).collect();
                    let word = all.put(&code, &[0x4e00 + i as u16, any(3) as u16]);
                    all.words.push(word);
                }
                let units = all.units.clone();
                all.words.sort_by(|a, b| code(&units, a).cmp(code(&units, b)));
                Rc::new(all)
            };
            let coded = [words(20), words(20), words(8)];
            for prefix in ["a", "b", "ab", "bbab"].map(utf16) {
                let mut wanted: Vec<Coded> = coded.iter().flat_map(|c| c.words(&prefix)).collect();
                wanted.sort_by_key(|w| w.0.len());
                let (mut found, longer) = by_length(coded.clone(), &prefix);
                found.sort_by_key(|w| w.0.len());
                assert_eq!(merged(found.into_iter(), longer).collect::<Vec<_>>(), wanted, "round {round}");
            }
        }
    }
}
