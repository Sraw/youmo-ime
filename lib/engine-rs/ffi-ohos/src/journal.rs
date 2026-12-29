//! 开发者's log and count of panics for ArkTS: `youmo_kept::journal`.

pub use youmo_kept::journal::*;

#[cfg(target_env = "ohos")]
mod door {
    use super::*;
    use napi_derive_ohos::napi;
    use std::path::Path;
    use youmo_typist::typist::Level;

    /// [super::open] in the data group's [dir]; [keyboard]: this is the keyboard's process.
    #[napi(catch_unwind)]
    pub fn journal_open(dir: String, keyboard: bool, verbose: bool) {
        open(Path::new(&dir), if keyboard { Process::Keyboard } else { Process::App }, verbose);
    }

    /// A line of ArkTS's: [event] a fixed name, never text of the user's, [numbers] sizes, counts and codes alone.
    #[napi(catch_unwind)]
    pub fn journal_note(event: String, numbers: String) {
        note(Level::Info, &event, &numbers);
    }

    #[napi(catch_unwind)]
    pub fn journal_read(dir: String) -> String {
        read(Path::new(&dir))
    }

    #[napi(catch_unwind)]
    pub fn journal_clear(dir: String) {
        clear(Path::new(&dir));
    }

    #[napi(catch_unwind)]
    pub fn engine_panics(dir: String) -> u32 {
        u32::try_from(panics(Path::new(&dir))).unwrap_or(u32::MAX)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use youmo_typist::typist::Level;

    // the sink's messages are private: only their class comes
    #[test]
    fn a_line_of_the_sinks_is_kept_without_its_message() {
        let dir = youmo_pack::testing::scratch("ohos-journal");
        open(&dir, Process::Keyboard, false);
        crate::logged(Level::Warn, "a list not read", "他打的字");
        let got = read(&dir);
        assert!(got.ends_with(" W keyboard: a list not read\n") && got.lines().count() == 1, "{got}");
    }
}
