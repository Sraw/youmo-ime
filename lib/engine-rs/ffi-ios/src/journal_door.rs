//! 开发者's log and count of panics for Swift: `youmo_kept::journal`; and the age of the data.

use crate::panics::calm;
use std::path::Path;
use youmo_kept::journal::{self, Process};
use youmo_typist::typist::Level;

/// This process's log kept in the App Group's [dir] from now on; [verbose]: 详细记录日志.
#[uniffi::export]
pub fn journal_open(dir: String, keyboard: bool, verbose: bool) {
    let process = if keyboard { Process::Keyboard } else { Process::App };
    calm(|| {}, || journal::open(Path::new(&dir), process, verbose))
}

/// A line of Swift's: [event] a fixed name, never text of the user's, [numbers] sizes, counts and codes alone.
#[uniffi::export]
pub fn journal_note(error: bool, event: String, numbers: String) {
    let level = if error { Level::Error } else { Level::Info };
    calm(|| {}, || journal::note(level, &event, &numbers))
}

/// [journal_note]'s, kept with 详细记录日志 on alone.
#[uniffi::export]
pub fn journal_detail(event: String, numbers: String) {
    calm(|| {}, || journal::note(Level::Debug, &event, &numbers))
}

#[uniffi::export]
pub fn journal_read(dir: String) -> String {
    calm(String::new, || journal::read(Path::new(&dir)))
}

#[uniffi::export]
pub fn journal_clear(dir: String) {
    calm(|| {}, || journal::clear(Path::new(&dir)))
}

/// The engine's panics so far, the app's and the keyboard's.
#[uniffi::export]
pub fn journal_panics(dir: String) -> u32 {
    calm(|| 0, || u32::try_from(journal::panics(Path::new(&dir))).unwrap_or(u32::MAX))
}

/// Whether the data of [releases], their tags, is over half a year old at [now]; [built_at], the commit's time, stands in
/// where none has a day. In epoch ms.
#[uniffi::export]
pub fn data_stale(releases: Vec<String>, built_at: i64, now: i64) -> bool {
    calm(|| false, || youmo_settings::data_age::stale(releases.iter().map(String::as_str), built_at, now))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn half_a_year_is_by_the_releases_day() {
        let day = 86_400_000;
        let made = youmo_settings::data_age::made_at(["words-20261201-1"]).unwrap();
        let tags = || vec!["engine-data-20261005-3".to_string(), "words-20261201-1".to_string()];
        assert!(!data_stale(tags(), 0, made + 183 * day));
        assert!(data_stale(tags(), made + 400 * day, made + 184 * day));
    }
}
