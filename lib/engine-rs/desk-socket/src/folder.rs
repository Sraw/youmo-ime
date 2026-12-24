//! The folders of an engine, the sockets' and the user's data: this user's own, and nobody else's to enter. What is said
//! of one that will not do goes into a log, so it never has the path, which names the user.

use crate::system::user;
use std::fs;
use std::io::{self, Read};
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

/// For typing: the words learned are never listed here.
pub const TYPING: &str = "typing.sock";
/// For the settings program.
pub const ADMIN: &str = "admin.sock";

/// What [ours] says of a folder that is another user's.
pub const ANOTHERS: &str = "another user's";

// a socket's path with the 0 after it
#[cfg(target_os = "macos")]
const PATH_MOST: usize = 104;
#[cfg(not(target_os = "macos"))]
const PATH_MOST: usize = 108;

/// `$XDG_RUNTIME_DIR/youmo`, where Linux has the sockets.
pub fn runtime() -> Result<PathBuf, String> {
    let dir = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from);
    dir.filter(|d| d.is_absolute()).map(|d| d.join("youmo")).ok_or_else(|| "XDG_RUNTIME_DIR is not set".to_owned())
}

/// Makes `dir` where it is not there, and looks at it as [ours] does.
pub fn make(dir: &Path) -> Result<(), String> {
    match fs::DirBuilder::new().mode(0o700).create(dir) {
        Err(e) if e.kind() != io::ErrorKind::AlreadyExists => return Err(e.kind().to_string()),
        _ => {}
    }
    ours(dir)?;
    // one of the user's own that is open to others is shut
    fs::set_permissions(dir, fs::Permissions::from_mode(0o700)).map_err(|e| e.kind().to_string())
}

/// The data folder, made where it is not there, with those above it that are not. What is in it is readable by others as
/// files are made, so it is shut to them; one its user made a link to is where that leads. Another user's will not do,
/// written or not: its words are not this user's. Whether it can be written.
pub fn keep(data: &Path) -> Result<bool, String> {
    let kind = |e: io::Error| e.kind().to_string();
    match fs::DirBuilder::new().recursive(true).mode(0o700).create(data) {
        Err(e) if !data.is_dir() => return if above(data) { Err(kind(e)) } else { Ok(false) },
        _ => {}
    }
    let dir = fs::canonicalize(data).map_err(kind)?;
    ours(&dir)?;
    let written = writable(&dir);
    let mode = fs::metadata(&dir).map_err(kind)?.permissions().mode() & 0o7777;
    // one its user keeps from being written stays so
    let own = mode & 0o700;
    let shut = if mode == own { Ok(()) } else { fs::set_permissions(&dir, fs::Permissions::from_mode(own)) };
    match shut {
        Err(e) if written => Err(kind(e)),
        // nothing is put there for others to read
        _ => Ok(written),
    }
}

// whether the nearest folder there is above `dir` can be written: what kept `dir` from being made is then another thing
fn above(dir: &Path) -> bool {
    dir.ancestors().skip(1).find(|d| d.is_dir()).is_some_and(writable)
}

fn writable(dir: &Path) -> bool {
    let Ok(dir) = std::ffi::CString::new(dir.as_os_str().as_bytes()) else { return false };
    // SAFETY: `dir` ends in a 0.
    unsafe { libc::faccessat(libc::AT_FDCWD, dir.as_ptr(), libc::W_OK | libc::X_OK, libc::AT_EACCESS) == 0 }
}

/// Whether `dir` is a folder of the user's, no link: what lies behind another's may be anybody's engine.
pub fn ours(dir: &Path) -> Result<(), String> {
    let is = fs::symlink_metadata(dir).map_err(|e| e.kind().to_string())?;
    match () {
        () if !is.is_dir() => Err("no folder".to_owned()),
        () if is.uid() != user() => Err(ANOTHERS.to_owned()),
        () => Ok(()),
    }
}

// in the data folder: where the engine that holds it has its sockets
const RUN: &str = "run.path";

/// Tells the user's other sessions where the sockets are.
#[cfg(feature = "engine")]
pub fn tell(data: &Path, run: &Path) -> io::Result<()> {
    let new = data.join("run.path.new");
    // never through a link that was put there
    let _ = fs::remove_file(&new);
    let mut file = fs::OpenOptions::new().write(true).create_new(true).open(&new)?;
    io::Write::write_all(&mut file, run.as_os_str().as_bytes())?;
    fs::rename(new, data.join(RUN))
}

/// What the engine before, or the one there, told. Only where to look: a folder and an engine found there are held to be
/// this user's as any are.
pub fn told(data: &Path) -> Option<PathBuf> {
    // a pipe there would hold the open until somebody writes
    let flags = libc::O_NONBLOCK | libc::O_NOFOLLOW;
    let file = fs::OpenOptions::new().read(true).custom_flags(flags).open(data.join(RUN)).ok()?;
    if !file.metadata().ok()?.is_file() {
        return None;
    }
    let mut text = Vec::new();
    file.take(PATH_MOST as u64).read_to_end(&mut text).ok()?;
    Some(PathBuf::from(std::ffi::OsString::from_vec(text))).filter(|run| run.is_absolute())
}

/// Whether a socket can have the path at all.
pub fn fits(path: &Path) -> Result<(), String> {
    let long = path.as_os_str().len();
    if long < PATH_MOST { Ok(()) } else { Err(format!("a path of {long} bytes, over {}", PATH_MOST - 1)) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_a_file_and_what_is_not_ours_are_no_folder_for_sockets() {
        let at = tempfile::tempdir().unwrap();
        let dir = at.path().join("run");
        make(&dir).unwrap();
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o755)).unwrap();
        make(&dir).unwrap();
        assert_eq!(fs::metadata(&dir).unwrap().permissions().mode() & 0o777, 0o700);
        let link = at.path().join("link");
        std::os::unix::fs::symlink(&dir, &link).unwrap();
        assert!(make(&link).is_err() && ours(&link).is_err());
        fs::write(at.path().join("file"), "").unwrap();
        assert!(make(&at.path().join("file")).is_err());
        assert!(user() == 0 || ours(Path::new("/")).unwrap_err().contains("another user's"));
    }

    #[test]
    fn the_data_folder_is_shut_to_others_made_or_found_and_one_shut_to_its_user_stays_so() {
        let at = tempfile::tempdir().unwrap();
        let mode = |dir: &Path| fs::metadata(dir).unwrap().permissions().mode() & 0o777;
        let set = |dir: &Path, mode| fs::set_permissions(dir, fs::Permissions::from_mode(mode)).unwrap();
        let data = at.path().join("share/youmo");
        assert_eq!(keep(&data), Ok(true));
        assert_eq!((mode(&data), mode(data.parent().unwrap())), (0o700, 0o700));
        set(&data, 0o755);
        let link = at.path().join("link");
        std::os::unix::fs::symlink(&data, &link).unwrap();
        assert_eq!((keep(&link), mode(&data)), (Ok(true), 0o700));
        fs::write(at.path().join("file"), "").unwrap();
        assert!(keep(&at.path().join("file")).is_err());
        if user() != 0 {
            set(&data, 0o555);
            assert_eq!((keep(&data), mode(&data)), (Ok(false), 0o500));
            assert_eq!(keep(&data.join("in")), Ok(false));
            set(&data, 0o700);
            // written by all, and by its owner alone
            for another in ["/tmp", "/"] {
                assert_eq!(keep(Path::new(another)), Err("another user's".to_owned()), "{another}");
            }
        }
    }

    #[cfg(feature = "engine")]
    #[test]
    fn a_link_where_the_sockets_place_is_written_is_not_followed() {
        let at = tempfile::tempdir().unwrap();
        let (data, other) = (at.path().join("data"), at.path().join("other"));
        fs::create_dir(&data).unwrap();
        fs::write(&other, "as it was").unwrap();
        std::os::unix::fs::symlink(&other, data.join("run.path.new")).unwrap();
        tell(&data, Path::new("/run/youmo")).unwrap();
        assert_eq!(fs::read_to_string(&other).unwrap(), "as it was");
        assert_eq!(told(&data), Some(PathBuf::from("/run/youmo")));
    }

    #[test]
    fn a_pipe_or_a_link_where_the_sockets_place_is_told_is_none_and_holds_nobody() {
        let at = tempfile::tempdir().unwrap();
        let file = at.path().join(RUN);
        let path = std::ffi::CString::new(file.as_os_str().as_bytes()).unwrap();
        // SAFETY: `path` ends in a 0.
        assert_eq!(unsafe { libc::mkfifo(path.as_ptr(), 0o600) }, 0);
        let (to, said) = std::sync::mpsc::channel();
        let data = at.path().to_owned();
        std::thread::spawn(move || to.send(told(&data)));
        assert_eq!(said.recv_timeout(std::time::Duration::from_secs(5)), Ok(None));
        fs::remove_file(&file).unwrap();
        fs::write(at.path().join("other"), "/run/youmo").unwrap();
        std::os::unix::fs::symlink(at.path().join("other"), &file).unwrap();
        assert_eq!(told(at.path()), None);
    }

    #[test]
    fn a_path_a_socket_cannot_have_is_told_before_it_is_tried() {
        let at = |long: usize| std::path::PathBuf::from(format!("/{}", "a".repeat(long - 1)));
        assert!(fits(&at(PATH_MOST - 1)).is_ok() && fits(&at(PATH_MOST)).is_err());
    }
}
