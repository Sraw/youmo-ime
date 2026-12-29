//! What a door answers instead (`EngineException` in Kotlin), and the panics it catches.

use std::cell::RefCell;
use std::fmt;
use youmo_engine::runtime::LoadError;

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "binding", derive(uniffi::Error))]
pub enum EngineError {
    /// Called off the thread that made the engine.
    OffThread,
    /// Called back from inside a door with no engine lent (a listener's callback, not an act's or a shown text's).
    Reentry,
    /// After close, or the engine never opened.
    Closed,
    /// The engine panicked in this call; its sessions are reset, the next call goes on.
    Panic { reason: String },
    /// A data file read but malformed (Kotlin's `DataFormatException`).
    Data { file: String, reason: String },
    /// A data file not read (Kotlin's `IOException`).
    Io { file: String, reason: String },
    /// The resource pack the file is in is not installed or not usable (`PackUnavailableException`).
    PackUnavailable { kind: String, status: String },
}

impl fmt::Display for EngineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EngineError::OffThread => write!(f, "called off the engine's thread"),
            EngineError::Reentry => write!(f, "called back into the engine with none lent"),
            EngineError::Closed => write!(f, "the engine is closed"),
            EngineError::Panic { reason } => write!(f, "the engine panicked: {reason}"),
            EngineError::Data { file, reason } => write!(f, "{file}: {reason}"),
            EngineError::Io { file, reason } => write!(f, "{file}: {reason}"),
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
        None => EngineError::Io { file: file.to_string(), reason: e.to_string() },
    }
}

impl From<LoadError> for EngineError {
    fn from(e: LoadError) -> Self {
        match &e {
            LoadError::Io { file, error } => io_error(file, error),
            LoadError::Format { file, error } => EngineError::Data { file: file.clone(), reason: error.to_string() },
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
            let at = info.location().map(|l| l.to_string()).unwrap_or_default();
            let told = told(info.payload());
            let _ = LAST.try_with(|l| *l.borrow_mut() = Some(format!("panicked at {at}:\n{told}\n{trace}")));
            before(info);
        }));
    });
}

/// A panic's message for the log, which people put in public issues: up to the first value it quotes, for that may be
/// what was typed (「…is not a char boundary; it is inside '中' (bytes 0..3) of `…`」).
fn told(payload: &(dyn std::any::Any + Send)) -> String {
    if let Some(fixed) = payload.downcast_ref::<&'static str>() {
        return fixed.to_string();
    }
    let Some(made) = payload.downcast_ref::<String>() else { return "a panic".to_string() };
    match made.find(['"', '\'', '`', '[', '{', '\n']) {
        Some(from) => format!("{}…", &made[..from]),
        None => made.clone(),
    }
}

/// The panic caught on this thread: its message, and where with the backtrace.
pub fn caught(payload: &(dyn std::any::Any + Send)) -> (String, String) {
    let message = told(payload);
    let trace = LAST.try_with(|l| l.borrow_mut().take()).ok().flatten().unwrap_or_else(|| message.clone());
    (message, trace)
}

/// Drops a panic's trace no door took (one caught inside a part that went on): whether there was one.
pub fn forget_last() -> bool {
    LAST.try_with(|l| l.borrow_mut().take()).ok().flatten().is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_panics_log_has_nothing_typed() {
        hook_panics();
        let log = |f: fn()| caught(&*std::panic::catch_unwind(f).unwrap_err());
        let cut = || drop(std::hint::black_box("我的地址")[1..].to_string());
        let (message, trace) = log(cut);
        assert!(message.contains("char boundary") && trace.contains("error.rs"), "{message}");
        let read = || std::hint::black_box(Err::<u8, _>("我的地址")).map(drop).expect("a word");
        let equal = || assert_eq!(std::hint::black_box("我的地址"), "");
        for (m, t) in [(message, trace), log(read), log(equal)] {
            assert!(!m.contains('我') && !t.contains('我') && !t.contains("地址"), "{m}\n{t}");
        }
        let (at, len) = std::hint::black_box((5, 3));
        assert!(log(|| panic!("out of room")).0 == "out of room");
        let (m, _) =
            caught(&*std::panic::catch_unwind(|| panic!("the len is {len} but the index is {at}")).unwrap_err());
        assert_eq!(m, "the len is 3 but the index is 5");
    }
}
