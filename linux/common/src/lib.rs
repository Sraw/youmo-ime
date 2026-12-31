//! Where the engine has its things on Linux, the same for the engine and for all who look for it.

pub mod ended;
#[cfg(feature = "fcitx5")]
pub mod fcitx5;
pub mod ibus;

use std::ffi::OsString;
use std::io::Write as _;
use std::path::PathBuf;

/// The engine's name on the session's D-Bus, which starts it by this (`engine/data`).
pub const NAME: &str = "io.github.sraw.youmo.Engine";

/// Where it panicked is said on standard error, which the journal keeps, and not why: that may have in it what was typed.
pub fn panics_say_where() {
    std::panic::set_hook(Box::new(|panic| {
        // eprintln! would panic in its turn where the terminal is gone, and end fcitx5 with the addon in it
        let _ = writeln!(
            std::io::stderr(),
            "panicked at {}",
            panic.location().map_or_else(String::new, ToString::to_string)
        );
    }));
}

/// No core dump of this process, whose memory has what was typed. Its `/proc/<pid>/exe`, `environ` and `root` are refused
/// to the user's other programs from then on, too.
/// Not for a program that asks the desktop's portals, as the settings do: they refuse one whose `root` they cannot open.
pub fn leaves_no_core() {
    #[cfg(target_os = "linux")]
    // SAFETY: it takes a number and touches no memory
    unsafe {
        libc::prctl(libc::PR_SET_DUMPABLE, 0 as libc::c_ulong);
    }
}

/// For a program that asks the portals: a limit of 1 is what the kernel gives its own collectors of dumps, and leaves
/// none for systemd-coredump or apport either. What it starts has the limit too, and may raise it again.
pub fn leaves_no_core_by_limit() {
    #[cfg(target_os = "linux")]
    // SAFETY: `limit` is this function's own and good for both calls
    unsafe {
        let mut limit = libc::rlimit { rlim_cur: 0, rlim_max: 0 };
        if libc::getrlimit(libc::RLIMIT_CORE, &raw mut limit) == 0 {
            limit.rlim_cur = limit.rlim_max.min(1);
            libc::setrlimit(libc::RLIMIT_CORE, &raw const limit);
        }
    }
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
    fn a_panic_with_nobody_to_tell_is_still_caught() {
        const AGAIN: &str = "YOUMO_TEST_PANICS";
        if std::env::var_os(AGAIN).is_some() {
            std::io::stdin().read_line(&mut String::new()).unwrap();
            panics_say_where();
            assert!(std::panic::catch_unwind(|| panic!("caught")).is_err());
            std::process::exit(7);
        }
        let mut one = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "--nocapture", "tests::a_panic_with_nobody_to_tell_is_still_caught"])
            .env(AGAIN, "1")
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        drop(one.stderr.take());
        // closed before it goes on
        drop(one.stdin.take());
        assert_eq!(one.wait().unwrap().code(), Some(7));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_process_that_is_to_leave_no_core_is_said_to_leave_none() {
        // SAFETY: as above
        let dumpable = || unsafe { libc::prctl(libc::PR_GET_DUMPABLE) };
        assert_eq!(dumpable(), 1);
        leaves_no_core();
        assert_eq!(dumpable(), 0);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn the_limit_is_lowered_and_may_be_raised_again() {
        let mut limit = libc::rlimit { rlim_cur: 0, rlim_max: 0 };
        // SAFETY: as above
        let mut now = || unsafe {
            assert_eq!(libc::getrlimit(libc::RLIMIT_CORE, &raw mut limit), 0);
            (limit.rlim_cur, limit.rlim_max)
        };
        let most = now().1;
        leaves_no_core_by_limit();
        assert_eq!(now(), (most.min(1), most));
    }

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
