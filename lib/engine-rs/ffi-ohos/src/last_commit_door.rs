//! 重复上屏: board's `last_commit`. IME Kit tells of no private field; a terminal is known by its app.
#[cfg(target_env = "ohos")]
use napi_derive_ohos::napi;

/// The keyboard's thread alone.
#[derive(Default)]
#[cfg_attr(target_env = "ohos", napi)]
pub struct LastCommit {
    last: youmo_board::last_commit::LastCommit,
}

#[cfg_attr(target_env = "ohos", napi)]
impl LastCommit {
    #[cfg_attr(target_env = "ohos", napi(constructor, catch_unwind))]
    pub fn new() -> Self {
        Self::default()
    }

    /// [text] went in, a stretch of the voice talk [talk]; [hidden]: a password's, or a clip's shown as dots.
    #[cfg_attr(target_env = "ohos", napi(catch_unwind))]
    pub fn told(&mut self, text: String, talk: Option<i32>, hidden: bool) {
        self.last.told(&text, talk, hidden);
    }

    /// Null where the key does nothing: in a [password], or while something is typed. Empty: nothing to repeat, to be said.
    #[cfg_attr(target_env = "ohos", napi(catch_unwind))]
    pub fn repeat(&self, password: bool, typing: bool) -> Option<String> {
        self.last.repeat(password, typing).map(str::to_string)
    }

    /// The keyboard put away.
    #[cfg_attr(target_env = "ohos", napi(catch_unwind))]
    pub fn forget(&mut self) {
        self.last.forget();
    }
}
