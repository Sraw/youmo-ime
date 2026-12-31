//! Where a session's engine is: its pipes' names, made up anew each time, and its process, in the user's registry. There
//! a sandboxed program can read the typing pipe's and no process of low integrity can write either, so it tells every
//! program which pipe is the engine's and nobody can have the name first.

use crate::who::{self, Token};
use crate::{descriptor, wide};
use std::hash::{BuildHasher, RandomState};
use std::os::windows::io::OwnedHandle;
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::Security::DACL_SECURITY_INFORMATION;
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_ALL_ACCESS, REG_OPTION_NON_VOLATILE, REG_OPTION_VOLATILE, REG_SZ, RRF_RT_REG_SZ,
    RegCloseKey, RegCreateKeyExW, RegGetValueW, RegSetKeySecurity, RegSetValueExW,
};
use windows::core::{PCWSTR, Result, w};

const PARENT: PCWSTR = w!(r"Software\Youmo");

/// The engine's three pipes. Their keys are gone with the machine's next start, as its engine is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Door {
    /// Every program's, one's in an app container too, but for one of low integrity.
    Typing,
    /// For typing too, and closed to a program in a sandbox or of low integrity: who comes in by it is neither.
    Vouched,
    /// The settings program's alone.
    Managing,
}

impl Door {
    pub(crate) fn key(self) -> PCWSTR {
        match self {
            Door::Typing => w!(r"Software\Youmo\Engine"),
            Door::Vouched => w!(r"Software\Youmo\Vouched"),
            Door::Managing => w!(r"Software\Youmo\Manage"),
        }
    }

    fn readers(self) -> &'static str {
        match self {
            Door::Typing => "(A;;KR;;;AC)",
            Door::Vouched | Door::Managing => "",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    pub pipe: String,
    pub process: u32,
    created: u64,
}

impl Place {
    /// This process, with a name nobody can guess.
    pub fn new() -> Result<Place> {
        let random = || RandomState::new().hash_one(());
        let process = std::process::id();
        let created = who::created(&who::process(process)?)?;
        Ok(Place { pipe: format!(r"\\.\pipe\youmo-{:016x}{:016x}", random(), random()), process, created })
    }

    /// This session's.
    pub fn read(door: Door) -> Option<Place> {
        let name = wide(&who::session().ok()?.to_string());
        let mut buffer = [0_u16; 256];
        let mut bytes = size_of_val(&buffer) as u32;
        // SAFETY: a NUL-terminated name; the buffer with its length in bytes.
        let read = unsafe {
            let into = Some(buffer.as_mut_ptr().cast());
            RegGetValueW(
                HKEY_CURRENT_USER,
                door.key(),
                PCWSTR(name.as_ptr()),
                RRF_RT_REG_SZ,
                None,
                into,
                Some(&mut bytes),
            )
        };
        if read != ERROR_SUCCESS {
            return None;
        }
        Place::parse(String::from_utf16_lossy(buffer.get(..bytes as usize / 2)?).trim_end_matches('\0'))
    }

    fn parse(text: &str) -> Option<Place> {
        let mut parts = text.splitn(3, ' ');
        let (process, created) = (parts.next()?.parse().ok()?, parts.next()?.parse().ok()?);
        let pipe = parts.next().filter(|p| p.starts_with(r"\\.\pipe\youmo-"))?.to_owned();
        Some(Place { pipe, process, created })
    }

    pub fn write(&self, door: Door) -> Result<()> {
        let user = Token::own()?.user()?;
        let access = descriptor(&format!("D:P(A;;KA;;;{user})(A;;KA;;;SY){}", door.readers()))?;
        let name = wide(&who::session()?.to_string());
        let text = wide(&format!("{} {} {}", self.process, self.created, self.pipe));
        let bytes: Vec<u8> = text.iter().flat_map(|c| c.to_le_bytes()).collect();
        let (mut parent, mut key) = (HKEY::default(), HKEY::default());
        // SAFETY: NUL-terminated names, out parameters, and keys closed once used.
        unsafe {
            let all = KEY_ALL_ACCESS;
            RegCreateKeyExW(
                HKEY_CURRENT_USER,
                PARENT,
                None,
                None,
                REG_OPTION_NON_VOLATILE,
                all,
                None,
                &mut parent,
                None,
            )
            .ok()?;
            let _ = RegCloseKey(parent);
            RegCreateKeyExW(HKEY_CURRENT_USER, door.key(), None, None, REG_OPTION_VOLATILE, all, None, &mut key, None)
                .ok()?;
            let written = RegSetKeySecurity(key, DACL_SECURITY_INFORMATION, access)
                .ok()
                .and_then(|()| RegSetValueExW(key, PCWSTR(name.as_ptr()), None, REG_SZ, Some(&bytes)).ok());
            let _ = RegCloseKey(key);
            written
        }
    }

    /// Whether the process is there still, and not another that got its number.
    pub fn lives(&self) -> bool {
        who::process(self.process).is_ok_and(|p| who::runs(&p) && self.is(&p))
    }

    pub fn is(&self, process: &OwnedHandle) -> bool {
        who::created(process) == Ok(self.created)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_is_read_as_written_and_is_this_process() {
        let place = Place::new().unwrap();
        assert!(place.lives());
        assert_ne!(place.pipe, Place::new().unwrap().pipe);
        for door in [Door::Typing, Door::Vouched, Door::Managing] {
            let before = Place::read(door);
            place.write(door).unwrap();
            assert_eq!(Place::read(door), Some(place.clone()));
            if let Some(b) = before {
                b.write(door).unwrap();
            }
        }
        assert!(!Place { created: place.created - 1, ..place }.lives(), "another process of that number");
    }

    #[test]
    fn what_is_no_place_is_none() {
        for text in ["", "1", "1 2", "x 2 \\\\.\\pipe\\youmo-1", "1 2 \\\\.\\pipe\\other", "1 2 C:\\a file"] {
            assert_eq!(Place::parse(text), None, "{text}");
        }
    }
}
