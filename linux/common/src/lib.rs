//! Where the engine has its things on Linux, the same for the engine and for all who look for it.

pub mod ended;
#[cfg(feature = "fcitx5")]
pub mod fcitx5;
pub mod ibus;

use std::ffi::OsString;
use std::path::PathBuf;

/// The engine's name on the session's D-Bus, which starts it by this (`engine/data`).
pub const NAME: &str = "io.github.sraw.youmo.Engine";

/// Where it panicked is said on standard error, which the journal keeps, and not why: that may have in it what was typed.
pub fn panics_say_where() {
    std::panic::set_hook(Box::new(|panic| {
        eprintln!("panicked at {}", panic.location().map_or_else(String::new, ToString::to_string));
    }));
}

/// The user's folder: `$XDG_DATA_HOME/youmo`. None: there is no home to have one in.
pub fn data() -> Option<PathBuf> {
    below(std::env::var_os("XDG_DATA_HOME"), std::env::var_os("HOME"))
}

fn below(data: Option<OsString>, home: Option<OsString>) -> Option<PathBuf> {
    // the XDG rules: one that is not absolute is as if not set
    let whole = |at: OsString| Some(PathBuf::from(at)).filter(|p| p.is_absolute());
    let share = data.and_then(whole).or_else(|| Some(home.and_then(whole)?.join(".local/share")))?;
    Some(share.join("youmo"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_folder_is_the_one_told_or_the_homes() {
        let at = |data: &str, home: &str| {
            let some = |s: &str| (!s.is_empty()).then(|| s.into());
            below(some(data), some(home)).map(|p| p.to_string_lossy().into_owned())
        };
        assert_eq!(at("/x", "/home/a").as_deref(), Some("/x/youmo"));
        assert_eq!(at("", "/home/a").as_deref(), Some("/home/a/.local/share/youmo"));
        assert_eq!(at("x", "/home/a").as_deref(), Some("/home/a/.local/share/youmo"));
        assert_eq!(at("", ""), None);
    }
}
