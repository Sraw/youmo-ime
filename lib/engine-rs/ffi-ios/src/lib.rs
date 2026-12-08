//! The surface Swift imports (`Keyboard`): one call a key, the reply saying what to delete, commit and show. Every
//! call on the thread that made it (the keyboard's main thread; the engine refuses others). Conversions only; the
//! logic is the shared typist's.

use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;
use youmo_typist::opener::Opener as Policy;
use youmo_typist::typist::{Key, LearnedWord, OpenError, Reply, StoreLock, Typist};

uniffi::setup_scaffolding!();

mod replay_door;

/// What one key or pick does to the field and the bar: delete [delete_before] characters before the cursor, insert
/// [commit], show [preedit] and [candidates]; [handed_back]: then do the key's own work in the field (Enter, or a
/// Backspace the engine left).
#[derive(uniffi::Record)]
pub struct KeyReply {
    pub commit: String,
    pub delete_before: i32,
    pub preedit: String,
    pub candidates: Vec<String>,
    pub predicting: bool,
    pub has_previous_page: bool,
    pub has_next_page: bool,
    pub handed_back: bool,
}

impl From<Reply> for KeyReply {
    fn from(r: Reply) -> Self {
        KeyReply {
            commit: r.commit,
            delete_before: r.delete_before,
            preedit: r.preedit,
            candidates: r.candidates,
            predicting: r.predicting,
            has_previous_page: r.has_previous_page,
            has_next_page: r.has_next_page,
            handed_back: r.handed_back,
        }
    }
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
    Failed {
        message: String,
    },
}

impl std::fmt::Display for TypingError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TypingError::Busy => f.write_str("the learning store is in use"),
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
}

impl Keyboard {
    fn of(typist: Typist) -> Arc<Keyboard> {
        let store = typist.store();
        let keeps = typist.keeps();
        Arc::new(Keyboard { typist: Mutex::new(typist), store, keeps })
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
        let wait = Duration::from_millis(u64::from(lock_wait_ms));
        let typist = Typist::open(Path::new(&data), user_dir.as_deref().map(Path::new), offset_ms, wait).map_err(
            |e| match e {
                OpenError::Busy => TypingError::Busy,
                OpenError::Failed(m) => failed(m),
            },
        )?;
        Ok(Keyboard::of(typist))
    }

    /// Whether what it learns is kept: false when it learns in memory alone (the store busy, not to be had).
    pub fn keeps(&self) -> bool {
        self.keeps
    }

    /// [key]: a character as typed, or `space`, `backspace`, `enter`, `pageUp`, `pageDown`.
    pub fn key(&self, key: String, learning: bool) -> Result<KeyReply, TypingError> {
        // the key's name is not in the message: a log may be read by others, a name is what was typed
        let k = Key::named(&key).ok_or_else(|| failed("no such key".to_string()))?;
        self.typist().key(k, learning).map(Into::into).map_err(failed)
    }

    /// The [index]th candidate of the page shown.
    pub fn pick(&self, index: i32, learning: bool) -> Result<KeyReply, TypingError> {
        self.typist().pick(index, learning).map(Into::into).map_err(failed)
    }

    pub fn reset(&self) -> Result<KeyReply, TypingError> {
        self.typist().reset().map(Into::into).map_err(failed)
    }

    pub fn set_offset(&self, offset_ms: i32) {
        self.typist().set_offset(offset_ms);
    }

    /// `LOW`, `MEDIUM` or `HIGH`: which sentence models run.
    pub fn set_model_level(&self, level: String) -> Result<(), TypingError> {
        self.typist().set_model_level(&level).map_err(failed)
    }

    pub fn mapped(&self) -> Result<Vec<String>, TypingError> {
        self.typist().mapped().map_err(failed)
    }

    /// The messages since the last take, oldest first.
    pub fn take_logs(&self) -> Vec<String> {
        self.typist().take_logs()
    }

    /// The learned words, for the app's word page.
    pub fn learned_words(&self) -> Result<Vec<Word>, TypingError> {
        self.typist().learned_words().map(|v| v.into_iter().map(Into::into).collect()).map_err(failed)
    }

    /// Forgets a learned word as listed; false if it is not learned.
    pub fn forget(&self, text: String, pinyin: String) -> Result<bool, TypingError> {
        self.typist().forget(&text, &pinyin).map_err(failed)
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
        self.store.let_go(Duration::from_millis(u64::from(timeout_ms)))
    }

    /// Whether this process holds the learning store (none for memory alone, or a store it may not write).
    pub fn holds_store(&self) -> bool {
        self.store.held()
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

    /// As [Keyboard::new]; nil when this same pack failed before. Throws Failed when it does not open now.
    pub fn open(
        &self,
        data: String,
        user_dir: Option<String>,
        offset_ms: i32,
        lock_wait_ms: u32,
    ) -> Result<Option<Arc<Keyboard>>, TypingError> {
        // a pack file is the keyboard's only unchecked input: its signature again (64 bytes and the manifest)
        if Path::new(&data).is_file() {
            installed_pack(data.clone())?;
        }
        let wait = Duration::from_millis(u64::from(lock_wait_ms));
        let opened = self.policy.open(Path::new(&data), user_dir.as_deref().map(Path::new), offset_ms, wait);
        Ok(opened.map_err(failed)?.map(Keyboard::of))
    }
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
/// is refused. Refused before anything is written: a pack not a text pack, one that does not fit in [free] bytes, or
/// one older than the [installed] version. Throws Failed saying why.
#[uniffi::export]
pub fn check_pack(path: String, out: String, free: u64, installed: Option<i32>) -> Result<PackInfo, TypingError> {
    use youmo_pack::manifest::PackKind;
    use youmo_pack::shelf::Refusal;
    let checking = youmo_pack::built::checker().begin(Path::new(&path)).map_err(refused)?;
    let m = checking.manifest();
    if m.kind != PackKind::Text {
        return Err(failed("这是语音包，不是文字包".to_string()));
    }
    let need = m.size().saturating_add(SPACE_MARGIN);
    if need > free {
        return Err(refused(Refusal::NoSpace { need, free }));
    }
    if installed.is_some_and(|v| m.version < v) {
        return Err(failed(format!("这个包（{}）比已导入的（{}）旧", m.version, installed.unwrap_or_default())));
    }
    let m = checking.write_to(Path::new(&out)).map_err(refused)?;
    Ok(PackInfo { version: m.version, format: m.format, size: m.size() })
}

/// The pack installed at [path], its signature checked again by this build's keys: a pack an earlier (debug) build
/// took is not used by a release one. Throws Failed saying why.
#[uniffi::export]
pub fn installed_pack(path: String) -> Result<PackInfo, TypingError> {
    let m = youmo_pack::built::checker().installed(Path::new(&path)).map_err(refused)?;
    Ok(PackInfo { version: m.version, format: m.format, size: m.size() })
}
