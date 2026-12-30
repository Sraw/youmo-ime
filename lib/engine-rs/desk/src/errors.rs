//! What the engine says went wrong, from whatever thread, until the loop writes it into the system's log: what happened
//! alone, as the message beside it may quote what was typed.

use std::collections::VecDeque;
use std::sync::{Mutex, PoisonError};
use youmo_typist::typist::{Level, set_sink};

// with nobody to take them
const MOST: usize = 32;

struct Errors(Mutex<VecDeque<String>>);

static ERRORS: Errors = Errors(Mutex::new(VecDeque::new()));

impl Errors {
    fn keep(&self, level: Level, class: &str) {
        if !matches!(level, Level::Warn | Level::Error) {
            return;
        }
        let mut kept = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if kept.len() < MOST {
            kept.push_back(format!("{level:?}: {class}"));
        }
    }

    fn take(&self) -> VecDeque<String> {
        std::mem::take(&mut *self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

pub(crate) fn listen() {
    set_sink(|level, class, _| ERRORS.keep(level, class));
}

pub(crate) fn take() -> VecDeque<String> {
    ERRORS.take()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn errors_wait_to_be_taken_once_and_not_without_end() {
        let errors = Errors(Mutex::default());
        errors.keep(Level::Info, "a");
        errors.keep(Level::Warn, "b");
        errors.keep(Level::Error, "c");
        assert_eq!(errors.take(), ["Warn: b", "Error: c"]);
        (0..100).for_each(|_| errors.keep(Level::Error, "d"));
        assert_eq!((errors.take().len(), errors.take().len()), (MOST, 0));
    }
}
