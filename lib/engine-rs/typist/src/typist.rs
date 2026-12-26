//! A keyboard's typing through the host Android runs (`RustHost`, [crate::host]) over the binding's engine: the input
//! method's keys in, what the field and the bar show out, so the platform side only draws and applies; each binding
//! (N-API, UniFFI) only converts.

use crate::address_backups;
use crate::fonts::Lacking;
use crate::host::{self, BULK, PAGED, UserFiles};
use crate::menu::{Held, table_name};
use crate::opener::Stamp;
use crate::touch::Tap;
use std::collections::{HashSet, VecDeque};
use std::ffi::OsString;
use std::fs::{File, OpenOptions, TryLockError};
use std::io::ErrorKind as IoKind;
use std::os::fd::IntoRawFd;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock, RwLock, Weak};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use youmo_board::clipboard_search::ClipboardSearch;
use youmo_engine::handwriting::InkReading;
use youmo_engine::learn::Code;
pub use youmo_engine::learn::control::TakenBack;
use youmo_engine::learn::record::kinds;
use youmo_engine::phrase::{CommonWords, CustomPhrases, Phrase};
use youmo_engine::pinyin::{Fuzzy, NineKeyLetters, ZhuyinKeys};
use youmo_engine::runtime::assets::files::PINYIN_DATA;
use youmo_engine::runtime::keyboard::{GLIDE, INK, event};
use youmo_engine::runtime::learning_ops::shown_keys;
use youmo_engine::runtime::settings::ModelLevel;
use youmo_engine::runtime::shelf::{self, TABLE_DIR};
use youmo_engine::runtime::{im, keyboard};
use youmo_engine::session::Action;
use youmo_engine::stroke::FilterAct;
use youmo_engine::stroke::aux_code::AuxScheme;
use youmo_engine::stroke::{StrokeKeys, Strokes, lookup::BLOCK_TABLE};
use youmo_engine::text::{lossy, u16s};
use youmo_engine::user::word_lists;
use youmo_engine_ffi::{
    AddressData, EngineError, EngineListener, ErrorKind, Opened, RsAction, RsAdditions, RsCandidateEntry, RsGlideKey,
    RsGlidePath, RsHostEvent, RsHostOut, RsLearningOp, RsLearningResult, RsListed, RsListedItem, RsNineKeys,
    RsPlatformFacts, RsQuickPhraseFound, RsRetyping, RsSameCode, RsSpan, RsStart, RsUserWord, RsUserWordKind,
    RustEngine, RustHost, Time, Utf16,
};
use youmo_host::engine_options::{AUTO_SELECT, EngineOptions, FUZZY, MODEL_LEVEL, ModelChoice, TOP_ON_NEXT, TRUE};
use youmo_host::host_core::HostSetup;
use youmo_host::ini::ConfigTree;
use youmo_host::input_context::Capability;
use youmo_host::key::{KeyStates, KeySyms};
use youmo_pack::DataSource;

const KEPT_LOGS: usize = 200;
// the typist's one input context
pub(crate) const CONTEXT: i32 = 1;

/// How bad a message is, as the system log has it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Debug,
    Info,
    Warn,
    Error,
}

/// Where every message goes as it comes, besides the lines [Typist::take_logs] hands out: the system log. [class] says
/// what happened and is never typed text; [message] may quote what was typed.
pub type Sink = fn(level: Level, class: &str, message: &str);

static SINK: OnceLock<Sink> = OnceLock::new();

/// Sets the [Sink] for every engine of the process; the first set stays.
pub fn set_sink(sink: Sink) {
    let _ = SINK.set(sink);
}

/// A message to the [Sink] alone, from what has no engine to keep it (the scene's caught panics).
pub fn to_sink(level: Level, class: &str, message: &str) {
    if let Some(sink) = SINK.get() {
        sink(level, class, message);
    }
}

/// The engine's files from a pack or a directory; the rest of what it asks answered as a keyboard with no settings
/// pages would: its messages to the [Sink] and kept for a debug page.
pub struct PackListener {
    pub(crate) source: DataSource,
    offset_ms: AtomicI32,
    logs: Mutex<VecDeque<String>>,
    // the user's lists not written ([ErrorKind::Unsaved]), so far
    pub(crate) unsaved: AtomicUsize,
    // learning set aside unread since the last take ([ErrorKind::KeptAside])
    pub(crate) kept_aside: AtomicUsize,
    // something learned or a list refused by the disk since the last take
    pub(crate) unkept: AtomicBool,
    // what the device's fonts lack, none till told ([Fonts::lack](crate::fonts::Fonts::lack))
    pub(crate) lacking: RwLock<Lacking>,
    // whose address book rides in the backups ([address_backups]); none on memory alone
    pub(crate) user_dir: Option<PathBuf>,
    lists: Mutex<OwnLists>,
}

/// The user's own lists that a held candidate can be taken out of, files of the app's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UserList {
    /// 自定义短语
    Phrases,
    /// 常用词
    CommonWords,
}

/// Writes a list changed from one text to another, over its file as it is now.
pub type SaveList = Box<dyn Fn(UserList, &str, &str) -> std::io::Result<()> + Send>;

// how they are written, and each list's text as the file last had it from here
#[derive(Default)]
struct OwnLists {
    save: Option<SaveList>,
    refused: usize,
    phrases: String,
    common_words: String,
}

/// [mine]'s changes since [base] over [theirs], each the file's text; None for a later version's, not to be saved over.
pub fn list_merged(list: UserList, base: &str, mine: &str, theirs: &str) -> Option<String> {
    if list == UserList::Phrases {
        let of = CustomPhrases::parse;
        return Some(CustomPhrases::format(&CustomPhrases::merged(&of(base), &of(mine), &of(theirs)).all()));
    }
    let of = |text: &str| CommonWords::parse(text, &|_| Default::default()).words;
    let theirs = of(theirs);
    (!theirs.newer).then(|| CommonWords::merged(&of(base), &of(mine), &theirs).format())
}

impl PackListener {
    // false, and nothing changed, where it is not written: the word stays in the list, to be tried again
    fn save_list(&self, list: UserList, mine: String) -> bool {
        let mut own = self.lists.lock().unwrap_or_else(|p| p.into_inner());
        let base = if list == UserList::Phrases { &own.phrases } else { &own.common_words };
        let saved = match &own.save {
            Some(save) => save(list, base, &mine),
            None => Err(std::io::ErrorKind::PermissionDenied.into()),
        };
        if let Err(e) = saved {
            own.refused += 1;
            self.keep(Level::Error, "a list not saved", &format!("{:?}", e.kind()));
            return false;
        }
        *(if list == UserList::Phrases { &mut own.phrases } else { &mut own.common_words }) = mine;
        true
    }

    /// How many changes of the user's own lists were not written.
    pub(crate) fn lists_refused(&self) -> usize {
        self.lists.lock().unwrap_or_else(|p| p.into_inner()).refused
    }

    fn told_lists(&self, phrases: &str, common_words: &str) {
        let mut own = self.lists.lock().unwrap_or_else(|p| p.into_inner());
        (own.phrases, own.common_words) = (phrases.to_string(), common_words.to_string());
    }

    pub(crate) fn keep(&self, level: Level, class: &str, message: &str) {
        if let Some(sink) = SINK.get() {
            sink(level, class, message);
        }
        let mut logs = self.logs.lock().unwrap_or_else(|p| p.into_inner());
        if logs.len() == KEPT_LOGS {
            logs.pop_front();
        }
        logs.push_back(if message.is_empty() { class.to_string() } else { format!("{class}: {message}") });
    }
}

impl EngineListener for PackListener {
    fn open(&self, path: String) -> Opened {
        match self.source.open_region(&path) {
            Ok((f, r)) => Opened::Region { fd: f.into_raw_fd(), offset: r.offset, length: r.length },
            Err(e) => Opened::Missing { message: e.to_string() },
        }
    }

    fn on_error(&self, kind: ErrorKind, message: String) {
        if kind == ErrorKind::Unsaved {
            self.unsaved.fetch_add(1, Ordering::Relaxed);
            self.unkept.store(true, Ordering::Relaxed);
        }
        if kind == ErrorKind::KeptAside {
            self.kept_aside.fetch_add(1, Ordering::Relaxed);
        }
        self.keep(Level::Error, &format!("error {kind:?}"), &message);
    }

    fn unkept(&self) {
        self.unkept.store(true, Ordering::Relaxed);
        self.keep(Level::Warn, "learning not kept", "");
    }

    fn shows(&self, text: String, emoji: bool) -> bool {
        self.lacking.read().unwrap_or_else(|p| p.into_inner()).draws(&text, emoji)
    }

    fn now(&self) -> i64 {
        now_ms()
    }

    fn offset(&self, _at: i64) -> i32 {
        self.offset_ms.load(Ordering::Relaxed)
    }

    fn save_phrases(&self, text: String) -> bool {
        self.save_list(UserList::Phrases, text)
    }

    fn save_common_words(&self, text: String) -> bool {
        self.save_list(UserList::CommonWords, text)
    }

    fn dictionary_pending(&self) -> bool {
        false
    }

    fn merged_unreadable(&self) {}

    fn addresses(&self) -> Option<AddressData> {
        address_backups::data(self.user_dir.as_deref())
    }

    fn put_addresses(&self, data: AddressData, merge: bool) {
        address_backups::put(self.user_dir.as_deref(), &data, merge);
    }

    fn log(&self, level: i32, message: String) {
        let level = match level {
            ..=0 => Level::Debug,
            1 => Level::Info,
            2 => Level::Warn,
            _ => Level::Error,
        };
        self.keep(level, "engine", &message);
    }
}

fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

/// A key of the first build's keyboard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    /// A letter, digit or mark as typed.
    Char(char),
    /// A digit as a keypad's: while typing it picks that candidate, else it is the digit; never a nine keys' letter key.
    Keypad(char),
    /// One of the two chosen by a swipe or a long press: Chinese types it as it is, what is typed going in first
    /// ([`KeyStates::PICKED`]).
    Picked {
        c: char,
        keypad: bool,
    },
    Space,
    Backspace,
    Enter,
    PageUp,
    PageDown,
    /// The cursor in what is typed.
    Left,
    Right,
    /// 笔画筛选's, one of `hspnz`.
    Stroke(char),
    /// 展开候选's bar's.
    Filter(FilterAct),
}

impl Key {
    /// A key by the name the keyboard sends: a single character as itself, else `space`, `backspace`, `enter`,
    /// `pageUp`, `pageDown`, `left`, `right`, `stroke:<h s p n z>`, or `keypad:<digit>` (as a key's list names it);
    /// `picked:` before a character or a keypad's digit a swipe or a long press chose;
    /// 展开候选's bar's `filter:stroke:<h s p n z>`, `filter:tone:<1-4>`, `filter:singles:<on off>`, `filter:clear`; the
    /// candidate bar's 形 `filter:aux`.
    pub fn named(name: &str) -> Option<Key> {
        let mut chars = name.chars();
        if let (Some(c), None) = (chars.next(), chars.next()) {
            return Some(Key::Char(c));
        }
        if let Some(picked) = name.strip_prefix("picked:") {
            return match Key::named(picked) {
                Some(Key::Char(c)) => Some(Key::Picked { c, keypad: false }),
                Some(Key::Keypad(c)) => Some(Key::Picked { c, keypad: true }),
                _ => None,
            };
        }
        if let Some(digit) = name.strip_prefix("keypad:") {
            let mut chars = digit.chars();
            return chars.next().filter(|c| c.is_ascii_digit() && chars.next().is_none()).map(Key::Keypad);
        }
        if let Some(stroke) = name.strip_prefix("stroke:") {
            let mut chars = stroke.chars();
            return chars.next().filter(|&c| "hspnz".contains(c) && chars.next().is_none()).map(Key::Stroke);
        }
        if let Some(act) = name.strip_prefix("filter:") {
            return filter_named(act).map(Key::Filter);
        }
        match name {
            "space" => Some(Key::Space),
            "backspace" => Some(Key::Backspace),
            "enter" => Some(Key::Enter),
            "pageUp" => Some(Key::PageUp),
            "pageDown" => Some(Key::PageDown),
            "left" => Some(Key::Left),
            "right" => Some(Key::Right),
            _ => None,
        }
    }
}

impl Key {
    fn sym(self) -> i32 {
        match self {
            Key::Char(c) | Key::Picked { c, keypad: false } => KeySyms::from_unicode(c as i32),
            Key::Keypad(c) | Key::Picked { c, .. } => KeySyms::KP_0 + c.to_digit(10).map_or(0, |d| d as i32),
            Key::Space => KeySyms::SPACE,
            Key::Backspace => KeySyms::BACKSPACE,
            Key::Enter => KeySyms::RETURN,
            Key::PageUp => KeySyms::PAGE_UP,
            Key::PageDown => KeySyms::PAGE_DOWN,
            Key::Left => KeySyms::LEFT,
            Key::Right => KeySyms::RIGHT,
            Key::Stroke(c) => KeySyms::from_unicode(keyboard::stroke_key(c as u16)),
            Key::Filter(act) => KeySyms::from_unicode(keyboard::filter_key(act)),
        }
    }
}

fn filter_named(name: &str) -> Option<FilterAct> {
    let one = |s: &str| {
        let mut chars = s.chars();
        chars.next().filter(|_| chars.next().is_none())
    };
    if let Some(stroke) = name.strip_prefix("stroke:") {
        return one(stroke).filter(|&c| "hspnz".contains(c)).map(|c| FilterAct::Stroke(c as u16));
    }
    if let Some(tone) = name.strip_prefix("tone:") {
        return one(tone)
            .and_then(|c| c.to_digit(10))
            .filter(|&t| (1..=4).contains(&t))
            .map(|t| FilterAct::Tone(t as i32));
    }
    match name {
        "singles:on" => Some(FilterAct::Singles(true)),
        "singles:off" => Some(FilterAct::Singles(false)),
        "clear" => Some(FilterAct::Clear),
        "aux" => Some(FilterAct::Aux),
        _ => None,
    }
}

// the host's input method for [method]: the nine keys' codes are read by pinyin
pub(crate) fn in_host(method: &str) -> &str {
    if method == im::T9 { im::PINYIN } else { method }
}

fn has_table(source: &DataSource, im: &str) -> bool {
    shelf::table_method(im).is_some_and(|m| source.find(&format!("{TABLE_DIR}/{}", m.file)).is_ok())
}

fn has_wubi98(source: &DataSource) -> bool {
    has_table(source, im::WUBI98) && has_table(source, im::WUBI_PINYIN98)
}

/// A toggle of the status area ([Typist::toggles]); [label] as its button shows it now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Toggle {
    pub id: i32,
    pub name: String,
    pub label: String,
    pub on: bool,
}

/// Some of the candidates, a column each; `readings` and `hints` empty where none has one.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WordPage {
    pub words: Vec<String>,
    pub readings: Vec<Vec<String>>,
    pub hints: Vec<String>,
    /// Those of variables, which [words] names as they were listed.
    pub live: Vec<LiveWord>,
}

/// What the [index]th of a list's words says now, and the variables text it is filled in from.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LiveWord {
    pub index: i32,
    pub text: String,
    pub template: String,
}

impl WordPage {
    pub(crate) fn of(candidates: &[RsCandidateEntry]) -> Self {
        let read = candidates.iter().any(|c| !c.readings.is_empty());
        let noted = candidates.iter().any(|c| !c.comment.0.is_empty());
        WordPage {
            words: candidates.iter().map(|c| c.text.lossy()).collect(),
            readings: candidates
                .iter()
                .filter(|_| read)
                .map(|c| c.readings.iter().map(|r| r.lossy()).collect())
                .collect(),
            hints: candidates.iter().filter(|_| noted).map(|c| c.comment.lossy()).collect(),
            live: (0..)
                .zip(candidates)
                .filter_map(|(index, c)| {
                    let now = c.now.as_ref()?;
                    Some(LiveWord { index, text: now.text.lossy(), template: now.template.clone() })
                })
                .collect(),
        }
    }
}

/// What one key or pick does: first delete [delete_before] code points before the cursor (Android deletes them with
/// deleteSurroundingTextInCodePoints; a host counting otherwise converts), then insert [commit]; then
/// show [preedit] in the field (or the bar) and [candidates] in the bar. [handed_back]: the engine left the key, so
/// after that the keyboard does what the key does in the field by itself (Enter: the field's action; Backspace:
/// deletes the character before the cursor), as Android hands the key to the app once the snapshot is shown.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Reply {
    pub commit: String,
    pub delete_before: i32,
    pub preedit: String,
    /// Where the cursor is in [preedit], in UTF-16 units.
    pub preedit_cursor: i32,
    /// The syllables of [preedit] a tap lists, each its first and last place one after another, and which is listed, -1
    /// for none.
    pub code_syllables: Vec<i32>,
    pub syllable_listed: i32,
    /// The places of [preedit] read as other keys than typed, each its first and last one after another.
    pub corrected: Vec<i32>,
    pub candidates: Vec<String>,
    pub predicting: bool,
    pub has_previous_page: bool,
    pub has_next_page: bool,
    pub handed_back: bool,
    /// The nine keys' syllables offered for what is typed, and the list's id their picks name ([syllable]).
    pub syllables: Vec<String>,
    pub syllables_id: i32,
    /// [syllables] as a screen reader says them where that is not as shown (a key's letter as 字母 A); empty: as shown.
    pub syllables_said: Vec<String>,
    /// Beside each of [candidates] (a table's keys still to press), empty for none; as many, or none at all.
    pub hints: Vec<String>,
    /// One per code point of each of [candidates] (候选词注音, or a hint's reading), empty for none; none at all when no
    /// candidate has any.
    pub readings: Vec<Vec<String>>,
    /// Those of [candidates] of variables: what each says now. A pick gives back the text of [candidates].
    pub live: Vec<LiveWord>,
    /// Characters the cursor goes back by once [commit] is in: between a pair typed together.
    pub cursor_back: i32,
    /// Before [preedit] on the code row: quick input's or Unicode input's name and hint, a table's 拼.
    pub aux: String,
    /// Quick input is open: [candidates] are its entries.
    pub quick_phrase: bool,
    /// A notice to show ("summary: body"), empty for none.
    pub tip: String,
    /// Quick input's ＋添加 was picked: the platform opens its card.
    pub add_phrase: bool,
    /// After [Typist::show_whole_list]: how many candidates there are, [candidates] the first 16 at most; -1 not counted,
    /// more than these.
    pub total: i32,
    /// The one space commits, drawn as the first, its place in [candidates]' list; -1 none, as for the first [lead_in] ms.
    pub lead: i32,
    pub lead_in: i64,
    /// A page's highlighted candidate (fcitx's cursor), its place on the page; -1 for the whole list.
    pub page_cursor: i32,
    /// The page asks to be laid out top to bottom (fcitx's layout hint: Unicode input's).
    pub vertical: bool,
    /// 展开候选's bar: lone characters only, as the engine lists them.
    pub singles_only: bool,
    /// The candidate bar's 形: shown, and lit (an aux code being typed).
    pub aux_code_offered: bool,
    pub aux_code_on: bool,
    /// [preedit] is written over the keys, not typed.
    pub inking: bool,
}

/// The nine keys' [digit] as the engine reads it while typing pinyin by them (a plain digit picks a candidate).
pub fn nine_key(digit: u32) -> Option<char> {
    use youmo_engine::runtime::keyboard::PINYIN_NINE;
    (digit <= 9).then(|| char::from_u32(PINYIN_NINE.0 as u32 + digit)).flatten()
}

/// 笔画's screen key by its layout's name (`h`, `s`, `p`, `n`, `z`, `any`, `split`, `clear`, `zero`), as a key.
pub fn stroke_key(name: &str) -> Option<char> {
    use youmo_engine::runtime::keyboard::{STROKE_KEYS, STROKE_ZERO};
    let code = match ["h", "s", "p", "n", "z", "any", "split", "clear"].iter().position(|n| *n == name) {
        Some(i) => STROKE_KEYS.0 + i as i32,
        None if name == "zero" => STROKE_ZERO,
        None => return None,
    };
    char::from_u32(code as u32)
}

/// The [index]th of the syllables a reply offered in list [id], as a key.
pub fn syllable(index: i32, id: i32) -> Option<char> {
    use youmo_engine::runtime::keyboard::SYLLABLES;
    let ok = (0..Action::SYLLABLE_MAX as i32).contains(&index) && (0..Action::SYLLABLE_IDS).contains(&id);
    ok.then(|| char::from_u32(SYLLABLES.0 as u32 + (id * Action::SYLLABLE_MAX as i32 + index) as u32)).flatten()
}

/// Why [Typist::open] gave no typist.
#[derive(Debug, PartialEq, Eq)]
pub enum OpenError {
    /// Another process (the app, the keyboard) holds the user directory past the wait.
    Busy,
    /// The data did not open: the message says why.
    Failed(String),
}

impl std::fmt::Display for OpenError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            OpenError::Busy => f.write_str("the learning store is in use"),
            OpenError::Failed(m) => f.write_str(m),
        }
    }
}

/// A learned word as a word page lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LearnedWord {
    pub text: String,
    pub pinyin: String,
}

/// The lock beside a user directory (`<dir>.lock`), so one process at a time has its engine on it: the engine
/// replays `learn.log` once at its open and folds it by renaming a rewrite over it, so a second process appending
/// meanwhile would write into the file renamed away, and neither would see the other's records. `flock(2)`: let go
/// when the file closes, so also when a process dies holding it. None only where the container may not be written
/// (a keyboard without 完全访问, where none was made): its engine cannot write there either, and a rename is atomic
/// to a reader. Any other failure (no space, too many files) is Failed: a process that can write must not do so unlocked.
pub fn lock_user_dir(dir: &Path, wait: Duration) -> Result<Option<File>, OpenError> {
    let mut name = OsString::from(dir.as_os_str());
    name.push(".lock");
    let path = PathBuf::from(name);
    let failed = |e: std::io::Error| OpenError::Failed(format!("{}: {e}", path.display()));
    let file = match OpenOptions::new().read(true).write(true).create(true).truncate(false).open(&path) {
        Ok(f) => f,
        Err(e) if matches!(e.kind(), IoKind::PermissionDenied | IoKind::ReadOnlyFilesystem) => {
            match File::open(&path) {
                Ok(f) => f,
                Err(_) => return Ok(None),
            }
        }
        Err(e) => return Err(failed(e)),
    };
    let until = Instant::now() + wait;
    loop {
        match file.try_lock() {
            Ok(()) => return Ok(Some(file)),
            Err(TryLockError::WouldBlock) if Instant::now() < until => std::thread::sleep(Duration::from_millis(10)),
            Err(TryLockError::WouldBlock) => return Err(OpenError::Busy),
            Err(TryLockError::Error(e)) => return Err(failed(e)),
        }
    }
}

/// A user directory's lock as held, shared with what lets go of it later: the thread waiting out writes that
/// outlast a close, and the platform's last word before the process is suspended ([StoreLock::let_go]).
#[derive(Clone, Default)]
pub struct StoreLock {
    file: Arc<Mutex<Option<File>>>,
    // the engine's own close returned: what may still write is its threads' work on files beside the log
    closed: Arc<AtomicBool>,
    // gives up what a closed engine has not begun to write ([RustEngine::abandons_learned])
    pub(crate) abandon: Arc<OnceLock<Box<dyn Fn() -> bool + Send + Sync>>>,
}

impl StoreLock {
    pub(crate) fn new(file: Option<File>) -> StoreLock {
        StoreLock { file: Arc::new(Mutex::new(file)), closed: Arc::default(), abandon: Arc::default() }
    }

    fn file(&self) -> std::sync::MutexGuard<'_, Option<File>> {
        self.file.lock().unwrap_or_else(|p| p.into_inner())
    }

    pub(crate) fn engine_closed(&self) {
        self.closed.store(true, Ordering::SeqCst);
    }

    /// [close] (the engine's own close, which may fold and rename in place), the lock its own until it returns.
    pub(crate) fn closing<T>(&self, close: impl FnOnce() -> T) -> T {
        let r = close();
        self.engine_closed();
        r
    }

    pub fn held(&self) -> bool {
        self.file().is_some()
    }

    /// Waits up to [wait] for the writes a close left running to end, then gives up what was learned and not begun to
    /// be written and lets go; true if they ended first. For a process about to be suspended: iOS kills one holding a lock in a shared container (0xdead10cc).
    /// An engine not yet closed keeps it (false), and one the disk has not answered: its close or its write may still
    /// fold and rename over what another process wrote meanwhile, and a process killed holding the lock writes
    /// nothing more.
    pub fn let_go(&self, wait: Duration) -> bool {
        let until = Instant::now() + wait;
        while self.held() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(10));
        }
        if !self.closed.load(Ordering::SeqCst) || self.held() && self.abandon.get().is_some_and(|given_up| !given_up())
        {
            return !self.held();
        }
        self.file().take().is_none()
    }

    /// Let go of once [writes] (given up to the ms to wait) says the writes ended, else kept until they do
    /// ([StoreLock::keep_until]); whether they had. A close's and a failed open's, one order for both.
    pub(crate) fn after_writes(&self, timeout_ms: u64, mut writes: impl FnMut(u64) -> bool + Send + 'static) -> bool {
        let written = writes(timeout_ms);
        if written {
            self.file().take();
        } else if self.held() {
            self.keep_until(move || writes(1000));
        }
        written
    }

    /// Kept until [ended] says the writes are done, on a thread of its own: let go before, the other process could
    /// open the store and append to a `learn.log` the late fold then renames over.
    pub(crate) fn keep_until(&self, mut ended: impl FnMut() -> bool + Send + 'static) {
        let lock = self.clone();
        std::thread::spawn(move || {
            // [ended] may answer at once (its worker gone): not a spin
            while !ended() {
                std::thread::sleep(Duration::from_millis(10));
            }
            lock.file().take();
        });
    }
}

mod hardware;

// the tests' look into close_awaiting while the engine closes (that the lock is not yet to be let go of)
#[cfg(test)]
thread_local! {
    pub(crate) static IN_CLOSE: std::cell::RefCell<Option<Box<dyn FnMut()>>> = const { std::cell::RefCell::new(None) };
}

/// One input method at a time on one engine, pinyin at first; on the thread that opened it (the binding refuses others).
pub struct Typist {
    pub(crate) engine: Arc<RustEngine>,
    pub(crate) listener: Arc<PackListener>,
    // held from before the engine's open to after its writes, when there is a user directory
    lock: StoreLock,
    closed: bool,
    started: Instant,
    pub(crate) host: Arc<RustHost>,
    pub(crate) menu: Held,
    // [Typist::lists]
    lists: AtomicU64,
    // its head ([Typist::card])
    pub(crate) card: Option<crate::card::HeldCard>,
    // what the host last had shown, and the files its modules keep: settings change them too, through &self
    shown: Mutex<Reply>,
    files: Mutex<UserFiles>,
    // the engine's calls that failed inside a key, as last counted
    failures: AtomicU64,
    // whether a page is shown or the whole list ([Typist::show_whole_list])
    paging: i32,
    // the capability flags last told
    flags: i64,
    // the field's own answer, a terminal's aside: what it was before one is so again after it
    learning: bool,
    // the input method typed with, one of [Typist::methods]
    im: String,
    // 五笔 types 98's tables
    pub(crate) wubi98: AtomicBool,
    // the field takes English suggestions ([Typist::set_word_hints])
    word_hints: bool,
    // English puts its own word in place of the one typed ([Typist::set_corrects])
    corrects: bool,
    // the field is a terminal's ([Typist::set_terminal])
    terminal: bool,
    // there is text before the cursor, as told or committed ([Typist::field])
    wrote: bool,
    // text is selected in the field, as last told ([Typist::field])
    pub(crate) selected: bool,
    // the user directory asked for, while it could not be written when the engine opened
    waiting: Option<PathBuf>,
    // what 清除 last dropped ([Typist::retype])
    cleared: Option<RsRetyping>,
    // 九键's letters, 2's first ([Typist::set_nine_letters]); empty: a phone's
    nine: Mutex<Vec<String>>,
    // the open clipboard searches' ([Typist::clip_matcher])
    pub(crate) clip_matcher: Mutex<Weak<ClipboardSearch>>,
    pub(crate) voice_ask: crate::voice_ask::Asking,
}

// whether [dir] can be made and written now: el2's files cannot before the first unlock, nor an App Group's without
// 完全访问; an engine that opened without reading its learning must not write there, so it learns in memory until opened again
fn writable(dir: &Path) -> bool {
    let probe = dir.join(".writable");
    let ok = std::fs::create_dir_all(dir).is_ok() && std::fs::write(&probe, b"").is_ok();
    let _ = std::fs::remove_file(&probe);
    ok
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
    /// The engine over [data] (a `.youmopack` or a directory of its files), learning into [user_dir] (memory alone
    /// if None, or if it cannot be written now: see [Typist::user_dir_ready]); [offset_ms] the time zone's offset now.
    /// With a user directory, its lock is taken first, waiting up to [wait] for another process to let go (Busy past
    /// it). Failed when pinyin's data does not open.
    pub fn open(data: &Path, user_dir: Option<&Path>, offset_ms: i32, wait: Duration) -> Result<Typist, OpenError> {
        let source = DataSource::open(data).map_err(|e| OpenError::Failed(format!("{}: {e}", data.display())))?;
        Typist::over(source, user_dir, offset_ms, wait)
    }

    /// The same over a pack already found, as one within a HAP.
    pub fn over(
        source: DataSource,
        user_dir: Option<&Path>,
        offset_ms: i32,
        wait: Duration,
    ) -> Result<Typist, OpenError> {
        let failed = |m: String| OpenError::Failed(m);
        let waiting = user_dir.filter(|d| !writable(d)).map(Path::to_path_buf);
        let user_dir = user_dir.filter(|_| waiting.is_none());
        let listener = Arc::new(PackListener {
            source,
            offset_ms: AtomicI32::new(offset_ms),
            logs: Mutex::new(VecDeque::new()),
            unsaved: AtomicUsize::new(0),
            kept_aside: AtomicUsize::new(0),
            unkept: AtomicBool::new(false),
            lists: Mutex::default(),
            lacking: RwLock::default(),
            user_dir: user_dir.map(Path::to_path_buf),
        });
        if let Some(d) = &waiting {
            listener.keep(
                Level::Warn,
                "learning in memory: the user directory cannot be written",
                &d.to_string_lossy(),
            );
        }
        let lock = StoreLock::new(match user_dir {
            Some(d) => lock_user_dir(d, wait)?,
            None => None,
        });
        let started = Instant::now();
        let start_time = Time { now: now_ms(), uptime: 0, offset: offset_ms };
        let start = RsStart {
            user_dir: user_dir.map(|d| d.to_string_lossy().into_owned()),
            install_file: user_dir.map(|d| d.join("install-id").to_string_lossy().into_owned()),
            app_version: env!("CARGO_PKG_VERSION").to_string(),
            legacy_files: Vec::new(),
            // none told yet, but how one is saved: a built-in date may be the first deleted
            additions: Some(RsAdditions::default()),
            background: true,
            reads_ahead: false,
            simplifier: false,
            kernel: None,
            kernel_tested: false,
            notes_restored: true,
            time: start_time,
        };
        let engine = RustEngine::open(listener.clone(), start);
        let _ = lock.abandon.set(Box::new(engine.abandons_learned()));
        // failing before there is a Typist to drop: closed as its Drop would, the lock kept till the writes end
        let given_up = |e: &EngineError| {
            let _ = lock.closing(|| engine.close_engine());
            let writes = engine.clone();
            lock.after_writes(0, move |ms| writes.await_writes(ms));
            failed(describe(e))
        };
        // a door answers why the engine did not open; the cheapest asks
        engine.use_habits().map_err(|e| given_up(&e))?;
        let wubi98 = has_wubi98(&listener.source);
        let host = host::open(&engine, &listener, start_time, wubi98).map_err(|e| given_up(&e))?;
        let typist = Typist {
            engine,
            listener,
            lock,
            closed: false,
            started,
            host,
            menu: Held::default(),
            lists: AtomicU64::new(0),
            card: None,
            shown: Mutex::new(Reply::default()),
            files: Mutex::new(UserFiles::default()),
            failures: AtomicU64::new(0),
            paging: PAGED,
            flags: 0,
            learning: true,
            im: im::PINYIN.to_string(),
            wubi98: AtomicBool::new(false),
            word_hints: true,
            corrects: true,
            terminal: false,
            wrote: false,
            selected: false,
            waiting,
            cleared: None,
            nine: Mutex::default(),
            clip_matcher: Mutex::default(),
            voice_ask: Default::default(),
        };
        typist.configure("HIGH", &[], true).map_err(failed)?;
        typist.tell_habits(true).map_err(failed)?;
        for out in host::focus(&typist.host, typist.time(), typist.flags).map_err(|e| failed(describe(&e)))? {
            typist.told([Ok(out)]).map_err(failed)?;
        }
        Ok(typist)
    }

    pub(crate) fn time(&self) -> Time {
        Time {
            now: now_ms(),
            uptime: self.started.elapsed().as_millis() as i64,
            offset: self.listener.offset_ms.load(Ordering::Relaxed),
        }
    }

    /// The engine under it, for the speed probes of youmo-eval's audit-2a.
    pub fn engine_probed(&self) -> &Arc<RustEngine> {
        &self.engine
    }

    pub fn set_offset(&self, offset_ms: i32) {
        self.listener.offset_ms.store(offset_ms, Ordering::Relaxed);
    }

    /// Which sentence models run by the settings' names: `LOW` none, `MEDIUM` the small one, `HIGH` the large one too
    /// where the small is unsure; every other setting Android's default, so no 模糊音 pairs.
    pub fn set_model_level(&self, level: &str) -> Result<(), String> {
        self.configure(level, &[], true)
    }

    /// [level] as [Typist::set_model_level], and [fuzzy] the 模糊音 pairs read as one by the engine's names
    /// (`Z_ZH`, `AN_ANG`, …); every other setting Android's default.
    pub fn set_settings(&self, level: &str, fuzzy: &[String]) -> Result<(), String> {
        if let Some(bad) = fuzzy.iter().find(|f| Fuzzy::of_name(f).is_none()) {
            return Err(format!("no such fuzzy pair: {bad}"));
        }
        let on: Vec<_> = fuzzy.iter().map(|f| (format!("{FUZZY}/{f}"), TRUE.to_string())).collect();
        self.configure(level, &on, true)
    }

    /// The engine's settings by the settings schema's keys (its `Store::Engine`: `ShuangpinProfile`, `WubiVersion`,
    /// `Wubi/Hint`, `Fuzzy/L_N`, `EnglishSuggest`, …), a flag `True` or `False`; each one not in [options] Android's
    /// default. [level] (as [Typist::set_model_level]) is what `ModelLevel` `Auto` stands for. One whose key or value is
    /// not the schema's (a later version's) is the default and logged, the others set. All of them the user's as stored:
    /// 0.7.3's table firsts move by their `OrderPolicy`, once.
    pub fn set_options(&self, level: &str, options: &[(String, String)]) -> Result<(), String> {
        self.configure(level, options, false)
    }

    // [stand_in]: not the user's, or not all of them
    fn configure(&self, level: &str, options: &[(String, String)], stand_in: bool) -> Result<(), String> {
        let auto = match level {
            "LOW" => ModelLevel::Low,
            "MEDIUM" => ModelLevel::Medium,
            "HIGH" => ModelLevel::High,
            _ => return Err(format!("no such model level: {level}")),
        };
        let options = topped_as_before(options);
        let mut tree = ConfigTree::new();
        for (key, value) in &options {
            tree.at(key).value.clone_from(value);
        }
        let mut read = EngineOptions::new();
        // a page's save: partial, so a table's group keeps what is not said
        read.set_page(im::PINYIN, &tree);
        for (key, value) in options.iter().filter(|(k, v)| read.get(k) != Some(v)) {
            self.log(Level::Warn, "no such setting", &format!("{key}={value}"));
        }
        // the host knows one level for Auto, the one it was made with
        if ModelChoice::of(read.get(MODEL_LEVEL).unwrap_or_default()).level().is_none() {
            let mut set = ConfigTree::new();
            set.at(MODEL_LEVEL).value = auto.key().to_string();
            read.set_page(im::PINYIN, &set);
        }
        let out = self.host.configure(self.time(), read.text(), stand_in).map_err(|e| describe(&e))?;
        let Some(taken) = &out.settings else { return Err("the engine did not take the settings".into()) };
        self.wubi98.store(taken.wubi98, Ordering::Relaxed);
        self.told([Ok(out)]).map(|_| ())
    }

    /// A layout's own groups of the letters, whose codes pinyin then reads; None for the app's keyboards. Not mid-word.
    pub fn set_own_keys(&self, own: Option<Vec<String>>) -> Result<(), String> {
        self.told([self.host.set_own_keys(self.time(), own)]).map(|_| ())
    }

    /// 句首自动大写: whether a word offered at a sentence's start has a capital. Not mid-word.
    pub fn set_sentence_caps(&self, on: bool) -> Result<(), String> {
        self.told([self.host.set_sentence_caps(self.time(), on)]).map(|_| ())
    }

    fn has(&self, file: &str) -> bool {
        self.listener.source.find(file).is_ok()
    }

    fn has_table(&self, im: &str) -> bool {
        has_table(&self.listener.source, im)
    }

    /// Whether the text pack has 五笔 98's tables (v2 on): without them `WubiVersion` `98` types 86's.
    pub fn has_wubi98(&self) -> bool {
        has_wubi98(&self.listener.source)
    }

    /// `AuxCode`'s values whose table the text pack does not have: 形 is not offered with them.
    pub fn aux_codes_lacking(&self) -> Vec<String> {
        let source = &self.listener.source;
        AuxScheme::lacking(|f| source.find(f).is_ok()).into_iter().map(|s| s.key().to_string()).collect()
    }

    /// The input methods the text pack has the data for, in Android's order, by its names (`engine-pinyin`,
    /// `engine-shuangpin`, `engine-wubi`, …, `keyboard-us`); then `engine-t9`, pinyin's nine keys.
    pub fn methods(&self) -> Vec<String> {
        let mut all = HostSetup::available();
        all.push(im::T9.to_string());
        all.retain(|m| match m.as_str() {
            im::STROKE => self.has("engine/stroke.data"),
            m if im::is_table(m) => self.has_table(m),
            _ => true,
        });
        all
    }

    /// The input method typed with.
    pub fn method(&self) -> &str {
        &self.im
    }

    /// Types with [name], one of [Typist::methods], from now on. What is typed goes in as Return commits it, as
    /// Android's switch; the reply is that and an empty bar, None where [name] was the input method already. Where [name]'s
    /// data does not open nothing changes; where the one left fails the switch is made all the same and what was typed
    /// lost, so the same call again is None. What the one left held is let go (an iOS keyboard on an iPhone 11 has 77 MB), but pinyin's; [Typist::field]
    /// is told again, as the new one has not heard it.
    pub fn set_method(&mut self, name: &str, learning: bool) -> Result<Option<Reply>, String> {
        if name == self.im {
            return Ok(None);
        }
        if !self.methods().iter().any(|m| m == name) {
            return Err(format!("no such input method: {name}"));
        }
        let name_in = in_host(name).to_string();
        self.engine.make(self.time(), name_in.clone()).map_err(|e| describe(&e))?;
        self.capabilities(learning)?;
        let old = std::mem::replace(&mut self.im, name.to_string());
        let old = in_host(&old).to_string();
        let t = self.time();
        // the nine keys are pinyin's own, so no switch to the host: what is typed goes in all the same
        if old == name_in {
            return self.commit_typed().map(Some);
        }
        // what it typed is out by the host's switch; a failure here is of the one left, which has nothing to give
        let outs = [self.host.set_current_input_method(t, name_in)];
        let left = self.did(outs);
        let _ = self.engine.on_event(t, old, event::RESET, event::RESET_LEAVE, learning, None);
        left.map(Some)
    }

    // what is typed committed as Return commits it, the session then reset
    fn commit_typed(&mut self) -> Result<Reply, String> {
        let t = self.time();
        self.did([self.host.commit_code(t), self.host.reset(t, false)])
    }

    pub fn shown_now(&self) -> Reply {
        self.shown.lock().unwrap_or_else(|p| p.into_inner()).still_shown()
    }

    /// Another number each time the candidates are told anew, changed or not: as Android, a held one's menu goes then and
    /// the expanded ones are read again.
    pub fn lists(&self) -> u64 {
        self.lists.load(Ordering::Relaxed)
    }

    // what these entries of the host's did, together
    pub(crate) fn told(&self, outs: impl IntoIterator<Item = Result<RsHostOut, EngineError>>) -> Result<Reply, String> {
        let mut shown = self.shown.lock().unwrap_or_else(|p| p.into_inner());
        let mut files = self.files.lock().unwrap_or_else(|p| p.into_inner());
        let mut reply = shown.still_shown();
        let mut told = Ok(());
        for out in outs {
            let list = |o: &RsHostOut| {
                o.events.iter().any(|e| matches!(e, RsHostEvent::Candidates { .. } | RsHostEvent::Paged { .. }))
            };
            if out.as_ref().is_ok_and(list) {
                self.lists.fetch_add(1, Ordering::Relaxed);
            }
            told = told.and(out.and_then(|o| reply.told(o, &self.host, &mut files)));
        }
        shown.clone_from(&reply);
        // the router resets a session that failed, and that answer is the one told: what the reply lacks is no typing
        let failures = self.failed();
        if self.failures.swap(failures, Ordering::Relaxed) < failures {
            told = told.and(Err(EngineError::Panic { reason: "a call failed inside a key".to_string() }));
        }
        told.map(|()| reply).map_err(|e| describe(&e))
    }

    fn failed(&self) -> u64 {
        self.host.failures().map_or(0, |f| f.values().sum())
    }

    // as [told], the field's text noted
    fn did<const N: usize>(&mut self, outs: [Result<RsHostOut, EngineError>; N]) -> Result<Reply, String> {
        let r = self.told(outs)?;
        self.wrote |= !r.commit.is_empty();
        // what goes into the field takes the selection's place, English's word as it is typed
        self.selected &= r.commit.is_empty() && !r.handed_back && !(self.english() && !r.preedit.is_empty());
        Ok(r)
    }

    // the field as the host knows it: [learning] false a sensitive one, English suggestions by [word_hints]
    fn capabilities(&mut self, learning: bool) -> Result<(), String> {
        self.learning = learning;
        let sensitive = if learning && !self.terminal { 0 } else { Capability::SENSITIVE };
        let terminal = if self.terminal { Capability::TERMINAL } else { 0 };
        let flags = sensitive | terminal | if self.word_hints { 0 } else { Capability::NO_SPELL_CHECK };
        if flags != self.flags {
            let told = self.host.set_capabilities(self.time(), flags);
            self.told([told])?;
            self.flags = flags;
        }
        Ok(())
    }

    /// Whether the field takes English suggestions: not a code field, a password, a URL or an email (the board's
    /// `english_field`). Without them English's keys type themselves.
    pub fn set_word_hints(&mut self, on: bool) {
        self.word_hints = on;
    }

    /// Whether a space or a mark may put English's word in place of the one typed: not in a one-time code's field, whose
    /// words are offered alone.
    pub fn set_corrects(&mut self, on: bool) {
        self.corrects = on;
    }

    /// Whether the field is a terminal's: its marks are half width till turned there, nothing typed is learned, and
    /// English types as it is. Told to the host at once, whose marks the keys show before the first of them.
    pub fn set_terminal(&mut self, on: bool) -> Result<(), String> {
        if on == self.terminal {
            return Ok(());
        }
        self.terminal = on;
        self.capabilities(self.learning)
    }

    /// The text before the cursor where the engine did not put it: a field [started], the cursor moved, text typed past
    /// the engine, an input method switched to. At least its last 64 characters where there are as many; not told for a
    /// field that must not be read (a password's). [after] the cursor as much, None where it is not known: with both what
    /// was committed is found again, so a word gone back to and typed again is learned as chosen in place of the first.
    pub fn field(
        &mut self,
        before: &str,
        after: Option<&str>,
        selected: bool,
        started: bool,
        learning: bool,
    ) -> Result<(), String> {
        // its messages were sent: FieldPolicy's
        let cleared = before.is_empty() && after.is_none_or(str::is_empty) && self.wrote;
        self.wrote = !before.is_empty();
        self.selected = selected;
        // English would offer a word in place of the one before the cursor, which nothing here shows
        let im = if self.english() { String::new() } else { in_host(&self.im).to_string() };
        let before = Utf16::from(before);
        self.engine
            .context(self.time(), im, before, learning, cleared, started, after.map(Utf16::from), selected, true)
            .map(|_| ())
            .map_err(|e| describe(&e))
    }

    /// The app shows no text, so what the engine wrote may be gone: [before], what it wrote there, still ranks the words
    /// to come but no pair is learned with it, as after a field that cleared itself. In place of [Typist::reset], which
    /// would lose the predictions too.
    pub fn unseen_field(&mut self, before: &str, learning: bool) -> Result<(), String> {
        let im = if self.english() { String::new() } else { in_host(&self.im).to_string() };
        self.engine
            .context(self.time(), im, Utf16::from(before), learning, true, false, None, false, false)
            .map(|_| ())
            .map_err(|e| describe(&e))
    }

    // the host's key for [sym], a screen key's press
    pub(crate) fn press(&mut self, sym: i32, payload: Option<RsAction>) -> Result<Reply, String> {
        let sent = self.host.send_key(self.time(), sym, KeyStates::VIRTUAL, false, true, 0, payload);
        self.did([sent])
    }

    fn english(&self) -> bool {
        self.im == im::ENGLISH
    }

    /// The pack's files the engine has mapped so far, for a debug page's memory figures.
    pub fn mapped(&self) -> Result<Vec<String>, String> {
        self.engine.mapped().map_err(|e| describe(&e))
    }

    /// [key] through the host; [learning] false in fields that must not be learned from (passwords).
    pub fn key(&mut self, key: Key, learning: bool) -> Result<Reply, String> {
        self.capabilities(learning)?;
        let shown = self.shown_now();
        if key == Key::Backspace && self.selected && shown.preedit.is_empty() && shown.candidates.is_empty() {
            // it takes the selection, not what is before the cursor: the engine is told of it by the field's text after
            self.selected = false;
            return Ok(Reply { handed_back: true, ..shown });
        }
        if matches!(key, Key::Picked { .. }) {
            let states = KeyStates::VIRTUAL | KeyStates::PICKED;
            let sent = self.host.send_key(self.time(), key.sym(), states, false, true, 0, None);
            return self.did([sent]);
        }
        self.typed(key, None, learning)
    }

    /// [key] as [Typist::key], from a finger at [tap]: a letter or nine key's neighbours are read too where the touch
    /// was near them.
    pub fn key_at(&mut self, key: Key, tap: Tap, learning: bool) -> Result<Reply, String> {
        self.capabilities(learning)?;
        let sym = key.sym();
        // the payload carries the place alone: the host's key is [sym]
        let char = KeySyms::to_unicode(sym) as u16;
        let payload =
            tap.touch().map(|t| RsAction::Key { char, glided: false, at: f32::NAN, touch: Some(t), caps_lock: false });
        self.typed(key, payload, learning)
    }

    fn typed(&mut self, key: Key, payload: Option<RsAction>, learning: bool) -> Result<Reply, String> {
        let ends = matches!(key, Key::Space) || matches!(key, Key::Char(c) if c.is_ascii_punctuation() && c != '\'');
        if self.corrects || !self.english() || !ends {
            return self.press(key.sym(), payload);
        }
        let word = self.commit_first(learning)?.commit;
        let after = self.press(key.sym(), payload)?;
        Ok(Reply { commit: word + &after.commit, ..after })
    }

    /// Whether strokes drawn keep some of what is offered (笔画筛选).
    pub fn filters_by_strokes(&self) -> bool {
        im::filters_by_strokes(&self.im)
    }

    /// Whether a glide over the full keyboard's letters, or the nine keys', is read.
    pub fn glides(&self) -> bool {
        im::glides(&self.im)
    }

    /// A [path] glided over the keys at [centres] (Android's `offerGlide`); None where it reads as nothing.
    pub fn glide(
        &mut self,
        path: Vec<f32>,
        centres: &[(u16, (f32, f32))],
        (shift, caps_lock): (bool, bool),
        learning: bool,
    ) -> Result<Option<Reply>, String> {
        self.capabilities(learning)?;
        let keys = centres.iter().map(|&(char, (x, y))| RsGlideKey { char, x, y }).collect();
        let glide = RsGlidePath { path, keys, shift, caps_lock };
        let (t, im) = (self.time(), in_host(&self.im).to_string());
        let read = self.engine.make(t, im.clone()).and_then(|()| self.engine.glide(t, im, glide));
        match read.map_err(|e| describe(&e))? {
            Some(read) => self.press(KeySyms::from_unicode(GLIDE), Some(read)).map(Some),
            None => Ok(None),
        }
    }

    /// The recognizer's [reading] of [piece] (empty: its strokes all taken back), written over the input method's keys
    /// (Android's `sendInk`); None where it writes on no keys. [Typist::ink_ended] after it, as after any other entry.
    pub fn ink(&mut self, piece: i32, reading: InkReading, learning: bool) -> Result<Option<Reply>, String> {
        if !im::writes_on_keys(&self.im) {
            return Ok(None);
        }
        self.capabilities(learning)?;
        let t = self.time();
        let im = in_host(&self.im).to_string();
        let ink = RsAction::from(Action::Ink { piece, reading: Some(reading) });
        let told = self.engine.make(t, im.clone()).and_then(|()| self.engine.ink(t, ink.clone(), true, im.clone()));
        told.map_err(|e| describe(&e))?;
        let shown = self.press(KeySyms::from_unicode(INK), Some(ink.clone()));
        // whatever the key came to: ink the session never got is held for the next
        self.engine.ink_sent(t, ink, im).map_err(|e| describe(&e))?;
        shown.map(Some)
    }

    /// The user moved the cursor or put the keyboard away: what is written on the keys goes in as shown, what is typed is
    /// dropped, as Android's reset.
    pub fn end_input(&mut self) -> Result<Reply, String> {
        let reset = self.host.reset(self.time(), false);
        self.did([reset])
    }

    /// The text pack's files and which pack it is, for the handwriting models the platform runs.
    pub fn data(&self) -> std::io::Result<(Stamp, DataSource)> {
        let (file, region) = self.listener.source.open_region(PINYIN_DATA)?;
        Ok((Stamp::of(&file.metadata()?, region.offset), self.listener.source.try_clone()?))
    }

    /// The latest piece the engine ended, whose ink the pad wipes; -1 for none.
    pub fn ink_ended(&self) -> Result<i32, String> {
        self.engine.ink_ended().map_err(|e| describe(&e))
    }

    /// [Reply::candidates] no page but the list's first ones, as Android's bar has them, and [pick] counting in it all.
    pub fn show_whole_list(&mut self) -> Result<(), String> {
        self.paging = BULK;
        self.told([self.host.set_candidate_paging_mode(self.time(), BULK)]).map(|_| ())
    }

    /// The [index]th candidate shown, where it still is [text]: the list can change under the finger, and then nothing is
    /// picked, as on Android.
    pub fn pick(&mut self, index: i32, text: &str, learning: bool) -> Result<Reply, String> {
        self.capabilities(learning)?;
        // the host does not check an empty one
        if text.is_empty() {
            return Ok(self.shown_now());
        }
        let picked = self.host.select(self.time(), index, text.to_string());
        self.did([picked])
    }

    /// [count] candidates of the whole list from the [from]th, fewer at its end: the expanded candidates' grid.
    pub fn candidates(&self, from: i32, count: i32) -> Result<Vec<String>, String> {
        Ok(self.candidates_read(from, count)?.words)
    }

    /// The folders 快速输入's open list can be viewed by ("" 未分类); none where its entries are all in one.
    pub fn quick_list_folders(&self) -> Result<Vec<String>, String> {
        self.host.quick_list_folders().map_err(|e| describe(&e))
    }

    /// 快速输入's entry at [index] of the whole list; none for ＋添加 or where it is not open.
    pub fn quick_phrase_at(&self, index: i32) -> Result<Option<RsQuickPhraseFound>, String> {
        self.host.quick_phrase_at(index).map_err(|e| describe(&e))
    }

    /// The candidates of the whole list of [folder]'s entries, ＋添加 last.
    pub fn quick_list_rows(&self, folder: &str) -> Result<Vec<i32>, String> {
        self.host.quick_list_rows(folder.to_string()).map_err(|e| describe(&e))
    }

    /// [candidates] with their readings and notes, as [Reply::readings] and [Reply::hints].
    pub fn candidates_read(&self, from: i32, count: i32) -> Result<WordPage, String> {
        let list = self.host.candidates(self.time(), from, count);
        // a failure here is not the next key's
        self.failures.store(self.failed(), Ordering::Relaxed);
        Ok(WordPage::of(&list.map_err(|e| describe(&e))?))
    }

    /// What the [index]th of [candidates] says now, of variables; none for another.
    pub fn candidate_now(&self, index: i32) -> Result<Option<String>, String> {
        self.said_now(self.host.candidate_of_all_now(self.time(), index))
    }

    /// What the [index]th of [Reply::candidates] says now, of variables; none for another.
    pub fn page_word_now(&self, index: i32) -> Result<Option<String>, String> {
        self.said_now(self.host.candidate_now(self.time(), index))
    }

    fn said_now(&self, now: Result<Option<Utf16>, EngineError>) -> Result<Option<String>, String> {
        self.failures.store(self.failed(), Ordering::Relaxed);
        Ok(now.map_err(|e| describe(&e))?.map(|text| text.lossy()))
    }

    /// The [index]th candidate of the whole list, as [candidates] counts, where it still is [text].
    pub fn pick_at(&mut self, index: i32, text: &str, learning: bool) -> Result<Reply, String> {
        if !text.is_empty() {
            return self.select_of_all(index, text, learning);
        }
        // the host does not check an empty one: the rest as for a text no longer there, as Android's host is told
        self.capabilities(learning)?;
        let (t, host) = (self.time(), self.host.clone());
        self.did([host.set_candidate_paging_mode(t, BULK), host.set_candidate_paging_mode(t, self.paging)])
    }

    fn select_of_all(&mut self, index: i32, text: &str, learning: bool) -> Result<Reply, String> {
        self.capabilities(learning)?;
        let t = self.time();
        let (host, bulk) = (self.host.clone(), self.host.set_candidate_paging_mode(t, BULK));
        self.did([bulk, host.select(t, index, text.to_string()), host.set_candidate_paging_mode(t, self.paging)])
    }

    /// Android's commitAndReset, before text typed past the engine: the whole list's first candidate commits whatever
    /// page is shown, then what it leaves (HostCore::commit_first); English's word goes in as typed (PendingInputPolicy).
    /// While something is typed alone: else it picks a prediction.
    pub fn commit_first(&mut self, learning: bool) -> Result<Reply, String> {
        self.capabilities(learning)?;
        // quick input's or Unicode input's code is not English's word
        let shown = self.shown_now();
        if self.english() && !shown.quick_phrase && shown.aux.is_empty() {
            return self.commit_typed();
        }
        let (t, host) = (self.time(), self.host.clone());
        let bulk = host.set_candidate_paging_mode(t, BULK);
        let picked = self.did([bulk, host.commit_first(t), host.set_candidate_paging_mode(t, self.paging)])?;
        let rest = self.reset()?;
        Ok(Reply {
            commit: picked.commit,
            delete_before: picked.delete_before,
            cursor_back: picked.cursor_back,
            ..rest
        })
    }

    /// Pinyin by the nine keys ([nine_key]'s digits, [syllable]'s picks) or by letters, whatever the input method
    /// was; what is typed is dropped.
    pub fn set_nine(&mut self, nine: bool) -> Result<Reply, String> {
        let r = self.reset()?;
        Ok(self.set_method(if nine { im::T9 } else { im::PINYIN }, self.learning)?.unwrap_or(r))
    }

    /// The field changed under the keyboard (another field, the cursor moved): what is typed is dropped.
    pub fn reset(&mut self) -> Result<Reply, String> {
        self.selected = false;
        let reset = self.host.reset(self.time(), true);
        self.told([reset])
    }

    /// The cursor moved, and [Typist::field] tells at once where to: as [Typist::reset], but with nothing typed the engine
    /// still knows the field its commits are in. One that does not tell it resets.
    pub fn moved(&mut self) -> Result<Reply, String> {
        // English is not told the field's text
        if self.english() {
            return self.reset();
        }
        let moved = self.host.cursor_left(self.time());
        self.told([moved])
    }

    /// A tap on the code row: the cursor before its code point [at], as `code_row::tap_at` counts.
    pub fn move_cursor(&mut self, at: i32) -> Result<Reply, String> {
        let moved = self.host.move_cursor(self.time(), at);
        self.told([moved])
    }

    /// A tap within the code row's text: the cursor there too, and the syllable it falls in listed. Past its end
    /// [move_cursor](Self::move_cursor) to the end lists the whole again.
    pub fn tap_code(&mut self, at: i32) -> Result<Reply, String> {
        let tapped = self.host.tap_code(self.time(), at);
        self.told([tapped])
    }

    /// 联想's × : its words put away, the context kept.
    pub fn drop_predictions(&mut self) -> Result<Reply, String> {
        let dropped = self.host.drop_predictions(self.time());
        self.told([dropped])
    }

    /// Whether to say now, this once, that the candidates of the input method in use follow the user's picks since the
    /// upgrade from 0.7.3 (the host's `order_notice_due`, then `order_notice_told`): asked as a keyboard shows or its
    /// input method changes. Counted as said here, so true is to be shown at once.
    pub fn take_order_notice(&mut self, learning: bool) -> Result<bool, String> {
        self.capabilities(learning)?;
        let asked = self.host.order_notice_due(self.time()).map_err(|e| describe(&e))?;
        let due = asked.answer;
        self.told([Ok(asked)])?;
        if due {
            let said = self.host.order_notice_told(self.time()).map_err(|e| describe(&e))?;
            self.told([Ok(said)])?;
        }
        Ok(due)
    }

    /// 清除 of what is typed; whether [Typist::retype] can type it again.
    pub fn clear_typed(&mut self, learning: bool) -> Result<(Reply, bool), String> {
        self.capabilities(learning)?;
        let cleared = self.host.clear_typed(self.time(), Some(self.im.clone())).map_err(|e| describe(&e))?;
        self.cleared = cleared.typing.filter(|t| t.keys.is_some());
        Ok((self.told([Ok(cleared.out)])?, self.cleared.is_some()))
    }

    /// What 清除 dropped, typed again; None where the input method changed since.
    pub fn retype(&mut self, learning: bool) -> Result<Option<Reply>, String> {
        let Some(typing) = self.cleared.take() else { return Ok(None) };
        self.capabilities(learning)?;
        if typing.keyboard.as_ref() != Some(&self.im) {
            return Ok(None);
        }
        let typed = self.host.retype(self.time(), typing, Some(self.im.clone()));
        self.did([typed]).map(Some)
    }

    /// Quick input open (Android's 快速输入), whatever the input method: its entries by what is typed until one is
    /// picked or it is left.
    pub fn quick_phrase(&mut self, learning: bool) -> Result<Reply, String> {
        self.capabilities(learning)?;
        let opened = self.host.trigger_quick_phrase(self.time());
        self.did([opened])
    }

    /// Whether learning was set aside unread since the last ask (Android's `RecordStore.KeptAside`): the user is to be
    /// told, once.
    pub fn take_kept_aside(&self) -> bool {
        self.listener.kept_aside.swap(0, Ordering::Relaxed) > 0
    }

    /// Whether something learned or a list of the user's was refused by the disk since the last ask (Android's
    /// `learningUnkept`): the user is to be told, once.
    pub fn take_unkept(&self) -> bool {
        self.listener.unkept.swap(false, Ordering::Relaxed)
    }

    /// Unicode input open: characters by code or name; nothing happens without its data ([host::CHAR_SELECT]).
    pub fn unicode(&mut self, learning: bool) -> Result<Reply, String> {
        self.capabilities(learning)?;
        let opened = self.host.trigger_unicode(self.time());
        self.did([opened])
    }

    /// The input method's toggles as Android's status area has them: 繁體, Chinese marks, full width; none in English.
    pub fn toggles(&self) -> Result<Vec<Toggle>, String> {
        let entries = self.host.status_area().map_err(|e| describe(&e))?;
        Ok(entries.into_iter().map(|e| Toggle { id: e.id, name: e.name, label: e.short_text, on: e.active }).collect())
    }

    /// Turns the toggle [id] over; [Typist::punctuation_keys] may change, and what is kept is in [Typist::take_files].
    pub fn toggle(&mut self, id: i32) -> Result<Reply, String> {
        let turned = self.host.activate_action(self.time(), id);
        self.told([turned])
    }

    /// The files of the host's modules by Android's paths under its data directory (`conf/punctuation.conf`,
    /// `conf/chttrans.conf`, `data/quickphrase.d/mine.mb`, its `mine.used` and `.disable`s), all of them each time:
    /// at the open and when a settings page changed one. An open quick input lists them anew. Changes not yet taken
    /// ([Typist::take_files]) go with the files they changed: take them first.
    pub fn set_files(&self, files: &[(String, Vec<u8>)]) -> Result<(), String> {
        let files = UserFiles::of(files);
        let read = files.read();
        *self.files.lock().unwrap_or_else(|p| p.into_inner()) = files;
        self.told([self.host.reload_modules(self.time(), read)]).map(|_| ())
    }

    /// The files of [Typist::set_files] a toggle or a pick changed since the last take, for the platform to write.
    pub fn take_files(&self) -> Vec<(String, String)> {
        std::mem::take(&mut self.files.lock().unwrap_or_else(|p| p.into_inner()).unsaved)
    }

    // quick input lists the user's own entries while the habits are used, as Android's
    fn tell_habits(&self, on: bool) -> Result<(), String> {
        let nine = self.nine.lock().unwrap_or_else(|p| p.into_inner()).clone();
        self.host.set_quick_phrase_hooks(nine, None, on).map_err(|e| describe(&e))
    }

    /// 九键's 按键字母, `t9_letters` as Android stores it (2–9's letters, comma-separated; anything else a phone's): the
    /// nine keys type by them, quick input's keys too. Not mid-word.
    pub fn set_nine_letters(&self, text: &str) -> Result<(), String> {
        let keys: Vec<String> = text.split(',').map(str::to_string).collect();
        let keys = if keys.len() == 8 { keys } else { Vec::new() };
        // the letters as the boards draw them (NineKeyLetters normalizes), as Android tells its host; quick input's
        // keys take the stored text, as Android's do
        let letters = NineKeyLetters::parse(text);
        let nine_keys = if &letters == NineKeyLetters::standard() {
            RsNineKeys::Named { name: "nine".into() }
        } else {
            let groups = (b'2'..=b'9').map(|d| String::from_utf16_lossy(letters.letters(u16::from(d)))).collect();
            RsNineKeys::Nine { groups }
        };
        *self.nine.lock().unwrap_or_else(|p| p.into_inner()) = keys;
        let facts = RsPlatformFacts { nine_keys, has_wubi98: self.has_wubi98() };
        self.told([self.host.set_platform_facts(self.time(), facts)])?;
        self.tell_habits(self.use_habits().unwrap_or(true))
    }

    /// Whether what it learns is kept: it holds its user directory's lock.
    pub fn keeps(&self) -> bool {
        self.lock.held()
    }

    /// A message of the platform's or the opener's, to the [Sink] and the kept lines as the engine's are.
    pub fn log(&self, level: Level, class: &str, message: &str) {
        self.listener.keep(level, class, message);
    }

    /// True once the user directory this engine was opened without can be written: then it is closed and opened
    /// again, to read the learning there before writing any.
    pub fn user_dir_ready(&self) -> bool {
        self.waiting.as_deref().is_some_and(writable)
    }

    /// The binding's messages since the last take (the last [KEPT_LOGS] of them), oldest first.
    pub fn take_logs(&self) -> Vec<String> {
        self.listener.logs.lock().unwrap_or_else(|p| p.into_inner()).drain(..).collect()
    }

    /// The learned words (`userWords(LEARNED)`), as Android's word page lists them.
    pub fn learned_words(&self) -> Result<Vec<LearnedWord>, String> {
        let words = self.engine.user_words(Some(RsUserWordKind::Learned)).map_err(|e| describe(&e))?;
        Ok(words.iter().map(|w| LearnedWord { text: w.text.lossy(), pinyin: w.pinyin.lossy() }).collect())
    }

    /// Forgets the learned [text] read as [pinyin] (`removeWords`, as Android's word page deletes); false if it
    /// is not learned.
    pub fn forget(&self, text: &str, pinyin: &str) -> Result<bool, String> {
        let words: Vec<_> = (self.engine.user_words(Some(RsUserWordKind::Learned)).map_err(|e| describe(&e))?)
            .into_iter()
            .filter(|w| w.text.lossy() == text && w.pinyin.lossy() == pinyin)
            .collect();
        if words.is_empty() {
            return Ok(false);
        }
        self.engine.remove_words(self.time(), words).map_err(|e| describe(&e))?;
        Ok(true)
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
    /// read, or that the disk refuses, leaves the old as it was.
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

    /// 「用我的输入习惯」: off, nothing is learned and nothing learned is used, the blocks apart. An engine opens with
    /// it on.
    pub fn set_use_habits(&self, on: bool) -> Result<(), String> {
        self.engine.set_use_habits(self.time(), on).map_err(|e| describe(&e))?;
        self.tell_habits(on)
    }

    pub fn use_habits(&self) -> Result<bool, String> {
        self.engine.use_habits().map_err(|e| describe(&e))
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

    /// The user's custom phrases ([phrases_text]'s text; empty for none, the built-in ones alone), 常用词
    /// ([common_words_text](crate::common_words::common_words_text)'s; empty for none) and 生僻字屏蔽
    /// ([RarePage::updated](crate::rare_chars::RarePage::updated)'s; empty for off), as Android's `reload` with the
    /// files read again; the platform has no dictionaries yet.
    pub fn set_additions(&self, phrases: &str, common_words: &str, rare_chars: &str) -> Result<(), String> {
        let additions = RsAdditions {
            phrases: phrases.to_string(),
            common_words: common_words.to_string(),
            rare_chars: rare_chars.to_string(),
            ..Default::default()
        };
        self.reload(additions)
    }

    pub(crate) fn reload(&self, additions: RsAdditions) -> Result<(), String> {
        self.listener.told_lists(&additions.phrases, &additions.common_words);
        self.engine.reload(self.time(), Some(additions)).map_err(|e| describe(&e))
    }

    /// How a held candidate is taken out of 自定义短语 or 常用词; None where the keyboard cannot write the app's files.
    pub fn keep_lists(&self, save: Option<SaveList>) {
        self.listener.lists.lock().unwrap_or_else(|p| p.into_inner()).save = save;
    }

    /// The user directory's lock, for letting go of it after a close that returned false ([StoreLock::let_go]).
    pub fn store(&self) -> StoreLock {
        self.lock.clone()
    }

    /// The keyboard was put away: what was learned is given a moment to be written.
    pub fn hidden(&self) {
        self.engine.put_away(&self.time());
    }

    /// Closes the engine, waiting up to [timeout_ms] for its writes; false if they outlast it, and then the user
    /// directory's lock is kept until they end ([StoreLock::keep_until]), or until the platform lets go of it.
    pub fn close(&mut self, timeout_ms: u64) -> Result<bool, String> {
        let engine = self.engine.clone();
        self.close_awaiting(timeout_ms, move |ms| engine.await_writes(ms))
    }

    /// [close] with [writes] waiting up to the ms given for the writes, true once they ended: a test's to hold.
    pub(crate) fn close_awaiting(
        &mut self,
        timeout_ms: u64,
        writes: impl FnMut(u64) -> bool + Send + 'static,
    ) -> Result<bool, String> {
        self.closed = true;
        let closed = self
            .lock
            .closing(|| {
                #[cfg(test)]
                IN_CLOSE.with(|probe| probe.borrow_mut().as_mut().map(|f| f()));
                let _ = self.host.close_host();
                self.engine.close_engine()
            })
            .map_err(|e| describe(&e));
        let written = self.lock.after_writes(timeout_ms, writes);
        closed.map(|()| written)
    }
}

// dropped unclosed: closed first, so the lock outlives the writes (the fields alone would drop the lock with them)
impl Drop for Typist {
    fn drop(&mut self) {
        if !self.closed {
            let _ = self.close(0);
        }
    }
}

pub(crate) fn describe(e: &EngineError) -> String {
    format!("{e:?}")
}

impl Typist {
    /// The host's `keys`: each key's first mark, as Android's keyboard shows them on its keys and long presses; none
    /// in English.
    pub fn punctuation_keys(&self) -> Vec<(String, String)> {
        let keys = self.host.punctuation_keys().unwrap_or_default();
        keys.into_iter().map(|p| (p.key.lossy(), p.value.lossy())).collect()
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

// a table's AutoSelect without its TopOnNext is from before there was one (HarmonyOS, iOS, a backup): 顶字 as
// AutoSelect had it, as Android's `load` reads androidengine.conf
fn topped_as_before(options: &[(String, String)]) -> Vec<(String, String)> {
    let known = EngineOptions::new();
    let mut out = options.to_vec();
    for (key, value) in options {
        let Some(group) = key.strip_suffix(&format!("/{AUTO_SELECT}")) else { continue };
        let top = format!("{group}/{TOP_ON_NEXT}");
        if known.get(&top).is_some() && !options.iter().any(|(k, _)| *k == top) {
            out.push((top, value.clone()));
        }
    }
    out
}

#[cfg(test)]
mod topped_tests {
    use super::*;

    fn top(options: &[(&str, &str)]) -> Option<String> {
        let options: Vec<(String, String)> = options.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        let mut tree = ConfigTree::new();
        for (key, value) in topped_as_before(&options) {
            tree.at(&key).value = value;
        }
        let mut read = EngineOptions::new();
        read.set_page(im::PINYIN, &tree);
        read.get("Wubi/TopOnNext").map(str::to_string)
    }

    #[test]
    fn an_auto_select_saved_before_top_on_next_keeps_both_off() {
        assert_eq!(top(&[("Wubi/AutoSelect", "False")]).as_deref(), Some("False"));
        assert_eq!(top(&[("Wubi/AutoSelect", "False"), ("Wubi/TopOnNext", "True")]).as_deref(), Some("True"));
        assert_eq!(top(&[]).as_deref(), Some("True"));
        // 笔画 has AutoSelect's like of no TopOnNext: nothing made up for it
        assert!(topped_as_before(&[("Stroke/AutoSelect".into(), "False".into())]).len() == 1);
    }
}
