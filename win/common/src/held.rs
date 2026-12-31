//! A folder or a file of ours held open where a user may have the folders above it: while it is held nobody deletes,
//! renames or replaces it. Looked at only once it is held, by the open handle and not by its path again.

use crate::engine::refused;
use crate::installed;
use crate::rights::{self, Entry};
use crate::who;
use std::fs::File;
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::os::windows::io::AsRawHandle;
use std::path::{Path, PathBuf};
use windows::Win32::Foundation::{GENERIC_READ, HANDLE, HLOCAL, LocalFree};
use windows::Win32::Security::Authorization::{GetSecurityInfo, SE_FILE_OBJECT};
use windows::Win32::Security::{
    ACCESS_ALLOWED_ACE, ACE_HEADER, ACL, DACL_SECURITY_INFORMATION, GetAce, INHERIT_ONLY_ACE,
    OWNER_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, PSID,
};
use windows::Win32::Storage::FileSystem::{
    FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_NAME_NORMALIZED,
    FILE_SHARE_READ, FILE_SHARE_WRITE, GETFINALPATHNAMEBYHANDLE_FLAGS, GetFinalPathNameByHandleW, VOLUME_NAME_GUID,
};
use windows::Win32::System::SystemServices::{
    ACCESS_ALLOWED_ACE_TYPE, ACCESS_ALLOWED_CALLBACK_ACE_TYPE, ACCESS_DENIED_ACE_TYPE, ACCESS_DENIED_CALLBACK_ACE_TYPE,
};
use windows::core::{Error, Result};

/// Held for as long as this lives.
pub struct Held(File);

impl Held {
    /// The folder at `path`, which is its true path. What is in it may still be written, by who has the right.
    pub fn folder(path: &Path) -> Result<Held> {
        Held::open(path, true)
    }

    /// The file at `path`, which others may read and run meanwhile.
    pub fn file(path: &Path) -> Result<Held> {
        Held::open(path, false)
    }

    fn open(path: &Path, folder: bool) -> Result<Held> {
        let share = if folder { FILE_SHARE_READ | FILE_SHARE_WRITE } else { FILE_SHARE_READ };
        let held = File::options()
            .access_mode(GENERIC_READ.0)
            .share_mode(share.0)
            // a link at the end of the path is opened itself, and refused
            .custom_flags((FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT).0)
            .open(path)?;
        let kind = held.metadata()?;
        let link = kind.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0;
        if link || kind.is_dir() != folder || !same(&true_path(&held)?, path) {
            return Err(refused());
        }
        Ok(Held(held))
    }

    pub fn on_volume(&self) -> Result<String> {
        on_volume(&self.0)
    }

    /// Whether that is `volume`, as it was written down.
    pub fn is_on(&self, volume: Option<&str>) -> Result<bool> {
        let on = self.on_volume()?;
        Ok(volume.is_some_and(|v| v.eq_ignore_ascii_case(&on)))
    }

    /// Refused where anyone but an administrator may change it.
    pub fn administrators(self) -> Result<Held> {
        let (owner, entries) = rights_of(&self.0)?;
        if rights::is_administrators(&owner, entries.as_deref()) { Ok(self) } else { Err(refused()) }
    }
}

/// Whether nobody but an administrator may so much as open `file`, and hold it so.
pub fn administrators_alone(file: &File) -> Result<bool> {
    let (owner, entries) = rights_of(file)?;
    Ok(rights::is_administrators_alone(&owner, entries.as_deref()))
}

/// A program of an installed build, held with its folder and found to be the administrators', where that is not the folder
/// under Program Files.
pub struct Program {
    pub file: PathBuf,
    _held: Option<(Held, Held)>,
}

/// `own`: the folder under Program Files of the build named `build`.
pub fn program(build: &str, own: &Path, name: &str) -> Result<Program> {
    let place = installed::place_of(build).unwrap_or_else(|| own.to_owned());
    let file = place.join(name);
    if same(&place, own) {
        return Ok(Program { file, _held: None });
    }
    // the file first: while it is open nothing above it is renamed, and what is looked at after stays so
    let program = Held::file(&file)?.administrators()?;
    let folder = Held::folder(&place)?.administrators()?;
    // the administrators have the same number on every computer: another disk under this letter may have one prepared
    if !folder.is_on(installed::volume_of(build).as_deref())? {
        return Err(refused());
    }
    Ok(Program { file, _held: Some((folder, program)) })
}

fn same(a: &Path, b: &Path) -> bool {
    a.as_os_str().eq_ignore_ascii_case(b.as_os_str())
}

/// Where an open file or folder truly lies, no link or other name of a drive in it.
pub fn true_path(file: &File) -> Result<PathBuf> {
    let path = path_of(file, FILE_NAME_NORMALIZED)?;
    // a share's `\\?\UNC\…` stays so, and is none that was asked for
    Ok(path.strip_prefix(r"\\?\").filter(|p| !p.starts_with(r"UNC\")).unwrap_or(&path).into())
}

/// The same by the volume's own name (`\\?\Volume{…}\…`), which another disk that takes the drive's letter has not. None
/// on the network has one.
pub fn on_volume(file: &File) -> Result<String> {
    path_of(file, VOLUME_NAME_GUID)
}

fn path_of(file: &File, how: GETFINALPATHNAMEBYHANDLE_FLAGS) -> Result<String> {
    let mut path = vec![0_u16; 1 << 15];
    // SAFETY: an open file and a buffer.
    let length = unsafe { GetFinalPathNameByHandleW(HANDLE(file.as_raw_handle()), &mut path, how) };
    let Some(path) = path.get(..length as usize).filter(|p| !p.is_empty()) else { return Err(Error::from_thread()) };
    Ok(String::from_utf16_lossy(path))
}

fn rights_of(file: &File) -> Result<(String, Option<Vec<Entry>>)> {
    let (mut owner, mut list) = (PSID::default(), std::ptr::null_mut::<ACL>());
    let mut descriptor = PSECURITY_DESCRIPTOR::default();
    // SAFETY: out parameters; what they point to lives in the descriptor, freed once read.
    unsafe {
        GetSecurityInfo(
            HANDLE(file.as_raw_handle()),
            SE_FILE_OBJECT,
            OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION,
            Some(&mut owner),
            None,
            Some(&mut list),
            None,
            Some(&mut descriptor),
        )
        .ok()?;
        let read = who::sid_text(owner).and_then(|owner| Ok((owner, entries(list)?)));
        LocalFree(Some(HLOCAL(descriptor.0)));
        read
    }
}

// SAFETY: for the caller: `list` is null or a valid list.
unsafe fn entries(list: *const ACL) -> Result<Option<Vec<Entry>>> {
    if list.is_null() {
        return Ok(None);
    }
    let mut all = Vec::new();
    // SAFETY: each entry is read as its type says.
    unsafe {
        for n in 0..u32::from((*list).AceCount) {
            let mut ace = std::ptr::null_mut();
            GetAce(list, n, &mut ace)?;
            let header = *ace.cast::<ACE_HEADER>();
            let kind = u32::from(header.AceType);
            let denies = [ACCESS_DENIED_ACE_TYPE, ACCESS_DENIED_CALLBACK_ACE_TYPE].contains(&kind);
            // no other kind is on a file of ours: it is taken for one that gives everything
            let (mask, sid) = if denies || [ACCESS_ALLOWED_ACE_TYPE, ACCESS_ALLOWED_CALLBACK_ACE_TYPE].contains(&kind) {
                let ace = ace.cast::<ACCESS_ALLOWED_ACE>();
                ((*ace).Mask, who::sid_text(PSID((&raw mut (*ace).SidStart).cast()))?)
            } else {
                (rights::CHANGES, String::new())
            };
            let inherit_only = u32::from(header.AceFlags) & INHERIT_ONLY_ACE.0 != 0;
            all.push(Entry { denies, inherit_only, mask, sid });
        }
    }
    Ok(Some(all))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn scratch(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("youmo-held-{name}-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        // the temporary folder's name may be a short one
        true_path(&open(&root)).unwrap()
    }

    fn open(path: &Path) -> File {
        let flags = FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT;
        File::options().read(true).custom_flags(flags.0).open(path).unwrap()
    }

    #[test]
    fn what_is_held_stays_in_its_place_with_all_above_it() {
        let root = scratch("place");
        let inner = root.join(r"a\b");
        fs::create_dir_all(&inner).unwrap();
        fs::write(inner.join("f"), "x").unwrap();
        let held = (Held::folder(&inner).unwrap(), Held::file(&inner.join("f")).unwrap());
        assert!(fs::rename(&inner, root.join("c")).is_err());
        assert!(fs::rename(root.join("a"), root.join("c")).is_err());
        assert!(fs::remove_file(inner.join("f")).is_err() && fs::write(inner.join("f"), "y").is_err());
        assert_eq!(fs::read_to_string(inner.join("f")).unwrap(), "x");
        fs::write(inner.join("g"), "more").unwrap();
        drop(held);
        fs::rename(root.join("a"), root.join("c")).unwrap();
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_volumes_name_is_the_same_for_all_that_is_on_it() {
        let root = scratch("volume");
        fs::create_dir(root.join("in")).unwrap();
        let name = |path: &Path| Held::folder(path).unwrap().on_volume().unwrap();
        let (outer, inner) = (name(&root), name(&root.join("in")));
        assert!(outer.starts_with(r"\\?\Volume{"), "{outer}");
        assert_eq!((name(&root), format!(r"{outer}\in")), (outer, inner.clone()));
        let held = Held::folder(&root.join("in")).unwrap();
        assert!(held.is_on(Some(&inner.to_ascii_uppercase())).unwrap());
        assert!(!held.is_on(Some(&inner.replace("Volume{", "Volume{0"))).unwrap() && !held.is_on(None).unwrap());
        drop(held);
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_link_another_kind_and_what_a_user_may_change_are_refused() {
        let root = scratch("refused");
        fs::create_dir_all(root.join(r"real\in")).unwrap();
        fs::write(root.join(r"real\f"), "x").unwrap();
        let link = root.join("link");
        let made = std::process::Command::new("cmd.exe")
            .args(["/c", "mklink", "/J"])
            .args([&link, &root.join("real")])
            .output()
            .unwrap();
        assert!(made.status.success());
        assert!(Held::folder(&link).is_err(), "itself one");
        assert!(Held::folder(&link.join("in")).is_err() && Held::file(&link.join("f")).is_err(), "through one");
        assert!(Held::folder(&root.join(r"real\f")).is_err() && Held::file(&root.join("real")).is_err());
        // the user's own temporary folder
        assert!(Held::folder(&root.join("real")).unwrap().administrators().is_err());
        assert!(Held::file(Path::new(r"C:\Windows\explorer.exe")).unwrap().administrators().is_ok());
        fs::remove_dir(&link).unwrap();
        fs::remove_dir_all(&root).unwrap();
    }
}
