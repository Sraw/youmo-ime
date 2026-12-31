//! Windows' virtual keys as fcitx's keysyms.

use youmo_wire::message::Key;

const SHIFT: i32 = 1;
const CTRL: i32 = 1 << 2;
const ALT: i32 = 1 << 3;
const SUPER: i32 = 1 << 6;

// X11's VoidSymbol: a key that types nothing but still comes between a Shift and its release
const OTHER: i32 = 0xff_ffff;
/// What a shell tells of what comes between two words and is no key, as a click is.
pub const NAMELESS: Key =
    Key { sym: OTHER, states: 0, up: false, repeat: false, time_ms: 0, vk: 0, unseen: false, alt_gr: false };
// a character with no key, sent by a program: the program's
const PACKET: u16 = 0xe7;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Held {
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
    pub windows: bool,
}

/// The keysym and X11 states of `key`, `extended` as its message says, its own release where `up`; `typed` is the
/// character the keyboard's layout has on it ([is_typing]). None: no key at all.
pub fn read(key: u16, extended: bool, up: bool, held: Held, typed: Option<char>) -> Option<(i32, i32)> {
    let sym = sym(key, extended, typed)?;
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

pub fn is_letter(key: &Key) -> bool {
    types(key.sym, key.states).is_some_and(|c| c.is_ascii_alphabetic())
}

/// Whether the user may have set one of our shortcuts on it, by what is held with it: one that opens the settings needs
/// the program's leave first.
pub fn may_be_shortcut(key: &Key) -> bool {
    let function = matches!(key.sym, 0xffbe..=0xffd5);
    // Space and Delete are the two the settings take with a Shift alone
    let shifted = key.states & SHIFT != 0 && matches!(key.sym, 0x20 | 0xffff);
    let set = function || shifted || key.alt_gr || key.states & (CTRL | ALT) != 0;
    !key.up && !key.repeat && acts(key.sym) && set
}

/// Whether the engine may open the settings by the key: a shortcut's, or one that picks where anything is `offered`, as
/// quick input's ＋添加 is.
pub fn may_open(key: &Key, offered: bool) -> bool {
    let picks = || matches!(key.sym, 0xff0d | 0xff8d) || types(key.sym, key.states).is_some() && !is_letter(key);
    may_be_shortcut(key) || offered && !key.up && picks()
}

/// Whether the key may do something to a program's text: not one that only goes with others, nor one of no name.
pub fn acts(sym: i32) -> bool {
    !matches!(sym, 0xffe1..=0xffee | OTHER)
}

pub fn is_alt(sym: i32) -> bool {
    matches!(sym, 0xffe9 | 0xffea)
}

/// Whether the key is an Alt on its way to the program's menu, and not to a shortcut with Ctrl or Shift.
pub fn is_for_menu(key: &Key) -> bool {
    is_alt(key.sym) && key.states & (CTRL | SHIFT) == 0
}

/// Whether the Alt held is of a shortcut with Ctrl or Shift once `key` is pressed, `before` it was.
pub fn joins_alt(key: &Key, before: bool) -> bool {
    if is_alt(key.sym) {
        // it goes on repeating after the other is let go
        return key.states & (CTRL | SHIFT) != 0 || key.repeat && before;
    }
    let over = key.states & ALT != 0;
    over && (before || matches!(key.sym, 0xffe1..=0xffe4))
}

/// Whether the key types a character that its layout says.
pub fn is_typing(key: u16) -> bool {
    matches!(key, 0x30..=0x39 | 0x41..=0x5a | 0xba..=0xc2 | 0xdb..=0xdf | 0xe2)
}

fn sym(key: u16, extended: bool, typed: Option<char>) -> Option<i32> {
    Some(match key {
        0 | PACKET => return None,
        _ if is_typing(key) => match typed.map(u32::from) {
            Some(c @ (0x20..=0x7e | 0xa0..=0xff)) => c as i32,
            Some(c) => 0x100_0000 | c as i32,
            // an accent waiting for its letter
            None => OTHER,
        },
        0x20 => b' '.into(),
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

    const NONE: Held = Held { shift: false, ctrl: false, alt: false, windows: false };

    fn sym_of(key: u16, typed: Option<char>) -> i32 {
        read(key, false, false, NONE, typed).unwrap().0
    }

    #[test]
    fn a_typing_key_is_what_its_layout_has_on_it() {
        assert_eq!(sym_of(0x4e, Some('n')), 'n' as i32);
        assert_eq!(sym_of(0x31, Some('&')), '&' as i32);
        assert_eq!(sym_of(0xbf, Some('é')), 0xe9);
        assert_eq!(sym_of(0x41, Some('ф')), 0x100_0444);
        assert_eq!(sym_of(0xdd, None), OTHER);
        assert_eq!(sym_of(0x20, None), ' ' as i32);
    }

    #[test]
    fn an_alt_with_ctrl_or_shift_held_is_not_on_its_way_to_a_menu() {
        let for_menu = |key: u16, held: Held| {
            let (sym, states) = read(key, false, false, held, None).unwrap();
            is_for_menu(&Key { sym, states, ..Key::default() })
        };
        assert!(for_menu(0xa4, NONE));
        assert!(!for_menu(0xa4, Held { ctrl: true, ..NONE }) && !for_menu(0xa4, Held { shift: true, ..NONE }));
        assert!(!for_menu(0xa2, NONE));
    }

    #[test]
    fn a_ctrl_or_shift_joins_the_alt_held_until_it_is_let_go() {
        let joins = |sym: i32, states: i32, before: bool| joins_alt(&Key { sym, states, ..Key::default() }, before);
        assert!(joins(0xffe3, ALT, false) && joins(0xffe1, ALT, false));
        assert!(joins('a' as i32, ALT | CTRL, true) && !joins('f' as i32, ALT, false));
        assert!(!joins(0xffe9, 0, true) && !joins(0xffe3, 0, true));
        // the other way round: Ctrl or Shift is held as Alt goes down
        assert!(joins(0xffe9, CTRL, false) && joins(0xffea, SHIFT, false));
        let again = |before: bool| joins_alt(&Key { sym: 0xffe9, repeat: true, ..Key::default() }, before);
        assert!(again(true) && !again(false), "Alt held on once the other is let go");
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
            assert_eq!(read(key, extended, false, NONE, None), Some((sym, 0)), "{key:#x}");
        }
        assert_eq!(read(0xe7, false, false, NONE, None), None);
        assert_eq!(sym_of(0xad, None), OTHER);
    }

    #[test]
    fn a_modifiers_own_state_is_off_going_down_and_on_coming_up() {
        let shift = Held { shift: true, ..NONE };
        assert_eq!(read(0x10, false, false, shift, None), Some((0xffe1, 0)));
        assert_eq!(read(0x10, false, true, NONE, None), Some((0xffe1, SHIFT)));
        assert_eq!(read(0x11, false, false, Held { ctrl: true, ..shift }, None), Some((0xffe3, SHIFT)));
        assert_eq!(read(0x43, false, false, Held { ctrl: true, ..NONE }, Some('c')), Some((b'c'.into(), CTRL)));
    }

    #[test]
    fn a_key_that_may_be_a_shortcut_has_ctrl_or_alt_or_is_an_f_key() {
        let key = |sym: i32, states: i32| Key { sym, states, ..NAMELESS };
        let add = key('A' as i32, CTRL | ALT | SHIFT);
        for (key, may) in [
            (add, true),
            (Key { up: true, ..add }, false),
            (Key { repeat: true, ..add }, false),
            (Key { alt_gr: true, ..key('a' as i32, 0) }, true),
            (key(sym_of(0x70, None), 0), true),
            (key(' ' as i32, SHIFT), true),
            (key(0xffff, SHIFT), true),
            (key(' ' as i32, 0), false),
            (key(0xffff, 0), false),
            (key('A' as i32, SHIFT), false),
            (key(0xff08, 0), false),
            (key(0xffe3, ALT), false),
            (Key { states: CTRL, ..NAMELESS }, false),
        ] {
            assert_eq!(may_be_shortcut(&key), may, "{key:?}");
        }
    }

    #[test]
    fn a_key_that_picks_what_is_offered_may_open_the_settings_too() {
        let key = |sym: i32, states: i32| Key { sym, states, ..NAMELESS };
        for sym in [' ' as i32, '3' as i32, ';' as i32, '\'' as i32, 0xffb3, 0xff0d, 0xff8d] {
            assert!(may_open(&key(sym, 0), true), "{sym:x}");
            assert!(!may_open(&key(sym, 0), false), "{sym:x} with nothing offered");
            assert!(!may_open(&Key { up: true, ..key(sym, 0) }, true), "{sym:x} let go");
        }
        assert!(!may_open(&key('a' as i32, 0), true) && !may_open(&key(0xff08, 0), true));
        assert!(may_open(&key('A' as i32, CTRL | ALT | SHIFT), false));
    }

    #[test]
    fn only_a_plain_key_types_its_character() {
        assert_eq!(types('a' as i32, 0), Some('a'));
        assert_eq!(types('A' as i32, SHIFT), Some('A'));
        assert_eq!(types('a' as i32, CTRL), None);
        assert_eq!(types(0xff08, 0), None);
        let keypad: String = (0x60..=0x6f).filter_map(|k| types(sym_of(k, None), 0)).collect();
        assert_eq!(keypad, "0123456789*+,-./");
        assert!(acts('v' as i32) && acts(0xff08) && !acts(0xffe3) && !acts(sym_of(0xad, None)));
    }
}
