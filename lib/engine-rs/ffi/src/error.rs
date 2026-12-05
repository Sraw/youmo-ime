//! What a door answers instead (`EngineException` in Kotlin), and the panics it catches.

use std::cell::RefCell;
use std::fmt;
use youmo_engine::runtime::LoadError;

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Error)]
pub enum EngineError {
    /// Called off the thread that made the engine.
    OffThread,
    /// Called back from inside a door with no engine lent (a callback other than a candidate's act).
    Reentry,
    /// After close, or the engine never opened.
    Closed,
    /// The engine panicked in this call; its sessions are reset, the next call goes on.
    Panic { message: String },
    /// A data file read but malformed (Kotlin's `DataFormatException`).
    Data { file: String, message: String },
    /// A data file not read (Kotlin's `IOException`).
    Io { file: String, message: String },
    /// The resource pack the file is in is not installed or not usable (`PackUnavailableException`).
    PackUnavailable { kind: String, status: String },
}

impl fmt::Display for EngineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EngineError::OffThread => write!(f, "called off the engine's thread"),
            EngineError::Reentry => write!(f, "called back into the engine with none lent"),
            EngineError::Closed => write!(f, "the engine is closed"),
            EngineError::Panic { message } => write!(f, "the engine panicked: {message}"),
            EngineError::Data { file, message } => write!(f, "{file}: {message}"),
            EngineError::Io { file, message } => write!(f, "{file}: {message}"),
            EngineError::PackUnavailable { kind, status } => write!(f, "the {kind} pack is {status}"),
        }
    }
}

impl std::error::Error for EngineError {}

/// The listener's answer that a pack is unusable, carried inside an `io::Error` through the core.
#[derive(Debug)]
pub struct Unavailable {
    pub kind: String,
    pub status: String,
}

impl fmt::Display for Unavailable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "the {} pack is {}", self.kind, self.status)
    }
}

impl std::error::Error for Unavailable {}

pub fn io_error(file: &str, e: &std::io::Error) -> EngineError {
    match e.get_ref().and_then(|inner| inner.downcast_ref::<Unavailable>()) {
        Some(u) => EngineError::PackUnavailable { kind: u.kind.clone(), status: u.status.clone() },
        None => EngineError::Io { file: file.to_string(), message: e.to_string() },
    }
}

impl From<LoadError> for EngineError {
    fn from(e: LoadError) -> Self {
        match &e {
            LoadError::Io { file, error } => io_error(file, error),
            LoadError::Format { file, error } => EngineError::Data { file: file.clone(), message: error.to_string() },
        }
    }
}

thread_local! {
    // the last panic's message, where and its backtrace, set by the hook before the unwinding starts
    static LAST: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// Keeps each panic's message, place and backtrace for the door that catches it; the default hook still prints.
pub fn hook_panics() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let before = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            let trace = std::backtrace::Backtrace::force_capture();
            let _ = LAST.try_with(|l| *l.borrow_mut() = Some(format!("{info}\n{trace}")));
            before(info);
        }));
    });
}

/// The panic caught on this thread: its message, and where with the backtrace.
pub fn caught(payload: &(dyn std::any::Any + Send)) -> (String, String) {
    let message = payload
        .downcast_ref::<&str>()
        .map(|s| s.to_string())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "a panic".to_string());
    let trace = LAST.try_with(|l| l.borrow_mut().take()).ok().flatten().unwrap_or_else(|| message.clone());
    (message, trace)
}
