//! Android's `PackDrawGuard`: a mark is on disk while a process first draws a user's theme. Still there at the next
//! start, the process ended drawing it: killed by the system, or by a crafted font. One end may be the system's doing;
//! at the `most`th in a row the theme is stopped, drawn no more until the app has told the user, or it is imported anew.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

/// The keyboard's, which draws its one theme: `theme-drawing`, `theme-stopped` in the data directory.
pub const KEYBOARD: &str = "theme";
pub const KEYBOARD_MOST: u32 = 2;
/// A theme's moving picture, whose later frames are first decoded long after the theme is trusted: the mark is held
/// through its first loop.
pub const PICTURE: &str = "theme-moving";
pub const PICTURE_MOST: u32 = KEYBOARD_MOST;

/// The theme a setting names (`user:<id>`, or a built-in's id, without its version) as it is now in `dir`: imported or
/// unpacked anew, it is another. By the setting's name, a user's `cream` is not the built-in `cream`.
pub fn key(name: &str, dir: &Path) -> String {
    format!("{name}@{}", crate::stamp(dir))
}

/// A key's theme, as the setting names it.
pub fn name_of(key: &str) -> &str {
    key.rsplit_once('@').map_or(key, |(name, _)| name)
}

fn stopped_file(home: &Path, name: &str) -> PathBuf {
    home.join(format!("{name}-stopped"))
}

/// The keys of the themes not to be drawn.
pub fn stopped(home: &Path, name: &str) -> Vec<String> {
    let text = fs::read_to_string(stopped_file(home, name)).unwrap_or_default();
    text.lines().filter(|l| !l.is_empty()).map(String::from).collect()
}

/// Where a drawing process keeps its marks: `home`, or its `own` directory where `home` takes none (iOS's keyboard
/// without 允许完全访问). What was stopped there is the app's to tell once `home` takes it.
pub fn marks(home: &Path, own: &Path, name: &str) -> PathBuf {
    let probe = home.join(format!("{name}-drawing.new-{}", std::process::id()));
    if fs::write(&probe, "").is_err() {
        _ = fs::create_dir_all(own);
        return own.into();
    }
    _ = fs::remove_file(&probe);
    let mine = stopped(own, name);
    if !mine.is_empty() {
        let all = |mut all: Vec<String>| {
            all.extend(mine.iter().filter(|k| !all.contains(k)).cloned().collect::<Vec<_>>());
            all
        };
        if changed(home, name, all).is_ok() {
            _ = write(&stopped_file(own, name), &[]);
        }
    }
    home.into()
}

/// [stopped] in `home` and in `own`. What `own` has of themes not `chosen` now is dropped: no app can settle it, so
/// another chosen in between tries it again.
pub fn stopped_here(home: &Path, own: &Path, name: &str, chosen: impl Fn(&str) -> bool) -> Vec<String> {
    let mine = stopped(own, name);
    let (here, gone): (Vec<String>, Vec<String>) = mine.into_iter().partition(|k| chosen(name_of(k)));
    if !gone.is_empty() {
        _ = settle(own, name, &gone);
    }
    let mut all = stopped(home, name);
    all.extend(here);
    all
}

/// The user knows of `keys`: chosen again, they are tried again.
pub fn settle(home: &Path, name: &str, keys: &[String]) -> io::Result<()> {
    changed(home, name, |all| all.into_iter().filter(|k| !keys.contains(k)).collect())
}

// the app settles while the keyboard stops another: one at a time, else one's change is lost; unlocked, as before
fn changed(home: &Path, name: &str, change: impl FnOnce(Vec<String>) -> Vec<String>) -> io::Result<()> {
    let lock =
        fs::OpenOptions::new().create(true).truncate(false).write(true).open(home.join(format!("{name}-stopped.lock")));
    let _held = lock.as_ref().ok().filter(|f| f.lock().is_ok());
    write(&stopped_file(home, name), &change(stopped(home, name)))
}

// whole or not at all: the other process reads it
fn write(file: &Path, lines: &[String]) -> io::Result<()> {
    if lines.is_empty() {
        return match fs::remove_file(file) {
            Err(e) if e.kind() != ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        };
    }
    let new = file.with_extension(format!("new-{}", std::process::id()));
    fs::write(&new, lines.join("\n"))?;
    youmo_os_file::rename(new, file)
}

/// Of the process that draws. A mark not written only leaves a theme unguarded: no error is told.
pub struct Guard {
    mark: PathBuf,
    drawing: Option<Drawing>,
    /// the processes in a row that ended drawing each
    ended: BTreeMap<Drawing, u32>,
    /// by this process, never marked again
    drawn: BTreeSet<Drawing>,
}

/// A theme's key, and whether the screen is turned (landscape): its keys, sizes and fonts are other ones, so each way
/// is drawn, counted and trusted apart; one stopped is stopped both ways.
type Drawing = (String, bool);

fn turn(landscape: bool) -> &'static str {
    if landscape { "L" } else { "P" }
}

// `<turn> <key>`; a mark of no turn is an older one, of the screen upright
fn drawing_of(line: &str) -> Drawing {
    match line.split_once(' ') {
        Some(("L", k)) => (k.into(), true),
        Some(("P", k)) => (k.into(), false),
        _ => (line.into(), false),
    }
}

impl Guard {
    /// As the process starts. Its files are `<name>-drawing` and `<name>-stopped` in `home`.
    pub fn new(home: &Path, name: &str, most: u32) -> Guard {
        let mark = home.join(format!("{name}-drawing"));
        let mut g = Guard { mark, drawing: None, ended: BTreeMap::new(), drawn: BTreeSet::new() };
        let text = fs::read_to_string(&g.mark).unwrap_or_default();
        let mut lines = text.lines();
        let drawing = lines.next().filter(|l| !l.is_empty()).map(drawing_of);
        g.ended =
            lines.filter_map(|l| l.split_once(' ').and_then(|(n, d)| Some((drawing_of(d), n.parse().ok()?)))).collect();
        if let Some(d) = drawing {
            let n = g.ended.entry(d.clone()).or_default();
            *n += 1;
            if *n >= most {
                g.ended.retain(|(k, _), _| *k != d.0);
                _ = changed(home, name, |mut all| {
                    if !all.contains(&d.0) {
                        all.push(d.0.clone());
                    }
                    all
                });
            }
            g.save();
        }
        g
    }

    fn save(&self) {
        if self.drawing.is_none() && self.ended.is_empty() {
            _ = fs::remove_file(&self.mark);
            return;
        }
        let line = |(k, l): &Drawing| format!("{} {k}", turn(*l));
        let mut out = format!("{}\n", self.drawing.as_ref().map(line).unwrap_or_default());
        for (d, n) in &self.ended {
            out += &format!("{n} {}\n", line(d));
        }
        // whole or not at all: iOS may kill the keyboard mid-write, and a torn line would count an end to another key
        let new = self.mark.with_extension(format!("new-{}", std::process::id()));
        if fs::write(&new, out).and_then(|()| youmo_os_file::rename(&new, &self.mark)).is_err() {
            _ = fs::remove_file(&new);
        }
    }

    /// Before any of its files is read, the screen turned or not (`landscape`). Whether its first frame is to be
    /// waited for, then [Guard::drew].
    pub fn begin(&mut self, key: &str, landscape: bool) -> bool {
        let d = (key.to_string(), landscape);
        if self.drawn.contains(&d) {
            self.hidden();
            return false;
        }
        if self.drawing.as_ref() != Some(&d) {
            self.drawing = Some(d);
            self.save();
        }
        true
    }

    /// What was begun is on the screen.
    pub fn drew(&mut self) {
        if let Some(d) = self.drawing.take() {
            self.ended.remove(&d);
            self.drawn.insert(d);
            self.save();
        }
    }

    /// The keyboard hidden, or another theme shown, before that: an end from here on is not the theme's doing. Whether
    /// one was begun, to be begun again when shown.
    pub fn hidden(&mut self) -> bool {
        let was = self.drawing.take().is_some();
        if was {
            self.save();
        }
        was
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(dir: &Path) -> Guard {
        Guard::new(dir, KEYBOARD, KEYBOARD_MOST)
    }

    fn dies(dir: &Path, key: &str) {
        at(dir).begin(key, false);
    }

    #[test]
    fn one_end_is_not_the_themes_doing_and_two_in_a_row_are() {
        let d = tempfile::tempdir().unwrap();
        dies(d.path(), "a@1");
        let mut g = at(d.path());
        assert!(stopped(d.path(), KEYBOARD).is_empty());
        g.begin("a@1", false);
        at(d.path());
        assert_eq!(stopped(d.path(), KEYBOARD), ["a@1"]);
        assert!(!d.path().join("theme-drawing").exists());
        assert_eq!(name_of("user:a@1"), "user:a");

        settle(d.path(), KEYBOARD, &["a@1".into()]).unwrap();
        let left: Vec<_> = fs::read_dir(d.path()).unwrap().map(|e| e.unwrap().file_name()).collect();
        assert_eq!(left, ["theme-stopped.lock"], "the lock alone, which another may hold");
        dies(d.path(), "a@1");
        at(d.path());
        assert!(stopped(d.path(), KEYBOARD).is_empty(), "tried again from the start");
    }

    #[test]
    fn a_theme_drawn_between_two_ends_goes_on() {
        let d = tempfile::tempdir().unwrap();
        for _ in 0..3 {
            dies(d.path(), "a@1");
            let mut g = at(d.path());
            g.begin("a@1", false);
            g.drew();
            assert!(!d.path().join("theme-drawing").exists());
            g.begin("a@1", false);
            assert!(!d.path().join("theme-drawing").exists(), "once a process");
        }
        assert!(stopped(d.path(), KEYBOARD).is_empty());
    }

    #[test]
    fn hidden_counts_for_nothing_and_takes_nothing_back() {
        let d = tempfile::tempdir().unwrap();
        for _ in 0..3 {
            let mut g = at(d.path());
            g.begin("a@1", false);
            assert!(g.hidden());
            assert!(!g.hidden());
        }
        assert!(stopped(d.path(), KEYBOARD).is_empty());
        dies(d.path(), "a@1");
        let mut g = at(d.path());
        g.begin("a@1", false);
        g.hidden();
        g.begin("a@1", false);
        at(d.path());
        assert_eq!(stopped(d.path(), KEYBOARD), ["a@1"], "the second end, hidden in between or not");
    }

    #[test]
    fn another_theme_drawn_in_between_clears_no_count() {
        let d = tempfile::tempdir().unwrap();
        dies(d.path(), "a@1");
        let mut g = at(d.path());
        g.begin("b@1", false);
        g.drew();
        dies(d.path(), "a@1");
        at(d.path());
        assert_eq!(stopped(d.path(), KEYBOARD), ["a@1"]);
    }

    #[test]
    fn a_settle_waits_for_the_other_process_change_and_keeps_it() {
        let d = tempfile::tempdir().unwrap();
        let list = |k: &[&str]| k.iter().map(|k| k.to_string()).collect::<Vec<_>>();
        write(&stopped_file(d.path(), KEYBOARD), &list(&["a@1", "b@1"])).unwrap();
        let lock = fs::File::create(d.path().join("theme-stopped.lock")).unwrap();
        lock.lock().unwrap();
        let home = d.path().to_path_buf();
        let app = std::thread::spawn(move || settle(&home, KEYBOARD, &list(&["a@1"])).unwrap());
        std::thread::sleep(std::time::Duration::from_millis(100));
        assert!(!app.is_finished());
        write(&stopped_file(d.path(), KEYBOARD), &list(&["a@1", "b@1", "c@1"])).unwrap();
        drop(lock);
        app.join().unwrap();
        assert_eq!(stopped(d.path(), KEYBOARD), ["b@1", "c@1"]);
    }

    #[test]
    fn a_card_is_stopped_by_one_end() {
        let d = tempfile::tempdir().unwrap();
        Guard::new(d.path(), "theme-card", 1).begin("a@1", false);
        Guard::new(d.path(), "theme-card", 1);
        assert_eq!(stopped(d.path(), "theme-card"), ["a@1"]);
        assert!(stopped(d.path(), KEYBOARD).is_empty());
    }

    #[test]
    fn a_picture_is_left_still_by_two_ends_and_moves_again_once_imported_anew() {
        let d = tempfile::tempdir().unwrap();
        let start = || Guard::new(d.path(), PICTURE, PICTURE_MOST);
        for _ in 0..3 {
            let mut g = start();
            assert!(g.begin("user:a@1 /d/dark b.webp", false));
            g.hidden();
        }
        start();
        assert!(stopped(d.path(), PICTURE).is_empty(), "hidden or ended normally in its first loop");
        start().begin("user:a@1 /d/dark b.webp", false);
        start().begin("user:a@1 /d/dark b.webp", false);
        assert!(stopped(d.path(), PICTURE).is_empty(), "one end may be the system's doing");
        start();
        assert_eq!(stopped(d.path(), PICTURE), ["user:a@1 /d/dark b.webp"]);
        assert!(stopped(d.path(), KEYBOARD).is_empty(), "the theme itself is still drawn");
        assert!(start().begin("user:a@2 /d/dark b.webp", false));
    }

    #[test]
    fn landscape_is_trusted_apart_from_portrait() {
        let d = tempfile::tempdir().unwrap();
        for _ in 0..2 {
            let mut g = at(d.path());
            assert!(g.begin("a@1", false));
            g.drew();
            assert!(!g.begin("a@1", false));
            // turned, it is drawn with other keys and fonts: an end there is the theme's too
            assert!(g.begin("a@1", true));
            assert!(d.path().join("theme-drawing").exists());
        }
        at(d.path());
        assert_eq!(stopped(d.path(), KEYBOARD), ["a@1"]);
        dies(d.path(), "b@1");
        let mut g = at(d.path());
        g.begin("b@1", true);
        g.drew();
        assert!(!g.begin("b@1", true));
        assert!(g.begin("b@1", false));
    }

    #[test]
    fn a_users_theme_is_not_the_built_in_of_its_id() {
        let d = tempfile::tempdir().unwrap();
        let (mine, built_in) = (d.path().join("themes/cream"), d.path().join("builtin-themes/cream"));
        for dir in [&mine, &built_in] {
            fs::create_dir_all(dir).unwrap();
            fs::write(dir.join("theme.xml"), "x").unwrap();
        }
        let (a, b) = (key("user:cream", &mine), key("cream", &built_in));
        assert_ne!(a, b);
        assert_eq!((name_of(&a), name_of(&b)), ("user:cream", "cream"));
        dies(d.path(), &b);
        dies(d.path(), &b);
        at(d.path());
        assert_eq!(stopped(d.path(), KEYBOARD), [b]);
    }

    #[cfg(unix)]
    #[test]
    fn a_home_that_takes_no_marks_is_guarded_from_the_process_own_directory() {
        use std::os::unix::fs::PermissionsExt;
        let (home, o) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let own = o.path().join("guard");
        let writable =
            |on| fs::set_permissions(home.path(), fs::Permissions::from_mode(if on { 0o755 } else { 0o555 }));
        let start = || at(&marks(home.path(), &own, KEYBOARD));
        let here = |chosen: &str| stopped_here(home.path(), &own, KEYBOARD, |n| n == chosen);
        writable(false).unwrap();
        if fs::write(home.path().join("probe"), "").is_ok() {
            writable(true).unwrap();
            assert!(std::env::var_os("CI").is_none(), "skipped on CI");
            return;
        }
        let end_twice = || {
            for _ in 0..2 {
                start().begin("user:a@1", false);
            }
            start();
        };
        end_twice();
        assert_eq!(here("user:a"), ["user:a@1"]);
        assert!(here("user:b").is_empty() && here("user:a").is_empty(), "another chosen meanwhile: tried again");
        end_twice();
        // turned on: the app is told, and settles it
        writable(true).unwrap();
        start();
        assert_eq!(stopped(home.path(), KEYBOARD), ["user:a@1"]);
        assert!(stopped(&own, KEYBOARD).is_empty());
        settle(home.path(), KEYBOARD, &["user:a@1".into()]).unwrap();
        assert!(here("user:a").is_empty());
    }

    #[test]
    fn imported_anew_it_is_another() {
        let d = tempfile::tempdir().unwrap();
        dies(d.path(), "a@1");
        dies(d.path(), "a@2");
        at(d.path());
        assert!(stopped(d.path(), KEYBOARD).is_empty());
    }
}
