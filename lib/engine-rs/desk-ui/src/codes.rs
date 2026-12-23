//! Where a key is on the keyboard, by the numbers macOS and Linux have for it, as Windows' virtual keys: the shortcuts
//! are kept by those (`Key::vk`), and a backup carries them between the three.

/// The virtual key and whether Windows calls it extended ([crate::keys::read]) of a `CGKeyCode`. None: a key Windows
/// has no name for, or one of a Japanese keyboard's.
pub fn mac(code: u16) -> Option<(u16, bool)> {
    let near = |vk| Some((vk, false));
    let far = |vk| Some((vk, true));
    match code {
        0x00..=0x2f | 0x32 if MAC_TYPING[usize::from(code)] != 0 => near(MAC_TYPING[usize::from(code)]),
        0x24 => near(0x0d),
        0x30 => near(0x09),
        0x31 => near(0x20),
        0x33 => near(0x08),
        0x35 => near(0x1b),
        0x36 => far(0x5c),
        0x37 => far(0x5b),
        0x38 => near(0xa0),
        0x39 => near(0x14),
        0x3a => near(0xa4),
        0x3b => near(0xa2),
        0x3c => near(0xa1),
        0x3d => far(0xa5),
        0x3e => far(0xa3),
        0x41 => near(0x6e),
        0x43 => near(0x6a),
        0x45 => near(0x6b),
        0x47 => near(0x0c),
        0x4b => far(0x6f),
        0x4c => far(0x0d),
        0x4e => near(0x6d),
        0x52..=0x59 => near(code - 0x52 + 0x60),
        0x5b | 0x5c => near(code - 0x5b + 0x68),
        0x60 => near(0x74),
        0x61 => near(0x75),
        0x62 => near(0x76),
        0x63 => near(0x72),
        0x64 => near(0x77),
        0x65 => near(0x78),
        0x67 => near(0x7a),
        0x69 => near(0x7c),
        0x6a => near(0x7f),
        0x6b => near(0x7d),
        0x6d => near(0x79),
        0x6f => near(0x7b),
        0x71 => near(0x7e),
        0x73 => far(0x24),
        0x74 => far(0x21),
        0x75 => far(0x2e),
        0x76 => near(0x73),
        0x77 => far(0x23),
        0x78 => near(0x71),
        0x79 => far(0x22),
        0x7a => near(0x70),
        0x7b => far(0x25),
        0x7c => far(0x27),
        0x7d => far(0x28),
        0x7e => far(0x26),
        _ => None,
    }
}

// by `CGKeyCode`, 0 where the key types no character of its own
#[rustfmt::skip]
const MAC_TYPING: [u16; 0x33] = [
    0x41, 0x53, 0x44, 0x46, 0x48, 0x47, 0x5a, 0x58, 0x43, 0x56, // a s d f h g z x c v
    0xe2, 0x42, 0x51, 0x57, 0x45, 0x52, 0x59, 0x54, // the key by a European left Shift, b q w e r y t
    0x31, 0x32, 0x33, 0x34, 0x36, 0x35, 0xbb, 0x39, 0x37, 0xbd, 0x38, 0x30, // 1 2 3 4 6 5 = 9 7 - 8 0
    0xdd, 0x4f, 0x55, 0xdb, 0x49, 0x50, 0, 0x4c, 0x4a, 0xde, 0x4b, 0xba, // ] o u [ i p Return l j ' k ;
    0xdc, 0xbc, 0xbf, 0x4e, 0x4d, 0xbe, 0, 0, 0xc0, // \ , / n m . Tab Space `
];

/// As [mac], of a key's number in `linux/input-event-codes.h`. IBus tells it so; X11 and fcitx5 tell it with 8 added.
pub fn linux(code: u16) -> Option<(u16, bool)> {
    let near = |vk| Some((vk, false));
    let far = |vk| Some((vk, true));
    match code {
        1..=58 | 71..=83 => near(LINUX[usize::from(code)]).filter(|k| k.0 != 0),
        59..=68 => near(code - 59 + 0x70),
        69 => far(0x90),
        70 => near(0x91),
        86 => near(0xe2),
        87 | 88 => near(code - 87 + 0x7a),
        96 => far(0x0d),
        97 => far(0xa3),
        98 => far(0x6f),
        99 => far(0x2c),
        100 => far(0xa5),
        102 => far(0x24),
        103 => far(0x26),
        104 => far(0x21),
        105 => far(0x25),
        106 => far(0x27),
        107 => far(0x23),
        108 => far(0x28),
        109 => far(0x22),
        110 => far(0x2d),
        111 => far(0x2e),
        119 => near(0x13),
        125 => far(0x5b),
        126 => far(0x5c),
        127 => far(0x5d),
        183..=194 => near(code - 183 + 0x7c),
        _ => None,
    }
}

#[rustfmt::skip]
const LINUX: [u16; 84] = [
    0, 0x1b, 0x31, 0x32, 0x33, 0x34, 0x35, 0x36, 0x37, 0x38, 0x39, 0x30, 0xbd, 0xbb, 0x08, // Escape 1 .. 0 - = Backspace
    0x09, 0x51, 0x57, 0x45, 0x52, 0x54, 0x59, 0x55, 0x49, 0x4f, 0x50, 0xdb, 0xdd, 0x0d, // Tab q .. p [ ] Return
    0xa2, 0x41, 0x53, 0x44, 0x46, 0x47, 0x48, 0x4a, 0x4b, 0x4c, 0xba, 0xde, 0xc0, // Ctrl a .. l ; ' `
    0xa0, 0xdc, 0x5a, 0x58, 0x43, 0x56, 0x42, 0x4e, 0x4d, 0xbc, 0xbe, 0xbf, 0xa1, // Shift \ z .. m , . / Shift
    0x6a, 0xa4, 0x20, 0x14, // the keypad's *, Alt, Space, Caps Lock
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, // the function keys, Num Lock, Scroll Lock
    0x67, 0x68, 0x69, 0x6d, 0x64, 0x65, 0x66, 0x6b, 0x61, 0x62, 0x63, 0x60, 0x6e, // the keypad
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keys::{Held, is_typing, read};

    // the same keys by both systems' numbers, from HIToolbox's Events.h and linux/input-event-codes.h
    const SAME: [(u16, u16, u16); 22] = [
        (0x00, 30, 0x41),
        (0x0c, 16, 0x51),
        (0x06, 44, 0x5a),
        (0x2e, 50, 0x4d),
        (0x1d, 11, 0x30),
        (0x16, 7, 0x36),
        (0x17, 6, 0x35),
        (0x19, 10, 0x39),
        (0x27, 40, 0xde),
        (0x2a, 43, 0xdc),
        (0x29, 39, 0xba),
        (0x2f, 52, 0xbe),
        (0x2c, 53, 0xbf),
        (0x32, 41, 0xc0),
        (0x31, 57, 0x20),
        (0x33, 14, 0x08),
        (0x75, 111, 0x2e),
        (0x4c, 96, 0x0d),
        (0x7a, 59, 0x70),
        (0x5c, 73, 0x69),
        (0x38, 42, 0xa0),
        (0x7e, 103, 0x26),
    ];

    #[test]
    fn one_key_is_one_key_on_every_system() {
        for (m, l, vk) in SAME {
            assert_eq!((mac(m).map(|k| k.0), linux(l).map(|k| k.0)), (Some(vk), Some(vk)), "{m:#x} {l}");
            assert_eq!(mac(m), linux(l), "{m:#x} {l}");
        }
    }

    #[test]
    fn no_two_keys_are_one_and_each_types_or_has_a_name() {
        for table in [mac, linux] {
            let all: Vec<_> = (0..256).filter_map(table).collect();
            for (i, key) in all.iter().enumerate() {
                assert!(!all[..i].contains(key), "{key:x?}");
            }
            let typing = |vk: &u16| all.contains(&(*vk, false));
            assert!((0x30..=0x39).chain(0x41..=0x5a).chain(0xba..=0xc0).chain(0xdb..=0xde).all(|vk| typing(&vk)));
            for (vk, far) in all {
                let typed = is_typing(vk).then_some('a');
                assert!(read(vk, far, false, Held::default(), typed).is_some(), "{vk:#x}");
            }
        }
    }
}
