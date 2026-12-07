//! The N-API surface ArkTS imports (`import { Engine } from 'libyoumo_ohos.so'`): [Engine] over a [Typist], every
//! call on the thread that made it (the extension's ArkTS thread). Conversions only; the logic is the typist's.

use napi_derive_ohos::napi;
use napi_ohos::{Error, Result, Status};
use std::ffi::{CString, c_char, c_int, c_uint};
use std::fs::File;
use std::os::fd::BorrowedFd;
use std::path::Path;
use std::time::Duration;
use youmo_typist::opener::Opener as Policy;
use youmo_typist::typist::{self, Key, Level, Reply, Typist};

#[link(name = "hilog_ndk.z")]
unsafe extern "C" {
    fn OH_LOG_Print(kind: c_int, level: c_int, domain: c_uint, tag: *const c_char, fmt: *const c_char, ...) -> c_int;
}

// the ArkTS side's domain and tag, so `hilog | grep youmo` shows both
const DOMAIN: c_uint = 0x5970;
const LOG_APP: c_int = 0;

// the class is public; the message private, since an engine's message can quote what was typed
fn hilog(level: Level, class: &str, message: &str) {
    let level = match level {
        Level::Debug => 3,
        Level::Info => 4,
        Level::Warn => 5,
        Level::Error => 6,
    };
    let text = |s: &str| CString::new(s.replace('\0', " ")).unwrap_or_default();
    let (class, message) = (text(class), text(message));
    // SAFETY: NUL-terminated strings that outlive the call, two `%s` for two of them
    unsafe {
        OH_LOG_Print(
            LOG_APP,
            level,
            DOMAIN,
            c"youmo".as_ptr(),
            c"%{public}s: %{private}s".as_ptr(),
            class.as_ptr(),
            message.as_ptr(),
        );
    }
}

fn opening() {
    typist::set_sink(hilog);
}

/// What one key or pick does to the field and the bar (`Reply`), with JS's names.
#[napi(object)]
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

fn failed(e: String) -> Error {
    Error::new(Status::GenericFailure, e)
}

/// Opens engines by one policy (`youmo-typist`'s): a pack that failed is not tried again until it changes; a learning
/// directory that is busy or cannot be written yet gives an engine that learns in memory ([Engine::keeps] false).
#[napi]
pub struct Opener {
    policy: Policy,
}

fn engine(opened: std::result::Result<Option<Typist>, String>) -> Result<Option<Engine>> {
    Ok(opened.map_err(failed)?.map(|typist| Engine { typist }))
}

#[napi]
impl Opener {
    #[napi(constructor, catch_unwind)]
    pub fn new() -> Self {
        opening();
        Opener { policy: Policy::new() }
    }

    /// [data]: the text pack's `.youmopack` or a directory of its files; [userDir]: where learning is kept, none for
    /// memory alone; [offsetMs]: the time zone's offset now. Null when this same pack failed before; throws when it
    /// does not open now.
    #[napi(catch_unwind)]
    pub fn open(&self, data: String, user_dir: Option<String>, offset_ms: i32) -> Result<Option<Engine>> {
        engine(self.policy.open(Path::new(&data), user_dir.as_deref().map(Path::new), offset_ms, Duration::ZERO))
    }

    /// The same over a pack lying in [fd] from [offset] for [length] bytes, as `getRawFdSync` gives a HAP's rawfile;
    /// [fd] is the caller's to close.
    #[napi(catch_unwind)]
    pub fn within(
        &self,
        fd: i32,
        offset: i64,
        length: i64,
        user_dir: Option<String>,
        offset_ms: i32,
    ) -> Result<Option<Engine>> {
        if fd < 0 || offset < 0 || length < 0 {
            return Err(failed("no such region".to_string()));
        }
        // SAFETY: the caller holds fd open for this call; only a duplicate of it is kept
        let file = unsafe { BorrowedFd::borrow_raw(fd) }.try_clone_to_owned().map_err(|e| failed(e.to_string()))?;
        engine(self.policy.open_within(
            File::from(file),
            offset as u64,
            length as u64,
            "rawfile/text.youmopack",
            user_dir.as_deref().map(Path::new),
            offset_ms,
            Duration::ZERO,
        ))
    }
}

#[napi]
pub struct Engine {
    typist: Typist,
}

#[napi]
impl Engine {
    /// Whether what it learns is kept (false: in memory, the learning directory not writable yet).
    #[napi(catch_unwind)]
    pub fn keeps(&self) -> bool {
        self.typist.keeps()
    }

    /// [key]: a character as typed, or `space`, `backspace`, `enter`, `pageUp`, `pageDown`.
    #[napi(catch_unwind)]
    pub fn key(&mut self, key: String, learning: bool) -> Result<KeyReply> {
        // the key's name is not in the message: the log is public, a name is what was typed
        let k = Key::named(&key).ok_or_else(|| failed("no such key".to_string()))?;
        self.typist.key(k, learning).map(Into::into).map_err(failed)
    }

    /// The [index]th candidate of the page shown.
    #[napi(catch_unwind)]
    pub fn pick(&mut self, index: i32, learning: bool) -> Result<KeyReply> {
        self.typist.pick(index, learning).map(Into::into).map_err(failed)
    }

    #[napi(catch_unwind)]
    pub fn reset(&mut self) -> Result<KeyReply> {
        self.typist.reset().map(Into::into).map_err(failed)
    }

    #[napi(catch_unwind)]
    pub fn set_offset(&self, offset_ms: i32) {
        self.typist.set_offset(offset_ms);
    }

    /// True once the learning directory this engine opened without (not writable yet: el2 before the first unlock)
    /// can be written: close it and open another, which reads the learning there.
    #[napi(catch_unwind)]
    pub fn user_dir_ready(&self) -> bool {
        self.typist.user_dir_ready()
    }

    /// The messages since the last take, oldest first; each went to hilog as it came.
    #[napi(catch_unwind)]
    pub fn take_logs(&self) -> Vec<String> {
        self.typist.take_logs()
    }

    /// Closes the engine, waiting up to [timeoutMs] for its writes; false if they outlast it.
    #[napi(catch_unwind)]
    pub fn close(&mut self, timeout_ms: u32) -> Result<bool> {
        self.typist.close(u64::from(timeout_ms)).map_err(failed)
    }
}

/// Reads the pack at [path] through as Android's import does (signature, manifest, every file's hash) and writes it to
/// [out] STORED, to be mapped in place, whatever zip it came as: its version, for the app's import before it renames
/// the pack into place. Trusts the release key alone.
#[napi(catch_unwind)]
pub fn check_pack(path: String, out: String) -> Result<i32> {
    let m = youmo_pack::built::checker()
        .begin(Path::new(&path))
        .and_then(|c| c.write_to(Path::new(&out)))
        .map_err(|r| failed(format!("{r:?}")))?;
    Ok(m.version)
}
