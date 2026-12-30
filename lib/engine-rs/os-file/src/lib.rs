//! What a file is to the system beyond std's portable part. [FileId] tells a file from another made under the same
//! name since (a rename over it, a directory put in another's place); a descriptor is how a binding hands a file
//! across as a number; [fits_here] tells a name the system would not keep.

use std::fs::File;
use std::io;
use std::path::Path;
use std::time::Duration;

/// The file itself, not its name: Unix's (device, inode), Windows' (volume serial, 128-bit file ID).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct FileId {
    volume: u64,
    file: u128,
}

#[cfg(unix)]
impl FileId {
    pub fn of(file: &File) -> io::Result<FileId> {
        Ok(Self::from(&file.metadata()?))
    }

    /// The file at [path], a link followed.
    pub fn at(path: &Path) -> io::Result<FileId> {
        Ok(Self::from(&std::fs::metadata(path)?))
    }

    fn from(m: &std::fs::Metadata) -> FileId {
        use std::os::unix::fs::MetadataExt;
        FileId { volume: m.dev(), file: m.ino().into() }
    }
}

#[cfg(windows)]
impl FileId {
    pub fn of(file: &File) -> io::Result<FileId> {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::Storage::FileSystem::{FILE_ID_INFO, FileIdInfo, GetFileInformationByHandleEx};
        let mut info = std::mem::MaybeUninit::<FILE_ID_INFO>::zeroed();
        // SAFETY: the handle is open as long as [file]; the buffer is a FILE_ID_INFO of the size given
        let ok = unsafe {
            GetFileInformationByHandleEx(
                file.as_raw_handle(),
                FileIdInfo,
                info.as_mut_ptr().cast(),
                size_of::<FILE_ID_INFO>() as u32,
            )
        };
        if ok == 0 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: the call succeeded, so it filled the buffer
        let info = unsafe { info.assume_init() };
        Ok(FileId { volume: info.VolumeSerialNumber, file: u128::from_le_bytes(info.FileId.Identifier) })
    }

    /// The file at [path], a link followed; a directory too, which only backup semantics opens.
    pub fn at(path: &Path) -> io::Result<FileId> {
        use std::os::windows::fs::OpenOptionsExt;
        use windows_sys::Win32::Storage::FileSystem::FILE_FLAG_BACKUP_SEMANTICS;
        // no access asked: the ID needs none, and a file another process opened without sharing reading still opens
        let file = File::options().access_mode(0).custom_flags(FILE_FLAG_BACKUP_SEMANTICS).open(path)?;
        Self::of(&file)
    }
}

/// [from] renamed to [to]. On Windows a scanner (Defender, the indexer) briefly opens a file just written without
/// letting it be moved, which fails the rename of it or of its directory: tried again for a few seconds, as
/// rustup and npm do. Elsewhere `fs::rename` alone.
pub fn rename(from: impl AsRef<Path>, to: impl AsRef<Path>) -> io::Result<()> {
    rename_within(from, to, Duration::from_secs(3))
}

/// [rename], a scanner waited for no longer than `most`.
pub fn rename_within(from: impl AsRef<Path>, to: impl AsRef<Path>, most: Duration) -> io::Result<()> {
    let (from, to) = (from.as_ref(), to.as_ref());
    #[cfg(windows)]
    {
        let mut wait = Duration::from_millis(5);
        let until = std::time::Instant::now() + most;
        loop {
            match std::fs::rename(from, to) {
                // ERROR_ACCESS_DENIED, ERROR_SHARING_VIOLATION
                Err(e) if matches!(e.raw_os_error(), Some(5 | 32)) && std::time::Instant::now() < until => {
                    std::thread::sleep(wait);
                    wait = (wait * 2).min(Duration::from_millis(200));
                }
                r => return r,
            }
        }
    }
    #[cfg(not(windows))]
    {
        let _ = most;
        std::fs::rename(from, to)
    }
}

/// A new file at `path`, which is a name of the caller's own: what a run cut short left there goes, and a link is
/// replaced, never written through.
pub fn create_anew(path: &Path) -> io::Result<File> {
    match std::fs::remove_file(path) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
        _ => {}
    }
    File::create_new(path)
}

/// A new file beside `to`, a path of the user's, to be renamed over it once whole: of a name nothing there has.
pub fn create_beside(to: &Path) -> io::Result<(std::path::PathBuf, File)> {
    beside(to, |new| File::create_new(new))
}

/// As [create_beside], a folder to write in.
pub fn folder_beside(to: &Path) -> io::Result<std::path::PathBuf> {
    beside(to, |new| std::fs::create_dir(new)).map(|made| made.0)
}

fn beside<T>(to: &Path, make: impl Fn(&Path) -> io::Result<T>) -> io::Result<(std::path::PathBuf, T)> {
    const TRIES: u32 = 100;
    let mut n = 0;
    loop {
        let mut new = to.as_os_str().to_owned();
        new.push(if n == 0 { ".new".to_owned() } else { format!(".new{n}") });
        let new = std::path::PathBuf::from(new);
        match make(&new) {
            // Windows denies a file the name of a folder
            Err(e) if n < TRIES && (e.kind() == io::ErrorKind::AlreadyExists || new.is_dir()) => n += 1,
            made => return made.map(|made| (new, made)),
        }
    }
}

/// [path], a file or a directory, opened so that `sync_all` may flush it. Windows flushes only a handle that may
/// write, and opens a directory only with backup semantics (its flush then fails, as some Unix file systems' does).
pub fn open_to_sync(path: &Path) -> io::Result<File> {
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        use windows_sys::Win32::Storage::FileSystem::FILE_FLAG_BACKUP_SEMANTICS;
        if std::fs::metadata(path)?.is_dir() {
            return File::options().read(true).custom_flags(FILE_FLAG_BACKUP_SEMANTICS).open(path);
        }
        File::options().read(true).write(true).open(path)
    }
    #[cfg(not(windows))]
    File::open(path)
}

/// [file] as the number a binding's listener hands over, which owns it from then: Unix's descriptor; Windows'
/// handle, of which only the low 32 bits are significant (as between 32- and 64-bit processes), so it fits.
#[cfg(unix)]
pub fn into_descriptor(file: File) -> i32 {
    use std::os::fd::IntoRawFd;
    file.into_raw_fd()
}

#[cfg(windows)]
pub fn into_descriptor(file: File) -> i32 {
    use std::os::windows::io::IntoRawHandle;
    file.into_raw_handle() as isize as i32
}

/// The file [into_descriptor] handed over.
///
/// # Safety
/// [descriptor] is an open descriptor (handle) nothing else owns, closes or uses.
#[cfg(unix)]
pub unsafe fn from_descriptor(descriptor: i32) -> File {
    use std::os::fd::{FromRawFd, OwnedFd};
    // SAFETY: as the caller promised
    File::from(unsafe { OwnedFd::from_raw_fd(descriptor) })
}

/// The file [into_descriptor] handed over, its handle sign-extended back.
///
/// # Safety
/// [descriptor] is an open handle nothing else owns, closes or uses.
#[cfg(windows)]
pub unsafe fn from_descriptor(descriptor: i32) -> File {
    use std::os::windows::io::{FromRawHandle, OwnedHandle, RawHandle};
    // SAFETY: as the caller promised
    File::from(unsafe { OwnedHandle::from_raw_handle(descriptor as isize as RawHandle) })
}

/// Whether Windows keeps [name] as it is, put under a directory: no `:` (`C:x` is relative to a drive's own
/// directory and replaces the path it is joined to, `a:b` is a file's stream), none of `<>"|?*`, no segment ending in
/// `.` or ` ` (dropped, so two names land on one file), no device's name (`CON`, `com1.txt`). The phones take them
/// all, and a backup made there may carry one: only Windows holds a name to this ([fits_here]).
pub fn windows_keeps(name: &str) -> bool {
    let segment = |s: &str| {
        let stem = s.split('.').next().unwrap_or(s).trim_end_matches(' ').to_ascii_uppercase();
        let device = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$")
            || ["COM", "LPT"].iter().filter_map(|d| stem.strip_prefix(d)).any(|n| {
                matches!(n, "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "\u{b9}" | "\u{b2}" | "\u{b3}")
            });
        !device && !s.ends_with(['.', ' ']) && !s.contains([':', '<', '>', '"', '|', '?', '*'])
    };
    name.strip_suffix('/').unwrap_or(name).split('/').all(segment)
}

/// Whether [name] may be a path on this system: [windows_keeps] on Windows, any name elsewhere.
pub fn fits_here(name: &str) -> bool {
    !cfg!(windows) || windows_keeps(name)
}

#[cfg(feature = "testing")]
pub mod testing;

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn a_file_renamed_over_another_is_another() {
        let dir = tempfile::tempdir().unwrap();
        let (a, b) = (dir.path().join("a"), dir.path().join("b"));
        fs::write(&a, "1").unwrap();
        fs::write(&b, "1").unwrap();
        let first = FileId::at(&a).unwrap();
        assert_eq!(FileId::of(&File::open(&a).unwrap()).unwrap(), first);
        assert_eq!(FileId::at(dir.path()).unwrap(), FileId::at(dir.path()).unwrap(), "a directory has one too");
        fs::rename(&b, &a).unwrap();
        assert_ne!(FileId::at(&a).unwrap(), first);
    }

    #[cfg(windows)]
    #[test]
    fn a_rename_waits_out_a_scanner_for_as_long_as_it_is_told() {
        use std::os::windows::fs::OpenOptionsExt;
        use std::time::Instant;
        let dir = tempfile::tempdir().unwrap();
        let (a, b) = (dir.path().join("a"), dir.path().join("b"));
        fs::write(&a, "1").unwrap();
        // read and write shared, not delete
        let scans = File::options().read(true).share_mode(3).open(&a).unwrap();
        let start = Instant::now();
        assert!(rename_within(&a, &b, Duration::from_millis(100)).is_err());
        assert!((100..1_000).contains(&start.elapsed().as_millis()), "{:?}", start.elapsed());
        let lets_go = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(300));
            drop(scans);
        });
        rename(&a, &b).unwrap();
        lets_go.join().unwrap();
    }

    #[test]
    fn a_name_beside_is_one_nothing_has_and_ones_own_is_made_anew() {
        let dir = tempfile::tempdir().unwrap();
        let (to, theirs) = (dir.path().join("a.txt"), dir.path().join("a.txt.new"));
        fs::write(&theirs, "the user's").unwrap();
        fs::create_dir(dir.path().join("a.txt.new1")).unwrap();
        let (new, _) = create_beside(&to).unwrap();
        assert_eq!(new, dir.path().join("a.txt.new2"));
        assert_eq!(folder_beside(&to).unwrap(), dir.path().join("a.txt.new3"));
        assert_eq!(fs::read_to_string(&theirs).unwrap(), "the user's");
        create_anew(&theirs).unwrap();
        assert_eq!(fs::read_to_string(&theirs).unwrap(), "");
        assert!(create_anew(&dir.path().join("a.txt.new1")).is_err(), "a folder is nobody's leavings");
    }

    #[cfg(unix)]
    #[test]
    fn nothing_new_is_written_through_a_link() {
        let dir = tempfile::tempdir().unwrap();
        let (to, target) = (dir.path().join("a"), dir.path().join("elsewhere"));
        for there in [true, false] {
            if there {
                fs::write(&target, "kept").unwrap();
            } else {
                fs::remove_file(&target).unwrap();
            }
            let link = dir.path().join("a.new");
            let _ = fs::remove_file(&link);
            std::os::unix::fs::symlink(&target, &link).unwrap();
            assert_eq!(create_beside(&to).unwrap().0, dir.path().join(if there { "a.new1" } else { "a.new2" }));
            create_anew(&link).unwrap();
            assert!(!fs::symlink_metadata(&link).unwrap().is_symlink());
            assert_eq!(fs::read_to_string(&target).ok().as_deref(), there.then_some("kept"));
        }
    }

    #[test]
    fn a_descriptor_hands_the_file_back() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("a");
        fs::write(&p, "abc").unwrap();
        let id = FileId::at(&p).unwrap();
        // SAFETY: the descriptor was just handed over and nothing else holds it
        let back = unsafe { from_descriptor(into_descriptor(File::open(&p).unwrap())) };
        assert_eq!(FileId::of(&back).unwrap(), id);
        assert_eq!(io::read_to_string(back).unwrap(), "abc");
    }
}
