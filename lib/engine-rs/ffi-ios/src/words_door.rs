//! The app's word pages for Swift: the typist's lists, files and pages, their types as UniFFI's. What changes the
//! learning runs on an engine holding its store; the lists in files (短语, 常用词, 生僻字) are texts the app keeps and
//! the keyboard reads.

use crate::import_door::ImportWork;
use crate::{Keyboard, TypingError, failed};
use std::fs::File;
use std::io::Read;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};
use youmo_engine::learn::backup::learn_backup;
use youmo_engine::phrase::CustomPhrases;
use youmo_typist::common_words::{self, CommonWord};
use youmo_typist::import_work::Step;
use youmo_typist::phrases;
use youmo_typist::rare_chars::{Level, RarePage, Row, Search};
use youmo_typist::typist::{ItemList, ItemRow, PhraseLine, Removed, TakenBack, Typist, WordKind, WordPut, WordRow};
use youmo_typist::word_files::{self, BatchRow, ImportDone, MAX_WORDS, Prepared, Reason, Refusal};
use youmo_typist::word_rows::{self as rows, Ask};

#[derive(Clone, uniffi::Enum)]
pub enum UserWordKind {
    Added,
    Learned,
    Blocked,
}

impl From<UserWordKind> for WordKind {
    fn from(k: UserWordKind) -> Self {
        match k {
            UserWordKind::Added => WordKind::Added,
            UserWordKind::Learned => WordKind::Learned,
            UserWordKind::Blocked => WordKind::Blocked,
        }
    }
}

/// [WordRow]; what it is told apart by is the text, the pinyin and the table.
#[derive(Clone, uniffi::Record)]
pub struct UserWord {
    pub text: String,
    pub pinyin: String,
    pub count: f32,
    pub last_used: i32,
    pub idle: i32,
    pub order: i64,
    pub table: String,
}

impl From<WordRow> for UserWord {
    fn from(w: WordRow) -> Self {
        let WordRow { text, pinyin, count, last_used, idle, order, table } = w;
        UserWord { text, pinyin, count, last_used, idle, order, table }
    }
}

impl From<UserWord> for WordRow {
    fn from(w: UserWord) -> Self {
        let UserWord { text, pinyin, count, last_used, idle, order, table } = w;
        WordRow { text, pinyin, count, last_used, idle, order, table }
    }
}

/// [rows::Listing].
#[derive(uniffi::Record)]
pub struct RecentCleared {
    /// The minute since the epoch cleared from.
    pub from_minute: i32,
    pub said: String,
}

#[derive(uniffi::Record)]
pub struct WordListing {
    pub places: Vec<u32>,
    pub said: String,
}

/// The words of one kind as they were listed, told apart by their place ([rows::WordRows]). It outlasts its engine.
#[derive(uniffi::Object)]
pub struct WordRows {
    rows: Mutex<rows::WordRows>,
}

impl WordRows {
    fn rows(&self) -> MutexGuard<'_, rows::WordRows> {
        self.rows.lock().unwrap_or_else(|e| e.into_inner())
    }
}

#[uniffi::export]
impl WordRows {
    #[uniffi::constructor]
    pub fn new(kind: UserWordKind, words: Vec<UserWord>) -> Arc<Self> {
        let words = words.into_iter().map(Into::into).collect();
        Arc::new(WordRows { rows: Mutex::new(rows::WordRows::new(kind.into(), words)) })
    }

    pub fn listed(&self, query: String, recent_first: bool, unused_only: bool) -> WordListing {
        let rows::Listing { places, said } = self.rows().listed(Ask { query: &query, recent_first, unused_only });
        WordListing { places, said }
    }

    pub fn row(&self, place: u32) -> Option<UserWord> {
        self.rows().row(place).cloned().map(Into::into)
    }

    /// Its lines, [held] the characters of it 生僻字屏蔽 holds back ([RareChars::held_in]).
    pub fn detail(&self, place: u32, held: Vec<String>) -> String {
        self.rows().detail(place, &held)
    }

    pub fn editable(&self, place: u32) -> bool {
        self.rows().editable(place)
    }

    /// An English word 恢复自动改 is offered for.
    pub fn never_corrected(&self, place: u32) -> bool {
        self.rows().never_corrected(place)
    }

    pub fn picked(&self, places: Vec<u32>) -> Vec<UserWord> {
        self.rows().picked(&places).into_iter().map(Into::into).collect()
    }

    /// Where the words at [places] of [before] are here.
    pub fn followed(&self, before: Arc<WordRows>, places: Vec<u32>) -> Vec<u32> {
        if std::ptr::eq(self, &*before) {
            return places;
        }
        self.rows().followed(&before.rows(), &places)
    }
}

/// What the form says under the word while it has the [held] characters; empty for none.
#[uniffi::export]
pub fn held_said(held: Vec<String>) -> String {
    rows::held_said(&held)
}

/// [Removed].
#[derive(uniffi::Record)]
pub struct WordsRemoved {
    pub count: u64,
    pub undo: Option<String>,
}

impl From<Removed> for WordsRemoved {
    fn from(r: Removed) -> Self {
        WordsRemoved { count: r.count as u64, undo: r.undo }
    }
}

/// [TakenBack].
#[derive(Debug, PartialEq, uniffi::Enum)]
pub enum RemovalUndone {
    Done,
    /// Cleared since, or the words are there again.
    Gone,
    /// The disk refused it.
    Failed,
    /// A batch that no longer fits in what the user's words take.
    Full,
}

#[derive(uniffi::Enum)]
pub enum WordAdded {
    Done,
    /// No reading found for a blank pinyin.
    Unknown,
    /// The pinyin does not read the word.
    Invalid,
}

impl From<WordPut> for WordAdded {
    fn from(p: WordPut) -> Self {
        match p {
            WordPut::Put(_) => WordAdded::Done,
            WordPut::Unknown => WordAdded::Unknown,
            WordPut::Invalid => WordAdded::Invalid,
        }
    }
}

#[derive(Clone, uniffi::Enum)]
pub enum LearnedList {
    Pins,
    Demoted,
    NoPredict,
    TableBlocks,
}

impl From<LearnedList> for ItemList {
    fn from(l: LearnedList) -> Self {
        match l {
            LearnedList::Pins => ItemList::Pins,
            LearnedList::Demoted => ItemList::Demoted,
            LearnedList::NoPredict => ItemList::NoPredict,
            LearnedList::TableBlocks => ItemList::TableBlocks,
        }
    }
}

/// [ItemRow].
#[derive(Clone, uniffi::Record)]
pub struct LearnedItem {
    pub text: String,
    pub reading: String,
    pub prev: String,
    pub kind: String,
    pub keys: String,
    pub shown: String,
    pub form: String,
    pub scheme: String,
    /// The input method whose table it is under, by name; empty for one under no table.
    pub table: String,
    pub old: bool,
}

impl From<ItemRow> for LearnedItem {
    fn from(i: ItemRow) -> Self {
        let table = i.table_name().unwrap_or_default().to_string();
        let ItemRow { text, reading, prev, kind, keys, shown, form, scheme, old } = i;
        LearnedItem { text, reading, prev, kind, keys, shown, form, scheme, table, old }
    }
}

impl From<LearnedItem> for ItemRow {
    fn from(i: LearnedItem) -> Self {
        let LearnedItem { text, reading, prev, kind, keys, shown, form, scheme, table: _, old } = i;
        ItemRow { text, reading, prev, kind, keys, shown, form, scheme, old }
    }
}

/// [BatchRow].
#[derive(Clone, uniffi::Record)]
pub struct WordBatch {
    pub id: i32,
    pub file: String,
    pub day: i32,
    pub left: i32,
}

/// [ImportDone].
#[derive(uniffi::Enum)]
pub enum WordsImported {
    Words {
        imported: u64,
        added: u64,
        blocked: u64,
        unread: u64,
    },
    /// [dropped]: how many of its imported words were left out, past [MAX_WORDS].
    Restored {
        dropped: u64,
    },
    Unsaved,
    /// [ImportDone::Undropped].
    Undropped,
    Full,
    Gone,
    Cancelled,
}

/// A word file read through: [words] counted to the limit, none for a backup; [made] when a backup was (ms, 0 for
/// one that does not say).
#[derive(uniffi::Record)]
pub struct WordFile {
    pub words: Option<u64>,
    pub unread: u64,
    pub made: i64,
}

/// [CommonWord].
#[derive(Clone, uniffi::Record)]
pub struct CommonWordRow {
    pub text: String,
    pub pinyin: String,
    pub replacements: Vec<String>,
    pub keys: Vec<String>,
    pub full_only: bool,
}

impl From<CommonWord> for CommonWordRow {
    fn from(w: CommonWord) -> Self {
        let CommonWord { text, pinyin, replacements, keys, full_only } = w;
        CommonWordRow { text, pinyin, replacements, keys, full_only }
    }
}

impl From<CommonWordRow> for CommonWord {
    fn from(w: CommonWordRow) -> Self {
        let CommonWordRow { text, pinyin, replacements, keys, full_only } = w;
        CommonWord { text, pinyin, replacements, keys, full_only }
    }
}

#[derive(uniffi::Record)]
pub struct SkippedLine {
    pub line: u64,
    pub text: String,
    pub problem: String,
}

/// [common_words::CommonImport].
#[derive(uniffi::Record)]
pub struct CommonWordsImport {
    pub list: Vec<CommonWordRow>,
    pub added: u64,
    pub updated: u64,
    pub skipped: Vec<SkippedLine>,
    pub full: Vec<String>,
    pub passed: u64,
}

impl Keyboard {
    // why [e], the engine's words, is the log's: a page tells the user what to do
    fn undone(typist: &Typist, e: &str) -> TypingError {
        typist.log(youmo_typist::typist::Level::Error, "a word page", e);
        failed("出错了，再试一次".to_string())
    }

    pub(crate) fn asked<T>(&self, f: impl FnOnce(&Typist) -> Result<T, String>) -> Result<T, TypingError> {
        let typist = self.typist();
        f(&typist).map_err(|e| Self::undone(&typist, &e))
    }

    // Failed too where not all of it reached the disk: the page opens another engine, which has what did
    fn changed<T>(&self, f: impl FnOnce(&Typist) -> Result<T, String>) -> Result<T, TypingError> {
        self.asked(|t| t.kept(f))?.ok_or_else(|| failed("没全存下：腾出空间，再试一次".to_string()))
    }
}

/// Said where a list of the user's words did not read: none of them can change till it does.
const UNREAD: &str = "词库里的词表现在读不出来：过一会儿再试，还不行就重启手机";

#[uniffi::export]
impl Keyboard {
    /// As [Keyboard::new] for the app's word pages: Failed where the learning at [user_dir] is not read and kept (the
    /// disk full), as an engine on memory alone lists no words and clears nothing. [clearing]: for a clear alone, which
    /// a list that did not read does not stop. [assets]: [Opener::open]'s, for what a page says of its words.
    #[uniffi::constructor(default(assets = None))]
    pub fn on_store(
        data: String,
        user_dir: String,
        offset_ms: i32,
        lock_wait_ms: u32,
        clearing: bool,
        assets: Option<String>,
    ) -> Result<Arc<Self>, TypingError> {
        let opened = Keyboard::over(&data, assets.as_deref(), Some(&user_dir), offset_ms, lock_wait_ms)?;
        let ready = opened.asked(if clearing { Typist::record_open } else { Typist::record_saved });
        if !opened.keeps() || !matches!(ready, Ok(true)) {
            // the record open and written, a list did not read: room does not help, an engine opened later may read it
            let unread = opened.keeps() && matches!(opened.asked(Typist::record_open), Ok(true));
            // dropped unclosed, its writes could hold the store as the app is suspended, which ends the app
            if !matches!(opened.close(5000), Ok(true)) {
                opened.let_go(10_000);
            }
            let why = if unread { UNREAD } else { "词库现在打不开：腾出空间，再试一次" };
            return Err(failed(why.to_string()));
        }
        Ok(opened)
    }

    pub fn set_additions(&self, phrases: String, common_words: String, rare_chars: String) -> Result<(), TypingError> {
        self.typist().set_additions(&phrases, &common_words, &rare_chars).map_err(failed)
    }

    pub fn set_use_habits(&self, on: bool) -> Result<(), TypingError> {
        self.typist().set_use_habits(on).map_err(failed)
    }

    /// `t9_letters`: the nine keys type by them.
    pub fn set_nine_letters(&self, text: String) -> Result<(), TypingError> {
        self.typist().set_nine_letters(&text).map_err(failed)
    }

    /// 句首自动大写: whether a word offered at a sentence's start has a capital.
    pub fn set_sentence_caps(&self, on: bool) -> Result<(), TypingError> {
        self.typist().set_sentence_caps(on).map_err(failed)
    }

    pub fn user_words(&self, kind: UserWordKind) -> Result<Vec<UserWord>, TypingError> {
        self.asked(|t| t.user_words(kind.into())).map(|v| v.into_iter().map(Into::into).collect())
    }

    /// The words of [kind] for their page.
    pub fn word_rows(&self, kind: UserWordKind) -> Result<Arc<WordRows>, TypingError> {
        let kind = kind.into();
        let words = self.asked(|t| t.user_words(kind))?;
        Ok(Arc::new(WordRows { rows: Mutex::new(rows::WordRows::new(kind, words)) }))
    }

    /// 英文词库's words for the same page.
    pub fn english_rows(&self) -> Result<Arc<WordRows>, TypingError> {
        let words = self.asked(Typist::english_words)?;
        Ok(Arc::new(WordRows { rows: Mutex::new(rows::WordRows::english(words)) }))
    }

    /// False for what English cannot type.
    pub fn add_english_word(&self, text: String) -> Result<bool, TypingError> {
        self.changed(|t| t.add_english_word(&text))
    }

    /// Undone by [undo_removal](Self::undo_removal).
    pub fn forget_english_words(&self, texts: Vec<String>) -> Result<WordsRemoved, TypingError> {
        self.changed(|t| t.forget_english_words(&texts)).map(Into::into)
    }

    /// 恢复自动改.
    pub fn restore_english_correction(&self, texts: Vec<String>) -> Result<(), TypingError> {
        self.changed(|t| t.restore_english_correction(&texts))
    }

    /// Finds the words of [rows] that the tables among [ims] cannot type, for [WordRows::detail].
    pub fn find_cut_short(&self, rows: Arc<WordRows>, ims: Vec<String>) -> Result<(), TypingError> {
        let texts: Vec<String> = rows.rows().texts().into_iter().map(str::to_string).collect();
        let found = self.asked(|t| t.same_codes(&texts.iter().map(String::as_str).collect::<Vec<_>>(), &ims))?;
        rows.rows().set_cut_short(found);
        Ok(())
    }

    /// Those of [words] listed go; [undo_removal] with what this gives brings them back.
    pub fn remove_words(&self, kind: UserWordKind, words: Vec<UserWord>) -> Result<WordsRemoved, TypingError> {
        let rows: Vec<WordRow> = words.into_iter().map(Into::into).collect();
        self.changed(|t| t.remove_words(kind.into(), &rows)).map(Into::into)
    }

    pub fn undo_removal(&self, undo: String) -> Result<RemovalUndone, TypingError> {
        Ok(match self.changed(|t| t.undo_removal(&undo))? {
            TakenBack::Done => RemovalUndone::Done,
            TakenBack::Gone => RemovalUndone::Gone,
            TakenBack::Failed => RemovalUndone::Failed,
            TakenBack::Full => RemovalUndone::Full,
        })
    }

    /// 编辑: [word], listed of [kind], made the added word [text] [pinyin]; the old one as it was unless Done,
    /// and on a refusing disk, which answers Done too: the app asks `refused`.
    pub fn edit_word(
        &self,
        kind: UserWordKind,
        word: UserWord,
        text: String,
        pinyin: String,
    ) -> Result<WordAdded, TypingError> {
        self.changed(|t| t.edit_word(kind.into(), &word.into(), &text, &pinyin)).map(Into::into)
    }

    /// Adds [text], or blocks it; a blank [pinyin] is the word's own.
    pub fn put_word(&self, text: String, pinyin: String, block: bool) -> Result<WordAdded, TypingError> {
        self.changed(|t| t.put_word(&text, &pinyin, block)).map(Into::into)
    }

    pub fn pinyin_of(&self, text: String) -> Result<Option<String>, TypingError> {
        self.asked(|t| t.pinyin_of(&text))
    }

    pub fn learned_items(&self, list: LearnedList) -> Result<Vec<LearnedItem>, TypingError> {
        self.asked(|t| t.list_items(list.into())).map(|v| v.into_iter().map(Into::into).collect())
    }

    pub fn remove_items(&self, list: LearnedList, items: Vec<LearnedItem>) -> Result<u64, TypingError> {
        let rows: Vec<ItemRow> = items.into_iter().map(Into::into).collect();
        self.changed(|t| t.remove_items(list.into(), &rows)).map(|n| n as u64)
    }

    /// False where there is no record to clear now.
    pub fn clear_learned(&self, all: bool) -> Result<bool, TypingError> {
        // the record rewritten whole or an error, the lists left be: kept, though a list that did not read leaves the
        // store never all saved
        if all { self.changed(|t| t.clear_learned(all)) } else { self.asked(|t| t.clear_learned(all)) }
    }

    /// 清掉最近 ([span] `TenMinutes`, `Hour` or `Today`): none where there is no record to clear now.
    pub fn clear_recent(&self, span: String) -> Result<Option<RecentCleared>, TypingError> {
        let done = self.asked(|t| t.clear_recent(&span))?;
        Ok(done.map(|c| RecentCleared { from_minute: c.from_minute, said: c.said }))
    }

    /// The whole user library as a learning backup at [to]; false where there was nothing in it.
    pub fn export_words(&self, to: String) -> Result<bool, TypingError> {
        self.asked(|t| t.export_words(Path::new(&to))).map(|e| !e.empty)
    }

    /// The file [prepare_words] wrote at [path] of the one named [name], [words] as it said. Full past [MAX_WORDS], as
    /// on Android: the keyboard's memory with them is testWordFilesFull's.
    pub fn import_words(
        &self,
        path: String,
        name: String,
        words: Option<u64>,
        work: Arc<ImportWork>,
    ) -> Result<WordsImported, TypingError> {
        // the record takes a list whole: no 取消 once it is begun
        if !work.0.began(Step::Importing) || !work.0.settle() {
            return Ok(WordsImported::Cancelled);
        }
        let words = words.map(|w| usize::try_from(w).unwrap_or(usize::MAX));
        let (done, dropped) = self.asked(|t| t.import_within(Path::new(&path), &name, words, MAX_WORDS))?;
        Ok(match done {
            ImportDone::Words { imported, added, blocked, unread } => {
                WordsImported::Words { imported, added, blocked, unread }
            }
            ImportDone::Restored => WordsImported::Restored { dropped },
            ImportDone::Unsaved => WordsImported::Unsaved,
            ImportDone::Undropped => WordsImported::Undropped,
            ImportDone::Full => WordsImported::Full,
            ImportDone::Gone => WordsImported::Gone,
        })
    }

    pub fn import_batches(&self) -> Result<Vec<WordBatch>, TypingError> {
        let batches = self.asked(Typist::import_batches)?;
        Ok(batches.into_iter().map(|b| WordBatch { id: b.id, file: b.file, day: b.day, left: b.left }).collect())
    }

    /// How many words went, the user's own staying; undone by [undo_removal](Self::undo_removal).
    pub fn drop_import(&self, batch: WordBatch) -> Result<WordsRemoved, TypingError> {
        let WordBatch { id, file, day, left } = batch;
        self.changed(|t| t.remove_import(&BatchRow { id, file, day, left })).map(Into::into)
    }

    /// [bytes], a user's file, laid over [list].
    pub fn import_common_words(
        &self,
        list: Vec<CommonWordRow>,
        bytes: Vec<u8>,
    ) -> Result<CommonWordsImport, TypingError> {
        let list: Vec<CommonWord> = list.into_iter().map(Into::into).collect();
        let made = self.typist().import_common_words(&list, &bytes).map_err(failed)?;
        let line = |(line, text, problem): (usize, String, &str)| SkippedLine {
            line: line as u64,
            text,
            problem: problem.to_string(),
        };
        Ok(CommonWordsImport {
            list: made.list.into_iter().map(Into::into).collect(),
            added: made.added as u64,
            updated: made.updated as u64,
            skipped: made.skipped.into_iter().map(line).collect(),
            full: made.full,
            passed: made.passed as u64,
        })
    }

    /// 生僻字屏蔽's page over its [file]'s text; nil where the levels are not there. It outlasts this engine.
    pub fn rare_chars(&self, file: String) -> Result<Option<Arc<RareChars>>, TypingError> {
        let page = self.asked(|t| t.rare_page(&file))?;
        Ok(page.map(|p| Arc::new(RareChars { page: Mutex::new(p) })))
    }
}

/// Whether [path] is a backup of the learned words, by its first bytes: not one of 备份全部's.
#[uniffi::export]
pub fn is_learning_backup(path: String) -> bool {
    let mut head = Vec::new();
    let read = File::open(&path).and_then(|f| f.take(64).read_to_end(&mut head));
    read.is_ok() && learn_backup::is_backup(&head)
}

/// Reads the picked [path], named [name], through and writes [out] for [Keyboard::import_words]; throws Failed saying
/// why not, as Android's page does; nil once cancelled.
#[uniffi::export]
pub fn prepare_words(
    path: String,
    name: String,
    out: String,
    work: Arc<ImportWork>,
) -> Result<Option<WordFile>, TypingError> {
    let read = File::open(&path)
        .map_err(Refusal::Io)
        .and_then(|mut f| word_files::prepare_told(&mut f, &name, Path::new(&out), &work.0));
    let read = match read {
        Err(Refusal::Cancelled) => return Ok(None),
        read => read.map_err(|r| failed(refusal(&r)))?,
    };
    Ok(Some(match read {
        Prepared::Backup { made } => WordFile { words: None, unread: 0, made: made.map_or(0, |(at, _)| at) },
        Prepared::Words { words, detected } => WordFile {
            words: Some(words as u64),
            unread: detected.map_or(0, |d| u64::try_from(d.unread).unwrap_or(0)),
            made: 0,
        },
    }))
}

fn refusal(r: &Refusal) -> String {
    let reason = match r {
        Refusal::Backup => return "不是本输入法的备份".into(),
        Refusal::Words => return "这个词库太大，用户词库放不下".into(),
        Refusal::Cancelled => return "已取消".into(),
        Refusal::Io(e) => return format!("没能读出文件：{e}"),
        Refusal::Format(Reason::Encoding) => "文件不是 UTF-8 或 GBK 文本",
        Refusal::Format(Reason::Binary) => "这不是文本文件",
        Refusal::Format(Reason::NoWords) => "里面没有一行是词和拼音",
        Refusal::Format(Reason::TooLarge) => "文件太大，导入不了这么大的这类文件",
        Refusal::Format(_) => "太多行读不出词和拼音",
    };
    format!("格式不支持：{reason}")
}

/// A custom phrase: [order] its place among the candidates from 1, negative while off.
#[derive(Clone, uniffi::Record)]
pub struct CustomPhrase {
    pub key: String,
    pub order: i32,
    pub value: String,
}

impl From<PhraseLine> for CustomPhrase {
    fn from(p: PhraseLine) -> Self {
        CustomPhrase { key: p.key, order: p.order, value: p.value }
    }
}

impl From<CustomPhrase> for PhraseLine {
    fn from(p: CustomPhrase) -> Self {
        PhraseLine { key: p.key, order: p.order, value: p.value }
    }
}

// throws nothing of its own: where it may not, Swift ends the app at a panic, and the text is the user's
#[uniffi::export]
pub fn phrases_of(text: String) -> Result<Vec<CustomPhrase>, TypingError> {
    Ok(youmo_typist::typist::phrases_of(&text).into_iter().map(Into::into).collect())
}

#[uniffi::export]
pub fn phrases_text(list: Vec<CustomPhrase>) -> String {
    let lines: Vec<PhraseLine> = list.into_iter().map(Into::into).collect();
    youmo_typist::typist::phrases_text(&lines)
}

/// [phrases::PhraseImport], [list] then whole.
#[derive(uniffi::Record)]
pub struct PhrasesImport {
    pub list: Vec<CustomPhrase>,
    pub added: u64,
    pub over: u64,
}

/// [bytes], a user's file, added to [list].
#[uniffi::export]
pub fn import_phrases(list: Vec<CustomPhrase>, bytes: Vec<u8>) -> Result<PhrasesImport, TypingError> {
    let mut list: Vec<PhraseLine> = list.into_iter().map(Into::into).collect();
    let made = phrases::import_phrases(&list, &bytes).map_err(failed)?;
    let added = made.added.len() as u64;
    list.extend(made.added);
    Ok(PhrasesImport { list: list.into_iter().map(Into::into).collect(), added, over: made.over as u64 })
}

/// What of [typed] in a phrase's 输入码 is kept.
#[uniffi::export]
pub fn phrase_key_typed(typed: String) -> String {
    CustomPhrases::key_typed(&typed)
}

#[uniffi::export]
pub fn max_phrases() -> u64 {
    phrases::MAX_PHRASES as u64
}

/// nil for a later version's file, which is neither shown nor written over.
#[uniffi::export]
pub fn common_words_of(text: String) -> Result<Option<Vec<CommonWordRow>>, TypingError> {
    Ok(common_words::common_words_of(&text).map(|v| v.into_iter().map(Into::into).collect()))
}

/// The dialog's fields as a word; throws Failed with `CommonWords.Problem`'s name.
#[uniffi::export]
pub fn common_word(text: String, pinyin: String, replacements: Vec<String>) -> Result<CommonWordRow, TypingError> {
    common_words::common_word(&text, &pinyin, &replacements).map(Into::into).map_err(|p| failed(p.to_string()))
}

/// [list] as the file, [file]'s lines that are no words kept.
#[uniffi::export]
pub fn common_words_text(list: Vec<CommonWordRow>, file: String) -> Result<String, TypingError> {
    let list: Vec<CommonWord> = list.into_iter().map(Into::into).collect();
    common_words::common_words_text(&list, &file).map_err(|_| failed("这个版本改不了这份常用词".to_string()))
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, uniffi::Enum)]
pub enum RareLevel {
    Ext,
    L3,
    Trad,
    Out,
}

impl From<RareLevel> for Level {
    fn from(l: RareLevel) -> Self {
        match l {
            RareLevel::Ext => Level::Ext,
            RareLevel::L3 => Level::L3,
            RareLevel::Trad => Level::Trad,
            RareLevel::Out => Level::Out,
        }
    }
}

// the page has these four alone
fn rare_level(l: Level) -> RareLevel {
    match l {
        Level::Ext => RareLevel::Ext,
        Level::L3 => RareLevel::L3,
        Level::Trad => RareLevel::Trad,
        _ => RareLevel::Out,
    }
}

/// A group as its card shows it.
#[derive(uniffi::Record)]
pub struct RareGroup {
    pub level: RareLevel,
    pub total: u64,
    pub held: u64,
    pub unread: u64,
    pub undrawn: u64,
}

/// The cells under one letter, or in a search under a group's name and the letter.
#[derive(uniffi::Record)]
pub struct RareSection {
    pub level: Option<RareLevel>,
    pub letter: String,
    pub cells: Vec<RareCell>,
}

#[derive(Clone, uniffi::Record)]
pub struct RareCell {
    pub id: u32,
    pub text: String,
    pub pinyin: String,
}

#[derive(uniffi::Enum)]
pub enum RareFound {
    Cells { sections: Vec<RareSection> },
    Common { text: String },
    NotOurs { text: String },
    NoCell { text: String, level: RareLevel },
}

#[derive(uniffi::Object)]
pub struct RareChars {
    page: Mutex<RarePage>,
}

impl RareChars {
    fn page(&self) -> MutexGuard<'_, RarePage> {
        self.page.lock().unwrap_or_else(|p| p.into_inner())
    }
}

fn sections(page: &RarePage, rows: Vec<Row>) -> Vec<RareSection> {
    let mut out: Vec<RareSection> = Vec::new();
    let mut level = None;
    for row in rows {
        match row {
            Row::Head(l, _) => level = Some(rare_level(l)),
            Row::Letter(l) => out.push(RareSection { level, letter: char::from(l).to_string(), cells: Vec::new() }),
            Row::Cell(i) => {
                if let (Some(s), Some((text, readings))) = (out.last_mut(), page.cell(i)) {
                    s.cells.push(RareCell { id: i as u32, text, pinyin: readings.join(" ") });
                }
            }
        }
    }
    out
}

#[uniffi::export]
impl RareChars {
    pub fn on(&self) -> bool {
        self.page().on()
    }

    /// A later version's file: shown as off, nothing may change.
    pub fn newer(&self) -> bool {
        self.page().newer()
    }

    pub fn held_count(&self) -> u64 {
        self.page().held_count() as u64
    }

    pub fn can_undo(&self) -> bool {
        self.page().can_undo()
    }

    pub fn groups(&self) -> Vec<RareGroup> {
        let page = self.page();
        page.groups()
            .into_iter()
            .map(|g| RareGroup {
                level: rare_level(g.level),
                total: g.total as u64,
                held: g.held as u64,
                unread: g.unread as u64,
                undrawn: g.undrawn as u64,
            })
            .collect()
    }

    /// Every character shown, for the phone to say by place which it cannot draw ([RareChars::set_undrawn]).
    pub fn chars(&self) -> Vec<String> {
        self.page().chars()
    }

    pub fn set_undrawn(&self, places: Vec<u32>) {
        let places: Vec<usize> = places.into_iter().map(|p| p as usize).collect();
        self.page().set_undrawn(&places);
    }

    /// A group card's few, the same till [RareChars::set_undrawn].
    pub fn samples(&self, level: RareLevel) -> Vec<String> {
        self.page().samples(level.into())
    }

    /// 1 at each cell's id held now: a page asks for its cells once and for this after each step.
    pub fn held(&self) -> Vec<u8> {
        let page = self.page();
        (0..page.size()).map(|i| u8::from(page.held(i))).collect()
    }

    pub fn cells(&self, level: RareLevel) -> Vec<RareSection> {
        let page = self.page();
        sections(&page, page.rows(level.into()))
    }

    pub fn search(&self, query: String) -> Result<RareFound, TypingError> {
        let page = self.page();
        Ok(match page.search(&query).map_err(failed)? {
            Search::Rows(rows) => RareFound::Cells { sections: sections(&page, rows) },
            Search::Common(text) => RareFound::Common { text },
            Search::NotOurs(text) => RareFound::NotOurs { text },
            Search::NoCell(text, level) => RareFound::NoCell { text, level: rare_level(level) },
        })
    }

    pub fn set_on(&self, on: bool) -> Result<(), TypingError> {
        self.page().set_on(on).map_err(failed)
    }

    pub fn set(&self, cells: Vec<u32>, held: bool) -> Result<(), TypingError> {
        let cells: Vec<usize> = cells.into_iter().map(|c| c as usize).collect();
        self.page().set(&cells, held).map_err(failed)
    }

    /// A group's box pressed: held whole, or let through where it was.
    pub fn check_group(&self, level: RareLevel) -> Result<(), TypingError> {
        self.page().check_group(level.into()).map_err(failed)
    }

    /// 恢复默认.
    pub fn restore_defaults(&self) -> Result<(), TypingError> {
        self.page().reset().map_err(failed)
    }

    pub fn undo(&self) -> bool {
        self.page().undo()
    }

    /// The characters of [text] held, each once.
    pub fn held_in(&self, text: String) -> Result<Vec<String>, TypingError> {
        self.page().held_in(&text).map_err(failed)
    }

    /// 放行 on a word page: [chars] let through.
    pub fn allow(&self, chars: Vec<String>) -> Result<(), TypingError> {
        self.page().allow(&chars).map_err(failed)
    }

    /// The changes not saved laid over [file], the file as it is now; nil for none. Once it is written,
    /// [RareChars::saved] with it and [sent].
    pub fn unsaved(&self, file: String) -> Result<Option<RareUnsaved>, TypingError> {
        let mut page = self.page();
        let sent = page.changes() as u64;
        if sent == 0 {
            return Ok(None);
        }
        page.updated(&file).map(|text| Some(RareUnsaved { text, sent })).map_err(failed)
    }

    pub fn saved(&self, text: String, sent: u64) -> Result<(), TypingError> {
        self.page().saved(&text, usize::try_from(sent).unwrap_or(usize::MAX)).map_err(failed)
    }
}

/// A file's new text, with the [sent] changes it has.
#[derive(uniffi::Record)]
pub struct RareUnsaved {
    pub text: String,
    pub sent: u64,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings_door::{SettingValue, engine_options};
    use std::collections::HashMap;
    use std::fs::Permissions;
    use std::os::unix::fs::PermissionsExt;
    use std::path::PathBuf;
    use youmo_pack::testing::scratch;

    fn data(name: &str) -> PathBuf {
        let dir = scratch(name);
        std::fs::create_dir_all(dir.join("engine")).unwrap();
        let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../parity/fixture.data");
        std::fs::copy(fixture, dir.join("engine/pinyin.data")).unwrap();
        dir
    }

    fn opened(data: &Path, user: &Path) -> Result<Arc<Keyboard>, String> {
        let path = |p: &Path| p.to_string_lossy().into_owned();
        Keyboard::on_store(path(data), path(user), 0, 0, false, None).map_err(|e| e.to_string())
    }

    #[test]
    fn a_word_list_cancelled_before_it_is_begun_is_not_imported() {
        let data = data("import-cancelled");
        let user = data.join("user");
        std::fs::create_dir_all(&user).unwrap();
        let k = opened(&data, &user).unwrap();
        let (list, out) = (data.join("a.txt"), data.join("a.lines"));
        std::fs::write(&list, "莫猴饼\tmo hou bing\t10\n").unwrap();
        let path = |p: &Path| p.to_string_lossy().into_owned();
        let read = |work| prepare_words(path(&list), "a.txt".into(), path(&out), work);
        let words = read(ImportWork::new()).unwrap().unwrap().words;
        let work = ImportWork::new();
        work.cancel();
        assert!(read(work.clone()).unwrap().is_none());
        let import = |work| k.import_words(path(&out), "a.txt".into(), words, work).unwrap();
        assert!(matches!(import(work), WordsImported::Cancelled));
        assert_eq!(k.import_batches().unwrap().len(), 0);
        let work = ImportWork::new();
        assert!(matches!(import(work.clone()), WordsImported::Words { imported: 1, .. }));
        assert!(!work.cancel(), "in the record by now");
    }

    #[test]
    fn a_word_page_opens_on_a_store_that_keeps_alone() {
        let data = data("on-store");
        let user = data.join("user");
        let k = opened(&data, &user).unwrap();
        assert!(matches!(k.put_word("你泥".into(), "ni ni".into(), false), Ok(WordAdded::Done)));
        assert_eq!(k.user_words(UserWordKind::Added).unwrap().len(), 1);
        assert!(k.close(5000).unwrap());
        // a directory that cannot be made, and a record that does not open
        std::fs::write(data.join("file"), b"").unwrap();
        std::fs::create_dir_all(data.join("record/learn.log/x")).unwrap();
        for user in ["file/user", "record"] {
            let refused = opened(&data, &data.join(user)).err().unwrap();
            assert!(refused.starts_with("词库现在打不开"), "{user}: {refused}");
        }
        // a list that did not read is not listed as empty, and 全部清空 deletes it
        let mode = |m| std::fs::set_permissions(user.join("words.added"), Permissions::from_mode(m)).unwrap();
        mode(0o000);
        // room would not help it
        assert_eq!(opened(&data, &user).err().unwrap(), UNREAD);
        let path = |p: &Path| p.to_string_lossy().into_owned();
        let clearing = || Keyboard::on_store(path(&data), path(&user), 0, 0, true, None).unwrap();
        // 清空学到的 leaves the lists be
        let k = clearing();
        assert!(k.clear_learned(false).unwrap() && k.close(5000).unwrap());
        let k = clearing();
        assert!(k.clear_learned(true).unwrap() && k.close(5000).unwrap());
        assert!(opened(&data, &user).unwrap().user_words(UserWordKind::Added).unwrap().is_empty());
    }

    // else a word with a character held back neither says so nor offers to let it through
    #[test]
    fn a_word_page_with_the_keyboards_files_knows_the_characters_held_back() {
        let data = data("store-levels");
        let (user, assets) = (data.join("user"), data.join("assets"));
        std::fs::create_dir_all(&assets).unwrap();
        let levels = Path::new(env!("CARGO_MANIFEST_DIR")).join("../parity/user/rare-levels.data");
        std::fs::copy(levels, assets.join("charlevels.data")).unwrap();
        let path = |p: &Path| p.to_string_lossy().into_owned();
        let page = |assets: Option<String>| {
            let k = Keyboard::on_store(path(&data), path(&user), 0, 0, false, assets).unwrap();
            let page = k.rare_chars(String::new()).unwrap();
            assert!(k.close(5000).unwrap());
            page.is_some()
        };
        assert!(page(Some(path(&assets))) && !page(None));
    }

    // the word pages and the keyboard's first keys come before the settings: 0.7.3's table firsts go by the stored
    // 调频 alone, whenever it is told
    #[test]
    fn an_old_table_first_stays_till_the_stored_settings_are_told() {
        use youmo_engine::learn::testing::{firsts_in, record_of_073};
        let data = data("old-order");
        let user = data.join("user");
        record_of_073(&user);
        let k = opened(&data, &user).unwrap();
        k.user_words(UserWordKind::Learned).unwrap();
        assert!(k.close(5000).unwrap());
        let cloud = Some("云".to_string());
        assert_eq!(firsts_in(&user), (cloud.clone(), None, false));
        let k = opened(&data, &user).unwrap();
        k.user_words(UserWordKind::Learned).unwrap();
        // as KeyboardSettings tells it: what is stored, by the engine's keys
        let stored = HashMap::from([("Wubi/OrderPolicy".to_string(), SettingValue::Text { text: "Freq".into() })]);
        k.set_options("HIGH".into(), engine_options(stored)).unwrap();
        assert!(k.close(5000).unwrap());
        assert_eq!(firsts_in(&user), (None, cloud, true));
    }

    #[test]
    fn the_bar_clears_the_recent_by_its_spans() {
        let data = data("clear-recent");
        let k = opened(&data, &data.join("user")).unwrap();
        for span in ["TenMinutes", "Hour", "Today"] {
            assert_eq!(k.clear_recent(span.into()).unwrap().unwrap().said, "已清掉", "{span}");
        }
        assert!(k.clear_recent("Week".into()).is_err());
    }

    #[test]
    fn a_change_that_is_not_on_the_disk_fails() {
        let data = data("not-kept");
        std::fs::create_dir_all(data.join("user/words.added.new/x")).unwrap();
        let k = opened(&data, &data.join("user")).unwrap();
        let put = k.put_word("你泥".into(), "ni ni".into(), false).err().unwrap();
        assert!(put.to_string().starts_with("没全存下"), "{put}");
    }
}
