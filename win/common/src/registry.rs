//! Lines of the registry, in the 64-bit programs' view of it, the 32-bit ones' or this program's own.

use crate::wide;
use std::ffi::c_void;
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_NO_MORE_ITEMS, ERROR_SUCCESS};
use windows::Win32::System::Registry::{
    HKEY, KEY_ALL_ACCESS, KEY_READ, KEY_WOW64_32KEY, KEY_WOW64_64KEY, REG_DWORD, REG_OPTION_NON_VOLATILE,
    REG_SAM_FLAGS, REG_SZ, REG_VALUE_TYPE, RRF_RT_REG_DWORD, RRF_RT_REG_SZ, RegCloseKey, RegCreateKeyExW,
    RegDeleteTreeW, RegDeleteValueW, RegEnumKeyExW, RegEnumValueW, RegFlushKey, RegGetValueW, RegOpenKeyExW,
    RegSetValueExW,
};
use windows::core::{PCWSTR, PWSTR, Result};

/// Whose programs see it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    Own,
    Bits64,
    Bits32,
}

impl View {
    fn flags(self) -> REG_SAM_FLAGS {
        match self {
            View::Own => REG_SAM_FLAGS(0),
            View::Bits64 => KEY_WOW64_64KEY,
            View::Bits32 => KEY_WOW64_32KEY,
        }
    }
}

/// An open key, closed when dropped.
pub struct Key(HKEY);

impl Drop for Key {
    fn drop(&mut self) {
        // SAFETY: opened here, and closed once.
        let _ = unsafe { RegCloseKey(self.0) };
    }
}

impl Key {
    pub fn open(root: HKEY, path: &str, view: View) -> Result<Key> {
        Key::opened(root, path, KEY_READ | view.flags())
    }

    pub fn open_to_change(root: HKEY, path: &str, view: View) -> Result<Key> {
        Key::opened(root, path, KEY_ALL_ACCESS | view.flags())
    }

    fn opened(root: HKEY, path: &str, access: REG_SAM_FLAGS) -> Result<Key> {
        let (path, mut key) = (wide(path), HKEY::default());
        // SAFETY: a NUL-terminated path and an out parameter.
        unsafe { RegOpenKeyExW(root, PCWSTR(path.as_ptr()), None, access, &mut key).ok()? };
        Ok(Key(key))
    }

    pub fn create(root: HKEY, path: &str, view: View) -> Result<Key> {
        let (path, mut key) = (wide(path), HKEY::default());
        let access = KEY_ALL_ACCESS | view.flags();
        // SAFETY: as in `opened`.
        unsafe {
            let path = PCWSTR(path.as_ptr());
            RegCreateKeyExW(root, path, None, None, REG_OPTION_NON_VOLATILE, access, None, &mut key, None).ok()?;
        }
        Ok(Key(key))
    }

    pub fn handle(&self) -> HKEY {
        self.0
    }

    /// `name` empty: the key's own value.
    pub fn text(&self, name: &str) -> Option<String> {
        let mut buffer = [0_u16; 1024];
        let mut bytes = size_of_val(&buffer) as u32;
        let name = wide(name);
        // SAFETY: a NUL-terminated name; the buffer with its length in bytes.
        let read = unsafe {
            let into = Some(buffer.as_mut_ptr().cast::<c_void>());
            RegGetValueW(self.0, None, PCWSTR(name.as_ptr()), RRF_RT_REG_SZ, None, into, Some(&mut bytes))
        };
        let text = buffer.get(..bytes as usize / 2).filter(|_| read == ERROR_SUCCESS)?;
        Some(String::from_utf16_lossy(text).trim_end_matches('\0').to_owned())
    }

    pub fn number(&self, name: &str) -> Option<u32> {
        let (mut number, mut bytes) = (0_u32, size_of::<u32>() as u32);
        let name = wide(name);
        // SAFETY: room for the number asked for, its size with it.
        let read = unsafe {
            let into = Some((&raw mut number).cast());
            RegGetValueW(self.0, None, PCWSTR(name.as_ptr()), RRF_RT_REG_DWORD, None, into, Some(&mut bytes))
        };
        (read == ERROR_SUCCESS).then_some(number)
    }

    pub fn set_text(&self, name: &str, value: &str) -> Result<()> {
        let bytes: Vec<u8> = wide(value).iter().flat_map(|c| c.to_le_bytes()).collect();
        self.set(name, REG_SZ, &bytes)
    }

    pub fn set_number(&self, name: &str, value: u32) -> Result<()> {
        self.set(name, REG_DWORD, &value.to_le_bytes())
    }

    fn set(&self, name: &str, kind: REG_VALUE_TYPE, bytes: &[u8]) -> Result<()> {
        let name = wide(name);
        // SAFETY: a NUL-terminated name and bytes with their length.
        unsafe { RegSetValueExW(self.0, PCWSTR(name.as_ptr()), None, kind, Some(bytes)).ok() }
    }

    /// What was changed is on the disk, in the whole hive the key is of: else Windows writes it some time later.
    pub fn flush(&self) -> Result<()> {
        // SAFETY: an open key.
        unsafe { RegFlushKey(self.0).ok() }
    }

    /// The names of the keys in it.
    pub fn keys(&self) -> Vec<String> {
        // SAFETY: a buffer with its length in characters, which is what the name then has.
        self.names(|n, name, length| unsafe { RegEnumKeyExW(self.0, n, Some(name), length, None, None, None, None) })
    }

    /// The names of its values.
    pub fn values(&self) -> Vec<String> {
        // SAFETY: as above.
        self.names(|n, name, length| unsafe { RegEnumValueW(self.0, n, Some(name), length, None, None, None, None) })
    }

    fn names(&self, next: impl Fn(u32, PWSTR, *mut u32) -> windows::Win32::Foundation::WIN32_ERROR) -> Vec<String> {
        let mut out = Vec::new();
        for n in 0.. {
            let mut name = [0_u16; 512];
            let mut length = name.len() as u32;
            match next(n, PWSTR(name.as_mut_ptr()), &mut length) {
                ERROR_SUCCESS => out.push(String::from_utf16_lossy(&name[..length as usize])),
                ERROR_NO_MORE_ITEMS => break,
                // too long for one of ours
                _ if n < 10_000 => {}
                _ => break,
            }
        }
        out
    }

    /// With all in it; what is not there is gone already.
    pub fn delete(&self, path: &str) -> Result<()> {
        let path = wide(path);
        // SAFETY: a NUL-terminated path.
        match unsafe { RegDeleteTreeW(self.0, PCWSTR(path.as_ptr())) } {
            ERROR_FILE_NOT_FOUND => Ok(()),
            deleted => deleted.ok(),
        }
    }

    pub fn delete_value(&self, name: &str) -> Result<()> {
        let name = wide(name);
        // SAFETY: a NUL-terminated name.
        match unsafe { RegDeleteValueW(self.0, PCWSTR(name.as_ptr())) } {
            ERROR_FILE_NOT_FOUND => Ok(()),
            deleted => deleted.ok(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::Registry::HKEY_CURRENT_USER;

    #[test]
    fn what_is_written_is_read_listed_and_deleted() {
        let name = format!("Youmo-registry-test-{}", std::process::id());
        let key = Key::create(HKEY_CURRENT_USER, &format!(r"Software\{name}"), View::Own).unwrap();
        key.set_text("", "幽默").unwrap();
        key.set_text("文字", "二").unwrap();
        key.set_number("number", 7).unwrap();
        Key::create(key.handle(), r"a\b", View::Own).unwrap();
        assert_eq!((key.text("").as_deref(), key.text("文字").as_deref()), (Some("幽默"), Some("二")));
        assert_eq!((key.number("number"), key.number("文字"), key.text("none")), (Some(7), None, None));
        assert_eq!(key.keys(), ["a"]);
        key.flush().unwrap();
        assert_eq!(key.values().len(), 3);
        key.delete_value("number").unwrap();
        key.delete_value("number").unwrap();
        assert_eq!(key.number("number"), None);
        let software = Key::open_to_change(HKEY_CURRENT_USER, "Software", View::Own).unwrap();
        software.delete(&name).unwrap();
        software.delete(&name).unwrap();
        assert!(Key::open(HKEY_CURRENT_USER, &format!(r"Software\{name}"), View::Own).is_err());
    }
}
