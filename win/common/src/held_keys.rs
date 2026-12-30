//! The shortcuts pressed with Alt, beside the engine's place in the registry ([crate::place]): Windows 11's Notepad and
//! the browsers give a text service such a key only where it asked TSF for it ahead, before any key is told of.

use crate::place::Door;
use crate::wide;
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_SET_VALUE, REG_SZ, RRF_RT_REG_SZ, RegCloseKey, RegGetValueW, RegOpenKeyExW,
    RegSetValueExW,
};
use windows::Win32::UI::TextServices::{TF_MOD_CONTROL, TF_MOD_LALT, TF_MOD_SHIFT};
use windows::core::{PCWSTR, Result, w};

const VALUE: PCWSTR = w!("Keys");

/// The modifiers held (`TF_MOD_…`) and the virtual key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HeldKey {
    pub held: u32,
    pub vk: u16,
}

impl HeldKey {
    /// With the left Alt, as the right one types characters on many layouts.
    pub fn new(ctrl: bool, shift: bool, vk: u16) -> HeldKey {
        let ctrl = if ctrl { TF_MOD_CONTROL } else { 0 };
        let shift = if shift { TF_MOD_SHIFT } else { 0 };
        HeldKey { held: TF_MOD_LALT | ctrl | shift, vk }
    }
}

/// For every program of the user's, a sandboxed one's too. The engine's place is written before.
pub fn write(keys: &[HeldKey]) -> Result<()> {
    let all: Vec<String> = keys.iter().map(|k| format!("{}+{}", k.held, k.vk)).collect();
    let bytes: Vec<u8> = wide(&all.join(" ")).iter().flat_map(|c| c.to_le_bytes()).collect();
    let mut key = HKEY::default();
    // SAFETY: NUL-terminated names, an out parameter, and the key closed once used.
    unsafe {
        RegOpenKeyExW(HKEY_CURRENT_USER, Door::Typing.key(), None, KEY_SET_VALUE, &mut key).ok()?;
        let written = RegSetValueExW(key, VALUE, None, REG_SZ, Some(&bytes)).ok();
        let _ = RegCloseKey(key);
        written
    }
}

/// As last written; None: no engine has said since the machine started.
pub fn read() -> Option<Vec<HeldKey>> {
    let mut buffer = [0_u16; 512];
    let mut bytes = size_of_val(&buffer) as u32;
    // SAFETY: the buffer with its length in bytes.
    let read = unsafe {
        let into = Some(buffer.as_mut_ptr().cast());
        RegGetValueW(HKEY_CURRENT_USER, Door::Typing.key(), VALUE, RRF_RT_REG_SZ, None, into, Some(&mut bytes))
    };
    let text = String::from_utf16_lossy(buffer.get(..bytes as usize / 2)?);
    (read == ERROR_SUCCESS).then(|| parse(text.trim_end_matches('\0')))
}

// only what a shortcut can be: a key kept from every program is one with Alt
fn parse(text: &str) -> Vec<HeldKey> {
    let one = |part: &str| {
        let (held, vk) = part.split_once('+')?;
        Some(HeldKey { held: held.parse().ok()?, vk: vk.parse().ok()? })
    };
    let known = TF_MOD_LALT | TF_MOD_CONTROL | TF_MOD_SHIFT;
    let shortcut = |k: &HeldKey| k.held & TF_MOD_LALT != 0 && k.held & !known == 0 && (1..0xff).contains(&k.vk);
    text.split(' ').filter_map(one).filter(shortcut).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_no_shortcut_with_alt_is_left_out() {
        let all = [HeldKey::new(true, true, 65), HeldKey::new(false, false, 88)];
        let good = all.map(|k| format!("{}+{}", k.held, k.vk)).join(" ");
        assert_eq!(parse(&format!("{good}  6+65 {}+65 64+0 64+255 64+x x", TF_MOD_LALT | 1)), all);
        assert!(parse("").is_empty());
    }

    #[test]
    fn the_keys_are_read_as_written() {
        let before = read();
        crate::place::Place::read(Door::Typing)
            .is_none()
            .then(|| crate::place::Place::new().unwrap().write(Door::Typing));
        for keys in [vec![HeldKey::new(true, true, 65), HeldKey::new(true, false, 78)], vec![]] {
            write(&keys).unwrap();
            assert_eq!(read(), Some(keys));
        }
        write(&before.unwrap_or_default()).unwrap();
    }
}
