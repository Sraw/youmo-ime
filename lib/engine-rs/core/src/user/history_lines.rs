// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! A history of words typed before a measurement, as record rows (`HistoryLines`): lines of `text` or
//! `text<TAB>reading`, each committed once today.

use super::UserModel;
use super::habit_counts;
use super::source_text::is_blank;
use crate::data::{NO_WORD, PinyinData, PinyinDictionary};
use crate::learn::record::kinds;
use crate::learn::{Code, Row, Word, Words};
use crate::pinyin::syllables;
use crate::text::u16s;
use std::collections::HashMap;

/// Each dictionary word with its reading (spellings space-separated) and weight, depth first.
pub fn for_each_word(data: &PinyinData, visit: &mut dyn FnMut(i32, &str, f32)) {
    fn walk(d: &PinyinDictionary, node: i32, path: &mut Vec<&'static str>, visit: &mut dyn FnMut(i32, &str, f32)) {
        if !path.is_empty() {
            let reading = path.join(" ");
            for w in 0..d.word_count(node) {
                visit(d.word(node, w), &reading, d.weight(node, w));
            }
        }
        let first = d.first_child(node);
        for child in first..first + d.child_count(node) {
            path.push(syllables().spelling(d.syllable(child)));
            walk(d, child, path, visit);
            path.pop();
        }
    }
    walk(&data.dictionary, PinyinDictionary::ROOT, &mut Vec::new(), visit);
}

pub fn rows(user: &mut UserModel, data: &PinyinData, lines: &[&str]) -> Vec<Row> {
    let wanted: Vec<Vec<&str>> = lines.iter().filter(|l| !is_blank(l)).map(|l| l.split('\t').collect()).collect();
    let mut readings: HashMap<String, Vec<String>> = HashMap::new();
    for line in wanted.iter().filter(|l| l.len() == 1) {
        readings.insert(line[0].to_string(), Vec::with_capacity(1));
    }
    if !readings.is_empty() {
        for_each_word(data, &mut |word, reading, _| {
            if let Some(r) = readings.get_mut(&data.vocabulary.word(word as usize)) {
                r.push(reading.to_string());
            }
        });
    }
    let mut rows = Vec::new();
    for line in &wanted {
        let of_line = if line.len() > 1 { vec![line[1].to_string()] } else { readings[line[0]].clone() };
        for reading in of_line {
            let (text, reading) = (u16s(line[0]), u16s(&reading));
            let known = habit_counts::entry(&text, &reading).map_or(NO_WORD, |e| user.known(&e));
            if known == NO_WORD {
                continue;
            }
            let keys = reading.iter().copied().filter(|&c| c != b' ' as u16).collect();
            rows.push(Row {
                flags: Row::PICK | Row::WHOLE,
                code: Code::new(u16s(kinds::FULL), keys),
                prev: Vec::new(),
                words: Words::new(vec![Word::new(text, reading)]),
                how: b'A' as u16,
                origin: Row::DICTIONARY,
                shown: Vec::new(),
            });
        }
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::user::fixture::words;

    #[test]
    fn each_line_is_a_word_committed_whole_at_its_reading_or_at_each_the_dictionary_has() {
        let w = words();
        let rows = rows(&mut w.model(), w.data, &["行", "", "你好\tni hao", "好\tni", "无", "好"]);
        let word = |text: &str, reading: &str| Word::new(u16s(text), u16s(reading));
        let mut committed: Vec<_> = rows.iter().map(|r| r.words.clone()).collect();
        // 行 at both, in either order
        committed[..2].sort_by_key(|w| format!("{w:?}"));
        let mut want = vec![word("行", "hang"), word("行", "xing")];
        want.sort_by_key(|w| format!("{:?}", Words::new(vec![w.clone()])));
        want.extend([word("你好", "ni hao"), word("好", "hao")]);
        assert_eq!(committed, want.into_iter().map(|w| Words::new(vec![w])).collect::<Vec<_>>());
        let row = &rows[2];
        assert_eq!(row.code, Code::new(u16s(kinds::FULL), u16s("nihao")));
        assert_eq!((row.flags, row.origin), (Row::PICK | Row::WHOLE, Row::DICTIONARY));
    }
}
