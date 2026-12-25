//! The log a user can share (开发者 → 实时日志), as HarmonyOS lets no app read hilog back: what happened, when, and
//! numbers, a file for each process in the data group. Never a message, as one may quote what was typed or name a file:
//! only the [class] hilog prints in public, which is no text of the user's. The engine's panics are counted here too.

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, Once, PoisonError};
use youmo_typist::typist::Level;

/// The process a journal is of: the app's or the keyboard's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Process {
    App,
    Keyboard,
}

impl Process {
    fn file(self) -> &'static str {
        match self {
            Process::App => "journal-app.log",
            Process::Keyboard => "journal-keyboard.log",
        }
    }

    fn name(self) -> &'static str {
        match self {
            Process::App => "app",
            Process::Keyboard => "keyboard",
        }
    }
}

/// A line for each panic, both processes' together.
const PANICS: &str = "engine-panics.log";
// a file this long becomes the older half, the one before it dropped
const HALF: u64 = 128 << 10;
const LINE: usize = 400;

struct Open {
    dir: PathBuf,
    process: Process,
    file: File,
    long: u64,
}

static OPEN: Mutex<Option<Open>> = Mutex::new(None);
static VERBOSE: AtomicBool = AtomicBool::new(false);

fn older(path: &Path) -> PathBuf {
    path.with_extension("old")
}

fn appended(path: &Path) -> std::io::Result<File> {
    OpenOptions::new().append(true).create(true).open(path)
}

impl Open {
    fn at(dir: &Path, process: Process) -> std::io::Result<Open> {
        let file = appended(&dir.join(process.file()))?;
        let long = file.metadata()?.len();
        Ok(Open { dir: dir.to_path_buf(), process, file, long })
    }

    fn write(&mut self, line: &str) -> std::io::Result<()> {
        let path = self.dir.join(self.process.file());
        // the app cleared it, or the data was put back from a backup: into the file that is there now
        if self.long >= HALF || !path.exists() {
            if self.long >= HALF {
                match std::fs::rename(&path, older(&path)) {
                    // cleared by the other process since: only a new file to open
                    Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
                    _ => {}
                }
            }
            *self = Open::at(&self.dir, self.process)?;
        }
        self.file.write_all(line.as_bytes())?;
        self.long += line.len() as u64;
        Ok(())
    }
}

/// This process's journal kept in [dir] from now on, [verbose] with the debug lines too (详细记录日志). Asked again with
/// the switch changed. Nothing is kept before the first.
pub fn open(dir: &Path, process: Process, verbose: bool) {
    VERBOSE.store(verbose, Ordering::Relaxed);
    let mut now = OPEN.lock().unwrap_or_else(PoisonError::into_inner);
    if now.as_ref().is_some_and(|o| o.dir == dir && o.process == process) {
        return;
    }
    *now = Open::at(dir, process).ok();
    drop(now);
    count_panics();
}

fn letter(level: Level) -> char {
    match level {
        Level::Debug => 'D',
        Level::Info => 'I',
        Level::Warn => 'W',
        Level::Error => 'E',
    }
}

/// A line of [class], what happened by its public name, and [numbers], if any; one that does not write is dropped.
pub fn note(level: Level, class: &str, numbers: &str) {
    if level == Level::Debug && !VERBOSE.load(Ordering::Relaxed) {
        return;
    }
    // no wait: the thread that panicked may hold it
    let Ok(mut open) = OPEN.try_lock() else { return };
    if let Some(o) = open.as_mut() {
        let said: String = if numbers.is_empty() { class.into() } else { format!("{class}: {numbers}") };
        let said: String = said.chars().map(|c| if c.is_control() { ' ' } else { c }).take(LINE).collect();
        let _ = o.write(&format!("{} {} {}: {said}\n", now(), letter(level), o.process.name()));
    }
}

// UTC, as Android's Commit Time: a phone's zone would not be known from the file
fn now() -> String {
    let at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    let day = i64::try_from(at.as_secs() / 86_400).unwrap_or_default();
    let (y, m, d) = youmo_settings::data_age::date(day);
    let s = at.as_secs() % 86_400;
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}.{:03}Z", s / 3600, s / 60 % 60, s % 60, at.subsec_millis())
}

// every door catches its panic: the hook is the one place that sees them all, and where they were
fn count_panics() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let before = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            let place = info.location().map_or_else(|| "?".to_string(), |l| format!("{}:{}", l.file(), l.line()));
            panicked(&place);
            before(info);
        }));
    });
}

fn panicked(place: &str) {
    let dir = OPEN.try_lock().ok().and_then(|o| o.as_ref().map(|o| o.dir.clone()));
    if let Some(dir) = dir {
        let path = dir.join(PANICS);
        // one at every key would fill the disk
        if std::fs::metadata(&path).map_or(0, |m| m.len()) < HALF {
            let _ = appended(&path).and_then(|mut f| f.write_all(format!("{place}\n").as_bytes()));
        }
    }
    note(Level::Error, "engine panic", place);
}

/// The engine's panics on this phone so far, both processes', as Android's `rust_engine_panics`.
pub fn panics(dir: &Path) -> usize {
    std::fs::read_to_string(dir.join(PANICS)).map_or(0, |t| t.lines().count())
}

/// Both processes' lines in [dir], oldest first.
pub fn read(dir: &Path) -> String {
    let mut lines: Vec<String> = Vec::new();
    for process in [Process::App, Process::Keyboard] {
        let path = dir.join(process.file());
        for p in [older(&path), path] {
            // a line cut by a kill may end inside a character
            let bytes = std::fs::read(p).unwrap_or_default();
            lines.extend(String::from_utf8_lossy(&bytes).lines().map(str::to_string));
        }
    }
    // each begins with its time; two of one time stay in turn
    lines.sort_by(|a, b| a.get(..24).cmp(&b.get(..24)));
    lines.iter().map(|l| format!("{l}\n")).collect()
}

/// The lines gone, and the panics with them.
pub fn clear(dir: &Path) {
    for process in [Process::App, Process::Keyboard] {
        let path = dir.join(process.file());
        let _ = std::fs::remove_file(older(&path));
        let _ = std::fs::remove_file(path);
    }
    let _ = std::fs::remove_file(dir.join(PANICS));
}

#[cfg(target_env = "ohos")]
mod door {
    use super::*;
    use napi_derive_ohos::napi;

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

    // one test: the journal is the process's
    #[test]
    fn it_keeps_what_happened_and_no_text_and_counts_the_panics() {
        let dir = youmo_pack::testing::scratch("ohos-journal");
        note(Level::Info, "before", "");
        open(&dir, Process::Keyboard, false);
        note(Level::Info, "field", "type=1 caps=0\n2");
        note(Level::Debug, "each key", "");
        // the sink's messages are private: only their class comes
        crate::logged(Level::Warn, "a list not read", "他打的字");
        let got = read(&dir);
        let lines: Vec<&str> = got.lines().collect();
        assert_eq!(lines.len(), 2, "{got}");
        assert_eq!(lines[0].get(24..), Some(" I keyboard: field: type=1 caps=0 2"));
        assert_eq!(lines[1].get(24..), Some(" W keyboard: a list not read"));
        open(&dir, Process::Keyboard, true);
        note(Level::Debug, "each key", "");
        assert!(read(&dir).contains("D keyboard: each key"));

        assert_eq!(panics(&dir), 0);
        let said = std::panic::catch_unwind(|| panic!("他打的字"));
        assert!(said.is_err());
        assert_eq!(panics(&dir), 1);
        let got = read(&dir);
        assert!(
            got.contains("E keyboard: engine panic: ") && got.contains("journal.rs:") && !got.contains("他打的字"),
            "{got}"
        );

        clear(&dir);
        assert_eq!((read(&dir).as_str(), panics(&dir)), ("", 0));
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
        for i in 0..6000 {
            note(Level::Info, "line", &format!("n={i} {}", "0".repeat(60)));
        }
        let got = read(&dir);
        assert!(got.len() as u64 <= 2 * HALF + LINE as u64 && got.len() as u64 > HALF, "{}", got.len());
        assert!(got.contains("n=5999 ") && !got.contains("n=0 "));
        // cleared as it is full: the next line goes into a new file
        while OPEN.lock().unwrap().as_ref().unwrap().long < HALF {
            note(Level::Info, "line", &"0".repeat(60));
        }
        clear(&dir);
        note(Level::Info, "after", "");
        assert_eq!(read(&dir).lines().count(), 1);
        assert!(read(&dir).ends_with("after\n"));
        std::fs::write(dir.join("journal-app.log"), "1999-01-01T00:00:00.000Z I app: first\n").unwrap();
        assert!(read(&dir).starts_with("1999-01-01"));
    }
}
