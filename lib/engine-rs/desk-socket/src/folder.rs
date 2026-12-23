//! The folder the sockets are in: the user's own, and nobody else's to enter.

use crate::system::user;
use std::fs;
use std::io;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};
use std::path::Path;

/// For typing: the words learned are never listed here.
pub const TYPING: &str = "typing.sock";
/// For the settings program.
pub const ADMIN: &str = "admin.sock";

// a socket's path with the 0 after it
#[cfg(target_os = "macos")]
const PATH_MOST: usize = 104;
#[cfg(not(target_os = "macos"))]
const PATH_MOST: usize = 108;

/// `$XDG_RUNTIME_DIR/youmo`, where Linux has the sockets.
pub fn runtime() -> Result<std::path::PathBuf, String> {
    let dir = std::env::var_os("XDG_RUNTIME_DIR").map(std::path::PathBuf::from);
    dir.filter(|d| d.is_absolute()).map(|d| d.join("youmo")).ok_or_else(|| "XDG_RUNTIME_DIR is not set".to_owned())
}

/// Makes `dir` where it is not there, and looks at it as [ours] does.
pub fn make(dir: &Path) -> Result<(), String> {
    match fs::DirBuilder::new().mode(0o700).create(dir) {
        Err(e) if e.kind() != io::ErrorKind::AlreadyExists => return Err(format!("{}: {e}", dir.display())),
        _ => {}
    }
    ours(dir)?;
    // one of the user's own that is open to others is shut
    fs::set_permissions(dir, fs::Permissions::from_mode(0o700)).map_err(|e| format!("{}: {e}", dir.display()))
}

/// Whether `dir` is a folder of the user's, no link: what lies behind another's may be anybody's engine.
pub fn ours(dir: &Path) -> Result<(), String> {
    let is = fs::symlink_metadata(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    match () {
        () if !is.is_dir() => Err(format!("{} is no folder", dir.display())),
        () if is.uid() != user() => Err(format!("{} is another user's", dir.display())),
        () => Ok(()),
    }
}

/// Whether a socket can have the path at all.
pub fn fits(path: &Path) -> Result<(), String> {
    let long = path.as_os_str().len();
    if long < PATH_MOST { Ok(()) } else { Err(format!("{} is {long} bytes, over {}", path.display(), PATH_MOST - 1)) }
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
    fn a_path_a_socket_cannot_have_is_told_before_it_is_tried() {
        let at = |long: usize| std::path::PathBuf::from(format!("/{}", "a".repeat(long - 1)));
        assert!(fits(&at(PATH_MOST - 1)).is_ok() && fits(&at(PATH_MOST)).is_err());
    }
}
