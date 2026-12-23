//! fcitx5's keys, which are X11's, as the engine has them on every computer.

use youmo_desk_ui::codes;
use youmo_wire::message::Key;

const SHIFT: i32 = 1;
const CTRL: i32 = 1 << 2;
const ALT: i32 = 1 << 3;
const SUPER: i32 = 1 << 6;
// fcitx5's other bit for it
const SUPER_TOO: i32 = 1 << 26;

// X11 counts the kernel's codes from 8
const FIRST: u32 = 8;

/// `states`: with Caps Lock, Num Lock and the layout's own shifts, which `sym` tells of already and the engine would
/// take for a shortcut's.
pub fn read(sym: i32, states: i32, code: u32, up: bool, repeat: bool, time_ms: i64) -> Key {
    let mut held = states & (SHIFT | CTRL | ALT | SUPER);
    if states & SUPER_TOO != 0 {
        held |= SUPER;
    }
    let code = code.checked_sub(FIRST).and_then(|c| u16::try_from(c).ok());
    let vk = code.and_then(codes::linux).map_or(0, |(vk, _)| vk);
    Key { sym: plain(sym), states: held, up, repeat, time_ms, vk, ..Key::default() }
}

// the names X11 has twice, by what is held or by where the key is
fn plain(sym: i32) -> i32 {
    match sym {
        // Shift and Tab
        0xfe20 => 0xff09,
        // Alt with Shift held
        0xffe7 | 0xffe8 => sym + 2,
        // the keypad without Num Lock
        0xff95 => 0xff50,
        0xff96..=0xff99 => sym - 0xff96 + 0xff51,
        0xff9a => 0xff55,
        0xff9b => 0xff56,
        0xff9c => 0xff57,
        0xff9e => 0xff63,
        0xff9f => 0xffff,
        _ => sym,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(sym: i32, states: i32) -> (i32, i32) {
        let key = read(sym, states, 0, false, false, 0);
        (key.sym, key.states)
    }

    #[test]
    fn the_locks_and_the_layouts_own_shifts_are_not_held_keys() {
        let (caps, num, third) = (1 << 1, 1 << 4, 1 << 7);
        assert_eq!(of('a' as i32, num), ('a' as i32, 0));
        assert_eq!(of('A' as i32, caps | num | SHIFT), ('A' as i32, SHIFT));
        assert_eq!(of(0x20ac, third), (0x20ac, 0));
        assert_eq!(of('.' as i32, CTRL | ALT), ('.' as i32, CTRL | ALT));
        assert_eq!((of(' ' as i32, SUPER), of(' ' as i32, SUPER_TOO)), ((' ' as i32, SUPER), (' ' as i32, SUPER)));
    }

    #[test]
    fn a_key_has_one_name() {
        for (theirs, ours) in [
            (0xfe20, 0xff09),
            (0xffe7, 0xffe9),
            (0xffe8, 0xffea),
            (0xff95, 0xff50),
            (0xff96, 0xff51),
            (0xff97, 0xff52),
            (0xff98, 0xff53),
            (0xff99, 0xff54),
            (0xff9a, 0xff55),
            (0xff9b, 0xff56),
            (0xff9c, 0xff57),
            (0xff9f, 0xffff),
            (0xffb1, 0xffb1),
            (0xffe1, 0xffe1),
        ] {
            assert_eq!(of(theirs, 0).0, ours, "{theirs:#x}");
        }
    }

    #[test]
    fn the_key_is_told_by_its_place_whatever_the_layout_has_there() {
        let vk = |code| read('q' as i32, 0, code, false, false, 0).vk;
        // where a US keyboard has a, and a French one q
        assert_eq!(vk(38), 0x41);
        assert_eq!((vk(0), vk(7), vk(u32::MAX), vk(50)), (0, 0, 0, 0xa0));
    }
}
