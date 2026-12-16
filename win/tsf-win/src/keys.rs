//! Windows' virtual keys as fcitx's keysyms, on a US layout.

const SHIFT: i32 = 1;
const CTRL: i32 = 1 << 2;
const ALT: i32 = 1 << 3;
const SUPER: i32 = 1 << 6;

// X11's VoidSymbol: a key that types nothing but still comes between a Shift and its release
const OTHER: i32 = 0xff_ffff;
// a character with no key, sent by a program: the program's
const PACKET: u16 = 0xe7;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Held {
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
    pub windows: bool,
    pub caps_lock: bool,
}

/// The keysym and X11 states of `key`, `extended` as its message says, its own release where `up`. None: no key at all.
pub fn read(key: u16, extended: bool, up: bool, held: Held) -> Option<(i32, i32)> {
    let sym = sym(key, extended, held)?;
    // X11 tells the states before the key: its own is not among them going down, and is coming up
    let state = |on: bool, bit: i32, own: &[i32]| if if own.contains(&sym) { up } else { on } { bit } else { 0 };
    let states = state(held.shift, SHIFT, &[0xffe1, 0xffe2])
        | state(held.ctrl, CTRL, &[0xffe3, 0xffe4])
        | state(held.alt, ALT, &[0xffe9, 0xffea])
        | state(held.windows, SUPER, &[0xffeb, 0xffec]);
    Some((sym, states))
}

/// The character `sym` types by itself, the keypad's too, where nothing else is held but Shift.
pub fn types(sym: i32, states: i32) -> Option<char> {
    let sym = if matches!(sym, 0xffaa..=0xffb9 | 0xffbd) { sym - 0xff80 } else { sym };
    let c = u8::try_from(sym).ok().filter(|c| (b' '..=b'~').contains(c))?;
    (states & !SHIFT == 0).then_some(c.into())
}

/// Whether the key may do something to a program's text: not one that only goes with others, nor one of no name.
pub fn acts(sym: i32) -> bool {
    !matches!(sym, 0xffe1..=0xffee | OTHER)
}

fn sym(key: u16, extended: bool, held: Held) -> Option<i32> {
    let pair = |plain: u8, shifted: u8| i32::from(if held.shift { shifted } else { plain });
    Some(match key {
        0 | PACKET => return None,
        0x41..=0x5a => i32::from(key) + if held.shift == held.caps_lock { 0x20 } else { 0 },
        0x30..=0x39 => pair(key as u8, b")!@#$%^&*("[usize::from(key - 0x30)]),
        0x20 => b' '.into(),
        0xba => pair(b';', b':'),
        0xbb => pair(b'=', b'+'),
        0xbc => pair(b',', b'<'),
        0xbd => pair(b'-', b'_'),
        0xbe => pair(b'.', b'>'),
        0xbf => pair(b'/', b'?'),
        0xc0 => pair(b'`', b'~'),
        0xdb => pair(b'[', b'{'),
        0xdc => pair(b'\\', b'|'),
        0xdd => pair(b']', b'}'),
        0xde => pair(b'\'', b'"'),
        0x08 => 0xff08,
        0x09 => 0xff09,
        0x0d if extended => 0xff8d,
        0x0d => 0xff0d,
        0x1b => 0xff1b,
        0x21 => 0xff55,
        0x22 => 0xff56,
        0x23 => 0xff57,
        0x24 => 0xff50,
        0x25..=0x28 => 0xff51 + i32::from(key - 0x25),
        0x2d => 0xff63,
        0x2e => 0xffff,
        0x60..=0x69 => 0xffb0 + i32::from(key - 0x60),
        0x6a..=0x6f => 0xffaa + i32::from(key - 0x6a),
        0x70..=0x87 => 0xffbe + i32::from(key - 0x70),
        0x10 | 0xa0 => 0xffe1,
        0xa1 => 0xffe2,
        0x11 if extended => 0xffe4,
        0x11 | 0xa2 => 0xffe3,
        0xa3 => 0xffe4,
        0x12 if extended => 0xffea,
        0x12 | 0xa4 => 0xffe9,
        0xa5 => 0xffea,
        0x5b => 0xffeb,
        0x5c => 0xffec,
        0x14 => 0xffe5,
        _ => OTHER,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const NONE: Held = Held { shift: false, ctrl: false, alt: false, windows: false, caps_lock: false };

    fn sym_of(key: u16, held: Held) -> i32 {
        read(key, false, false, held).unwrap().0
    }

    #[test]
    fn letters_digits_and_marks_are_their_characters() {
        let shift = Held { shift: true, ..NONE };
        let caps = Held { caps_lock: true, ..NONE };
        let typed = |keys: &[u16], held| keys.iter().map(|k| sym_of(*k, held) as u8 as char).collect::<String>();
        let marks = [0x31, 0x30, 0xba, 0xbb, 0xbc, 0xbd, 0xbe, 0xbf, 0xc0, 0xdb, 0xdc, 0xdd, 0xde];
        assert_eq!(typed(&[0x4e, 0x49, 0x20], NONE), "ni ");
        assert_eq!(typed(&[0x4e, 0x49], shift), "NI");
        assert_eq!(typed(&[0x4e, 0x31], caps), "N1");
        assert_eq!(typed(&[0x4e], Held { shift: true, ..caps }), "n");
        assert_eq!(typed(&marks, NONE), "10;=,-./`[\\]'");
        assert_eq!(typed(&marks, shift), "!):+<_>?~{|}\"");
    }

    #[test]
    fn keys_with_no_character_are_x11s() {
        for (key, extended, sym) in [
            (0x08, false, 0xff08),
            (0x0d, false, 0xff0d),
            (0x0d, true, 0xff8d),
            (0x1b, false, 0xff1b),
            (0x21, true, 0xff55),
            (0x22, true, 0xff56),
            (0x25, true, 0xff51),
            (0x28, true, 0xff54),
            (0x60, false, 0xffb0),
            (0x69, false, 0xffb9),
            (0x70, false, 0xffbe),
            (0x2e, true, 0xffff),
        ] {
            assert_eq!(read(key, extended, false, NONE), Some((sym, 0)), "{key:#x}");
        }
        assert_eq!(read(0xe7, false, false, NONE), None);
        assert_eq!(read(0xad, false, false, NONE).unwrap().0, OTHER);
    }

    #[test]
    fn a_modifiers_own_state_is_off_going_down_and_on_coming_up() {
        let shift = Held { shift: true, ..NONE };
        assert_eq!(read(0x10, false, false, shift), Some((0xffe1, 0)));
        assert_eq!(read(0x10, false, true, NONE), Some((0xffe1, SHIFT)));
        assert_eq!(read(0x11, false, false, Held { ctrl: true, ..shift }), Some((0xffe3, SHIFT)));
        assert_eq!(read(0x43, false, false, Held { ctrl: true, ..NONE }), Some((b'c'.into(), CTRL)));
    }

    #[test]
    fn only_a_plain_key_types_its_character() {
        assert_eq!(types('a' as i32, 0), Some('a'));
        assert_eq!(types('A' as i32, SHIFT), Some('A'));
        assert_eq!(types('a' as i32, CTRL), None);
        assert_eq!(types(0xff08, 0), None);
        let keypad: String = (0x60..=0x6f).filter_map(|k| types(sym_of(k, NONE), 0)).collect();
        assert_eq!(keypad, "0123456789*+,-./");
        assert!(acts('v' as i32) && acts(0xff08) && !acts(0xffe3) && !acts(sym_of(0xad, NONE)));
    }
}
