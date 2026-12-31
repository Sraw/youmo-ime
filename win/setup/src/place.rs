//! The folder the user chose for the engine, the settings program and the text pack.

use std::path::{Path, PathBuf};

const LAST: &str = "Youmo";
const OPEN: &str = "open-";
// a build's folder and the longest name in it still fit what Windows allows a path
const LONGEST: usize = 150;

/// Why a place is not taken, each with the installer's words for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// Not a folder's path, or its drive is not there.
    Path,
    /// A drive that can be taken away: a stick, a disk on USB, a network's, a disc, one that is a file.
    Removable,
    /// Files there have no rights.
    Format,
    /// Windows' own folder.
    System,
    /// Something of another's is there.
    Taken,
    Room,
    /// It could not be made, or did not turn out to be where it was made.
    Other,
}

impl Refused {
    pub fn word(self) -> &'static str {
        match self {
            Refused::Path => "path",
            Refused::Removable => "removable",
            Refused::Format => "format",
            Refused::System => "system",
            Refused::Taken => "taken",
            Refused::Room => "room",
            Refused::Other => "other",
        }
    }
}

/// The folder `text` names, its last part always `Youmo`. The dots at its end are the installer's, which keep a
/// backslash there from the quotes.
pub fn chosen(text: &str) -> Result<PathBuf, Refused> {
    let text = text.trim().replace('/', r"\");
    let text = text.trim_end_matches(['\\', '.', ' ']);
    let (drive, rest) = text.split_once(':').ok_or(Refused::Path)?;
    let parts: Vec<&str> = rest.split('\\').skip(1).collect();
    let good = |part: &&str| {
        let ends = part.ends_with(['.', ' ']) || part.starts_with(' ');
        !part.is_empty() && !ends && !part.contains(|c: char| c < ' ' || r#"<>:"|?*"#.contains(c))
    };
    let letter = drive.len() == 1 && drive.starts_with(|c: char| c.is_ascii_alphabetic());
    if !letter || !(rest.is_empty() || rest.starts_with('\\')) || !parts.iter().all(good) {
        return Err(Refused::Path);
    }
    let mut path = format!("{}:", drive.to_ascii_uppercase());
    let named = parts.last().is_some_and(|last| last.eq_ignore_ascii_case(LAST));
    for part in parts.iter().chain((!named).then_some(&LAST)) {
        path.push('\\');
        path.push_str(part);
    }
    if path.encode_utf16().count() > LONGEST { Err(Refused::Path) } else { Ok(path.into()) }
}

/// Whether `path` is `folder` or in it.
fn is_in(path: &Path, folder: &Path) -> bool {
    let lower = |p: &Path| PathBuf::from(p.as_os_str().to_ascii_lowercase());
    lower(path).starts_with(lower(folder))
}

/// Whether this is what [Place::open] had open as the power went: Windows deletes it with its handle, and only then.
fn is_left_open(name: &str, bytes: u64) -> bool {
    let number = name.strip_prefix(OPEN).unwrap_or_default();
    bytes == 0 && !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit())
}

#[cfg(windows)]
pub use win::{Place, made, true_place};

#[cfg(windows)]
mod win {
    use super::{OPEN, Refused, is_in, is_left_open};
    use std::fs::{self, File};
    use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
    use std::os::windows::io::AsRawHandle;
    use std::path::{Path, PathBuf};
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::Security::{PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES};
    use windows::Win32::Storage::FileSystem::{
        BusTypeFileBackedVirtual, BusTypeUsb, BusTypeVirtual, CreateDirectoryW, DELETE, FILE_ATTRIBUTE_REPARSE_POINT,
        FILE_DISPOSITION_FLAG_DELETE, FILE_DISPOSITION_FLAG_POSIX_SEMANTICS, FILE_DISPOSITION_INFO,
        FILE_DISPOSITION_INFO_EX, FILE_DISPOSITION_INFO_EX_FLAGS, FILE_FLAG_BACKUP_SEMANTICS,
        FILE_FLAG_DELETE_ON_CLOSE, FILE_FLAG_OPEN_REPARSE_POINT, FILE_READ_ATTRIBUTES, FILE_SHARE_DELETE,
        FILE_SHARE_READ, FILE_SHARE_WRITE, FileDispositionInfo, FileDispositionInfoEx, GetDiskFreeSpaceExW,
        GetDriveTypeW, GetVolumeInformationW, SetFileInformationByHandle,
    };
    use windows::Win32::System::IO::DeviceIoControl;
    use windows::Win32::System::Ioctl::{
        IOCTL_STORAGE_QUERY_PROPERTY, PropertyStandardQuery, STORAGE_DEVICE_DESCRIPTOR, STORAGE_PROPERTY_QUERY,
        StorageDeviceProperty,
    };
    use windows::Win32::System::SystemServices::FILE_PERSISTENT_ACLS;
    use windows::Win32::System::WindowsProgramming::DRIVE_FIXED;
    use windows::Win32::UI::Shell::FOLDERID_Windows;
    use windows::core::{HSTRING, Result};
    use youmo_win_common::engine::refused;
    use youmo_win_common::held::{Held, on_volume, true_path};
    use youmo_win_common::{descriptor, known};

    // the administrators', and every user reads and runs what is in it; nothing from the folder above
    const RIGHTS: &str = "O:BAG:BAD:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;0x1200a9;;;BU)";

    /// `chosen` by its true path, whatever links and other names are in what of it is there; and that such a place will do.
    pub fn true_place(chosen: &Path) -> std::result::Result<PathBuf, Refused> {
        let there = chosen.ancestors().find(|p| p.is_dir()).ok_or(Refused::Path)?;
        let folder = File::options().read(true).custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0).open(there);
        let folder = folder.map_err(|_| Refused::Path)?;
        let base = true_path(&folder).map_err(|_| Refused::Path)?;
        // joined to nothing it would end in a backslash
        let rest = chosen.strip_prefix(there).unwrap_or(Path::new(""));
        let place = if rest.as_os_str().is_empty() { base } else { base.join(rest) };
        if !place.ancestors().last().is_some_and(|d| d.to_string_lossy().ends_with(r":\")) {
            return Err(Refused::Removable);
        }
        will_do(&folder)?;
        if known(&FOLDERID_Windows).is_some_and(|windows| is_in(&place, &windows)) {
            return Err(Refused::System);
        }
        Ok(place)
    }

    // Asked of the volume the folder is on: another than its letter's may be mounted in a folder.
    fn will_do(folder: &File) -> std::result::Result<(), Refused> {
        let at = on_volume(folder).map_err(|_| Refused::Removable)?;
        let volume = &at[..=at.find('}').ok_or(Refused::Removable)?];
        let root = HSTRING::from(format!(r"{volume}\"));
        let mut flags = 0;
        // SAFETY: strings that outlive the calls, and an out parameter.
        unsafe {
            if GetDriveTypeW(&root) != DRIVE_FIXED || goes(volume) {
                return Err(Refused::Removable);
            }
            GetVolumeInformationW(&root, None, None, None, Some(&mut flags), None).map_err(|_| Refused::Path)?;
        }
        if flags & FILE_PERSISTENT_ACLS == 0 { Err(Refused::Format) } else { Ok(()) }
    }

    // A disk on USB calls itself fixed, and so does one that is a file, which its owner may change while it is not in use.
    // One that does not tell is taken for one in the computer.
    fn goes(volume: &str) -> bool {
        // to ask this takes no rights
        let mut open = File::options();
        open.access_mode(0).share_mode((FILE_SHARE_READ | FILE_SHARE_WRITE).0);
        let Ok(volume) = open.open(volume) else { return false };
        let query = STORAGE_PROPERTY_QUERY {
            PropertyId: StorageDeviceProperty,
            QueryType: PropertyStandardQuery,
            ..Default::default()
        };
        let (mut out, mut got) = ([0_u64; 128], 0);
        // SAFETY: both buffers with their lengths, the second aligned for the structure it begins with.
        unsafe {
            DeviceIoControl(
                HANDLE(volume.as_raw_handle()),
                IOCTL_STORAGE_QUERY_PROPERTY,
                Some((&raw const query).cast()),
                size_of_val(&query) as u32,
                Some(out.as_mut_ptr().cast()),
                size_of_val(&out) as u32,
                Some(&mut got),
                None,
            )
            .is_ok()
                && [BusTypeUsb, BusTypeVirtual, BusTypeFileBackedVirtual]
                    .contains(&(*out.as_ptr().cast::<STORAGE_DEVICE_DESCRIPTOR>()).BusType)
        }
    }

    /// A place that is ours, held: neither it nor a folder above it goes or is renamed while this lives.
    pub struct Place {
        pub path: PathBuf,
        held: Held,
        // Windows promises that no folder above an open file is renamed; it goes with its handle
        file: Option<File>,
        // the folders above that were not there before
        above: Vec<PathBuf>,
    }

    impl Place {
        /// The place at `path`, a true one, where an installer made it before.
        pub fn open(path: &Path) -> Result<Place> {
            // before anything is put into it, and again once nothing above it is renamed any more
            let ours = || Held::folder(path)?.administrators();
            drop(ours()?);
            let name = path.join(format!("{OPEN}{}", std::process::id()));
            let mut open = File::options();
            open.write(true).create_new(true).share_mode(0).custom_flags(FILE_FLAG_DELETE_ON_CLOSE.0);
            let file = open.open(&name)?;
            if !true_path(&file)?.as_os_str().eq_ignore_ascii_case(name.as_os_str()) {
                return Err(refused());
            }
            let held = ours()?;
            for left in fs::read_dir(path).into_iter().flatten().flatten() {
                let bytes = left.metadata().ok().filter(|m| m.is_file()).map(|m| m.len());
                // one in use stays: it is shared with nobody
                if bytes.is_some_and(|bytes| is_left_open(&left.file_name().to_string_lossy(), bytes)) {
                    let _ = fs::remove_file(left.path());
                }
            }
            Ok(Place { path: path.to_owned(), held, file: Some(file), above: Vec::new() })
        }

        /// The one under Program Files, where the folders above are Windows' own.
        pub fn fixed(path: &Path) -> Result<Place> {
            Ok(Place { path: path.to_owned(), held: Held::folder(path)?, file: None, above: Vec::new() })
        }

        /// A place as [Place::open] finds it, made where there is none yet; an empty folder there is another's until it is made anew.
        pub fn make(path: &Path) -> std::result::Result<Place, Refused> {
            if let Ok(ours) = Place::open(path) {
                return Ok(ours);
            }
            let above: Vec<PathBuf> =
                path.ancestors().skip(1).take_while(|p| !p.exists()).map(Path::to_owned).collect();
            let made = || {
                // each held before the next is made in it, or a user could have that made elsewhere
                let mut held = Vec::new();
                let parents: Vec<&Path> = path.ancestors().skip(1).take(above.len() + 1).collect();
                for folder in parents.into_iter().rev() {
                    if above.iter().any(|a| a == folder) {
                        fs::create_dir(folder).map_err(|_| Refused::Other)?;
                    }
                    held.push(stays(folder).map_err(|_| Refused::Other)?);
                }
                // a link too, or a disk mounted here
                if fs::symlink_metadata(path).is_ok() {
                    gone_if_empty(path).map_err(|_| Refused::Taken)?;
                }
                made(path).map_err(|_| Refused::Other)?;
                Place::open(path).map_err(|_| {
                    let _ = gone_if_empty(path);
                    Refused::Other
                })
            };
            match made() {
                Ok(place) => Ok(Place { above, ..place }),
                Err(why) => {
                    gone(&above);
                    Err(why)
                }
            }
        }

        /// How many folders above it were made with it.
        pub fn above(&self) -> u32 {
            self.above.len() as u32
        }

        /// So many above it were made with it, by an installer that ended since.
        pub fn made_with(self, above: u32) -> Place {
            let above = self.path.ancestors().skip(1).take(above as usize).map(Path::to_owned).collect();
            Place { above, ..self }
        }

        /// By the volume's own name.
        pub fn on_volume(&self) -> Result<String> {
            self.held.on_volume()
        }

        pub fn free(&self) -> u64 {
            let mut free = 0;
            // SAFETY: an out parameter.
            let told = unsafe { GetDiskFreeSpaceExW(&HSTRING::from(self.path.as_path()), None, None, Some(&mut free)) };
            // the disk says so itself where it is full
            if told.is_ok() { free } else { u64::MAX }
        }

        /// Lets it go, and it goes too where nothing is left in it.
        pub fn leave(self) {
            let Place { path, held, file, above } = self;
            drop((held, file));
            if gone_if_empty(&path).is_ok() {
                gone(&above);
            }
        }
    }

    // Held against another in its place, as [Held::folder] does it, but a disk mounted there is no link to elsewhere.
    fn stays(folder: &Path) -> Result<File> {
        let mut open = File::options();
        open.read(true).share_mode((FILE_SHARE_READ | FILE_SHARE_WRITE).0);
        let held = open.custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0).open(folder)?;
        // part by part: a disk's root may end in a backslash
        let there = true_path(&held)?;
        if is_in(&there, folder) && is_in(folder, &there) { Ok(held) } else { Err(refused()) }
    }

    // The innermost first, up to one that stays; one that was not made yet is passed over.
    fn gone(folders: &[PathBuf]) {
        let _ = folders.iter().all(|f| gone_if_empty(f).is_ok() || fs::symlink_metadata(f).is_err());
    }

    // The folder truly at `path`, by its handle: by its path a user who has one above could have another's deleted.
    fn gone_if_empty(path: &Path) -> Result<()> {
        let folder = File::options()
            .access_mode(DELETE.0 | FILE_READ_ATTRIBUTES.0)
            .share_mode((FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE).0)
            .custom_flags((FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT).0)
            .open(path)?;
        let kind = folder.metadata()?;
        let link = kind.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0;
        let there = true_path(&folder)?;
        if link || !kind.is_dir() || !there.as_os_str().eq_ignore_ascii_case(path.as_os_str()) {
            return Err(refused());
        }
        let handle = HANDLE(folder.as_raw_handle());
        // its name is free at once, though a window of Explorer has it open
        let flags = FILE_DISPOSITION_FLAG_DELETE.0 | FILE_DISPOSITION_FLAG_POSIX_SEMANTICS.0;
        let now = FILE_DISPOSITION_INFO_EX { Flags: FILE_DISPOSITION_INFO_EX_FLAGS(flags) };
        let last = FILE_DISPOSITION_INFO { DeleteFile: true.into() };
        // SAFETY: an open folder, and the structure each asks for with its size.
        unsafe {
            SetFileInformationByHandle(handle, FileDispositionInfoEx, (&raw const now).cast(), size_of_val(&now) as u32)
                // not every file system knows that
                .or_else(|_| {
                    let size = size_of_val(&last) as u32;
                    SetFileInformationByHandle(handle, FileDispositionInfo, (&raw const last).cast(), size)
                })
        }
    }

    /// A folder with its rights from the start, whatever those above have; fails where there is one.
    pub fn made(path: &Path) -> Result<()> {
        let PSECURITY_DESCRIPTOR(rights) = descriptor(RIGHTS)?;
        let with = SECURITY_ATTRIBUTES {
            nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: rights,
            bInheritHandle: false.into(),
        };
        // SAFETY: a string and a structure that outlive the call.
        unsafe { CreateDirectoryW(&HSTRING::from(path), Some(&with)) }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn only_an_empty_folder_truly_there_goes_and_its_name_is_free_at_once() {
            let root = std::env::temp_dir().join(format!("youmo-gone-{}", std::process::id()));
            fs::create_dir_all(root.join(r"real\b")).unwrap();
            let open = |path: &Path| File::options().read(true).custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0).open(path);
            let root = true_path(&open(&root).unwrap()).unwrap();
            let (real, link) = (root.join("real"), root.join("link"));
            let made = std::process::Command::new("cmd.exe").args(["/c", "mklink", "/J"]).args([&link, &real]).output();
            assert!(made.unwrap().status.success());
            assert!(gone_if_empty(&link.join("b")).is_err() && real.join("b").is_dir(), "through a link");
            assert!(gone_if_empty(&link).is_err() && link.is_symlink(), "a link");
            assert!(stays(&link).is_err() && stays(&link.join("b")).is_err());
            let held = stays(&real.join("b")).unwrap();
            assert!(fs::rename(real.join("b"), real.join("c")).is_err() && gone_if_empty(&real.join("b")).is_err());
            drop(held);
            assert!(gone_if_empty(&real).is_err() && real.join("b").is_dir(), "not empty");
            fs::write(real.join("f"), "").unwrap();
            assert!(gone_if_empty(&real.join("f")).is_err() && real.join("f").is_file(), "a file");
            let window = open(&real.join("b")).unwrap();
            gone_if_empty(&real.join("b")).unwrap();
            fs::create_dir(real.join("b")).unwrap();
            drop(window);
            assert!(real.join("b").is_dir(), "the new one");
            fs::remove_dir(&link).unwrap();
            fs::remove_dir_all(&root).unwrap();
        }

        // in the temporary folder, whose drive is this computer's own; administrators alone may make one
        #[test]
        fn a_place_is_made_with_its_rights_and_found_again_and_anothers_is_not_taken() {
            let root = std::env::temp_dir().join(format!("youmo-place-{}", std::process::id()));
            fs::create_dir_all(&root).unwrap();
            let folder = File::options().read(true).custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0).open(&root).unwrap();
            let root = true_path(&folder).unwrap();
            drop(folder);
            let path = root.join(r"new\Youmo");
            let place = match Place::make(&path) {
                Err(Refused::Other) if std::env::var_os("CI").is_none() => {
                    return println!("not looked at: this may not make a folder the administrators'");
                }
                place => place.unwrap_or_else(|e| panic!("{e:?}")),
            };
            fs::write(path.join("in"), "x").unwrap();
            assert!(fs::rename(root.join("new"), root.join("old")).is_err());
            place.leave();
            assert!(path.join("in").is_file(), "it is not empty");
            // the power went while two had it, and one has it now
            fs::write(path.join("open-1"), "").unwrap();
            fs::write(path.join("open-2"), "x").unwrap();
            let other = File::options().write(true).create_new(true).share_mode(0).open(path.join("open-3")).unwrap();
            assert!(Place::make(&path).is_ok(), "ours");
            let there = ["open-1", "open-2", "open-3"].map(|n| path.join(n).exists());
            assert_eq!(there, [false, true, true]);
            drop(other);
            assert_eq!(fs::read_dir(&path).unwrap().count(), 3, "its own went with it");
            let theirs = root.join(r"theirs\Youmo");
            fs::create_dir_all(&theirs).unwrap();
            fs::write(theirs.join("photo"), "x").unwrap();
            assert_eq!(Place::make(&theirs).err(), Some(Refused::Taken));
            assert!(theirs.join("photo").is_file());
            assert!(Place::open(&theirs).is_err());
            fs::remove_file(theirs.join("photo")).unwrap();
            Place::make(&theirs).unwrap_or_else(|e| panic!("{e:?}")).leave();
            assert!(!theirs.exists());
            // an installer that fails is another process than the one that made the place
            let deep = root.join(r"a\b\Youmo");
            let above = Place::make(&deep).unwrap_or_else(|e| panic!("{e:?}")).above();
            assert_eq!(above, 2);
            Place::open(&deep).unwrap().made_with(above).leave();
            assert!(!root.join("a").exists() && root.exists());
            let above = Place::make(&deep).unwrap_or_else(|e| panic!("{e:?}")).above();
            fs::write(root.join(r"a\photo"), "x").unwrap();
            Place::open(&deep).unwrap().made_with(above).leave();
            assert!(root.join(r"a\photo").is_file() && !root.join(r"a\b").exists(), "up to the one with a photo");
            fs::remove_file(root.join(r"a\photo")).unwrap();
            gone(&[root.join(r"a\b\c"), root.join(r"a\b"), root.join("a")]);
            assert!(!root.join("a").exists(), "those inside were not made yet");
            fs::create_dir(root.join("a")).unwrap();
            let above = Place::make(&deep).unwrap_or_else(|e| panic!("{e:?}")).above();
            Place::open(&deep).unwrap().made_with(above).leave();
            assert!(root.join("a").exists() && !root.join(r"a\b").exists(), "it was there before");
            fs::remove_dir_all(&root).unwrap();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_typed_becomes_a_folder_of_our_name() {
        for (text, path) in [
            (r"D:\.", r"D:\Youmo"),
            ("d:", r"D:\Youmo"),
            (r" D:\软件\. ", r"D:\软件\Youmo"),
            (r"D:\软件\youmo.", r"D:\软件\youmo"),
            ("E:/a b/c", r"E:\a b\c\Youmo"),
            (r"D:\Youmo2", r"D:\Youmo2\Youmo"),
        ] {
            assert_eq!(chosen(text), Ok(path.into()), "{text}");
        }
        let long = format!(r"D:\{}", "长".repeat(150));
        for text in
            ["", "Youmo", r"\\nas\share", r"\\?\D:\a", "D:a", r"D:\a\..\b", r"D:\a?", r"D:\a\\b", r"DD:\a", &long]
        {
            assert_eq!(chosen(text), Err(Refused::Path), "{text}");
        }
    }

    #[test]
    fn only_an_empty_file_of_that_name_was_left_open() {
        assert!(is_left_open("open-3668", 0));
        for (name, bytes) in
            [("open-3668", 1), ("open-", 0), ("open-3668.txt", 0), ("open-x", 0), ("reopen-1", 0), ("3668", 0)]
        {
            assert!(!is_left_open(name, bytes), "{name}");
        }
    }

    // a path's parts are Windows' only there
    #[cfg(windows)]
    #[test]
    fn a_folder_is_in_another_by_whole_names() {
        let windows = Path::new(r"C:\Windows");
        assert!(is_in(Path::new(r"c:\windows\Youmo"), windows) && is_in(windows, windows));
        assert!(!is_in(Path::new(r"C:\Windows2\Youmo"), windows));
    }
}
