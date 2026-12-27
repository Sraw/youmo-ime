//! The pages of the user's words and phrases: what they list, change and clear, apart from what a key press does.

use super::{Typist, describe};
use crate::menu::table_name;
use std::collections::HashSet;
use youmo_engine::learn::Code;
use youmo_engine::learn::control::TakenBack;
use youmo_engine::learn::record::kinds;
use youmo_engine::phrase::{CustomPhrases, Phrase};
use youmo_engine::pinyin::{NineKeyLetters, ZhuyinKeys};
use youmo_engine::runtime::learning_ops::shown_keys;
use youmo_engine::stroke::lookup::BLOCK_TABLE;
use youmo_engine::stroke::{StrokeKeys, Strokes};
use youmo_engine::text::{lossy, u16s};
use youmo_engine::user::word_lists;
use youmo_engine_ffi::{
    RsLearningOp, RsLearningResult, RsListed, RsListedItem, RsSameCode, RsSpan, RsUserWord, RsUserWordKind, Time, Utf16,
};

/// A learned word as a word page lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LearnedWord {
    pub text: String,
    pub pinyin: String,
}

/// What [Typist::clear_recent] did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecentCleared {
    /// The minute since the epoch cleared from: what the panels' 最近 is cleared from too.
    pub from_minute: i32,
    /// Android's learning_cleared, or its learning_cleared_from.
    pub said: String,
}

impl RecentCleared {
    // [span] asked of just before [now]: what a restore, or a record written whole, folded in cannot be told apart
    pub(crate) fn from(from_minute: i32, span: RsSpan, now: Time) -> Self {
        let local = |ms: i64| ms.div_euclid(60_000) + i64::from(now.offset).div_euclid(60_000);
        let (from, now) = (local(i64::from(from_minute) * 60_000), local(now.now));
        let asked = match span {
            RsSpan::TenMinutes => now - 10,
            RsSpan::Hour => now - 60,
            RsSpan::Today => now - now.rem_euclid(24 * 60),
        };
        let at = from.rem_euclid(24 * 60);
        let said = if from <= asked {
            "已清掉".to_string()
        } else {
            format!("已清掉 {:02}:{:02} 以后学到的，再早的清不掉", at / 60, at % 60)
        };
        RecentCleared { from_minute, said }
    }
}

impl Typist {
    /// The learned words (`userWords(LEARNED)`), as Android's word page lists them.
    pub fn learned_words(&self) -> Result<Vec<LearnedWord>, String> {
        let words = self.engine.user_words(Some(RsUserWordKind::Learned)).map_err(|e| describe(&e))?;
        Ok(words.iter().map(|w| LearnedWord { text: w.text.lossy(), pinyin: w.pinyin.lossy() }).collect())
    }

    /// The user's words of one [kind] as Android's word page lists them (`userWords(kind)`).
    pub fn user_words(&self, kind: WordKind) -> Result<Vec<WordRow>, String> {
        let words = self.engine.user_words(Some(kind.rs())).map_err(|e| describe(&e))?;
        Ok(words.iter().map(WordRow::of).collect())
    }

    /// Android's `pinyinOf`: the reading the dictionary gives [text], none when it has none; a word page fills its
    /// pinyin field with it for the user to check (a polyphone may read otherwise) before adding.
    pub fn pinyin_of(&self, text: &str) -> Result<Option<String>, String> {
        Ok(self.engine.pinyin_of(Utf16::from(text.trim())).map_err(|e| describe(&e))?.map(|p| p.lossy()))
    }

    /// Android's 添加词 ([block] false) or 屏蔽一个词 (true): [pinyin] blank reads the word's own (`pinyinOf`).
    pub fn put_word(&self, text: &str, pinyin: &str, block: bool) -> Result<WordPut, String> {
        let text = text.trim();
        let pinyin = if pinyin.trim().is_empty() {
            match self.pinyin_of(text)? {
                Some(p) => p,
                None => return Ok(WordPut::Unknown),
            }
        } else {
            pinyin.to_string()
        };
        if !word_reads(text, &pinyin) {
            return Ok(WordPut::Invalid);
        }
        let time = self.time();
        let put = if block {
            self.engine.block_word(time, text.to_string(), pinyin.clone())
        } else {
            self.engine.add_word(time, text.to_string(), pinyin.clone())
        };
        Ok(if put.map_err(|e| describe(&e))? { WordPut::Put(pinyin) } else { WordPut::Invalid })
    }

    /// Android's 删除 on the word page: of [kind], each [words] row as listed (text, pinyin and table alike) added
    /// words untypeable, learned ones forgotten, blocked ones shown again (`LearningOp.RemoveWords`). Where the disk
    /// refuses it nothing is removed, and there is no undo.
    pub fn remove_words(&self, kind: WordKind, words: &[WordRow]) -> Result<Removed, String> {
        let asked: HashSet<_> = words.iter().map(WordRow::id).collect();
        let mut listed = self.engine.user_words(Some(kind.rs())).map_err(|e| describe(&e))?;
        listed.retain(|w| asked.contains(&WordRow::of(w).id()));
        let count = listed.len();
        let undo = match count {
            0 => None,
            _ => self.engine.remove_kept(&self.time(), listed).map_err(|e| describe(&e))?,
        };
        Ok(Removed { count, undo })
    }

    /// 撤销 of the removal that gave [undo], by this engine or one before it, whatever was learned since: the words with
    /// their uses, days and places as they were. [TakenBack::Gone] once cleared, or where they are there again;
    /// [TakenBack::Full] for a batch that no longer fits in [MAX_WORDS](crate::word_files::MAX_WORDS).
    pub fn undo_removal(&self, undo: &str) -> Result<TakenBack, String> {
        self.undo_removal_within(undo, crate::word_files::MAX_WORDS)
    }

    pub(crate) fn undo_removal_within(&self, undo: &str, most: usize) -> Result<TakenBack, String> {
        self.engine.put_back(&self.time(), undo, most).map_err(|e| describe(&e))
    }

    /// 编辑: [old], listed under [kind], made the added word [text] [pinyin] (blank: the word's own). One that does not
    /// read leaves the old as it was; so does a refusing disk, though the answer is still [WordPut::Put]: ask
    /// [refused](Self::refused).
    pub fn edit_word(&self, kind: WordKind, old: &WordRow, text: &str, pinyin: &str) -> Result<WordPut, String> {
        let text = text.trim();
        let pinyin = match pinyin.trim() {
            "" => match self.pinyin_of(text)? {
                Some(p) => p,
                None => return Ok(WordPut::Unknown),
            },
            p => p.to_string(),
        };
        let mut listed = self.engine.user_words(Some(kind.rs())).map_err(|e| describe(&e))?;
        listed.retain(|w| WordRow::of(w).id() == old.id());
        let put = self.engine.edit_word(&self.time(), listed, text, &pinyin).map_err(|e| describe(&e))?;
        Ok(if put { WordPut::Put(pinyin) } else { WordPut::Invalid })
    }

    /// The words of [texts] that tables among [ims] cannot type, each with those tables and the word each commits first.
    pub fn same_codes(&self, texts: &[&str], ims: &[String]) -> Result<Vec<CutShort>, String> {
        let texts = texts.iter().map(|t| Utf16::from(*t)).collect();
        let found = self.engine.same_codes(texts, ims.to_vec()).map_err(|e| describe(&e))?;
        let of = |c: Vec<RsSameCode>| c.into_iter().map(|c| (c.im, c.code.lossy())).collect();
        Ok(found.into_iter().map(|s| (s.text.lossy(), of(s.codes))).collect())
    }

    /// What the learning keeps of one of Android's lists of [what] (`ListItems`), in its order.
    pub fn list_items(&self, what: ItemList) -> Result<Vec<ItemRow>, String> {
        Ok(self.listed(what)?.iter().map(ItemRow::of).collect())
    }

    /// Takes the [rows] as listed off [what] (`RemoveItems`): unpinned, predicted again, shown again, no longer put
    /// back. How many were there.
    pub fn remove_items(&self, what: ItemList, rows: &[ItemRow]) -> Result<usize, String> {
        let mut items = self.listed(what)?;
        items.retain(|i| rows.iter().any(|r| r.same(i)));
        let n = items.len();
        if n > 0 {
            (self.engine.learning(self.time(), None, RsLearningOp::RemoveItems { items }, None, None))
                .map_err(|e| describe(&e))?;
        }
        Ok(n)
    }

    fn listed(&self, what: ItemList) -> Result<Vec<RsListedItem>, String> {
        let op = RsLearningOp::ListItems { list: what.rs() };
        match self.engine.learning(self.time(), None, op, None, None).map_err(|e| describe(&e))? {
            RsLearningResult::Listed { items } => Ok(items),
            _ => Err("the learning is not there to list".to_string()),
        }
    }

    /// Clears what was learned, as Android's 清空学到的: the orders, picks and counts, the pairs and learned
    /// predictions, so the habits that put a word first go with it; the user's own words (their counts zeroed),
    /// pins and blocks stay unless [all] (back to as installed). False if the engine has no record to clear now
    /// (Android's learning_not_now); an error if the clear failed on disk (learning_clear_failed: try again). Nothing
    /// changed either way.
    pub fn clear_learned(&self, all: bool) -> Result<bool, String> {
        let done = self
            .engine
            .learning(self.time(), None, RsLearningOp::ClearLearned { all }, None, None)
            .map_err(|e| describe(&e))?;
        match done {
            RsLearningResult::Cleared { .. } => Ok(true),
            RsLearningResult::Failed => Err("not cleared: the record could not be written".to_string()),
            _ => Ok(false),
        }
    }

    /// 清掉最近: what was learned in the last ten minutes, hour or today ([span] `TenMinutes`, `Hour`, `Today`) forgotten;
    /// the user's own doings stay. None and an error as [clear_learned]'s false and error.
    pub fn clear_recent(&self, span: &str) -> Result<Option<RecentCleared>, String> {
        let span = match span {
            "TenMinutes" => RsSpan::TenMinutes,
            "Hour" => RsSpan::Hour,
            "Today" => RsSpan::Today,
            other => return Err(format!("no span {other}")),
        };
        let done = self
            .engine
            .learning(self.time(), None, RsLearningOp::ClearRecent { span }, None, None)
            .map_err(|e| describe(&e))?;
        match done {
            RsLearningResult::Cleared { count } => Ok(Some(RecentCleared::from(count, span, self.time()))),
            RsLearningResult::Failed => Err("not cleared: the record could not be written".to_string()),
            _ => Ok(None),
        }
    }
}

/// A custom phrase as the phrase page lists it: [order] its place among the candidates from 1, negative while off.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PhraseLine {
    pub key: String,
    pub order: i32,
    pub value: String,
}

/// The user's phrase file read as the engine reads it, turned-off ones too, each key's in order.
pub fn phrases_of(text: &str) -> Vec<PhraseLine> {
    CustomPhrases::parse(text)
        .all()
        .into_iter()
        .map(|p| PhraseLine { key: p.key, order: p.order, value: p.value })
        .collect()
}

/// [lines] as the phrase file (`CustomPhrases.format`), for [phrases_of] and [Typist::set_additions].
pub fn phrases_text(lines: &[PhraseLine]) -> String {
    let phrases: Vec<Phrase> =
        lines.iter().map(|l| Phrase { key: l.key.clone(), order: l.order, value: l.value.clone() }).collect();
    CustomPhrases::format(&phrases)
}

/// Whether [key] may be a phrase's key: letters alone (`CustomPhrases.isKey`).
pub fn is_phrase_key(key: &str) -> bool {
    CustomPhrases::is_key(key)
}

/// Which of the user's word lists (`UserWord.Kind`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WordKind {
    Added,
    Learned,
    Blocked,
}

impl WordKind {
    /// By Android's names in lower case: `added`, `learned`, `blocked`.
    pub fn named(name: &str) -> Option<WordKind> {
        match name {
            "added" => Some(WordKind::Added),
            "learned" => Some(WordKind::Learned),
            "blocked" => Some(WordKind::Blocked),
            _ => None,
        }
    }

    fn rs(self) -> RsUserWordKind {
        match self {
            WordKind::Added => RsUserWordKind::Added,
            WordKind::Learned => RsUserWordKind::Learned,
            WordKind::Blocked => RsUserWordKind::Blocked,
        }
    }
}

/// A word a code table cannot type: by which input method, what its first codes put in instead.
pub type CutShort = (String, Vec<(String, String)>);

/// A word as the word page lists it: [count] its uses, [last_used] local days since the epoch and [idle] typing days
/// since (each [i32::MIN] when unknown), [order] larger for later learned, [table] the input method of a table's word
/// (empty for pinyin's).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WordRow {
    pub text: String,
    pub pinyin: String,
    pub count: f32,
    pub last_used: i32,
    pub idle: i32,
    pub order: i64,
    pub table: String,
}

impl WordRow {
    fn of(w: &RsUserWord) -> WordRow {
        WordRow {
            text: w.text.lossy(),
            pinyin: w.pinyin.lossy(),
            count: w.count,
            last_used: w.last_used,
            idle: w.idle,
            order: w.order,
            table: w.table.lossy(),
        }
    }

    /// What tells it apart: a text may be learned under two readings, and in a table.
    pub fn id(&self) -> (String, String, String) {
        (self.text.clone(), self.pinyin.clone(), self.table.clone())
    }
}

/// How many words [Typist::remove_words] found and what [Typist::undo_removal] takes; no [undo] where none went.
#[derive(Clone, Debug, PartialEq)]
pub struct Removed {
    pub count: usize,
    pub undo: Option<String>,
}

/// Which of the lists of what the user set on a word (`LearningOp.Listed`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItemList {
    Pins,
    NoPredict,
    Demoted,
    TableBlocks,
}

impl ItemList {
    /// By Android's names in lower case: `pins`, `no_predict`, `demoted`, `table_blocks`.
    pub fn named(name: &str) -> Option<ItemList> {
        match name {
            "pins" => Some(ItemList::Pins),
            "no_predict" => Some(ItemList::NoPredict),
            "demoted" => Some(ItemList::Demoted),
            "table_blocks" => Some(ItemList::TableBlocks),
            _ => None,
        }
    }

    fn rs(self) -> RsListed {
        match self {
            ItemList::Pins => RsListed::Pins,
            ItemList::NoPredict => RsListed::NoPredict,
            ItemList::Demoted => RsListed::Demoted,
            ItemList::TableBlocks => RsListed::TableBlocks,
        }
    }
}

/// A row of an [ItemList]. A pin, a demoted or a table's blocked word is under [keys] typed as [kind] (both empty for
/// a prediction off), which the page shows as [shown] and by [form] (the keyboard, by the end of Android's
/// `learning_kind_` names) and [scheme] (双拼's, a table's name where its keys have several letters, else empty); [old] one no longer read. A prediction is off after
/// [prev], empty for a whole phrase.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct ItemRow {
    pub text: String,
    pub reading: String,
    pub prev: String,
    pub kind: String,
    pub keys: String,
    pub shown: String,
    pub form: String,
    pub scheme: String,
    pub old: bool,
}

impl ItemRow {
    pub(crate) fn of(i: &RsListedItem) -> ItemRow {
        let row =
            ItemRow { text: i.text.lossy(), reading: i.reading.lossy(), prev: i.prev.lossy(), ..Default::default() };
        let Some(code) = &i.code else { return row };
        let code = Code::new(code.kind.0.clone(), code.keys.0.clone());
        ItemRow {
            kind: lossy(&code.kind),
            keys: lossy(&code.keys),
            shown: item_keys(&code),
            form: item_form(&code).to_string(),
            scheme: match kinds::shuangpin_scheme(&code.kind) {
                Some(s) => lossy(&s),
                None if item_form(&code).starts_with("table_") => table_name(&lossy(&kinds::table_im(&code.kind))),
                None => String::new(),
            },
            old: kinds::is_zhuyin(&code.kind) && code.keys.iter().any(|&c| ZhuyinKeys::tone_of(c) > 0),
            ..row
        }
    }

    /// The input method whose table it is under, by name; none for one under no table.
    pub fn table_name(&self) -> Option<&str> {
        let table = lossy(&kinds::table_of(&u16s(&self.kind)));
        let named = || crate::menu::TABLES.iter().find(|t| t.0 == table).map(|t| t.1);
        (self.form == "table").then(named).flatten()
    }

    fn same(&self, i: &RsListedItem) -> bool {
        let r = ItemRow::of(i);
        (&self.text, &self.reading, &self.prev, &self.kind, &self.keys)
            == (&r.text, &r.reading, &r.prev, &r.kind, &r.keys)
    }
}

// a character blocked under strokes typed (笔画查字) is filed as a table's block
fn is_strokes(kind: &[u16]) -> bool {
    kind == kinds::table(&u16s(BLOCK_TABLE))
}

/// `LearnedItemsFragment.keys`: 笔画's as strokes, a word's characters apart by '; others as [shown_keys].
fn item_keys(code: &Code) -> String {
    let sep = StrokeKeys::SEPARATOR;
    if is_strokes(&code.kind) && code.keys.iter().all(|c| *c == sep || Strokes::KEYS.contains(c)) {
        return code.keys.split(|&c| c == sep).map(Strokes::shown).collect::<Vec<_>>().join("'");
    }
    shown_keys(code)
}

/// `LearnedItemsFragment.kind`.
fn item_form(code: &Code) -> &'static str {
    let kind = code.kind.as_slice();
    let tag = kinds::keys_tag(kind);
    let nine_sp = NineKeyLetters::nine_sp();
    let on = |k: &NineKeyLetters| tag.as_deref() == Some(u16s(&k.tag()).as_slice());
    if kinds::is(kind, kinds::FULL) {
        "full"
    } else if kinds::is(kind, kinds::HANDWRITING) {
        "handwriting"
    } else if kinds::is(kind, kinds::ZHUYIN_NINE) {
        "zhuyin_nine"
    } else if kinds::is(kind, kinds::ZHUYIN_DACHEN) {
        "zhuyin_full"
    } else if is_strokes(kind) {
        "strokes"
    } else if kinds::is_shuangpin(kind) {
        match tag {
            None => "shuangpin",
            // a layout's own groups may be written the same: its codes are others
            Some(_) if on(nine_sp) && code.keys.iter().any(|&c| !nine_sp.letters(c).is_empty()) => "shuangpin_nine",
            Some(_) if on(NineKeyLetters::g14()) => "shuangpin_keys14",
            Some(_) if on(NineKeyLetters::g18()) => "shuangpin_keys18",
            Some(_) => "shuangpin_keys_own",
        }
    } else if kinds::is_nine_keys(&kinds::keyboard(kind)) {
        "nine_keys"
    } else if kinds::is_grouped(kind) {
        if on(NineKeyLetters::g18()) {
            "keys18"
        } else if on(NineKeyLetters::g14()) {
            "keys14"
        } else {
            "keys_own"
        }
    } else {
        match tag {
            None => "table",
            Some(_) if on(NineKeyLetters::g18()) => "table_keys18",
            Some(_) if on(NineKeyLetters::g14()) => "table_keys14",
            Some(_) if on(NineKeyLetters::standard()) => "table_nine",
            Some(_) => "table_keys_own",
        }
    }
}

/// What [Typist::put_word] did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WordPut {
    /// Added or blocked, read as this pinyin.
    Put(String),
    /// No reading found for a blank pinyin (`word_pinyin_unknown`).
    Unknown,
    /// The pinyin does not read the word, a syllable a character (`word_pinyin_invalid`).
    Invalid,
}

/// Whether [pinyin] reads [text], a syllable a character (`WordLists.entry`), for a page to say so before asking.
pub fn word_reads(text: &str, pinyin: &str) -> bool {
    word_lists::entry(text, pinyin).is_some()
}
