//! The input method taken out of this Mac. The two apps are root's, so an administrator's password takes them out
//! ([command]); the rest is the user's own, and goes with no password: the words where they are to go ([clean]), and what
//! macOS keeps for a program by its name ([after]).

use std::fs;
use std::io;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;
use youmo_desk_socket::lock::{self, DATA_LOCK, Taken};

pub const METHOD: &str = "/Library/Input Methods/幽默输入法.app";
pub const SETTINGS: &str = "/Applications/幽默输入法设置.app";
// where the installer lays the apps before they take their places (mac/tools/package.sh)
const OURS: &str = "/Library/Application Support/Youmo";
const RECEIPT: &str = "io.github.sraw.youmo.pkg";

/// The folders of what the user taught and wrote: words, phrases, common words.
const WORDS: [&str; 2] = ["engine", "host-data"];

/// The engine looks for its file every three seconds, then waits five for a word being typed, and writes.
pub const LEAVES: Duration = Duration::from_secs(20);

const NAMES: [&str; 3] = [
    "io.github.sraw.youmo.settings",
    "io.github.sraw.inputmethod.youmo",
    // what the window's library calls it
    "com.youmo.ime.settings",
];

/// What the administrator's password runs. Each app goes from its place whole, so that macOS starts none of which half is
/// gone; where the second cannot, the first is put back, to be typed with. `root`: before every path, empty but in a test.
pub fn command(root: &str) -> String {
    format!(
        "set -e
ours='{root}{OURS}'
/bin/rm -rf \"$ours\"
/bin/mkdir -p \"$ours/old\"
method='{root}{METHOD}' settings='{root}{SETTINGS}'
if [ -e \"$method\" ]; then /bin/mv \"$method\" \"$ours/old/method\"; fi
if [ -e \"$settings\" ] && ! /bin/mv \"$settings\" \"$ours/old/settings\"; then
  if [ -e \"$ours/old/method\" ]; then /bin/mv \"$ours/old/method\" \"$method\"; fi
  /bin/rm -rf \"$ours\"
  exit 1
fi
/bin/rm -rf \"$ours\"
/usr/sbin/pkgutil --volume '{root}/' --forget {RECEIPT} >/dev/null 2>&1 || :"
    )
}

/// The user's folder emptied, but for the words where they are to stay; Err: what is there is as it was, or some of it
/// cannot be deleted. Not before the engine has written what it learned and left.
pub fn clean(data: &Path, words_stay: bool, leaves: Duration) -> io::Result<()> {
    if !data.exists() {
        return Ok(());
    }
    let held = lock::take(&data.join(DATA_LOCK), leaves);
    let _held = held.map_err(|Taken| io::Error::from(io::ErrorKind::ResourceBusy))?;
    let mut stay = false;
    for entry in fs::read_dir(data)? {
        let entry = entry?;
        if words_stay && WORDS.iter().any(|w| entry.file_name() == *w) {
            stay = true;
        } else if entry.file_type()?.is_dir() {
            fs::remove_dir_all(entry.path())?;
        } else {
            fs::remove_file(entry.path())?;
        }
    }
    if stay {
        Ok(())
    } else if data.is_symlink() {
        fs::remove_file(data)
    } else {
        fs::remove_dir(data)
    }
}

const AFTER: &str = r#"
pid=$1 library=$2; shift 2
while /bin/kill -0 "$pid" 2>/dev/null; do /bin/sleep 0.2; done
for name; do
  /usr/bin/defaults delete "$library/Preferences/$name"
  /bin/rm -rf "$library/Preferences/$name.plist" "$library/Caches/$name" "$library/WebKit/$name" \
    "$library/HTTPStorages/$name" "$library/HTTPStorages/$name.binarycookies" \
    "$library/Saved Application State/$name.savedState" "$library/Application Support/$name"
done
/bin/rm -f "$library/Logs/DiagnosticReports/"{Youmo,youmo-settings}-*.ips
"#;

/// Once the process `pid` has ended, which still writes some of it: what macOS keeps of the two programs in the user's
/// `library`, their crash reports among it.
pub fn after(pid: u32, library: &Path) -> io::Result<std::process::Child> {
    Command::new("/bin/bash")
        .args(["-c", AFTER, "youmo"])
        .arg(pid.to_string())
        .arg(library)
        .args(NAMES)
        .current_dir("/")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use youmo_desk_socket::lock::Lock;

    struct Place(PathBuf);

    impl Place {
        fn new(name: &str) -> Place {
            let dir = std::env::temp_dir().join(format!("youmo-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            Place(dir)
        }

        fn write(&self, files: &[&str]) {
            for file in files {
                let at = self.0.join(file.trim_start_matches('/'));
                fs::create_dir_all(at.parent().unwrap()).unwrap();
                fs::write(at, "1").unwrap();
            }
        }

        fn files(&self) -> Vec<String> {
            fn all(dir: &Path, found: &mut Vec<PathBuf>) {
                for f in fs::read_dir(dir).unwrap().map(|f| f.unwrap().path()) {
                    if f.is_dir() {
                        all(&f, found)
                    } else {
                        found.push(f)
                    }
                }
            }
            let mut found = Vec::new();
            all(&self.0, &mut found);
            let name = |f: &PathBuf| f.strip_prefix(&self.0).unwrap().display().to_string();
            let mut names: Vec<_> = found.iter().map(name).collect();
            names.sort();
            names
        }
    }

    impl Drop for Place {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn the_two_apps_go_and_nothing_beside_them() {
        let root = Place::new("command");
        let others = [
            "Applications/Safari.app/x",
            "Library/Application Support/Other/x",
            "Library/Input Methods/Other.app/x",
        ];
        root.write(&others);
        root.write(&[
            &format!("{METHOD}/Contents/x"),
            &format!("{SETTINGS}/Contents/x"),
            &format!("{OURS}/new/x"),
        ]);
        let line = command(root.0.to_str().unwrap());
        // the second time with nothing there
        for _ in 0..2 {
            let done = Command::new("/bin/sh").args(["-c", &line]).status();
            assert!(done.unwrap().success());
            assert_eq!(root.files(), others);
            assert!(!root.0.join("Library/Application Support/Youmo").exists());
        }
    }

    #[test]
    fn an_app_that_cannot_go_leaves_both_where_they_were() {
        let root = Place::new("stuck");
        let apps = [
            &format!("{SETTINGS}/Contents/x")[1..],
            &format!("{METHOD}/Contents/x")[1..],
        ];
        root.write(&apps);
        let stuck = root.0.join(&SETTINGS[1..]);
        let flags = |to: &str| {
            let done = Command::new("/usr/bin/chflags")
                .arg(to)
                .arg(&stuck)
                .status();
            assert!(done.unwrap().success());
        };
        flags("uchg");
        let line = command(root.0.to_str().unwrap());
        let done = Command::new("/bin/sh")
            .args(["-c", &line])
            .output()
            .unwrap();
        flags("nouchg");
        assert!(!done.status.success());
        assert_eq!(root.files(), apps);
    }

    const ALL: [&str; 7] = [
        "data.lock",
        "engine/user.dict",
        "host-config/x",
        "host-data/customphrase",
        "packs/text.youmopack",
        "run/admin.sock",
        "settings.json",
    ];

    #[test]
    fn the_words_alone_stay_or_nothing_does() {
        let data = Place::new("clean");
        data.write(&ALL);
        clean(&data.0, true, Duration::ZERO).unwrap();
        assert_eq!(data.files(), ["engine/user.dict", "host-data/customphrase"]);
        clean(&data.0, false, Duration::ZERO).unwrap();
        assert!(!data.0.exists());
        clean(&data.0, false, Duration::ZERO).unwrap();
        // no words to keep
        fs::create_dir(&data.0).unwrap();
        data.write(&["settings.json"]);
        clean(&data.0, true, Duration::ZERO).unwrap();
        assert!(!data.0.exists());
    }

    #[test]
    fn nothing_goes_while_an_engine_may_still_write() {
        let data = Place::new("held");
        data.write(&ALL);
        let engine = lock::take(&data.0.join(DATA_LOCK), Duration::ZERO).unwrap();
        assert!(matches!(engine, Lock::Held(_)));
        assert!(clean(&data.0, false, Duration::ZERO).is_err());
        assert_eq!(data.files(), ALL);
        drop(engine);
        clean(&data.0, false, Duration::ZERO).unwrap();
    }

    #[test]
    fn what_macos_keeps_of_the_programs_goes_once_they_have_ended() {
        let library = Place::new("after");
        let others = [
            "Caches/other/x",
            "Logs/DiagnosticReports/Other-1.ips",
            "Preferences/other.plist",
        ];
        library.write(&others);
        library.write(&[
            "Caches/io.github.sraw.youmo.settings/x",
            "WebKit/io.github.sraw.youmo.settings/x",
            "Preferences/io.github.sraw.inputmethod.youmo.plist",
            "Saved Application State/io.github.sraw.youmo.settings.savedState/x",
            "Logs/DiagnosticReports/Youmo-2026-12-29-101010.ips",
        ]);
        let mut program = Command::new("/bin/sleep").arg("60").spawn().unwrap();
        let mut sweeps = after(program.id(), &library.0).unwrap();
        std::thread::sleep(Duration::from_millis(500));
        assert_eq!(library.files().len(), 8, "not while the program runs");
        program.kill().unwrap();
        program.wait().unwrap();
        sweeps.wait().unwrap();
        assert_eq!(library.files(), others);
    }
}
