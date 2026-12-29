//! The host's settings files past the quick phrases, by Android's paths under its config directory
//! (`conf/chttrans.conf`, `conf/punctuation.conf`): where a backup takes them from and puts them back, and what the
//! keyboard's 简繁 and 中英文标点 write. Only the
//! keyboard and a restore write them. A restore needs no lock: it holds the learning, so the keyboard's engine is closed, and
//! reads them anew as it opens. Another process's keyboard may have turned the marks since this one's host read them:
//! only what this one turned is written over that, one process at a time.

use crate::files::Kept;
use crate::phrases::Files;
use std::io::{self, ErrorKind};
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use youmo_host::module_configs::{CHTTRANS, PUNCTUATION, punctuation_over};
use youmo_typist::host::punctuation_marks;

const NAMES: [&str; 2] = [CHTTRANS, PUNCTUATION];

pub struct Confs {
    kept: Kept,
    // the last read did not get them all, or none was made yet: the host's text is its defaults, not the file's
    unread: AtomicBool,
    // the marks' file as the host has it: as last read, or as it last wrote it
    marks: Mutex<Option<String>>,
}

impl Confs {
    pub fn new(dir: &str) -> Self {
        Self { kept: Kept::new(PathBuf::from(dir)), unread: AtomicBool::new(true), marks: Mutex::default() }
    }

    /// Those there, for `Typist::set_files`; one that does not read is left out, and not written over until it reads.
    pub fn files(&self) -> Files {
        let mut out = Files::new();
        let mut unread = false;
        for name in NAMES {
            match self.kept.read(name) {
                Ok(bytes) => {
                    if name == PUNCTUATION {
                        self.has_marks(bytes.as_deref().map(text_of));
                    }
                    out.extend(bytes.map(|b| (name.into(), b)));
                }
                Err(_) => unread = true,
            }
        }
        self.unread.store(unread, Ordering::Relaxed);
        out
    }

    /// The ones of [changed] (`Typist::take_files`) that are these files, written.
    pub fn keep(&self, changed: &[(String, String)]) -> io::Result<()> {
        for (path, text) in changed.iter().filter(|(path, _)| NAMES.contains(&path.as_str())) {
            if self.unread.load(Ordering::Relaxed) {
                return Err(io::Error::new(ErrorKind::InvalidData, format!("{path} did not read: not written over")));
            }
            if path != PUNCTUATION {
                self.kept.replace(path, text.as_bytes())?;
                continue;
            }
            let was = self.marks();
            let write = |kept: &Kept| {
                let there = kept.read(path)?.map(|b| text_of(&b));
                if there == was {
                    kept.replace(path, text.as_bytes())
                } else {
                    kept.replace(path, punctuation_over(there.as_deref(), was.as_deref(), text).as_bytes())
                }
            };
            // what the user turned is not lost to a process stopped at it, nor to a disk with no locks
            let lock = self.kept.hold();
            write(&self.kept)?;
            drop(lock);
            self.has_marks(Some(text.clone()));
        }
        Ok(())
    }

    /// The marks' file as the host has it, which another process may have written since.
    pub fn marks(&self) -> Option<String> {
        self.marks.lock().unwrap_or_else(|p| p.into_inner()).clone()
    }

    fn has_marks(&self, text: Option<String>) {
        *self.marks.lock().unwrap_or_else(|p| p.into_inner()) = text;
    }
}

/// `punctuation_marks` with the marks' file under [dir] as it is now; one that does not read is as none kept.
pub fn marks_in(dir: &str) -> Vec<(String, String)> {
    let text = Kept::new(PathBuf::from(dir)).read(PUNCTUATION).ok().flatten().map(|b| text_of(&b));
    punctuation_marks(text.as_deref())
}

fn text_of(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn text(c: &Confs) -> Vec<(String, String)> {
        c.files().into_iter().map(|(p, b)| (p, String::from_utf8(b).unwrap())).collect()
    }

    #[test]
    fn what_the_host_changed_is_read_back_and_nothing_else_is_written() {
        let dir = tempfile::TempDir::new().unwrap();
        let c = Confs::new(dir.path().to_str().unwrap());
        assert_eq!(text(&c), []);
        let changed = [
            (CHTTRANS.to_string(), "EnabledIM=pinyin\n".to_string()),
            ("data/quickphrase.d/mine.used".into(), "x".into()),
            (PUNCTUATION.to_string(), "Enabled=False\n".to_string()),
        ];
        c.keep(&changed).unwrap();
        let read = [changed[0].clone(), changed[2].clone()];
        assert_eq!(text(&c), read);
        assert!(!dir.path().join("data").exists());
    }

    // @Uat("TBL-69")
    #[test]
    fn the_settings_marks_are_the_keyboards_as_the_toggle_was_left() {
        let dir = tempfile::TempDir::new().unwrap();
        let at = dir.path().to_str().unwrap();
        let mark = |k: &str| marks_in(at).into_iter().find(|m| m.0 == k).map(|m| m.1);
        assert_eq!((mark(","), mark(".")), (Some("，".into()), Some("。".into())));
        let c = Confs::new(at);
        c.files();
        c.keep(&[(PUNCTUATION.into(), "Enabled=False\n".into())]).unwrap();
        assert_eq!(marks_in(at), []);
    }

    // @Uat("TM-05")
    #[test]
    fn the_last_to_turn_a_toggle_wins_and_the_other_toggle_stays() {
        use youmo_host::module_configs::{punctuation, punctuation_text};
        use youmo_host::punctuation::PunctuationConfig;
        let dir = tempfile::TempDir::new().unwrap();
        let open = || {
            let c = Confs::new(dir.path().to_str().unwrap());
            c.files();
            (c, PunctuationConfig::default())
        };
        let turned = |c: &Confs, now: PunctuationConfig| {
            c.keep(&[(PUNCTUATION.into(), punctuation_text(c.marks().as_deref(), now))]).unwrap();
            let there = punctuation(text(&Confs::new(dir.path().to_str().unwrap())).first().map(|f| f.1.as_str()));
            (there.enabled, there.enabled_in_terminal)
        };
        let ((a, mut of_a), (b, mut of_b)) = (open(), open());
        of_a.enabled = false;
        assert_eq!(turned(&a, of_a), (false, false));
        of_b.enabled_in_terminal = true;
        assert_eq!(turned(&b, of_b), (false, true), "b still had the other as it was");
        of_a.enabled = true;
        assert_eq!(turned(&a, of_a), (true, true));
        of_b.enabled = false;
        assert_eq!(turned(&b, of_b), (false, true), "the last wins");
    }

    #[test]
    fn two_processes_turning_at_once_lose_neither() {
        use youmo_host::module_configs::{punctuation, punctuation_text};
        use youmo_host::punctuation::PunctuationConfig;
        let dir = tempfile::TempDir::new().unwrap();
        let here = Confs::new(dir.path().to_str().unwrap());
        here.files();
        let mine = punctuation_text(None, PunctuationConfig { enabled: false, ..PunctuationConfig::default() });
        let theirs = PunctuationConfig { enabled_in_terminal: true, ..PunctuationConfig::default() };
        let other = Kept::new(dir.path().to_owned());
        let lock = other.hold().unwrap();
        let writes = std::thread::spawn(move || here.keep(&[(PUNCTUATION.into(), mine)]));
        std::thread::sleep(std::time::Duration::from_millis(50));
        other.replace(PUNCTUATION, punctuation_text(None, theirs).as_bytes()).unwrap();
        drop(lock);
        writes.join().unwrap().unwrap();
        let there = punctuation(text(&Confs::new(dir.path().to_str().unwrap())).first().map(|f| f.1.as_str()));
        assert_eq!((there.enabled, there.enabled_in_terminal), (false, true));
    }

    #[test]
    fn one_never_read_or_not_readable_is_not_written_over() {
        let dir = tempfile::TempDir::new().unwrap();
        let c = Confs::new(dir.path().to_str().unwrap());
        let changed = [(CHTTRANS.to_string(), "new".to_string())];
        assert!(c.keep(&changed).is_err(), "before any read the host had only its defaults");
        assert!(!c.kept.path(CHTTRANS).exists());
        // a directory where the file would be: it does not read
        fs::create_dir_all(c.kept.path(CHTTRANS)).unwrap();
        assert_eq!(text(&c), []);
        assert_eq!(c.keep(&changed).unwrap_err().kind(), ErrorKind::InvalidData);
        // nothing of it changed: nothing to refuse
        c.keep(&[]).unwrap();
    }
}
