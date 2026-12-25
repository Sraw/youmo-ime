// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::DayCounts;
use crate::text::{Text, u16s};
use std::hash::{Hash, Hasher};

/// A word as learned (`Word`): simplified text and its reading (spelt syllables space-separated; empty for none).
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Word {
    pub text: Text,
    pub reading: Text,
}

impl Word {
    pub fn new(text: Text, reading: Text) -> Self {
        Word { text, reading }
    }
}

/// Words as chosen (`Words`), equal by text and reading together.
#[derive(Clone, Debug)]
pub struct Words {
    pub list: Vec<Word>,
    pub text: Text,
    pub reading: Text,
}

impl Words {
    pub fn new(list: Vec<Word>) -> Self {
        let text = list.iter().flat_map(|w| w.text.iter().copied()).collect();
        let mut reading = Text::new();
        for w in list.iter().filter(|w| !w.reading.is_empty()) {
            if !reading.is_empty() {
                reading.push(b' ' as u16);
            }
            reading.extend_from_slice(&w.reading);
        }
        Words { list, text, reading }
    }

    pub fn of(text: Text, reading: Text) -> Self {
        Words::new(vec![Word::new(text, reading)])
    }
}

impl PartialEq for Words {
    fn eq(&self, other: &Self) -> bool {
        self.text == other.text && self.reading == other.reading
    }
}

impl Eq for Words {}

impl Hash for Words {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.text.hash(state);
        self.reading.hash(state);
    }
}

/// What was typed (`Code`): the keyboard's [kind] ([kinds]) and the keys pressed.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Code {
    pub kind: Text,
    pub keys: Text,
}

impl Code {
    pub fn new(kind: Text, keys: Text) -> Self {
        Code { kind, keys }
    }
}

/// The kinds of [Code] (`Kinds`), stored in the log: never renamed.
pub mod kinds {
    use crate::text::Text;

    pub const FULL: &str = "qp";
    pub const HANDWRITING: &str = "hw";
    pub const PREDICTION: &str = "pred";
    pub const ZHUYIN_NINE: &str = "zy:nine";
    pub const ZHUYIN_DACHEN: &str = "zy:dachen";
    const TABLE: &str = "tb:";
    const SHUANGPIN: &str = "sp:";
    const KEYS: &str = "qk:";
    const SHUANGPIN_KEYS: &str = "spk:";
    const NINE_KEYS: &str = "t9:";
    const NINE_MULTI_TAP: &str = "t9m:";

    fn starts(kind: &[u16], prefix: &str) -> bool {
        kind.len() >= prefix.len() && kind.iter().zip(prefix.bytes()).all(|(&a, b)| a == b as u16)
    }

    fn prefixed(prefix: &str, rest: &[u16]) -> Text {
        prefix.encode_utf16().chain(rest.iter().copied()).collect()
    }

    pub fn is(kind: &[u16], name: &str) -> bool {
        kind.len() == name.len() && starts(kind, name)
    }

    pub fn is_zhuyin(kind: &[u16]) -> bool {
        starts(kind, "zy:")
    }

    pub fn shuangpin(scheme: &[u16]) -> Text {
        prefixed(SHUANGPIN, scheme)
    }

    pub fn nine_keys(layout: &[u16]) -> Text {
        prefixed(NINE_KEYS, layout)
    }

    pub fn nine_keys_multi_tap(layout: &[u16]) -> Text {
        prefixed(NINE_MULTI_TAP, layout)
    }

    pub fn keys(tag: &[u16]) -> Text {
        prefixed(KEYS, tag)
    }

    pub fn shuangpin_keys(scheme: &[u16], tag: &[u16]) -> Text {
        let mut k = prefixed(SHUANGPIN_KEYS, scheme);
        k.push(b':' as u16);
        k.extend_from_slice(tag);
        k
    }

    pub fn is_shuangpin(kind: &[u16]) -> bool {
        starts(kind, SHUANGPIN) || starts(kind, SHUANGPIN_KEYS)
    }

    pub fn is_nine_keys(kind: &[u16]) -> bool {
        starts(kind, NINE_KEYS)
    }

    /// A grouped keyboard's keys (`qk:`).
    pub fn is_grouped(kind: &[u16]) -> bool {
        starts(kind, KEYS)
    }

    pub fn shuangpin_scheme(kind: &[u16]) -> Option<Text> {
        if starts(kind, SHUANGPIN_KEYS) {
            let rest = &kind[SHUANGPIN_KEYS.len()..];
            Some(rest.iter().take_while(|&&c| c != b':' as u16).copied().collect())
        } else if starts(kind, SHUANGPIN) {
            Some(kind[SHUANGPIN.len()..].to_vec())
        } else {
            None
        }
    }

    pub fn take_layout(kind: &[u16], tag: &[u16]) -> Text {
        if starts(kind, SHUANGPIN_KEYS) { kind[SHUANGPIN_KEYS.len()..].to_vec() } else { tag.to_vec() }
    }

    /// For a [keys], [shuangpin_keys] or [table_keys] kind; None for others.
    pub fn keys_tag(kind: &[u16]) -> Option<Text> {
        if starts(kind, KEYS) {
            return Some(kind[KEYS.len()..].to_vec());
        }
        if !starts(kind, SHUANGPIN_KEYS) && !starts(kind, TABLE) {
            return None;
        }
        // substringAfter(':').substringAfter(':', "")
        let colon = b':' as u16;
        let first = kind.iter().position(|&c| c == colon)?;
        let after = &kind[first + 1..];
        let tag = after.iter().position(|&c| c == colon).map(|i| after[i + 1..].to_vec()).unwrap_or_default();
        (!tag.is_empty()).then_some(tag)
    }

    pub fn table(im: &[u16]) -> Text {
        prefixed(TABLE, im)
    }

    /// [kind], a [table]'s, typed on keys of several letters, [tag] theirs: a table's to a version that knows of none.
    pub fn table_keys(kind: &[u16], tag: &[u16]) -> Text {
        [kind, &[b':' as u16], tag].concat()
    }

    /// What [table] makes [kind] of: the input method, and the keys' tag where they have several letters.
    pub fn table_of(kind: &[u16]) -> Text {
        if starts(kind, TABLE) { kind[TABLE.len()..].to_vec() } else { kind.to_vec() }
    }

    /// The input method alone.
    pub fn table_im(kind: &[u16]) -> Text {
        table_of(kind).into_iter().take_while(|&c| c != b':' as u16).collect()
    }

    /// The keyboard [kind] is typed on: nine-key 连按 is the nine keys.
    pub fn keyboard(kind: &[u16]) -> Text {
        if starts(kind, NINE_MULTI_TAP) { prefixed(NINE_KEYS, &kind[NINE_MULTI_TAP.len()..]) } else { kind.to_vec() }
    }

    /// A table's, handwriting's or 联想's: words without a reading, counted by text.
    pub fn by_text(kind: &[u16]) -> bool {
        is(kind, HANDWRITING) || is(kind, PREDICTION) || starts(kind, TABLE)
    }
}

/// One learning row (`Row`).
#[derive(Clone, Debug)]
pub struct Row {
    pub flags: i32,
    pub code: Code,
    pub prev: Text,
    pub words: Words,
    pub how: u16,
    pub origin: i32,
    pub shown: Text,
}

impl Row {
    pub const PICK: i32 = 1;
    pub const WHOLE: i32 = 2;
    pub const WORD: i32 = 4;
    pub const LEVELS: i32 = Self::PICK | Self::WHOLE | Self::WORD;
    pub const CORRECTED: i32 = 8;
    pub const RETYPED: i32 = 16;
    pub const OWN_FIRST: i32 = 32;
    /// A whole row of a word picked in pieces by its parts' strokes (分词), the user's at once (to [MAX_SPLIT] Han); written
    /// for those longer than pinyin learns.
    pub const SPLIT: i32 = 64;
    pub const HOW_FIRST: u16 = b'A' as u16;
    pub const HOW_PICKED: u16 = b'B' as u16;
    pub const DICTIONARY: i32 = 0;
    pub const ADDED: i32 = 1;
    pub const IMPORTED: i32 = 2;
    pub const NONE: i32 = 3;

    pub fn corrected(&self) -> bool {
        self.flags & Self::CORRECTED != 0
    }

    pub fn whole(&self) -> bool {
        self.flags & Self::WHOLE != 0
    }

    pub fn own_first(&self) -> bool {
        self.flags & Self::OWN_FIRST != 0
    }
}

impl PartialEq for Row {
    fn eq(&self, o: &Self) -> bool {
        self.flags == o.flags
            && self.code == o.code
            && self.prev == o.prev
            && self.words.list == o.words.list
            && self.how == o.how
            && self.origin == o.origin
            && self.shown == o.shown
    }
}

/// A nine-key bar syllable the commit kept (`Take`).
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Take {
    pub layout: Text,
    pub digits: Text,
    pub syllable: Text,
}

/// A first, the words corrected to since it was last used (`First`).
#[derive(Clone, Debug, PartialEq)]
pub struct First {
    pub first: Option<Words>,
    pub set: Vec<Words>,
    pub last_day: i32,
    pub last_by: i64,
}

/// Text committed once, not yet the user's word (`Pending`).
#[derive(Clone, Debug, PartialEq)]
pub struct Pending {
    pub reading: Text,
    pub first_day: i32,
    pub last_by: i64,
}

/// The user's word (`Mine`).
#[derive(Clone, Debug, PartialEq)]
pub struct Mine {
    pub reading: Text,
    pub how: i32,
    pub since: i32,
    pub since_seq: i64,
    pub last_used_day: i32,
    pub last_used_local_day: i32,
    pub last_by: i64,
}

impl Mine {
    pub const FORMED: i32 = 0;
    pub const FORMED_FROM_IMPORT: i32 = 1;
    pub const CONVERTED: i32 = 2;
    pub const TAKEN_IN: i32 = 3;
}

/// A row before a commit changed it (`Before`).
#[derive(Clone, Debug, PartialEq)]
pub enum Before {
    OfFirst { code: Code, prev: Text, value: Option<First> },
    OfPending { text: Text, value: Option<Pending> },
    OfMine { text: Text, value: Option<Mine> },
}

/// `learn.log`'s records (`LearnRecord`): events, then after compaction a snapshot's rows.
#[derive(Clone, Debug, PartialEq)]
pub enum LearnRecord {
    Commit(Commit),
    Undo { undone_seq: i64, minute: i32, day: i32, local_day: i32, undone: Box<LearnRecord>, befores: Vec<Before> },
    Pin { minute: i32, day: i32, code: Code, text: Text, reading: Text, on: bool },
    // 往后排: [text] read [reading] put past the first page under [code] ([on]), or back; a pick of it there undoes it
    // too.
    Demote { minute: i32, day: i32, code: Code, text: Text, reading: Text, on: bool },
    // [older]: the tables' remembered copies too. [buries]: the user's word, never learned back with no pick of it.
    Forget { minute: i32, day: i32, text: Text, older: bool, buries: bool },
    // 0.7.3's Forget, which does not say whether it buries: [LearnState::apply] tells by whose word it was.
    ForgetUnsaid { minute: i32, day: i32, text: Text, older: bool },
    PhraseForget { minute: i32, text: Text },
    NoPredict { minute: i32, prev: Text, text: Text, on: bool },
    TableOrderReset { minute: i32, im: Text },
    TableForget { minute: i32, im: Text, code: Text, text: Text },
    TableBlock { minute: i32, im: Text, code: Text, text: Text, on: bool },
    EnCommit(EnCommit),
    EnForget { minute: i32, word: Text },
    EnAdd { minute: i32, word: Text, on: bool },
    EnCorrect { minute: i32, word: Text },
    Restored { minute: i32 },
    ImportBatch { id: i32, file: Text, local_day: i32, count: i32 },
    Imported { batch: i32, order: i32, text: Text, reading: Text },
    ImportUndo { batch: i32 },
    Absorbed { minute: i32, added: Vec<LearnRecord>, removed: Vec<LearnRecord>, remembered: bool },
    // 0.7.3's table firsts, learned with no word before, made firsts anywhere under [kept]'s kinds from that code
    // length on and dropped elsewhere in [tables]; once per record, as 调频 was set then.
    FirstsMoved { minute: i32, tables: Vec<Text>, kept: Vec<(Text, i32)> },
    // Words of characters 笔画 typed one at a time, the last of them commit [seq]: recalled by 分词 in 笔画 alone, no
    // word of the user's.
    RunTyped { seq: i64, minute: i32, day: i32, words: Vec<Text> },
    Head(Head),
    StatRow { code: Code, words: Words, uses: DayCounts, corrections: DayCounts, older: i32, first_seq: i64 },
    FirstRow { code: Code, prev: Text, value: First },
    PendingRow { text: Text, value: Pending },
    MineRow { text: Text, value: Mine },
    PairRow { prev: Text, next: Text, next_reading: Text, count: i32, last_day: i32 },
    PinRow { code: Code, text: Text, reading: Text },
    // A [Demote]'d word; names its kind in full, not by a snapshot's id.
    DemoteRow { code: Code, text: Text, reading: Text },
    BarRow { take: Take, count: i32, last_day: i32 },
    EnWordRow { word: Text, flags: i32, uses: DayCounts },
    EnPairRow { prev: Text, word: Text, count: i32, last_day: i32 },
    TableWordRow { im: Text, code: Text, text: Text, since: i32 },
    NoPredictRow { prev: Text, text: Text },
    PhraseRow { text: Text, count: i32, last_day: i32 },
    TableBlockRow { im: Text, code: Text, text: Text },
    Cut,
    BatchRow { id: i32, file: Text, local_day: i32, count: i32 },
    ImportedRow { batch: i32, order: i32, text: Text, reading: Text },
    // [last], as a [RunRow]'s: the commit it was last put in whole by, 0 not known, for the order of one day's.
    WordUseRow { text: Text, reading: Text, uses: DayCounts, last: i64 },
    DateRow { day: i32, local_day: i32 },
    // A [RunTyped]'s word.
    RunRow { text: Text, uses: DayCounts, last: i64 },
    // [FirstsMoved] was done.
    FirstsMovedRow,
    // A word the user deleted: never learned again with no pick of it.
    BuriedRow { text: Text },
    Unknown { kind: i8, fields: Vec<u8> },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Commit {
    pub seq: i64,
    pub minute: i32,
    pub day: i32,
    pub local_day: i32,
    pub flags: i32,
    pub rows: Vec<Row>,
    pub takes: Vec<Take>,
    pub continued: Text,
}

#[derive(Clone, Debug, PartialEq)]
pub struct EnCommit {
    pub seq: i64,
    pub minute: i32,
    pub day: i32,
    pub local_day: i32,
    pub flags: i32,
    pub prev: Text,
    pub word: Text,
    pub typed: Text,
    pub how: i32,
}

impl EnCommit {
    pub const TYPED: i32 = 0;
    pub const AUTOCORRECTED: i32 = 1;
    pub const PICKED: i32 = 2;
    pub const REVERTED: i32 = 3;
}

#[derive(Clone, Debug, PartialEq)]
pub struct Head {
    pub cut: i32,
    pub last_minute: i32,
    pub day: i32,
    pub local_day: i32,
    pub next_seq: i64,
    pub converted_day: i32,
    pub restored_minute: i32,
    pub converted_tables: Text,
}

/// `EnWordRow`'s flags.
pub mod en_word {
    pub const NEVER_CORRECT: i32 = 1;
    pub const ADDED: i32 = 2;
    pub const OWN: i32 = 4;
}

impl LearnRecord {
    /// The epoch minute written, for the cuts; None if none.
    pub fn minute(&self) -> Option<i32> {
        use LearnRecord::*;
        match self {
            Commit(c) => Some(c.minute),
            EnCommit(c) => Some(c.minute),
            Undo { minute, .. }
            | Pin { minute, .. }
            | Demote { minute, .. }
            | Forget { minute, .. }
            | ForgetUnsaid { minute, .. }
            | PhraseForget { minute, .. }
            | NoPredict { minute, .. }
            | TableOrderReset { minute, .. }
            | TableForget { minute, .. }
            | TableBlock { minute, .. }
            | EnForget { minute, .. }
            | EnAdd { minute, .. }
            | EnCorrect { minute, .. }
            | Restored { minute }
            | Absorbed { minute, .. }
            | FirstsMoved { minute, .. }
            | RunTyped { minute, .. } => Some(*minute),
            _ => None,
        }
    }
}

/// For tests and dumps: `Words.of` with `&str`s.
pub fn words(text: &str, reading: &str) -> Words {
    Words::of(u16s(text), u16s(reading))
}
