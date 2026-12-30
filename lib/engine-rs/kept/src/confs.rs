//! The host's settings files past the quick phrases, by Android's paths under its config directory
//! (`conf/chttrans.conf`, `conf/punctuation.conf`): where a backup takes them from and puts them back, and what the
//! keyboard's 简繁 and 中英文标点 write. Only the
//! keyboard and a restore write them. A restore needs no lock: it holds the learning, so the keyboard's engine is closed, and
//! reads them anew as it opens. The file may have what this one's host does not: another process's keyboard wrote it, or
//! it did not read as the host was given it. Only what this one turned is written over that, one process at a time.

use crate::files::Kept;
use crate::phrases::Files;
use std::io;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};
use youmo_host::module_configs::{CHTTRANS, PUNCTUATION, chttrans_over, punctuation_over};
use youmo_typist::host::punctuation_marks;

const NAMES: [&str; 2] = [CHTTRANS, PUNCTUATION];

// one of the files
#[derive(Default)]
struct Conf {
    // as the host has it; none, its defaults
    host: Option<String>,
    // it did not read the last time
    unread: bool,
    // written with what the host does not have
    behind: bool,
    // what the host turned and the file does not have yet, in order: the host's text before and after
    owed: Vec<(Option<String>, String)>,
}

impl Conf {
    fn turned(&mut self, text: &str) {
        let step = (self.host.replace(text.into()), text.to_owned());
        // the same turned again: the last of them does all the first did
        self.owed.retain(|s| *s != step);
        self.owed.push(step);
    }

    // [there], the file now, with what is owed to it
    fn over(&self, name: &str, there: Option<String>) -> Option<String> {
        let over = if name == PUNCTUATION { punctuation_over } else { chttrans_over };
        self.owed.iter().fold(there, |there, (was, new)| {
            Some(if there == *was { new.clone() } else { over(there.as_deref(), was.as_deref(), new) })
        })
    }

    fn write(&mut self, kept: &Kept, name: &str) -> io::Result<()> {
        let there = kept.read(name).inspect_err(|_| self.unread = true)?;
        if let Some(bytes) = there.as_deref().filter(|b| !whole(b)) {
            set_aside(kept, name, bytes)?;
        }
        let text = self.over(name, there.as_deref().map(text_of)).unwrap_or_default();
        kept.replace(name, text.as_bytes())?;
        self.behind |= self.unread || self.host.as_ref() != Some(&text);
        self.unread = false;
        self.owed.clear();
        Ok(())
    }
}

pub struct Confs {
    kept: Kept,
    all: Mutex<[Conf; 2]>,
}

impl Confs {
    pub fn new(dir: &str) -> Self {
        Self { kept: Kept::new(PathBuf::from(dir)), all: Mutex::default() }
    }

    fn all(&self) -> MutexGuard<'_, [Conf; 2]> {
        self.all.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// Those there, for `Typist::set_files`, with what the host turned and could not be written; one that does not read is
    /// as the host last had it, and none where it never had it.
    pub fn files(&self) -> Files {
        let mut out = Files::new();
        for (name, conf) in NAMES.into_iter().zip(self.all().iter_mut()) {
            match self.kept.read(name) {
                Ok(bytes) => {
                    conf.host = conf.over(name, bytes.as_deref().map(text_of));
                    (conf.unread, conf.behind) = (false, false);
                }
                Err(_) => conf.unread = true,
            }
            out.extend(conf.host.as_ref().map(|text| (name.into(), text.clone().into_bytes())));
        }
        out
    }

    /// The ones of [changed] (`Typist::take_files`) that are these files, written, with those not written before. One that
    /// cannot be stays owed.
    pub fn keep(&self, changed: &[(String, String)]) -> io::Result<()> {
        let mut done = Ok(());
        let mut lock = None;
        for (name, conf) in NAMES.into_iter().zip(self.all().iter_mut()) {
            for (_, text) in changed.iter().filter(|(path, _)| path == name) {
                conf.turned(text);
            }
            if !conf.owed.is_empty() {
                // what the user turned is not lost to a process stopped at it, nor to a disk with no locks
                lock.get_or_insert_with(|| self.kept.hold());
                done = done.and(conf.write(&self.kept, name));
            }
        }
        done
    }

    /// The files as the host has them, which another process may have written since.
    pub fn had(&self) -> [Option<String>; 2] {
        self.all().each_ref().map(|c| c.host.clone())
    }

    /// Whether the host turned something the files do not have yet.
    pub fn owes(&self) -> bool {
        self.all().iter().any(|c| !c.owed.is_empty())
    }

    /// Whether the files may have what the host does not: [Confs::files] is to be given to it anew.
    pub fn behind(&self) -> bool {
        self.all().iter().any(|c| c.unread || c.behind)
    }

    /// Whether one did not read the last time.
    pub fn unread(&self) -> bool {
        self.all().iter().any(|c| c.unread)
    }

    /// What is owed given up: the files were put back as a backup has them since.
    pub fn forget(&self) {
        self.all().iter_mut().for_each(|c| c.owed.clear());
    }
}

// Whether all of it is a settings file's: one cut off by a power failure may be zeros, and what is no line of its is lost
// as it is written again.
fn whole(bytes: &[u8]) -> bool {
    let line = |l: &str| l.is_empty() || l.starts_with(['#', '[']) || l.contains('=');
    std::str::from_utf8(bytes).is_ok_and(|t| !t.contains('\0') && t.lines().all(|l| line(l.trim())))
}

// a copy beside it, under the first name no other copy has
fn set_aside(kept: &Kept, name: &str, bytes: &[u8]) -> io::Result<()> {
    for n in 1_u32.. {
        let aside = if n == 1 { format!("{name}.broken") } else { format!("{name}.broken{n}") };
        match kept.read(&aside)? {
            None => return kept.replace(&aside, bytes),
            Some(there) if there == bytes => break,
            Some(_) => {}
        }
    }
    Ok(())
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
    use crate::files::FULL;
    use std::fs;
    #[cfg(windows)]
    use std::fs::File;
    use youmo_os_file::testing::set_mode;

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
            c.keep(&[(PUNCTUATION.into(), punctuation_text(c.had()[1].as_deref(), now))]).unwrap();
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

    fn with(there: &[u8]) -> (tempfile::TempDir, Confs) {
        let dir = tempfile::TempDir::new().unwrap();
        let c = Confs::new(dir.path().to_str().unwrap());
        c.kept.replace(PUNCTUATION, there).unwrap();
        (dir, c)
    }

    fn off() -> [(String, String); 1] {
        [(PUNCTUATION.into(), "Enabled=False\n".into())]
    }

    #[test]
    fn one_that_does_not_read_is_not_written_over_and_has_what_was_turned_once_it_does() {
        let (_dir, c) = with(b"EnabledInTerminal=True\n");
        let path = c.kept.path(PUNCTUATION);
        set_mode(&path, 0o000);
        assert_eq!(text(&c), []);
        assert!(c.behind() && c.unread() && !c.owes());
        assert_eq!(c.keep(&off()).unwrap_err().kind(), io::ErrorKind::PermissionDenied);
        // turned on again and off again: only the last counts
        c.keep(&[(PUNCTUATION.into(), "Enabled=True\n".into())]).unwrap_err();
        c.keep(&off()).unwrap_err();
        assert!(c.owes());
        assert_eq!(text(&c), off(), "the host keeps what it turned");
        set_mode(&path, 0o600);
        assert_eq!(fs::read(&path).unwrap(), b"EnabledInTerminal=True\n");
        c.keep(&[]).unwrap();
        assert!(!c.owes() && !c.unread() && c.behind(), "the host has not the terminals' yet");
        let now = text(&c).remove(0).1;
        assert_eq!(now, fs::read_to_string(&path).unwrap());
        assert!(now.contains("\nEnabled=False\n") && now.contains("EnabledInTerminal=True\n"), "{now}");
        assert!(!c.behind());
        assert_eq!(fs::read_dir(path.parent().unwrap()).unwrap().count(), 1, "no copy of a whole one");
    }

    #[test]
    fn turned_on_and_back_before_the_file_read_it_is_as_last_turned() {
        use youmo_host::module_configs::{chttrans, chttrans_text};
        let (_dir, c) = with(b"");
        let on = |ims: &[&str]| chttrans_text(None, &ims.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        c.kept.replace(CHTTRANS, on(&["a", "b"]).as_bytes()).unwrap();
        for now in [on(&["a"]), on(&[]), on(&["a"]), on(&[])] {
            c.all()[0].turned(&now);
        }
        assert_eq!(c.all()[0].owed.len(), 3, "no more than there are ways to turn them");
        c.keep(&[]).unwrap();
        let there = String::from_utf8(c.kept.read(CHTTRANS).unwrap().unwrap()).unwrap();
        assert_eq!(chttrans(Some(&there)), ["b"]);
    }

    #[test]
    fn one_that_no_longer_reads_is_as_the_host_had_it() {
        let (_dir, c) = with(b"Enabled=False\n");
        assert_eq!(text(&c), off());
        set_mode(&c.kept.path(PUNCTUATION), 0o000);
        assert_eq!(text(&c), off());
        set_mode(&c.kept.path(PUNCTUATION), 0o600);
    }

    #[test]
    fn a_directory_in_ones_place_stays() {
        let (_dir, c) = with(b"");
        fs::create_dir_all(c.kept.path(CHTTRANS)).unwrap();
        assert_eq!(c.keep(&[(CHTTRANS.into(), "a=b\n".into())]).unwrap_err().kind(), io::ErrorKind::InvalidData);
        assert!(c.kept.path(CHTTRANS).is_dir() && c.owes());
    }

    #[test]
    fn a_broken_one_is_copied_before_it_is_written_over() {
        let broken: [&[u8]; 3] = [&[0; 40], b"Enabled=True\n\xff\xfe=\n", b"EnabledInTerminal=True\nEnab"];
        for there in broken {
            let (_dir, c) = with(there);
            let aside = |n: &str| c.kept.path(&format!("{PUNCTUATION}.broken{n}"));
            c.files();
            assert_eq!(fs::read(c.kept.path(PUNCTUATION)).unwrap(), there, "a read changes nothing");
            assert!(!aside("").exists());
            // no copy, nothing written over
            fs::create_dir(aside("")).unwrap();
            assert!(c.keep(&off()).is_err());
            assert_eq!(fs::read(c.kept.path(PUNCTUATION)).unwrap(), there);
            fs::remove_dir(aside("")).unwrap();
            c.keep(&[]).unwrap();
            assert_eq!(fs::read(aside("")).unwrap(), there);
            assert!(whole(&c.kept.read(PUNCTUATION).unwrap().unwrap()));
            // another one later is another copy, the same one is not
            for (bytes, second) in [(there, false), (b"\0".as_slice(), true)] {
                c.kept.replace(PUNCTUATION, bytes).unwrap();
                c.keep(&off()).unwrap();
                assert_eq!((fs::read(aside("")).unwrap().as_slice(), aside("2").exists()), (there, second));
            }
        }
    }

    #[test]
    fn a_full_disk_leaves_the_file_whole_and_the_change_owed() {
        let (_dir, c) = with(b"EnabledInTerminal=True\n");
        c.files();
        FULL.set(true);
        assert_eq!(c.keep(&off()).unwrap_err().kind(), io::ErrorKind::StorageFull);
        assert_eq!(c.kept.read(PUNCTUATION).unwrap().unwrap(), b"EnabledInTerminal=True\n");
        FULL.set(false);
        c.keep(&[]).unwrap();
        assert!(!c.owes());
        assert!(text(&c)[0].1.contains("Enabled=False\n"));
    }

    // what a virus scanner or a backup program does to a file just written
    #[cfg(windows)]
    #[test]
    fn one_held_open_without_sharing_is_read_and_written_once_it_is_let_go() {
        use std::os::windows::fs::OpenOptionsExt;
        let (_dir, c) = with(b"EnabledInTerminal=True\n");
        let held = File::options().read(true).share_mode(0).open(c.kept.path(PUNCTUATION)).unwrap();
        assert_eq!(text(&c), []);
        assert!(c.unread());
        assert!(c.keep(&off()).is_err());
        drop(held);
        c.keep(&[]).unwrap();
        let now = text(&c).remove(0).1;
        assert!(now.contains("Enabled=False\n") && now.contains("EnabledInTerminal=True\n"), "{now}");
        // read by others while it is written: they may read, it may not be replaced
        let held = File::options().read(true).share_mode(1).open(c.kept.path(PUNCTUATION)).unwrap();
        c.keep(&[(PUNCTUATION.into(), "Enabled=True\n".into())]).unwrap_err();
        assert!(c.owes());
        drop(held);
        c.keep(&[]).unwrap();
        assert!(!text(&c)[0].1.contains("\nEnabled=False") && !c.owes());
    }
}
