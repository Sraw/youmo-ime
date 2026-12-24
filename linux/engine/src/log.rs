//! The log a test build keeps in `$XDG_STATE_HOME/youmo/logs`: times, sizes and errors, never what is typed.

use std::ffi::OsString;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Sender, channel};
use youmo_desk_socket::system::now_ms;

pub const ON: bool = cfg!(feature = "log");

const MOST: u64 = 4 << 20;

/// Written by a thread of its own: a write waits for the disk now and then, longer than a key may.
pub struct Log(Option<Sender<Said>>);

enum Said {
    Line(String),
    Told(Sender<()>),
}

impl Log {
    pub fn open() -> Log {
        ON.then(folder).flatten().and_then(|dir| begin(&dir)).map_or(Log(None), Log::to)
    }

    fn to(mut file: impl Write + Send + 'static) -> Log {
        let (to, said) = channel();
        std::thread::spawn(move || {
            for said in said {
                match said {
                    Said::Line(line) => drop(writeln!(file, "{line}")),
                    Said::Told(done) => drop(done.send(())),
                }
            }
        });
        Log(Some(to))
    }

    pub fn line(&self, line: &str) {
        match &self.0 {
            Some(to) => drop(to.send(Said::Line(format!("{} {line}", now_ms())))),
            None if ON => eprintln!("youmo-engine: {line}"),
            None => {}
        }
    }

    /// Until all said is written: the process ends.
    pub fn flush(&self) {
        let (done, wait) = channel();
        if self.0.as_ref().is_some_and(|to| to.send(Said::Told(done)).is_ok()) {
            let _ = wait.recv();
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
        let say = |line| {
            let log = Log::to(begin(&dir).unwrap());
            log.line(line);
            log.flush();
        };
        say("one");
        say("two");
        assert_eq!(fs::read_to_string(&at).unwrap().lines().count(), 2);
        File::options().write(true).open(&at).unwrap().set_len(MOST + 1).unwrap();
        say("three");
        assert_eq!(fs::read_to_string(&at).unwrap().lines().count(), 1);
        assert_eq!(fs::metadata(dir.join("engine.log.1")).unwrap().len(), MOST + 1);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_disk_that_hangs_holds_up_nobody_who_says_a_line() {
        struct Hangs(std::sync::mpsc::Receiver<()>);
        impl Write for Hangs {
            fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
                let _ = self.0.recv_timeout(std::time::Duration::from_secs(5));
                Ok(bytes.len())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        let (go_on, hangs) = channel();
        let log = Log::to(Hangs(hangs));
        let began = std::time::Instant::now();
        (0..3).for_each(|_| log.line("key"));
        assert!(began.elapsed().as_secs() < 1);
        drop(go_on);
        log.flush();
    }
}
