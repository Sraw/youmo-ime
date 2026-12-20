// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::dictionary::TableDictionary;
use super::rules::code_point_count;
use std::collections::BTreeMap;

/// Texts of two characters or more under their table code (`CodedWords` of `table/SharedWords.kt`): the user's
/// words as a table types them, none the table has so. Codes in UTF-16 order, as Kotlin's TreeMap keeps them.
#[derive(Clone, Debug, PartialEq)]
pub struct CodedWords {
    by_code: BTreeMap<Vec<u16>, Vec<Vec<u16>>>,
}

impl CodedWords {
    pub fn new<'t>(table: &TableDictionary, texts: impl IntoIterator<Item = &'t [u16]>) -> Self {
        let mut by_code: BTreeMap<Vec<u16>, Vec<Vec<u16>>> = BTreeMap::new();
        if !table.rules.is_empty() {
            for text in texts {
                let Some(code) = code_of(table, text) else { continue };
                let list = by_code.entry(code).or_default();
                if !list.iter().any(|t| t == text) {
                    list.push(text.to_vec());
                }
            }
        }
        CodedWords { by_code }
    }

    /// [texts] coded anew where they changed, the same as [new](Self::new) over every text [at] places in order:
    /// those at none dropped, the rest put among their code's by place.
    pub fn recode(&mut self, table: &TableDictionary, texts: &[Vec<u16>], at: impl Fn(&[u16]) -> Option<i32>) {
        let coded: Vec<(Vec<u16>, &Vec<u16>)> = texts.iter().filter_map(|t| Some((code_of(table, t)?, t))).collect();
        // all out first, so each goes back among places that hold
        for (code, text) in &coded {
            if let Some(list) = self.by_code.get_mut(code) {
                list.retain(|t| t != *text);
                if list.is_empty() {
                    self.by_code.remove(code);
                }
            }
        }
        for (code, text) in coded {
            let Some(place) = at(text) else { continue };
            let list = self.by_code.entry(code).or_default();
            if list.iter().any(|t| t == text) {
                continue;
            }
            let i = list.iter().position(|t| at(t).is_none_or(|p| p > place)).unwrap_or(list.len());
            list.insert(i, text.clone());
        }
    }

    /// `words`: (code, text) under codes starting with [prefix], by code.
    pub fn words(&self, prefix: &[u16]) -> Vec<(Vec<u16>, Vec<u16>)> {
        self.range(prefix).flat_map(|(code, list)| list.iter().map(move |t| (code.clone(), t.clone()))).collect()
    }

    /// The texts under [code] itself.
    pub fn under(&self, code: &[u16]) -> &[Vec<u16>] {
        self.by_code.get(code).map_or(&[], Vec::as_slice)
    }

    pub fn leads_anywhere(&self, prefix: &[u16]) -> bool {
        self.range(prefix).next().is_some()
    }

    pub fn size(&self) -> usize {
        self.by_code.values().map(Vec::len).sum()
    }

    // codes from [prefix] to [prefix] U+FFFF, as the Kotlin subMap; none for no prefix
    fn range(&self, prefix: &[u16]) -> std::collections::btree_map::Range<'_, Vec<u16>, Vec<Vec<u16>>> {
        let mut upper = prefix.to_vec();
        if !prefix.is_empty() {
            upper.push(0xffff);
        }
        self.by_code.range(prefix.to_vec()..upper)
    }
}

// [text]'s code where the table codes it and has it not so
fn code_of(table: &TableDictionary, text: &[u16]) -> Option<Vec<u16>> {
    if table.rules.is_empty() || code_point_count(text) < 2 {
        return None;
    }
    table.encode(text).filter(|c| !table.contains(c, text))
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
        let mut coded = CodedWords::new(&table, []);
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
            let anew = CodedWords::new(&table, all.into_iter().map(|(_, t)| t.as_slice()));
            assert_eq!(coded, anew, "step {step}");
        }
        assert!(coded.size() > 0);
    }
}
