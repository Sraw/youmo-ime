// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Words as text, as the dictionary reads them (`WordText`): `ni'hao` readings, libime text dictionary lines
//! (`text pin'yin cost`), and likeliest readings of bare texts.

use crate::data::{PinyinDictionary, Vocabulary};
use crate::pinyin::syllables;
use crate::text::{Text, code_point_count, code_points, u16s};
use crate::user::Entry;
use crate::user::bits::BitSet;
use crate::user::source_text::{escape_value, java_float, java_float_string, split_values};
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// The dictionary's likeliest reading of each of [texts] (highest weight, first of equals), in one trie walk as deep
/// as the longest text, by the syllables each character has alone, plus one stray syllable a path (儿 is r in 这儿);
/// a stray at the first depth only with [stray_first], as it costs some hundred times the walk.
pub fn readings(
    dictionary: &PinyinDictionary,
    vocabulary: &Vocabulary,
    texts: &BTreeSet<Text>,
    stray_first: bool,
) -> BTreeMap<Text, Vec<i32>> {
    let mut best: BTreeMap<Text, Vec<i32>> = BTreeMap::new();
    let mut weights: HashMap<Text, f32> = HashMap::new();
    each_reading(dictionary, vocabulary, texts, stray_first, &mut |text, weight, path| {
        if weight > *weights.get(&text).unwrap_or(&f32::NEG_INFINITY) {
            weights.insert(text.clone(), weight);
            best.insert(text, path.to_vec());
        }
    });
    best
}

/// The readings the dictionary has of [text], but any with two syllables its characters do not have alone.
pub fn readings_of(dictionary: &PinyinDictionary, vocabulary: &Vocabulary, text: &[u16]) -> Vec<Vec<i32>> {
    let mut out = Vec::new();
    let texts = BTreeSet::from([text.to_vec()]);
    each_reading(dictionary, vocabulary, &texts, true, &mut |_, _, path| out.push(path.to_vec()));
    out
}

// [found]: a text of [texts], its weight and its reading
fn each_reading(
    dictionary: &PinyinDictionary,
    vocabulary: &Vocabulary,
    texts: &BTreeSet<Text>,
    stray_first: bool,
    found: &mut dyn FnMut(Text, f32, &[i32]),
) {
    let Some(deepest) = texts.iter().map(|t| code_point_count(t)).max() else { return };
    // a reading is a syllable a character, so a word at depth d has d characters
    let mut depths = vec![false; deepest + 1];
    let mut firsts = BitSet::new();
    for text in texts {
        depths[code_point_count(text)] = true;
        if let Some(&c) = text.first() {
            firsts.set(c as i32);
        }
    }
    let walk = Walk {
        dictionary,
        vocabulary,
        texts,
        depths,
        firsts,
        walked: syllables_at(dictionary, vocabulary, texts, deepest),
        deepest,
        stray_first,
    };
    let mut path = vec![0; deepest];
    walk.visit(PinyinDictionary::ROOT, 0, false, &mut path, found);
}

struct Walk<'w, 'a> {
    dictionary: &'w PinyinDictionary<'a>,
    vocabulary: &'w Vocabulary<'a>,
    texts: &'w BTreeSet<Text>,
    depths: Vec<bool>,
    firsts: BitSet,
    walked: Vec<BitSet>,
    deepest: usize,
    stray_first: bool,
}

impl Walk<'_, '_> {
    fn visit(
        &self,
        node: i32,
        depth: usize,
        strayed: bool,
        path: &mut [i32],
        found: &mut dyn FnMut(Text, f32, &[i32]),
    ) {
        let (d, v) = (self.dictionary, self.vocabulary);
        if self.depths[depth] {
            for i in 0..d.word_count(node) {
                let id = d.word(node, i) as usize;
                if v.length(id) == 0 || !self.firsts.get(v.char_at(id, 0) as i32) {
                    continue;
                }
                let text = v.utf16(id);
                if self.texts.contains(&text) {
                    found(text, d.weight(node, i), &path[..depth]);
                }
            }
        }
        if depth == self.deepest {
            return;
        }
        let may_stray = !strayed && (depth > 0 || self.stray_first);
        let first = d.first_child(node);
        for child in first..first + d.child_count(node) {
            let syllable = d.syllable(child);
            let stray = !self.walked[depth].get(syllable);
            if stray && !may_stray {
                continue;
            }
            path[depth] = syllable;
            self.visit(child, depth + 1, strayed || stray, path, found);
        }
    }
}

fn syllables_at(
    dictionary: &PinyinDictionary,
    vocabulary: &Vocabulary,
    texts: &BTreeSet<Text>,
    deepest: usize,
) -> Vec<BitSet> {
    let chars: Vec<u32> = texts.iter().flat_map(|t| code_points(t)).collect::<BTreeSet<_>>().into_iter().collect();
    let mut alone = vec![BitSet::new(); chars.len()];
    let first = dictionary.first_child(PinyinDictionary::ROOT);
    for node in first..first + dictionary.child_count(PinyinDictionary::ROOT) {
        for i in 0..dictionary.word_count(node) {
            if let Some(cp) = code_point_of(vocabulary, dictionary.word(node, i) as usize) {
                if let Ok(at) = chars.binary_search(&cp) {
                    alone[at].set(dictionary.syllable(node));
                }
            }
        }
    }
    let count = syllables().count();
    let mut walked = vec![BitSet::new(); deepest];
    for text in texts {
        for (depth, c) in code_points(text).enumerate() {
            let at = chars.binary_search(&c).expect("a character of the texts");
            // none alone: in longer words it may be read as any
            if alone[at].is_empty() {
                walked[depth].set_range(0, count as i32);
            } else {
                walked[depth].or(&alone[at]);
            }
        }
    }
    walked
}

fn code_point_of(vocabulary: &Vocabulary, id: usize) -> Option<u32> {
    match vocabulary.length(id) {
        1 => Some(vocabulary.char_at(id, 0) as u32),
        2 => {
            let (high, low) = (vocabulary.char_at(id, 0), vocabulary.char_at(id, 1));
            let pair = (0xD800..0xDC00).contains(&high) && (0xDC00..0xE000).contains(&low);
            pair.then(|| 0x10000 + ((high as u32 - 0xD800) << 10) + (low as u32 - 0xDC00))
        }
        _ => None,
    }
}

/// The word of a libime text dictionary line as libime reads it (cost optional, any whitespace, quoted values
/// unescaped); None for a blank or unreadable line.
pub fn dictionary_entry(line: &str) -> Option<Entry> {
    entry_of_values(&split_values(line))
}

fn entry_of_values(values: &[String]) -> Option<Entry> {
    if !(2..=3).contains(&values.len()) || values.len() == 3 && java_float(&values[2]).is_none() {
        return None;
    }
    entry(&values[0], &values[1])
}

/// A libime text dictionary's line as `text pin'yin cost`; None for an unreadable one.
pub fn dictionary_text(line: &str) -> Option<String> {
    let values = split_values(line);
    entry_of_values(&values)?;
    let cost = values.get(2).and_then(|c| java_float(c)).unwrap_or(0.0);
    Some(format!("{} {} {}", escape_value(&values[0]), values[1], java_float_string(cost)))
}

/// [text] read [code] (`ni'hao`, libime's spellings); None unless each character has a syllable of this build.
pub fn entry(text: &str, code: &str) -> Option<Entry> {
    if text.is_empty() {
        return None;
    }
    let all = syllables();
    let ids: Vec<i32> = code.split('\'').map(|s| all.id(&spelling(s))).collect();
    if ids.iter().any(|&s| s < 0) || ids.len() != text.chars().count() {
        return None;
    }
    Some(Entry::new(u16s(text), ids))
}

/// `WordText.spelling`: libime writes lü and nüe with the ü, and reads lue as lüe.
pub(crate) fn spelling(s: &str) -> String {
    match s {
        "lue" => "lve".into(),
        "nue" => "nve".into(),
        s => s.replace('ü', "v"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::PinyinData;

    fn read(texts: &[&str], stray_first: bool) -> Vec<(String, String)> {
        let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../parity/user/polyphones.data");
        let bytes = std::fs::read(file).expect("parity/user/polyphones.data");
        let data = PinyinData::open(&bytes, true).expect("the words open");
        let asked = texts.iter().map(|t| u16s(t)).collect();
        let all = readings(&data.dictionary, &data.vocabulary, &asked, stray_first);
        let spelled = |s: &[i32]| s.iter().map(|&s| syllables().spelling(s)).collect::<Vec<_>>().join(" ");
        all.iter().map(|(t, s)| (String::from_utf16_lossy(t), spelled(s))).collect()
    }

    fn reading(text: &str, stray_first: bool) -> Option<String> {
        read(&[text], stray_first).pop().map(|(_, r)| r)
    }

    #[test]
    fn a_word_kept_without_its_reading_is_read_as_the_dictionary_reads_it_most() {
        let expected =
            [("好", "hao"), ("行", "xing"), ("银行", "yin hang")].map(|(t, r)| (t.to_string(), r.to_string()));
        assert_eq!(read(&["行", "银行", "好", "ABC", "银好"], false), expected);
        assert!(read(&[], false).is_empty());
    }

    #[test]
    fn a_character_is_read_inside_a_word_as_it_is_never_alone_once_a_word() {
        let rows = [
            ("银河", Some("yin he")),
            ("江河", Some("jiang he")),
            ("这儿", Some("zhe r")),
            ("𠀀", Some("qiu")),
            // neither syllable is its character's alone
            ("𠀀儿", None),
            // the first character only where an import asks
            ("了解", None),
        ];
        for (text, expected) in rows {
            assert_eq!(reading(text, false).as_deref(), expected, "{text}");
        }
        assert_eq!(reading("了解", true).as_deref(), Some("liao jie"));
        assert_eq!(reading("𠀀儿", true), None);
    }
}
