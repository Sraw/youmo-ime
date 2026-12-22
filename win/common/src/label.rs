//! Mandatory labels on folders: programs of low integrity are kept from writing by Windows itself, from reading only by
//! a label that says so.

use crate::descriptor;
use std::fs;
use std::io::Result;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::fs::MetadataExt;
use std::path::Path;
use windows::Win32::Security::{LABEL_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, SetFileSecurityW};
use windows::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;
use windows::core::PCWSTR;

/// The settings' browser keeps its own there, and its processes are of low integrity.
pub const BROWSER: &str = "WebView2";

/// Nothing in `root`, the user's data folder, is read by a program of low integrity from now on, nor anything made there
/// later; but for [BROWSER]. What could not be labelled, or is a link, whose other end is left as it is, makes it fail
/// once all the rest is done.
pub fn shut(root: &Path) -> Result<()> {
    // made there, WebView2's folder included, it has this; the folder itself is passed through to the browser's
    let root_label = descriptor("S:(ML;OICIIO;NWNRNX;;;ME)")?;
    let (folder, file) = (descriptor("S:(ML;OICI;NWNRNX;;;ME)")?, descriptor("S:(ML;;NWNRNX;;;ME)")?);
    let mut done = put(root, root_label);
    for entry in fs::read_dir(root)?.flatten() {
        if !entry.file_name().eq_ignore_ascii_case(BROWSER) {
            done = done.and(each(&entry.path(), folder, file));
        }
    }
    done
}

/// The browser's folder is made, its processes free to read what is made in it.
pub fn browsers(folder: &Path) -> Result<()> {
    fs::create_dir_all(folder)?;
    put(folder, descriptor("S:(ML;OICI;NW;;;ME)")?)
}

/// `path` alone.
pub fn one(path: &Path) -> Result<()> {
    put(path, descriptor("S:(ML;;NWNRNX;;;ME)")?)
}

fn each(path: &Path, folder: PSECURITY_DESCRIPTOR, file: PSECURITY_DESCRIPTOR) -> Result<()> {
    let there = fs::symlink_metadata(path)?;
    if there.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0 {
        return Err(std::io::Error::other("a link in it leads to what is not labelled"));
    }
    if !there.is_dir() {
        return put(path, file);
    }
    let mut done = put(path, folder);
    for entry in fs::read_dir(path)?.flatten() {
        done = done.and(each(&entry.path(), folder, file));
    }
    done
}

fn put(path: &Path, label: PSECURITY_DESCRIPTOR) -> Result<()> {
    let path: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    // SAFETY: a NUL-terminated path and a descriptor kept for good.
    unsafe { SetFileSecurityW(PCWSTR(path.as_ptr()), LABEL_SECURITY_INFORMATION, label).ok()? };
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wide;
    use windows::Win32::Security::Authorization::{
        ConvertSecurityDescriptorToStringSecurityDescriptorW, SDDL_REVISION_1,
    };
    use windows::Win32::Security::GetFileSecurityW;
    use windows::core::PWSTR;

    fn label(path: &Path) -> String {
        let path = wide(path.to_str().unwrap());
        let mut buffer = [0_u64; 64];
        let there = PSECURITY_DESCRIPTOR(buffer.as_mut_ptr().cast());
        let (mut size, mut text) = (0, PWSTR::null());
        // SAFETY: room with its length in bytes; the text is leaked.
        unsafe {
            let what = LABEL_SECURITY_INFORMATION.0;
            GetFileSecurityW(PCWSTR(path.as_ptr()), what, Some(there), size_of_val(&buffer) as u32, &mut size)
                .ok()
                .unwrap();
            ConvertSecurityDescriptorToStringSecurityDescriptorW(
                there,
                SDDL_REVISION_1,
                LABEL_SECURITY_INFORMATION,
                &mut text,
                None,
            )
            .unwrap();
            text.to_string().unwrap()
        }
    }

    #[test]
    fn what_is_there_and_what_comes_is_shut_but_the_browsers_and_what_links_lead_to() {
        let dir = std::env::temp_dir().join(format!("youmo-label-{}", std::process::id()));
        let (root, other) = (dir.join("Youmo"), dir.join("other"));
        for d in [&root.join("engine/learn"), &root.join(BROWSER), &other] {
            fs::create_dir_all(d).unwrap();
        }
        for f in
            [root.join("engine/learn/a"), root.join("settings.json"), root.join(BROWSER).join("b"), other.join("c")]
        {
            fs::write(f, "x").unwrap();
        }
        let made = std::process::Command::new("cmd")
            .args(["/c", "mklink", "/j"])
            .args([root.join("themes"), other.clone()])
            .output()
            .unwrap();
        assert!(made.status.success());
        assert!(shut(&root).is_err(), "a link is told of");
        fs::write(root.join("later"), "x").unwrap();
        fs::create_dir(root.join("made")).unwrap();
        fs::write(root.join("made/d"), "x").unwrap();
        for shut in ["engine", "engine/learn", "engine/learn/a", "settings.json", "later", "made", "made/d"] {
            let label = label(&root.join(shut));
            assert!(label.contains("NR") && label.contains("ME"), "{shut}: {label}");
        }
        assert!(!label(&root.join(BROWSER)).contains("NR") && !label(&other).contains("NR"));
        assert!(!label(&other.join("c")).contains("NR"));
        browsers(&root.join("new")).unwrap();
        fs::write(root.join("new/e"), "x").unwrap();
        assert!(!label(&root.join("new/e")).contains("NR"), "{}", label(&root.join("new/e")));
        fs::remove_dir(root.join("themes")).unwrap();
        fs::remove_dir_all(dir).unwrap();
    }
}
