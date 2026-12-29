//! The surface Swift imports (`Keyboard`): one call a key, the reply saying what to delete, commit and show. Every
//! call on the thread that made it (the keyboard's main thread; the engine refuses others). Conversions only; the
//! logic is the shared typist's.

use std::collections::HashMap;
use std::fs::File;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;
use youmo_kept::files::Trouble;
use youmo_kept::panel::GivenPhrases;
use youmo_typist::fonts;
use youmo_typist::opener::Opener as Policy;
use youmo_typist::typist::{Key, LearnedWord, OpenError, Reply, StoreLock, Typist};

mod address_lists_door;
mod addresses_door;
mod aux_code_door;
#[path = "../../backup/door/uniffi.rs"]
mod backup;
mod backups_door;
mod base_door;
mod boards_door;
mod card_door;
mod clears;
mod clock_door;
mod dictionaries_door;
mod double_space_door;
mod editing;
mod field_door;
mod field_walk;
mod fx_door;
mod guide_door;
mod import_door;
mod journal_door;
mod kept_door;
mod key_lists_door;
mod last_commit_door;
mod layouts_door;
mod log_door;
mod looks_door;
mod mark_offers_door;
mod menu_door;
mod methods_door;
mod nine_letters_door;
mod offers_door;
mod opened_file_door;
mod pages_door;
mod panels_door;
mod panics;
mod pet_door;
mod restore_door;
mod scene;
mod scheme_door;
mod search_door;
mod settings_door;
mod sizes_door;
mod sticky_door;
mod style_door;
mod swipe_door;
mod text_variables_door;
mod themes;
mod toggles_door;
mod touch_door;
mod unicode_door;
mod words_door;
mod zones_door;

uniffi::setup_scaffolding!();

mod replay_door;
#[cfg(feature = "replay")]
mod replay_doors;

// for youmo-platforms' test, which holds the list and the keyboards of each platform to platforms.tsv
pub use boards_door::board_choices;
pub use layouts_door::{ChosenLayouts, LayoutPage};
pub use settings_door::SettingValue;
pub use touch_door::DONE;

/// What the [index]th of a list's words says now, and the variables text it is filled in from.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct LiveWord {
    pub index: i32,
    pub text: String,
    pub template: String,
}

impl From<youmo_typist::typist::LiveWord> for LiveWord {
    fn from(w: youmo_typist::typist::LiveWord) -> Self {
        LiveWord { index: w.index, text: w.text, template: w.template }
    }
}

/// What one key or pick does to the field and the bar: delete [delete_before] code points before the cursor, insert
/// [commit] and move the cursor back by [cursor_back], show [aux], [preedit] and [candidates], each with its one of
/// [hints] if any; [handed_back]: then do the key's own work in the field (Enter, or a Backspace the engine left).
#[derive(uniffi::Record)]
pub struct KeyReply {
    pub commit: String,
    pub delete_before: i32,
    pub preedit: String,
    /// In UTF-16 units.
    pub preedit_cursor: i32,
    /// The syllables of [preedit] a tap lists, each its first and last place one after another, and which is listed, -1
    /// for none.
    pub code_syllables: Vec<i32>,
    pub syllable_listed: i32,
    /// The places of [preedit] read as other keys than typed, as [code_syllables].
    pub corrected: Vec<i32>,
    pub candidates: Vec<String>,
    pub predicting: bool,
    pub has_previous_page: bool,
    pub has_next_page: bool,
    pub handed_back: bool,
    /// The nine keys' syllables offered for what is typed, and the list's id their picks name ([syllable_key]).
    pub syllables: Vec<String>,
    pub syllables_id: i32,
    /// [syllables] as VoiceOver says them where that is not as shown (a key's letter as 字母 A); empty: as shown.
    pub syllables_said: Vec<String>,
    pub hints: Vec<String>,
    /// Each candidate's readings, one a code point; none at all where none has.
    pub readings: Vec<Vec<String>>,
    /// Those of [candidates] of variables; a pick names one by its text in [candidates].
    pub live: Vec<LiveWord>,
    pub cursor_back: i32,
    pub aux: String,
    /// 快速输入 is open: the preedit is its keyword, the candidates its phrases.
    pub quick_phrase: bool,
    /// Its ＋添加 was picked.
    pub add_phrase: bool,
    /// 展开候选's bar: lone characters only, as the engine lists them.
    pub singles_only: bool,
    /// The candidate bar's 形: shown, and lit.
    pub aux_code_offered: bool,
    pub aux_code_on: bool,
    /// The candidate of the page space commits, drawn as the first; -1 none. After [lead_in] ms only, till then none is.
    pub lead: i32,
    pub lead_in: i64,
}

impl From<Reply> for KeyReply {
    fn from(r: Reply) -> Self {
        KeyReply {
            commit: r.commit,
            delete_before: r.delete_before,
            preedit: r.preedit,
            preedit_cursor: r.preedit_cursor,
            code_syllables: r.code_syllables,
            syllable_listed: r.syllable_listed,
            corrected: r.corrected,
            candidates: r.candidates,
            predicting: r.predicting,
            has_previous_page: r.has_previous_page,
            has_next_page: r.has_next_page,
            handed_back: r.handed_back,
            syllables: r.syllables,
            syllables_id: r.syllables_id,
            syllables_said: r.syllables_said,
            hints: r.hints,
            readings: r.readings,
            live: r.live.into_iter().map(Into::into).collect(),
            cursor_back: r.cursor_back,
            aux: r.aux,
            quick_phrase: r.quick_phrase,
            add_phrase: r.add_phrase,
            singles_only: r.singles_only,
            aux_code_offered: r.aux_code_offered,
            aux_code_on: r.aux_code_on,
            lead: r.lead,
            lead_in: r.lead_in,
        }
    }
}

/// The emoji, and the characters one at a time, that candidates may hold and a font may lack.
#[derive(uniffi::Record)]
pub struct FontTexts {
    pub emoji: Vec<String>,
    pub text: Vec<String>,
}

/// A learned word on the app's word page.
#[derive(uniffi::Record)]
pub struct Word {
    pub text: String,
    pub pinyin: String,
}

impl From<LearnedWord> for Word {
    fn from(w: LearnedWord) -> Self {
        Word { text: w.text, pinyin: w.pinyin }
    }
}

#[derive(Debug, uniffi::Error)]
pub enum TypingError {
    /// The other process (the app or the keyboard) has the learning store past the wait.
    Busy,
    /// Of the clipboard's, the quick phrases' or the lists' files (youmo-kept).
    Kept {
        trouble: Trouble,
    },
    Failed {
        message: String,
    },
}

impl std::fmt::Display for TypingError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TypingError::Busy => f.write_str("the learning store is in use"),
            TypingError::Kept { trouble } => f.write_str(trouble.said()),
            TypingError::Failed { message } => f.write_str(message),
        }
    }
}

impl std::error::Error for TypingError {}

fn failed(message: String) -> TypingError {
    TypingError::Failed { message }
}

#[derive(uniffi::Object)]
pub struct Keyboard {
    // UniFFI's objects are shared; the engine is still called from one thread, so the lock is never contended
    typist: Mutex<Typist>,
    // apart from the typist: let go of from another thread while a call may hold it
    store: StoreLock,
    keeps: bool,
    phrases: Mutex<Option<GivenPhrases>>,
}

impl Keyboard {
    fn of(typist: Typist) -> Arc<Keyboard> {
        let store = typist.store();
        let keeps = typist.keeps();
        Arc::new(Keyboard { typist: Mutex::new(typist), store, keeps, phrases: Mutex::default() })
    }

    // [assets]: Opener::open's
    fn over(
        data: &str,
        assets: Option<&str>,
        user_dir: Option<&str>,
        offset_ms: i32,
        lock_wait_ms: u32,
    ) -> Result<Arc<Keyboard>, TypingError> {
        let wait = Duration::from_millis(u64::from(lock_wait_ms));
        let lent = assets.map(|d| lent(Path::new(d))).unwrap_or_default();
        let source = youmo_pack::DataSource::open(Path::new(data))
            .and_then(|pack| lent.into_iter().try_fold(pack, |s, (n, f, o, l)| s.lend(&n, f, o, l)))
            .map_err(|e| failed(format!("{data}: {e}")))?;
        let typist = Typist::over(source, user_dir.map(Path::new), offset_ms, wait).map_err(|e| match e {
            OpenError::Busy => TypingError::Busy,
            OpenError::Failed(m) => failed(m),
        })?;
        Ok(Keyboard::of(typist))
    }

    fn typist(&self) -> MutexGuard<'_, Typist> {
        self.typist.lock().unwrap_or_else(|p| p.into_inner())
    }
}

#[uniffi::export]
impl Keyboard {
    /// [data]: the text pack's `.youmopack` or a directory of its files; [user_dir]: where learning is kept, none for
    /// memory alone; [offset_ms]: the time zone's offset now; [lock_wait_ms]: how long to wait for the other
    /// process to let go of [user_dir] (Busy past it). Throws Failed when pinyin's data does not open.
    #[uniffi::constructor]
    pub fn new(
        data: String,
        user_dir: Option<String>,
        offset_ms: i32,
        lock_wait_ms: u32,
    ) -> Result<Arc<Self>, TypingError> {
        Keyboard::over(&data, None, user_dir.as_deref(), offset_ms, lock_wait_ms)
    }

    /// Whether what it learns is kept: false when it learns in memory alone (the store busy, not to be had).
    pub fn keeps(&self) -> bool {
        self.keeps
    }

    /// Each punctuation key's first mark, as the keys, their bubbles and long presses show it.
    pub fn punctuation_keys(&self) -> HashMap<String, String> {
        crate::panics::calm(HashMap::new, || self.typist().punctuation_keys().into_iter().collect())
    }

    /// [key]: a character as typed, or `space`, `backspace`, `enter`, `pageUp`, `pageDown`, `keypad:<digit>`.
    pub fn key(&self, key: String, learning: bool) -> Result<KeyReply, TypingError> {
        // the key's name is not in the message: a log may be read by others, a name is what was typed
        let k = Key::named(&key).ok_or_else(|| failed("no such key".to_string()))?;
        self.typist().key(k, learning).map(Into::into).map_err(failed)
    }

    /// The [index]th candidate of the page shown; nothing where it no longer is [text].
    pub fn pick(&self, index: i32, text: String, learning: bool) -> Result<KeyReply, TypingError> {
        self.typist().pick(index, &text, learning).map(Into::into).map_err(failed)
    }

    /// The whole list's first candidate committed and the rest of what is typed dropped.
    pub fn commit_first(&self, learning: bool) -> Result<KeyReply, TypingError> {
        self.typist().commit_first(learning).map(Into::into).map_err(failed)
    }

    /// All there is to test the system's fonts for; any thread, and no key waits for it.
    pub fn font_asks(&self) -> FontTexts {
        let none = || FontTexts { emoji: Vec::new(), text: Vec::new() };
        crate::panics::calm(none, || {
            let fonts = self.typist().fonts();
            let t = fonts.asks();
            FontTexts { emoji: t.emoji, text: t.text }
        })
    }

    /// Those of [font_asks] the fonts lack: no candidates from now on.
    pub fn fonts_lack(&self, lacking: FontTexts) -> Result<(), TypingError> {
        let lacking = fonts::FontTexts { emoji: lacking.emoji, text: lacking.text };
        self.typist().fonts().lack(lacking).map_err(failed)
    }

    pub fn reset(&self) -> Result<KeyReply, TypingError> {
        self.typist().reset().map(Into::into).map_err(failed)
    }

    pub fn set_offset(&self, offset_ms: i32) {
        crate::panics::calm(
            || {},
            || {
                self.typist().set_offset(offset_ms);
            },
        )
    }

    pub fn mapped(&self) -> Result<Vec<String>, TypingError> {
        self.typist().mapped().map_err(failed)
    }

    /// The learned words, for the app's word page.
    pub fn learned_words(&self) -> Result<Vec<Word>, TypingError> {
        self.typist().learned_words().map(|v| v.into_iter().map(Into::into).collect()).map_err(failed)
    }

    /// Closes the engine and lets go of the learning store, waiting up to [timeout_ms] for its writes; false if they
    /// outlast it, and then the store is kept until they end: [let_go] before the process may be suspended.
    pub fn close(&self, timeout_ms: u32) -> Result<bool, TypingError> {
        self.typist().close(u64::from(timeout_ms)).map_err(failed)
    }

    /// After a close that returned false: waits up to [timeout_ms] for the writes, then lets go of the learning
    /// store anyway (a process suspended holding it is killed); true if they ended first. Any thread. Before the
    /// close the store is kept (false): let go of then, the close could write over another process's writes.
    pub fn let_go(&self, timeout_ms: u32) -> bool {
        crate::panics::calm(|| false, || self.store.let_go(Duration::from_millis(u64::from(timeout_ms))))
    }

    /// Whether this process holds the learning store (none for memory alone, or a store it may not write).
    pub fn holds_store(&self) -> bool {
        crate::panics::calm(|| true, || self.store.held())
    }
}

/// Opens the keyboard's engine by one policy (`youmo-typist`'s): a pack that failed is not tried again until an import
/// changes its file; a learning store busy or not to be had gives an engine that learns in memory ([Keyboard::keeps]).
#[derive(uniffi::Object, Default)]
pub struct Opener {
    policy: Policy,
}

#[uniffi::export]
impl Opener {
    #[uniffi::constructor]
    pub fn new() -> Arc<Self> {
        Arc::new(Opener::default())
    }

    /// As [Keyboard::new]; nil when this same pack failed before. Throws Failed when it does not open now. [assets]:
    /// the directory of the keyboard's own engine files, what Android's APK holds rather than the text pack (the
    /// emoji, 拆字), lent to a pack file.
    pub fn open(
        &self,
        data: String,
        assets: Option<String>,
        user_dir: Option<String>,
        offset_ms: i32,
        lock_wait_ms: u32,
    ) -> Result<Option<Arc<Keyboard>>, TypingError> {
        let path = Path::new(&data);
        let user_dir = user_dir.as_deref().map(Path::new);
        let wait = Duration::from_millis(u64::from(lock_wait_ms));
        let opened = if path.is_file() {
            // a pack file is the keyboard's only unchecked input: its signature again (64 bytes and the manifest)
            head(path).map_err(refused)?;
            let unread = |e: std::io::Error| failed(format!("{data}: {e}"));
            let file = File::open(path).map_err(unread)?;
            let size = file.metadata().map_err(unread)?.len();
            let lent = assets.map(|d| lent(Path::new(&d))).unwrap_or_default();
            self.policy.open_within(file, 0, size, &data, lent, user_dir, offset_ms, wait)
        } else {
            self.policy.open(path, user_dir, offset_ms, wait)
        };
        Ok(opened.map_err(failed)?.map(Keyboard::of))
    }
}

/// The files of [dir] under the names the engine asks for: `engine/<file>`, and one in a directory of it by its path
/// there (`unicode/charselectdata`, the host's); one not read is as if not there.
fn lent(dir: &Path) -> Vec<(String, File, u64, u64)> {
    let files = std::fs::read_dir(dir).into_iter().flatten().flatten();
    let mut lent = Vec::new();
    for f in files {
        let Some(name) = f.file_name().to_str().map(str::to_string) else { continue };
        if f.file_type().is_ok_and(|t| t.is_dir()) {
            let inner = std::fs::read_dir(f.path()).into_iter().flatten().flatten();
            lent.extend(inner.filter_map(|g| opened(&g.path(), format!("{name}/{}", g.file_name().to_str()?))));
        } else {
            lent.extend(opened(&f.path(), format!("engine/{name}")));
        }
    }
    lent
}

fn opened(path: &Path, name: String) -> Option<(String, File, u64, u64)> {
    let file = File::open(path).ok()?;
    let size = file.metadata().ok()?.len();
    Some((name, file, 0, size))
}

/// A text pack checked through: its version and format.
#[derive(uniffi::Record)]
pub struct PackInfo {
    pub version: i32,
    pub format: i32,
    pub size: u64,
}

// what is told of a refused pack; an unlisted file's name is never in it (the sender chose it)
fn refused(r: youmo_pack::shelf::Refusal) -> TypingError {
    use youmo_pack::shelf::Refusal;
    failed(match r {
        Refusal::NotAPack(_) => "不是幽默输入法的资源包".to_string(),
        Refusal::BadSignature(_) => "签名不对：不是幽默输入法发布的包".to_string(),
        Refusal::BadFile(f) if f == youmo_pack::shelf::UNLISTED => "包里有不该有的文件，请重新下载".to_string(),
        Refusal::BadFile(f) => format!("包里的文件坏了（{f}），请重新下载"),
        Refusal::Incompatible(m) => {
            let checker = youmo_pack::built::checker();
            if checker.requirement(m.kind).needs_newer_app(&m) {
                "这个包比 App 新，请先更新 App".to_string()
            } else {
                "这个包太旧，请下载新版".to_string()
            }
        }
        Refusal::NoSpace { .. } => "空间不够".to_string(),
        Refusal::Unreadable(e) => format!("读不了：{}", youmo_pack::shelf::shown(&e)),
        Refusal::Unsupported(..) => "这台设备用不了这个包".to_string(),
    })
}

// room past the pack itself for the zip's headers and the file system
const SPACE_MARGIN: u64 = 16 << 20;

/// Reads the pack at [path] through as Android's import does (signature, manifest, every file's hash) and writes it to
/// [out] as the build makes packs (STORED, to be mapped in place) whatever zip it came as; nothing left at [out] if it
/// is refused. Refused before anything is written: a pack not a text pack, one no newer than the app's [own] (its
/// version), one that does not fit in [free] bytes, or one older than the [installed] version. Throws Failed saying why.
#[uniffi::export]
pub fn check_pack(
    path: String,
    out: String,
    free: u64,
    own: Option<i32>,
    installed: Option<i32>,
) -> Result<PackInfo, TypingError> {
    checked(&youmo_pack::built::checker(), Path::new(&path), Path::new(&out), free, own, installed)
}

fn checked(
    checker: &youmo_pack::shelf::Checker,
    path: &Path,
    out: &Path,
    free: u64,
    own: Option<i32>,
    installed: Option<i32>,
) -> Result<PackInfo, TypingError> {
    use youmo_pack::manifest::PackKind;
    use youmo_pack::shelf::Refusal;
    let checking = checker.begin(path).map_err(refused)?;
    let m = checking.manifest();
    if m.kind != PackKind::Text {
        return Err(failed("这是语音包，不是文字包".to_string()));
    }
    // before the room is asked for: what the app has already needs none
    if let Some(own) = own.filter(|&v| m.version <= v) {
        return Err(failed(format!("App 自带的文字包（v{own}）不比它旧，不用导入")));
    }
    let need = m.size().saturating_add(SPACE_MARGIN);
    if need > free {
        return Err(refused(Refusal::NoSpace { need, free }));
    }
    if installed.is_some_and(|v| m.version < v) {
        return Err(failed(format!("这个包（{}）比已导入的（{}）旧", m.version, installed.unwrap_or_default())));
    }
    let m = checking.write_to(out).map_err(refused)?;
    Ok(PackInfo { version: m.version, format: m.format, size: m.size() })
}

/// The pack installed at [path], its signature checked again by this build's keys: a pack an earlier (debug) build
/// took is not used by a release one. Throws Failed saying why.
#[uniffi::export]
pub fn installed_pack(path: String) -> Result<PackInfo, TypingError> {
    let m = head(Path::new(&path)).map_err(refused)?;
    Ok(PackInfo { version: m.version, format: m.format, size: m.size() })
}

/// How many large sentence models this process's engines hold in memory now.
#[uniffi::export]
pub fn large_models() -> u32 {
    crate::panics::calm(|| 0, youmo_engine_ffi::large_models)
}

/// The nine keys' [digit] as a key while typing pinyin by them; nil for no digit.
#[uniffi::export]
pub fn nine_key(digit: u32) -> Option<String> {
    youmo_typist::typist::nine_key(digit).map(String::from)
}

/// The [index]th of the syllables a reply offered in list [id], as a key; nil for none.
#[uniffi::export]
pub fn syllable_key(index: i32, id: i32) -> Option<String> {
    crate::panics::calm(|| None, || youmo_typist::typist::syllable(index, id).map(String::from))
}

// the signed head, and a format and version this build reads (an older or newer pack is Incompatible, as at import)
fn head(path: &Path) -> Result<youmo_pack::manifest::Manifest, youmo_pack::shelf::Refusal> {
    use youmo_pack::shelf::{Refusal, Status};
    let checker = youmo_pack::built::checker();
    match checker.judge(&checker.installed(path)?) {
        Status::Ready(m) => Ok(m),
        Status::NeedsUpdate(m) | Status::NeedsNewerApp(m) | Status::Damaged(m) => Err(Refusal::Incompatible(m)),
        Status::Missing => Err(Refusal::NotAPack(String::new())),
    }
}

/// Why the keyboard cannot use a pack, as Android's gate (PackGateView) says it.
#[derive(uniffi::Enum, Debug, PartialEq, Eq)]
pub enum PackGate {
    /// Not a pack this build trusts: as none, imported anew (Android reads it as missing).
    Unsigned,
    /// Older than this build reads: [version] is the oldest it takes.
    NeedsUpdate {
        version: i32,
    },
    /// Made for a newer app: [version] is the pack's.
    NeedsNewerApp {
        version: i32,
    },
    Damaged,
}

/// Whether the text pack at [path] has 五笔 98's tables (v2 on).
#[uniffi::export]
pub fn pack_has_wubi98(path: String) -> bool {
    use youmo_engine::runtime::{im, shelf};
    let Ok(pack) = youmo_pack::DataSource::open(Path::new(&path)) else { return false };
    let has =
        |m| shelf::table_method(m).is_some_and(|t| pack.find(&format!("{}/{}", shelf::TABLE_DIR, t.file)).is_ok());
    has(im::WUBI98) && has(im::WUBI_PINYIN98)
}

/// `AuxCode`'s values whose table the text pack at [path] does not have: all but 自然码 before v5, or where it does not
/// open.
#[uniffi::export]
pub fn pack_aux_codes_lacking(path: String) -> Vec<String> {
    use youmo_engine::stroke::aux_code::AuxScheme;
    let pack = youmo_pack::DataSource::open(Path::new(&path)).ok();
    let lacking = AuxScheme::lacking(|f| pack.as_ref().is_some_and(|p| p.find(f).is_ok()));
    lacking.into_iter().map(|s| s.key().to_string()).collect()
}

/// The gate for the pack at [path] when its head is what stops it; nil when the head is fine (a pack that still does
/// not open is damaged).
#[uniffi::export]
pub fn pack_gate(path: String) -> Option<PackGate> {
    crate::panics::calm(|| None, || head(Path::new(&path)).err().map(gate_of))
}

fn gate_of(r: youmo_pack::shelf::Refusal) -> PackGate {
    use youmo_pack::shelf::Refusal;
    match r {
        Refusal::NotAPack(_) | Refusal::BadSignature(_) => PackGate::Unsigned,
        Refusal::Incompatible(m) => {
            let needed = youmo_pack::built::checker().requirement(m.kind).clone();
            if needed.needs_newer_app(&m) {
                PackGate::NeedsNewerApp { version: m.version }
            } else {
                PackGate::NeedsUpdate { version: needed.min_version.get(&m.engine).copied().unwrap_or(m.version) }
            }
        }
        _ => PackGate::Damaged,
    }
}

#[cfg(test)]
mod lent_tests {
    use super::*;

    #[test]
    fn the_keyboards_files_are_lent_as_the_engine_asks_for_them() {
        let dir = std::env::temp_dir().join(format!("youmo-lent-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("emoji.data"), b"abc").unwrap();
        let files: Vec<_> = lent(&dir).into_iter().map(|(name, _, from, size)| (name, from, size)).collect();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(files, [("engine/emoji.data".to_string(), 0, 3)]);
        assert!(lent(&dir).is_empty());
    }
}

#[cfg(test)]
mod gate_tests {
    use super::*;
    use youmo_pack::built::{TEXT_FORMAT, TEXT_MIN_FORMAT, TEXT_MIN_VERSION};
    use youmo_pack::manifest::{Manifest, PackKind};
    use youmo_pack::shelf::Refusal;

    fn text(version: i32, format: i32) -> Manifest {
        Manifest {
            kind: PackKind::Text,
            version,
            format,
            files: vec![],
            key: String::new(),
            engine: PackKind::Text.engine().into(),
        }
    }

    #[test]
    fn gates_as_android_says_them() {
        assert_eq!(gate_of(Refusal::BadSignature("test".into())), PackGate::Unsigned);
        assert_eq!(gate_of(Refusal::NotAPack("no manifest.json".into())), PackGate::Unsigned);
        assert_eq!(
            gate_of(Refusal::Incompatible(text(TEXT_MIN_VERSION + 3, TEXT_FORMAT + 1))),
            PackGate::NeedsNewerApp { version: TEXT_MIN_VERSION + 3 }
        );
        assert_eq!(
            gate_of(Refusal::Incompatible(text(TEXT_MIN_VERSION, TEXT_MIN_FORMAT - 1))),
            PackGate::NeedsUpdate { version: TEXT_MIN_VERSION }
        );
        assert_eq!(gate_of(Refusal::Unreadable("gone".into())), PackGate::Damaged);
        assert_eq!(pack_gate("/nonexistent/text.youmopack".into()), Some(PackGate::Damaged));
    }
}

#[cfg(test)]
mod import_tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};
    use sha2::{Digest, Sha256};
    use youmo_pack::built::{TEXT_FORMAT, TEXT_MIN_VERSION, requirements};
    use youmo_pack::manifest::hex;
    use youmo_pack::shelf::Checker;
    use youmo_pack::testing::{any_zip, scratch, test_seed};

    const DATA: &[u8] = b"the text pack's words, more than a line of them";

    fn pack(version: i32, deflate: bool) -> Vec<u8> {
        let manifest = format!(
            r#"{{"pack":"text","version":{version},"format":{TEXT_FORMAT},"key":"test","files":[{{"path":"engine/pinyin.data","size":{},"sha256":"{}"}}]}}"#,
            DATA.len(),
            hex(&Sha256::digest(DATA))
        );
        let signature = SigningKey::from_bytes(&test_seed()).sign(manifest.as_bytes()).to_bytes();
        let files =
            [("manifest.json", manifest.as_bytes()), ("manifest.sig", &signature), ("engine/pinyin.data", DATA)];
        any_zip(&files, deflate, deflate)
    }

    fn take(name: &str, pack: &[u8], free: u64, own: Option<i32>) -> Result<i32, String> {
        let key = SigningKey::from_bytes(&test_seed()).verifying_key().to_bytes();
        let checker = Checker::new(vec![key], requirements()).unwrap();
        let dir = scratch(&format!("ios-import-{name}"));
        let (picked, out) = (dir.join("in.zip"), dir.join("text.youmopack.part"));
        std::fs::write(&picked, pack).unwrap();
        let r = checked(&checker, &picked, &out, free, own, None);
        assert_eq!(out.exists(), r.is_ok());
        r.map(|m| m.version).map_err(|e| {
            let TypingError::Failed { message } = e else { panic!("{e:?}") };
            message
        })
    }

    // @Uat("ST-63")
    #[test]
    fn a_pack_no_newer_than_the_apps_own_is_refused_before_the_room_is_asked_for() {
        let own = TEXT_MIN_VERSION + 1;
        let told = Err(format!("App 自带的文字包（v{own}）不比它旧，不用导入"));
        for deflate in [false, true] {
            assert_eq!(take("own", &pack(own, deflate), 0, Some(own)), told, "{deflate}");
            assert_eq!(take("own", &pack(own - 1, deflate), 0, Some(own)), told, "{deflate}");
            assert_eq!(take("own", &pack(own + 1, deflate), 0, Some(own)), Err("空间不够".into()), "{deflate}");
            assert_eq!(take("own", &pack(own + 1, deflate), u64::MAX, Some(own)), Ok(own + 1), "{deflate}");
            assert_eq!(take("own", &pack(own, deflate), u64::MAX, None), Ok(own), "{deflate}");
        }
    }

    #[test]
    fn a_pack_cut_off_says_to_download_it_again() {
        for deflate in [false, true] {
            let whole = pack(TEXT_MIN_VERSION, deflate);
            // within the last file, the end record's 22 bytes after it
            let cut = &whole[..whole.len() - 22 - 30];
            let told = "包里的文件坏了（engine/pinyin.data），请重新下载";
            assert_eq!(take("cut", cut, u64::MAX, None), Err(told.into()), "{deflate}");
        }
    }
}
