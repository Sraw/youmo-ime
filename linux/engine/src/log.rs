//! The log a test build keeps in `$XDG_STATE_HOME/youmo/logs`: times, sizes and errors, never what is typed.

use std::ffi::OsString;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use youmo_desk_socket::system::now_ms;

pub const ON: bool = cfg!(feature = "log");

const MOST: u64 = 4 << 20;

pub struct Log(Option<File>);

impl Log {
    pub fn open() -> Log {
        Log(ON.then(folder).flatten().and_then(|dir| begin(&dir)))
    }

    pub fn line(&mut self, line: &str) {
        match &mut self.0 {
            Some(file) => drop(writeln!(file, "{} {line}", now_ms())),
            None if ON => eprintln!("youmo-engine: {line}"),
            None => {}
        }
    }
}

fn folder() -> Option<PathBuf> {
    let whole = |at: OsString| Some(PathBuf::from(at)).filter(|p| p.is_absolute());
    let home = || Some(std::env::var_os("HOME").and_then(whole)?.join(".local/state"));
    Some(std::env::var_os("XDG_STATE_HOME").and_then(whole).or_else(home)?.join("youmo/logs"))
}

// the one before is kept, once this one is long
fn begin(dir: &Path) -> Option<File> {
    fs::DirBuilder::new().recursive(true).mode(0o700).create(dir).ok()?;
    let at = dir.join("engine.log");
    if fs::metadata(&at).is_ok_and(|m| m.len() > MOST) {
        fs::rename(&at, dir.join("engine.log.1")).ok()?;
    }
    OpenOptions::new().append(true).create(true).mode(0o600).open(at).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_log_is_put_aside_and_a_short_one_goes_on() {
        let dir = std::env::temp_dir().join(format!("youmo-log-{}", std::process::id()));
        let at = dir.join("engine.log");
        Log(begin(&dir)).line("one");
        Log(begin(&dir)).line("two");
        assert_eq!(fs::read_to_string(&at).unwrap().lines().count(), 2);
        File::options().write(true).open(&at).unwrap().set_len(MOST + 1).unwrap();
        Log(begin(&dir)).line("three");
        assert_eq!(fs::read_to_string(&at).unwrap().lines().count(), 1);
        assert_eq!(fs::metadata(dir.join("engine.log.1")).unwrap().len(), MOST + 1);
        fs::remove_dir_all(dir).unwrap();
    }
}
