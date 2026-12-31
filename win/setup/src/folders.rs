//! The builds' folders, one beside another under Program Files.

use crate::order::Build;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::E_ACCESSDENIED;
use windows::Win32::Storage::FileSystem::{MOVEFILE_DELAY_UNTIL_REBOOT, MoveFileExW};
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::{
    FOLDERID_CommonPrograms, FOLDERID_ProgramFiles, KF_FLAG_DEFAULT, SHGetKnownFolderPath,
};
use windows::core::{GUID, HSTRING, Result};
use youmo_win_common::installed;

// for an engine, a settings window that is ending by itself
const ENDS: Duration = Duration::from_secs(5);

fn known(id: &GUID) -> Result<PathBuf> {
    // SAFETY: the string is ours to free once copied.
    unsafe {
        let path = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None)?;
        let out = path.to_string();
        CoTaskMemFree(Some(path.0.cast()));
        Ok(out?.into())
    }
}

/// Where all builds are.
pub fn root() -> Result<PathBuf> {
    Ok(known(&FOLDERID_ProgramFiles)?.join("Youmo"))
}

/// This build's, which has to be one of them: only administrators write there, and programs of all users load from it.
pub fn own() -> Result<PathBuf> {
    let own = installed::own().ok_or(E_ACCESSDENIED)?;
    let root = root()?;
    if own.parent().is_some_and(|p| p.as_os_str().eq_ignore_ascii_case(root.as_os_str())) {
        Ok(own)
    } else {
        Err(E_ACCESSDENIED.into())
    }
}

/// The input method's, as the task bar shows it.
pub fn icon(root: &Path) -> PathBuf {
    root.join("icon.ico")
}

/// Written beside it first: on a full disk the build in use keeps the one it has.
pub fn put_icon(icon: &Path, what: &[u8]) -> Result<()> {
    if fs::read(icon).is_ok_and(|there| there == what) {
        return Ok(());
    }
    let new = icon.with_extension("new");
    // on the disk before it has the name, or a power cut could leave an empty one there
    let written = File::create(&new).and_then(|mut f| f.write_all(what).and_then(|()| f.sync_all()));
    let put = written.and_then(|()| youmo_os_file::rename(&new, icon));
    if put.is_err() {
        let _ = fs::remove_file(&new);
    }
    Ok(put?)
}

/// Deleted, or out of the way under a name of its own where a program holds it, then deleted as Windows starts next: an
/// install before that writes the icon anew.
pub fn icon_gone(root: &Path) {
    let icon = icon(root);
    if fs::remove_file(&icon).is_err() && icon.exists() {
        let aside = root.join(format!("icon-{}.old", std::process::id()));
        if fs::rename(&icon, &aside).is_ok() {
            later(&aside);
        }
    }
}

/// The line in the Start menu, which the installer makes.
pub fn shortcut() -> Result<PathBuf> {
    Ok(known(&FOLDERID_CommonPrograms)?.join("幽默输入法设置.lnk"))
}

/// A test build's second line there.
pub fn shortcut_diagnosis() -> Result<PathBuf> {
    Ok(known(&FOLDERID_CommonPrograms)?.join("幽默输入法 导出诊断信息.lnk"))
}

pub fn size(folder: &Path) -> u64 {
    let files = fs::read_dir(folder).into_iter().flatten().flatten();
    files.filter_map(|f| f.metadata().ok()).map(|m| m.len()).sum()
}

/// The installer's logs in a test build, beside the builds: deleted with the rest as Windows starts next after
/// an uninstall.
pub const LOGS: &str = "logs";

/// Deletes the folder of every build but `keeps` and those that `stay`, by their names; true: programs have some of it in
/// use still, and Windows deletes that as it starts next.
pub fn sweep(root: &Path, keeps: Option<&str>, stay: &[String]) -> bool {
    let until = Instant::now() + ENDS;
    let mut waits = false;
    // one made after it is a later installer's, being written: this one may outlive its own when that is ended
    let made = |f: &Path| fs::metadata(f).and_then(|m| m.created()).ok();
    let since = keeps.and_then(|k| made(&root.join(k)));
    for folder in fs::read_dir(root).into_iter().flatten().flatten().map(|f| f.path()) {
        let named = |name: &str| folder.file_name().is_some_and(|n| n.eq_ignore_ascii_case(name));
        let newer = since.is_some_and(|since| made(&folder).is_some_and(|m| m > since));
        if !folder.is_dir()
            || Build::of(&folder).is_none()
            || newer
            || keeps.is_some_and(named)
            || stay.iter().any(|s| named(s))
        {
            continue;
        }
        while fs::remove_dir_all(&folder).is_err() && folder.exists() {
            if Instant::now() > until {
                later(&folder);
                waits = true;
                break;
            }
            std::thread::sleep(Duration::from_millis(200));
        }
    }
    waits
}

/// Deleted with all in it, what is in a folder before it: now, or what a program holds as Windows starts next.
/// Of a link the link alone, wherever it leads.
/// For what is under Program Files alone: where a user can write, a folder could be swapped for a link meanwhile.
pub fn later(path: &Path) {
    if fs::symlink_metadata(path).is_ok_and(|m| m.is_dir()) {
        fs::read_dir(path).into_iter().flatten().flatten().for_each(|f| later(&f.path()));
    }
    if fs::remove_file(path).or_else(|_| fs::remove_dir(path)).is_ok() {
        return;
    }
    // SAFETY: the path outlives the call.
    let _ = unsafe { MoveFileExW(&HSTRING::from(path), None, MOVEFILE_DELAY_UNTIL_REBOOT) };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_icon_that_cannot_be_written_leaves_the_one_there() {
        let root = std::env::temp_dir().join(format!("youmo-icon-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        let (icon, new) = (icon(&root), root.join("icon.new"));
        put_icon(&icon, b"old").unwrap();
        fs::create_dir(&new).unwrap();
        put_icon(&icon, b"new").unwrap_err();
        assert_eq!(fs::read(&icon).unwrap(), b"old");
        fs::remove_dir(&new).unwrap();
        put_icon(&icon, b"new").unwrap();
        assert_eq!((fs::read(&icon).unwrap().as_slice(), new.exists()), (&b"new"[..], false));
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn what_no_program_holds_goes_at_once_and_only_the_rest_waits_for_a_restart() {
        use std::{os::windows::fs::OpenOptionsExt, process::Command};
        let root = std::env::temp_dir().join(format!("youmo-later-{}", std::process::id()));
        fs::create_dir_all(root.join("build")).unwrap();
        for name in ["a.exe", "b.dll", "c.exe"] {
            fs::write(root.join("build").join(name), b"x").unwrap();
        }
        let others = std::env::temp_dir().join(format!("youmo-later-others-{}", std::process::id()));
        fs::create_dir_all(&others).unwrap();
        fs::write(others.join("photo"), b"x").unwrap();
        let link = Command::new("cmd").args(["/c", "mklink", "/J"]).arg(root.join("link")).arg(&others).output();
        assert!(link.unwrap().status.success());
        let held = fs::OpenOptions::new().read(true).share_mode(1).open(root.join("build").join("b.dll")).unwrap();
        later(&root);
        let left: Vec<_> = fs::read_dir(root.join("build")).unwrap().flatten().map(|f| f.file_name()).collect();
        assert_eq!(left, ["b.dll"]);
        assert!(!root.join("link").exists() && others.join("photo").exists());
        drop(held);
        later(&root);
        assert!(!root.exists());
        fs::remove_dir_all(&others).unwrap();
    }

    #[test]
    fn the_builds_before_go_and_a_later_one_and_what_is_no_build_stay() {
        let root = std::env::temp_dir().join(format!("youmo-sweep-{}", std::process::id()));
        // a later installer's last, which an earlier one's sweep must not take
        let [first, stays, kept, last] = [1, 2, 3, 4].map(|n| format!("0.8.0-test.{n}-01dc0a1b2c3d4e5{n}"));
        for folder in [&first, &stays, "photos", &kept, LOGS, &last] {
            fs::create_dir_all(root.join(folder)).unwrap();
            fs::write(root.join(folder).join("f"), b"x").unwrap();
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(!sweep(&root, Some(&kept), std::slice::from_ref(&stays)));
        let mut left: Vec<_> = fs::read_dir(&root).unwrap().flatten().map(|f| f.file_name()).collect();
        left.sort();
        assert_eq!(left, [stays.as_str(), &kept, &last, LOGS, "photos"]);
        fs::remove_dir_all(&root).unwrap();
    }
}
