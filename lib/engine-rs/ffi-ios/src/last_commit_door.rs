//! 重复上屏 for Swift: board's `last_commit`. iOS tells of no private field and no terminal; a password is told by its own.

use crate::panics::calm;
use std::sync::Mutex;

#[derive(uniffi::Object, Default)]
pub struct LastCommit {
    last: Mutex<youmo_board::last_commit::LastCommit>,
}

#[uniffi::export]
impl LastCommit {
    #[uniffi::constructor]
    pub fn new() -> Self {
        Self::default()
    }

    /// [text] went in; [hidden]: nothing of the field is learned.
    pub fn told(&self, text: String, hidden: bool) {
        self.of((), |l| l.told(&text, None, hidden));
    }

    /// Nil where the key does nothing: in a [password], or while something is typed. Empty: nothing to repeat, to be said.
    pub fn repeat(&self, password: bool, typing: bool) -> Option<String> {
        self.of(None, |l| l.repeat(password, typing).map(str::to_string))
    }

    /// The keyboard put away.
    pub fn forget(&self) {
        self.of((), |l| l.forget());
    }
}

impl LastCommit {
    fn of<T>(&self, none: T, f: impl FnOnce(&mut youmo_board::last_commit::LastCommit) -> T) -> T {
        calm(|| none, || f(&mut self.last.lock().unwrap_or_else(|p| p.into_inner())))
    }
}
