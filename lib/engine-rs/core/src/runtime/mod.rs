// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The engine behind one door (`engine/runtime`): [engines::Engines] holds every input method's session, made from
//! [settings::EngineSettings] and the user's learning, and answers the host's keys ([EngineHost]); the platform
//! hands in the data and the user's files at start and the clocks as values.

pub mod assets;
pub mod background;
pub mod card;
#[cfg(feature = "golden")]
pub mod dump;
#[cfg(feature = "golden")]
pub mod dump_more;
pub mod engines;
pub mod extensions;
pub mod factory;
pub mod keyboard;
pub mod keyboard_pair;
pub mod latin_sync;
pub mod learner;
pub mod learning_ops;
pub mod lexicon;
pub mod load_error;
#[cfg(test)]
mod phrases_typed;
pub mod queries;
pub mod removal;
pub mod settings;
pub mod shelf;
pub mod table_doors;
pub mod tables;
pub mod upkeep;
pub mod voice;
pub mod word_import;
pub mod wrapped;

pub use engines::{EngineHost, Engines};
pub use load_error::LoadError;

use crate::session::{Action, GlidePath, Session, Snapshot};
use crate::text::Text;

/// `InputMethodCatalog`'s input methods, by the names the addon lists.
pub mod im {
    pub const PINYIN: &str = "engine-pinyin";
    pub const PINYIN_KEYS: &str = "engine-pinyin#keys";
    pub const PINYIN_KEYS18: &str = "engine-pinyin#keys18";
    pub const PINYIN_KEYS_OWN: &str = "engine-pinyin#keysOwn";
    pub const ZHUYIN_NINE: &str = "engine-pinyin#zhuyin9";
    pub const ZHUYIN: &str = "engine-pinyin#zhuyin";
    pub const SHUANGPIN: &str = "engine-shuangpin";
    pub const SHUANGPIN_KEYS18: &str = "engine-shuangpin#keys18";
    pub const SHUANGPIN_NINE: &str = "engine-shuangpin#nine";
    pub const SHUANGPIN_KEYS14: &str = "engine-shuangpin#keys14";
    pub const SHUANGPIN_KEYS_OWN: &str = "engine-shuangpin#keysOwn";
    pub const T9: &str = "engine-t9";
    pub const WUBI: &str = "engine-wubi";
    pub const CANGJIE: &str = "engine-cangjie";
    pub const ZIRANMA: &str = "engine-ziranma";
    pub const ERBI: &str = "engine-erbi";
    pub const WUBI_PINYIN: &str = "engine-wubipinyin";
    pub const STROKE: &str = "engine-stroke";
    /// 五笔 98's tables, typed by [WUBI]'s and [WUBI_PINYIN]'s sessions where 98 is chosen: never listed.
    pub const WUBI98: &str = "engine-wubi98";
    pub const WUBI_PINYIN98: &str = "engine-wubipinyin98";
    pub const ENGLISH: &str = "keyboard-us";
    /// The user's list as installed, in order.
    pub const INSTALLED: [&str; 2] = [PINYIN, ENGLISH];

    /// An input method the user can have. The iPhone shows these names and lines; Android's strings, being in three languages,
    /// and HarmonyOS's table, whose unit tests run without this library, are held to them by youmo-platforms' tests.
    #[derive(Clone, Copy, Debug)]
    pub struct Listed {
        pub id: &'static str,
        /// What a hardware keyboard's window shows of it.
        pub label: &'static str,
        pub name: &'static str,
        /// A line under its name where one is added.
        pub about: &'static str,
    }

    const fn row(id: &'static str, label: &'static str, name: &'static str, about: &'static str) -> Listed {
        Listed { id, label, name, about }
    }

    /// `InputMethodCatalog.LISTED`, in its order: English last.
    pub const LISTED: [Listed; 9] = [
        row(PINYIN, "拼", "拼音", "全拼、简拼，整句出字；可换九键、14 键、18 键"),
        row(SHUANGPIN, "双", "双拼", "一个字两个键（小鹤、自然码、微软、首道、乱序17），整句出字"),
        row(WUBI, "五", "五笔", "字形码，86 版或 98 版"),
        row(CANGJIE, "倉", "仓颉", "字形码"),
        row(ZIRANMA, "自", "自然码", "码表式的自然码：每个字按双拼加字形码，按码表出字，没有整句"),
        row(ERBI, "二", "二笔", "字形码"),
        row(WUBI_PINYIN, "五", "五笔拼音", "五笔编码和全拼混着打"),
        row(STROKE, "笔", "笔画", "按横竖撇点折打字，不会拼音也能用"),
        row(ENGLISH, "En", "英文", "一次打一个词，有单词提示和改正"),
    ];

    /// All of [LISTED] but English.
    pub const CHINESE: [&str; LISTED.len() - 1] = {
        let mut ids = [""; LISTED.len() - 1];
        let mut i = 0;
        while i < ids.len() {
            ids[i] = LISTED[i].id;
            i += 1;
        }
        ids
    };

    pub fn listed(id: &str) -> Option<&'static Listed> {
        LISTED.iter().find(|l| l.id == id)
    }

    /// `TABLES`' names.
    pub const TABLES: [&str; 5] = [WUBI, CANGJIE, ZIRANMA, ERBI, WUBI_PINYIN];
    /// `READS_PINYIN_DATA`.
    pub const READS_PINYIN_DATA: [&str; 4] = [PINYIN, SHUANGPIN, T9, STROKE];
    /// `KeyboardPair.KEYED`: sessions taking grouped keys' codes, nine-keys-kind keyboards.
    pub const KEYED: [&str; 10] = [
        PINYIN_KEYS,
        PINYIN_KEYS18,
        PINYIN_KEYS_OWN,
        T9,
        ZHUYIN_NINE,
        ZHUYIN,
        SHUANGPIN_KEYS18,
        SHUANGPIN_KEYS14,
        SHUANGPIN_KEYS_OWN,
        SHUANGPIN_NINE,
    ];

    /// A keyboard of several letters a key that a table is typed on.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum TableBoard {
        Keys18,
        Keys14,
        Nine,
        /// A layout's own groups.
        Own,
    }

    impl TableBoard {
        /// In the order of [TABLE_KEYED]'s names and of the boards' codes.
        pub const ALL: [Self; 4] = [Self::Keys18, Self::Keys14, Self::Nine, Self::Own];
    }

    macro_rules! on_boards {
        ($im:literal) => {
            [concat!($im, "#keys18"), concat!($im, "#keys14"), concat!($im, "#keys9"), concat!($im, "#keysOwn")]
        };
    }

    /// [TABLES]' sessions on keys of several letters, a [TableBoard] each.
    pub const TABLE_KEYED: [[&str; 4]; 5] = [
        on_boards!("engine-wubi"),
        on_boards!("engine-cangjie"),
        on_boards!("engine-ziranma"),
        on_boards!("engine-erbi"),
        on_boards!("engine-wubipinyin"),
    ];

    /// Table [im]'s session on [board]; None for an input method that is no table.
    pub fn table_on(im: &str, board: TableBoard) -> Option<&'static str> {
        TABLES.iter().position(|t| *t == im).map(|t| TABLE_KEYED[t][board as usize])
    }

    /// The table and the board [name] is the session of; None for any other session.
    pub fn table_board(name: &str) -> Option<(&'static str, TableBoard)> {
        TABLES
            .iter()
            .zip(&TABLE_KEYED)
            .find_map(|(&t, on)| on.iter().zip(TableBoard::ALL).find(|(n, _)| **n == name).map(|(_, board)| (t, board)))
    }

    /// Whether [name] is a table's session, on whatever keyboard.
    pub fn types_table(name: &str) -> bool {
        is_table(name) || table_board(name).is_some()
    }

    /// `FieldContext.LATIN_IMS`: typing 中英混输's Latin words.
    pub const LATIN_IMS: [&str; 2] = [PINYIN, SHUANGPIN];

    /// Those typing on a T9 segmenter: the sentence models' nine keys' gate.
    pub const NINE_KEYS: [&str; 6] = [PINYIN_KEYS, PINYIN_KEYS18, PINYIN_KEYS_OWN, T9, ZHUYIN_NINE, ZHUYIN];

    pub fn is_table(name: &str) -> bool {
        TABLES.contains(&name)
    }

    /// `tableOf`: the table [name] types with, its 98 one where [wubi98].
    pub fn table_of(name: &str, wubi98: bool) -> &str {
        match name {
            WUBI if wubi98 => WUBI98,
            WUBI_PINYIN if wubi98 => WUBI_PINYIN98,
            _ => name,
        }
    }

    pub fn keyed(name: &str) -> bool {
        KEYED.contains(&name) || table_board(name).is_some()
    }

    /// `glides`.
    pub fn glides(name: &str) -> bool {
        name == ENGLISH || name == PINYIN || name == SHUANGPIN || name == T9 || is_table(name)
    }

    /// Whether a line drawn on [name]'s keys, a stroke or a tone, filters its candidates (笔画筛选), and a stroke does at
    /// all: every Chinese one but 笔画, where a line drawn is taken for the stroke typed.
    pub fn filters_by_strokes(name: &str) -> bool {
        filters_candidates(name) && name != STROKE
    }

    /// Whether [name]'s keys type 辅助码: pinyin's and 双拼's 26 keys, 14, 18 and nine keys, a key's letters each, and
    /// 乱序17's own ([scheme], 双拼's), by their initials ([`AuxKeys`](crate::stroke::aux_code::AuxKeys)); its scheme
    /// has no grouped keys.
    pub fn takes_aux_code(name: &str, scheme: &str) -> bool {
        let grouped =
            [SHUANGPIN_KEYS18, SHUANGPIN_KEYS14, SHUANGPIN_NINE].contains(&name) && scheme != super::settings::LUAN17;
        grouped || [SHUANGPIN, PINYIN, PINYIN_KEYS, PINYIN_KEYS18, T9].contains(&name)
    }

    /// Whether [name]'s last keys may be an aux code without 形 (辅助码直接接着打): where 形 is, and on a layout's own
    /// groups.
    pub fn reads_aux_direct(name: &str, scheme: &str) -> bool {
        [PINYIN_KEYS_OWN, SHUANGPIN_KEYS_OWN].contains(&name) || takes_aux_code(name, scheme)
    }

    /// Whether [name]'s candidates are filtered, by lone characters and tones at least: every Chinese one.
    pub fn filters_candidates(name: &str) -> bool {
        writes_on_keys(name)
    }

    /// `writesOnKeys`: every Chinese one.
    pub fn writes_on_keys(name: &str) -> bool {
        !name.is_empty() && name != ENGLISH
    }
}

/// A session as [engines::Engines] holds it: the session API plus what the Kotlin engine asked of a session's
/// class (`as? InkOver`, `is EnglishSession`), each answered by the wrapper that has it.
pub trait EngineSession: Session {
    /// `InkOver.endInput`: what ending input puts in, or None where nothing writes over the keys.
    fn end_input(&mut self) -> Option<Snapshot> {
        None
    }

    /// What is typed put in before something else goes in: its [index]th candidate, then what that leaves.
    fn commit_first(&mut self, index: i32) -> Snapshot {
        self.apply(&Action::Pick(index))
    }

    /// `InkOver.inking`.
    fn inking(&self) -> bool {
        false
    }

    /// `is EnglishSession`.
    fn is_english(&self) -> bool {
        false
    }

    /// `Engines.glide` on the innermost session: [g] read before its key is sent; None where it does not glide.
    fn glide(&mut self, _g: GlidePath) -> Option<Action> {
        None
    }

    /// `PinyinSession.heldBack`, for a glide's word the pinyin session held back.
    fn held_back(&mut self, _word: &[u16], _reading: &[u16], _first: Text) {}

    /// `Engines.ink`: the handwriting over the keys made, [ink] held for the next unless [shown].
    fn ink(&mut self, _ink: &Action, _shown: bool) {}

    /// `Engines.inkSent`: [ink] the made handwriting never took held for the next.
    fn ink_sent(&mut self, _ink: &Action) {}

    /// The made handwriting's `ended` and `latestPiece`, None where none is made.
    fn pieces(&self) -> Option<(i32, i32)> {
        None
    }

    /// 展开候选's bar: [act] done by the filter round the session; None where none filters (English).
    fn filter(&mut self, _act: crate::stroke::FilterAct) -> Option<Snapshot> {
        None
    }
}

/// What a word is to the user's lists (`UserWord.Kind`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum UserWordKind {
    /// Added by hand in the settings.
    Added,
    /// Formed by the user from pieces while typing.
    Learned,
    /// Never offered.
    Blocked,
}

/// A word of the user dictionary page (`UserWord`).
#[derive(Clone, Debug)]
pub struct UserWord {
    pub text: Text,
    pub pinyin: Text,
    pub kind: UserWordKind,
    pub count: f32,
    pub never_corrected: bool,
    /// Local days since the epoch; [UserWord::NEVER] if unknown.
    pub last_used: i32,
    /// Typing days since last use, [UserWord::NEVER] if unknown: what 「很久没用」 counts.
    pub idle: i32,
    /// Larger is later: the page's 「最近学到」 order.
    pub order: i64,
    /// An added word voice puts in wherever it reads alike, the word model not asked (「以后总是换」).
    pub voice_always: bool,
    /// A word a table remembered: that input method, [pinyin](Self::pinyin) its code there; empty for pinyin's.
    pub table: Text,
}

impl UserWord {
    pub const NEVER: i32 = i32::MIN;

    pub fn new(text: Text, pinyin: Text, kind: UserWordKind) -> Self {
        UserWord {
            text,
            pinyin,
            kind,
            count: 0.0,
            never_corrected: false,
            last_used: Self::NEVER,
            idle: Self::NEVER,
            order: 0,
            voice_always: false,
            table: Text::new(),
        }
    }

    // a data class's equality compares a Float by Float.compare: NaNs equal, 0.0 and -0.0 not
    fn count_bits(&self) -> u32 {
        if self.count.is_nan() { f32::NAN.to_bits() } else { self.count.to_bits() }
    }
}

impl PartialEq for UserWord {
    fn eq(&self, o: &Self) -> bool {
        self.text == o.text
            && self.pinyin == o.pinyin
            && self.kind == o.kind
            && self.count_bits() == o.count_bits()
            && self.never_corrected == o.never_corrected
            && self.last_used == o.last_used
            && self.idle == o.idle
            && self.order == o.order
            && self.voice_always == o.voice_always
            && self.table == o.table
    }
}

impl Eq for UserWord {}

impl std::hash::Hash for UserWord {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.text.hash(state);
        self.pinyin.hash(state);
        self.order.hash(state);
    }
}
