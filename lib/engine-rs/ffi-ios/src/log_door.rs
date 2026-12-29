//! What the engine says of itself, for the system log of the process it is in: the keyboard's or the app's.

use crate::panics::calm;
use std::sync::{Arc, OnceLock};
use youmo_typist::typist::{Level, set_sink};

/// Swift's logger. [class] says what happened and is never typed text; [message] may quote what was typed: private there.
#[uniffi::export(with_foreign)]
pub trait EngineLogs: Send + Sync {
    fn log(&self, error: bool, class: String, message: String);
}

static LOGS: OnceLock<Arc<dyn EngineLogs>> = OnceLock::new();

/// Every engine's messages but the debug ones, as they come, for the process; the first given stays.
#[uniffi::export]
pub fn log_to(logs: Arc<dyn EngineLogs>) {
    calm(
        || {},
        || {
            if LOGS.set(logs).is_ok() {
                set_sink(told);
            }
        },
    )
}

fn told(level: Level, class: &str, message: &str) {
    // 开发者's log goes out of the phone: what happened, never the message
    youmo_kept::journal::note(level, class, "");
    if let (Some(logs), true) = (LOGS.get(), level != Level::Debug) {
        logs.log(matches!(level, Level::Warn | Level::Error), class.into(), message.into());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;
    use youmo_typist::typist::to_sink;

    struct Kept(Mutex<Vec<(bool, String, String)>>);

    impl EngineLogs for Kept {
        fn log(&self, error: bool, class: String, message: String) {
            self.0.lock().unwrap().push((error, class, message));
        }
    }

    #[test]
    fn what_the_engine_says_is_told_with_its_class_apart() {
        let kept = Arc::new(Kept(Mutex::default()));
        log_to(kept.clone());
        to_sink(Level::Debug, "log_door", "a");
        to_sink(Level::Info, "log_door", "b");
        to_sink(Level::Error, "log_door", "c");
        let told: Vec<_> = kept.0.lock().unwrap().iter().filter(|l| l.1 == "log_door").cloned().collect();
        assert_eq!(told, [(false, "log_door".into(), "b".into()), (true, "log_door".into(), "c".into())]);
    }
}
