// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! 0.7.3's table words made the user's words: one word for a text however many tables saved it, so every table and
//! pinyin show the one copy.

use super::record::Before;
use super::state::{LearnState, TableWordKey};
use super::{LearnRecord, Mine};
use crate::text::Text;
use std::collections::{BTreeMap, BTreeSet};

impl LearnState {
    /// 0.7.3's forget, applied now, as one that says whether it buries, None for any other record: it buries what is
    /// the user's own, not a dictionary's word, nor one a table keeps, which it left there on purpose.
    pub(super) fn said(&self, record: &LearnRecord) -> Option<LearnRecord> {
        let LearnRecord::ForgetUnsaid { minute, day, text, older } = record else { return None };
        let theirs = self.mine.contains_key(text) || !self.imports.places_of(text).is_empty();
        let in_a_table = self.table_words.keys().any(|k| &k.2 == text);
        let (minute, day, text, older) = (*minute, *day, text.clone(), *older);
        Some(LearnRecord::Forget { minute, day, text, older, buries: if in_a_table { older } else { theirs } })
    }

    /// [apply](Self::apply) of a record as a log has it, 0.7.3's too: a word a table is told to remember is wanted
    /// again.
    pub fn replay(&mut self, record: &LearnRecord) -> Vec<Before> {
        let befores = self.apply(record);
        if let LearnRecord::Absorbed { added, remembered: true, .. } = record {
            for r in added {
                if let LearnRecord::TableWordRow { text, .. } = r {
                    self.buried.remove(text);
                }
            }
        }
        befores
    }
}

/// Words a record takes at most.
pub const WORDS: usize = 100;

/// The records that make [s]'s table words the user's: a text's rows in every table go in the record its word is added
/// in (one the user's already is only removed), its oldest day its `since`; not `remembered`, so 清掉最近 leaves them.
/// A text stays a table word where [reading_of] has no reading for it, or no row of it is one [codes] (a table that
/// codes it so by its rules: one with no rules would lose it); a row [codes] does not stays.
pub fn table_words_converted(
    s: &LearnState,
    minute: i32,
    codes: &dyn Fn(&TableWordKey) -> bool,
    reading_of: &dyn Fn(&[u16]) -> Option<Text>,
) -> Vec<LearnRecord> {
    let coded: BTreeSet<&Text> = s.table_words.keys().filter(|k| codes(k)).map(|k| &k.2).collect();
    let mut by_text: BTreeMap<&Text, (Vec<LearnRecord>, i32)> = BTreeMap::new();
    for ((im, code, text), &since) in s.table_words.iter() {
        let (rows, oldest) = by_text.entry(text).or_insert((Vec::new(), since));
        rows.push(LearnRecord::TableWordRow { im: im.clone(), code: code.clone(), text: text.clone(), since });
        *oldest = (*oldest).min(since);
    }
    let mut records = Vec::new();
    let (mut added, mut removed, mut words) = (Vec::new(), Vec::new(), 0);
    for (text, (rows, since)) in by_text {
        let mine = s.mine.contains_key(text);
        // a word the user deleted goes from the tables and does not come back as theirs
        let buried = !mine && s.buried.contains(text);
        if !coded.contains(text) && !buried {
            continue;
        }
        let reading = if mine || buried { None } else { reading_of(text) };
        if !mine && !buried && reading.is_none() {
            continue;
        }
        if let Some(reading) = reading {
            let value = Mine {
                reading,
                how: Mine::CONVERTED,
                since,
                since_seq: 0,
                last_used_day: since,
                // [since] counts days since the record began; the list shows calendar days
                last_used_local_day: s.dates.get(&since).copied().unwrap_or(i32::MIN),
                last_by: 0,
            };
            added.push(LearnRecord::MineRow { text: text.clone(), value });
        }
        // a row under a code its table's rules do not give stays, typed as it was
        removed.extend(rows.into_iter().filter(|r| match r {
            LearnRecord::TableWordRow { im, code, text, .. } => {
                buried || codes(&(im.clone(), code.clone(), text.clone()))
            }
            _ => true,
        }));
        words += 1;
        if words == WORDS {
            records.push(absorbed(minute, &mut added, &mut removed));
            words = 0;
        }
    }
    if words > 0 {
        records.push(absorbed(minute, &mut added, &mut removed));
    }
    records
}

fn absorbed(minute: i32, added: &mut Vec<LearnRecord>, removed: &mut Vec<LearnRecord>) -> LearnRecord {
    LearnRecord::Absorbed { minute, added: std::mem::take(added), removed: std::mem::take(removed), remembered: false }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::u16s;

    fn saved(s: &mut LearnState, im: &str, code: &str, text: &str, since: i32) {
        let row = LearnRecord::TableWordRow { im: u16s(im), code: u16s(code), text: u16s(text), since };
        s.apply(&LearnRecord::Absorbed { minute: 1, added: vec![row], removed: Vec::new(), remembered: true });
    }

    fn reading(t: &[u16]) -> Option<Text> {
        (t != u16s("𠀀𠀁").as_slice()).then(|| u16s("du'qu"))
    }

    // (why, 0.7.3's forget: the tables' copies too, whose the word is, whether it is never learned back)
    #[test]
    fn a_forget_that_does_not_say_buries_only_the_users_own() {
        let text = || u16s("读取");
        let mine = |s: &mut LearnState| {
            let (reading, how) = (u16s("du'qu"), Mine::FORMED);
            let value =
                Mine { reading, how, since: 1, since_seq: 0, last_used_day: 1, last_used_local_day: 1, last_by: 0 };
            s.apply(&LearnRecord::MineRow { text: text(), value });
        };
        let imported = |s: &mut LearnState| {
            s.apply(&LearnRecord::ImportBatch { id: 1, file: u16s("a"), local_day: 1, count: 1 });
            s.apply(&LearnRecord::Imported { batch: 1, order: 0, text: text(), reading: u16s("du qu") });
        };
        let of_a_table = |s: &mut LearnState| saved(s, "wubi86", "abcd", "读取", 30);
        let both = |s: &mut LearnState| {
            mine(s);
            of_a_table(s)
        };
        type Rows<'a> = [(&'a str, bool, &'a dyn Fn(&mut LearnState), bool); 6];
        let rows: Rows<'_> = [
            ("a dictionary's", false, &|_| {}, false),
            ("the user's", false, &mine, true),
            ("imported", false, &imported, true),
            ("a table's, left there", false, &of_a_table, false),
            ("a table's and the user's", false, &both, false),
            ("a table's, gone from there", true, &of_a_table, true),
        ];
        for (why, older, whose, buried) in rows {
            let mut s = LearnState::new();
            whose(&mut s);
            s.apply(&LearnRecord::ForgetUnsaid { minute: 1, day: 1, text: text(), older });
            assert_eq!(s.buried.contains(&text()), buried, "{why}");
            assert!(!s.mine.contains_key(&text()) && s.kept.is_empty(), "{why}");
        }
    }

    #[test]
    fn a_word_of_several_tables_becomes_one_of_the_users_and_one_with_no_reading_stays() {
        let mut s = LearnState::new();
        saved(&mut s, "wubi86", "abcd", "读取", 30);
        saved(&mut s, "zhengma", "xy", "读取", 20);
        saved(&mut s, "wubi86", "ef", "𠀀𠀁", 25);
        saved(&mut s, "cangjie5", "ab", "仓颉", 25);
        for r in table_words_converted(&s, 9, &|k| k.0 != u16s("cangjie5"), &reading) {
            s.apply(&r);
        }
        let m = &s.mine[&u16s("读取")];
        assert_eq!((m.how, m.since, m.reading.clone()), (Mine::CONVERTED, 20, u16s("du'qu")));
        let left: Vec<Text> = s.table_words.keys().map(|k| k.2.clone()).collect();
        assert_eq!(left, vec![u16s("𠀀𠀁"), u16s("仓颉")]);
        // a table with no rules keeps its word; a second time changes nothing
        assert!(!table_words_converted(&s, 9, &|_| true, &reading).is_empty());
        assert!(table_words_converted(&s, 9, &|k| k.0 != u16s("cangjie5"), &reading).is_empty());
    }

    #[test]
    fn a_row_under_a_code_the_rules_do_not_give_stays_where_it_was() {
        let mut s = LearnState::new();
        saved(&mut s, "wubi86", "abcd", "读取", 30);
        saved(&mut s, "wubi86", "zzzz", "读取", 30);
        for r in table_words_converted(&s, 9, &|k| k.1 == u16s("abcd"), &reading) {
            s.apply(&r);
        }
        assert!(s.mine.contains_key(&u16s("读取")));
        let left: Vec<Text> = s.table_words.keys().map(|k| k.1.clone()).collect();
        assert_eq!(left, vec![u16s("zzzz")]);
        assert!(table_words_converted(&s, 9, &|k| k.1 == u16s("abcd"), &reading).is_empty());
    }

    #[test]
    fn a_word_converted_was_last_used_on_the_calendar_day_it_was_saved_or_never_known() {
        for (date, last) in [(None, i32::MIN), (Some(20_500), 20_500)] {
            let mut s = LearnState::new();
            saved(&mut s, "wubi86", "abcd", "读取", 30);
            if let Some(d) = date {
                s.dates.insert(30, d);
            }
            let records = table_words_converted(&s, 9, &|_| true, &reading);
            let LearnRecord::Absorbed { added, .. } = &records[0] else { panic!("{records:?}") };
            let [LearnRecord::MineRow { value, .. }] = added.as_slice() else { panic!("{added:?}") };
            assert_eq!((value.last_used_day, value.last_used_local_day), (30, last));
        }
    }

    #[test]
    fn a_text_the_user_has_loses_its_table_rows_only_and_a_record_holds_a_hundred_words() {
        let mut s = LearnState::new();
        saved(&mut s, "wubi86", "abcd", "读取", 30);
        let mine = Mine {
            reading: u16s("du'qu"),
            how: Mine::FORMED,
            since: 40,
            since_seq: 7,
            last_used_day: 40,
            last_used_local_day: 40,
            last_by: 7,
        };
        s.apply(&LearnRecord::Absorbed {
            minute: 1,
            added: vec![LearnRecord::MineRow { text: u16s("读取"), value: mine.clone() }],
            removed: Vec::new(),
            remembered: true,
        });
        for i in 0..150 {
            saved(&mut s, "wubi86", "zz", &format!("读{}", char::from_u32(0x4e00 + i).unwrap()), 3);
        }
        let records = table_words_converted(&s, 9, &|_| true, &reading);
        assert_eq!(records.len(), 2);
        for r in &records {
            s.apply(r);
        }
        assert_eq!(s.mine[&u16s("读取")], mine);
        assert!(s.table_words.is_empty());
        assert_eq!(s.mine.len(), 151);
    }

    #[test]
    fn a_word_the_user_deleted_loses_its_rows_in_every_table_and_is_not_made_theirs() {
        let mut s = LearnState::new();
        saved(&mut s, "wubi86", "abcd", "读取", 30);
        saved(&mut s, "cangjie5", "ab", "读取", 30);
        s.buried.insert(u16s("读取"));
        for r in table_words_converted(&s, 9, &|k| k.0 != u16s("cangjie5"), &reading) {
            s.apply(&r);
        }
        assert!(s.mine.is_empty() && s.table_words.is_empty());
        saved(&mut s, "cangjie5", "ab", "读取", 30);
        assert!(!table_words_converted(&s, 9, &|_| false, &reading).is_empty(), "a table with no rules too");
    }
}
