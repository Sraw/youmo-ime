//! macOS's key events as fcitx's keysyms, with Windows' virtual keys beside them, by which the shortcuts are kept on
//! every computer.

use crate::border::caught;

const SHIFT: i32 = 1;
const LOCK: i32 = 1 << 1;
const CTRL: i32 = 1 << 2;
const ALT: i32 = 1 << 3;
const SUPER: i32 = 1 << 6;

// X11's VoidSymbol: a key that types nothing but still comes between a Shift and its release
pub(crate) const OTHER: i32 = 0xff_ffff;

// those that may be the voice key, the right Control and Option
const VOICE: [i32; 2] = [0xffe4, 0xffea];

/// An `NSEvent` of a key or a modifier.
#[derive(Clone, Debug, Default, PartialEq, Eq, uniffi::Record)]
pub struct Press {
    pub code: u16,
    /// `modifierFlags`, the device's bits with them.
    pub flags: u64,
    /// `flagsChanged`: whether the modifier went down is in `flags` alone.
    pub modifier: bool,
    pub up: bool,
    pub repeat: bool,
    /// What the layout types with the Shift, Caps Lock and Option held, whatever else is; empty for a dead key.
    pub typed: String,
    /// What it types with nothing held.
    pub plain: String,
    pub time_ms: i64,
}

/// The key as the engine takes it (`youmo-wire`'s `Key`).
#[derive(Clone, Debug, Default, PartialEq, Eq, uniffi::Record)]
pub struct MacKey {
    pub sym: i32,
    pub states: i32,
    pub up: bool,
    pub repeat: bool,
    pub time_ms: i64,
    pub vk: u16,
    /// Option typed a character of the layout's third level (å), as AltGr does on Windows: no Alt is told of.
    pub alt_gr: bool,
}

struct Modifier {
    code: u16,
    sym: i32,
    vk: u16,
    bit: i32,
    // NSEvent's flag for either side, this side's own of IOKit's, and both sides'
    flag: u64,
    own: u64,
    either: u64,
}

impl Modifier {
    // with both Shifts down the common flag stays on as one comes up; a key another program sends has that one alone
    fn down(&self, flags: u64) -> bool {
        if flags & self.either != 0 { flags & self.own != 0 } else { flags & self.flag != 0 }
    }
}

const fn modifier(code: u16, sym: i32, vk: u16, bit: i32, flag: u64, own: u64, either: u64) -> Modifier {
    Modifier { code, sym, vk, bit, flag, own, either }
}

const SHIFT_FLAG: u64 = 1 << 17;
const CTRL_FLAG: u64 = 1 << 18;
const OPTION_FLAG: u64 = 1 << 19;
const COMMAND_FLAG: u64 = 1 << 20;
const CAPS_FLAG: u64 = 1 << 16;

const MODIFIERS: [Modifier; 8] = [
    modifier(56, 0xffe1, 0x10, SHIFT, SHIFT_FLAG, 0x2, 0x6),
    modifier(60, 0xffe2, 0x10, SHIFT, SHIFT_FLAG, 0x4, 0x6),
    modifier(59, 0xffe3, 0x11, CTRL, CTRL_FLAG, 0x1, 0x2001),
    modifier(62, 0xffe4, 0x11, CTRL, CTRL_FLAG, 0x2000, 0x2001),
    modifier(58, 0xffe9, 0x12, ALT, OPTION_FLAG, 0x20, 0x60),
    modifier(61, 0xffea, 0x12, ALT, OPTION_FLAG, 0x40, 0x60),
    modifier(55, 0xffeb, 0x5b, SUPER, COMMAND_FLAG, 0x8, 0x18),
    modifier(54, 0xffec, 0x5c, SUPER, COMMAND_FLAG, 0x10, 0x18),
];

/// None: nothing the engine hears of (Caps Lock, 🌐, the keys of a Japanese keyboard that change its input source).
/// `held`: the modifiers down now by the system, looked at for a modifier alone.
#[uniffi::export]
pub fn mac_key(press: Press, held: u64) -> Option<MacKey> {
    caught(|| {
        let key = read(&press)?;
        // The program in front passes its keys on itself: one nobody pressed would open the microphone for it
        let made_up = VOICE.contains(&key.sym) && !key.up && self::held(key.sym, held) == Some(false);
        Some(if made_up { MacKey { sym: OTHER, vk: 0, ..key } } else { key })
    })
    .flatten()
}

fn read(press: &Press) -> Option<MacKey> {
    let held = |flag: u64, bit: i32| if press.flags & flag != 0 { bit } else { 0 };
    let states = held(SHIFT_FLAG, SHIFT)
        | held(CAPS_FLAG, LOCK)
        | held(CTRL_FLAG, CTRL)
        | held(OPTION_FLAG, ALT)
        | held(COMMAND_FLAG, SUPER);
    let key = MacKey { states, up: press.up, repeat: press.repeat, time_ms: press.time_ms, ..MacKey::default() };
    if press.modifier {
        let m = MODIFIERS.iter().find(|m| m.code == press.code)?;
        let down = m.down(press.flags);
        // as X11's: its own is off as it goes down, on as it comes up
        let states = if down { states & !m.bit } else { states | m.bit };
        return Some(MacKey { sym: m.sym, vk: m.vk, states, up: !down, ..key });
    }
    if let Some((sym, vk)) = fixed(press.code) {
        return Some(MacKey { sym, vk, ..key });
    }
    if matches!(press.code, 102 | 104) {
        return None;
    }
    let (typed, plain) = (one(&press.typed), one(&press.plain));
    let alt_gr = states & ALT != 0 && states & (CTRL | SUPER) == 0 && typed.is_some() && typed != plain;
    Some(MacKey {
        sym: typed.map_or(OTHER, sym),
        vk: vk(press.code, plain),
        states: if alt_gr { states & !ALT } else { states },
        alt_gr,
        ..key
    })
}

/// Whether the modifier `sym` is down by `flags`; None: it is no modifier.
pub(crate) fn held(sym: i32, flags: u64) -> Option<bool> {
    MODIFIERS.iter().find(|m| m.sym == sym).map(|m| m.down(flags))
}

// a key of several characters types them in the program: no letter of a code
fn one(text: &str) -> Option<char> {
    let mut all = text.chars();
    // AppKit's own for keys that type nothing
    all.next().filter(|c| all.next().is_none() && !matches!(*c as u32, 0..=0x1f | 0x7f | 0xf700..=0xf8ff))
}

fn sym(c: char) -> i32 {
    match u32::from(c) {
        c @ (0x20..=0x7e | 0xa0..=0xff) => c as i32,
        c => 0x100_0000 | c as i32,
    }
}

/// The digits by their place, as a French keyboard types them with Shift; a letter or mark by what is on it, else by its
/// place on a US one.
fn vk(code: u16, plain: Option<char>) -> u16 {
    let us = us(code);
    if (0x30..=0x39).contains(&us) {
        return us;
    }
    match plain {
        Some(c) if c.is_ascii_alphabetic() => c.to_ascii_uppercase() as u16,
        Some(c) => match c {
            ';' => 0xba,
            '=' => 0xbb,
            ',' => 0xbc,
            '-' => 0xbd,
            '.' => 0xbe,
            '/' => 0xbf,
            '`' => 0xc0,
            '[' => 0xdb,
            '\\' => 0xdc,
            ']' => 0xdd,
            '\'' => 0xde,
            _ => us,
        },
        None => us,
    }
}

fn us(code: u16) -> u16 {
    // in the order of Apple's codes, 0 to 50; 0: a key of `fixed`'s or none
    const KEYS: [u16; 51] = [
        0x41, 0x53, 0x44, 0x46, 0x48, 0x47, 0x5a, 0x58, 0x43, 0x56, 0xe2, 0x42, 0x51, 0x57, 0x45, 0x52, 0x59, 0x54,
        0x31, 0x32, 0x33, 0x34, 0x36, 0x35, 0xbb, 0x39, 0x37, 0xbd, 0x38, 0x30, 0xdd, 0x4f, 0x55, 0xdb, 0x49, 0x50, 0,
        0x4c, 0x4a, 0xde, 0x4b, 0xba, 0xdc, 0xbc, 0xbf, 0x4e, 0x4d, 0xbe, 0, 0, 0xc0,
    ];
    KEYS.get(usize::from(code)).copied().unwrap_or(0)
}

/// The keys that are the same on every layout: keysym and virtual key.
fn fixed(code: u16) -> Option<(i32, u16)> {
    let pad = |digit: u16| (0xffb0 + i32::from(digit), 0x60 + digit);
    let f = |n: u16| (0xffbd + i32::from(n), 0x6f + n);
    Some(match code {
        36 => (0xff0d, 0x0d),
        48 => (0xff09, 0x09),
        49 => (0x20, 0x20),
        51 => (0xff08, 0x08),
        53 => (0xff1b, 0x1b),
        65 => (0xffae, 0x6e),
        67 => (0xffaa, 0x6a),
        69 => (0xffab, 0x6b),
        71 => (0xff0b, 0x0c),
        75 => (0xffaf, 0x6f),
        76 => (0xff8d, 0x0d),
        78 => (0xffad, 0x6d),
        81 => (0xffbd, 0xbb),
        82..=89 => pad(code - 82),
        91 | 92 => pad(code - 83),
        122 => f(1),
        120 => f(2),
        99 => f(3),
        118 => f(4),
        96 => f(5),
        97 => f(6),
        98 => f(7),
        100 => f(8),
        101 => f(9),
        109 => f(10),
        103 => f(11),
        111 => f(12),
        105 => f(13),
        107 => f(14),
        113 => f(15),
        106 => f(16),
        64 => f(17),
        79 => f(18),
        80 => f(19),
        90 => f(20),
        114 => (0xff63, 0x2d),
        115 => (0xff50, 0x24),
        116 => (0xff55, 0x21),
        117 => (0xffff, 0x2e),
        119 => (0xff57, 0x23),
        121 => (0xff56, 0x22),
        123 => (0xff51, 0x25),
        124 => (0xff53, 0x27),
        125 => (0xff54, 0x28),
        126 => (0xff52, 0x26),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(code: u16, flags: u64, typed: &str, plain: &str) -> Press {
        Press { code, flags, typed: typed.into(), plain: plain.into(), ..Press::default() }
    }

    fn key(code: u16, flags: u64, typed: &str, plain: &str) -> MacKey {
        mac_key(press(code, flags, typed, plain), flags).unwrap()
    }

    // `typed` as macOS's own layouts answer UCKeyTranslate
    #[test]
    fn a_typing_key_is_what_its_layout_has_on_it_and_a_shortcut_goes_by_the_key() {
        for (layout, code, typed, sym, vk) in [
            ("US", 0, "a", 'a' as i32, 0x41),
            ("French", 0, "q", 'q' as i32, 0x51),
            ("French", 12, "a", 'a' as i32, 0x41),
            ("French", 18, "&", '&' as i32, 0x31),
            ("French", 41, "m", 'm' as i32, 0x4d),
            ("French", 39, "ù", 0xf9, 0xde),
            ("German", 6, "y", 'y' as i32, 0x59),
            ("German", 16, "z", 'z' as i32, 0x5a),
            ("German", 27, "ß", 0xdf, 0xbd),
            ("Dvorak", 12, "'", '\'' as i32, 0xde),
            ("Dvorak", 47, "v", 'v' as i32, 0x56),
            ("Russian", 0, "ф", 0x100_0444, 0x41),
            ("Russian", 43, "б", 0x100_0431, 0xbc),
        ] {
            let k = key(code, 0, typed, typed);
            assert_eq!((k.sym, k.vk, k.states), (sym, vk, 0), "{layout} {code}");
        }
        let dead = key(33, 0, "", "");
        assert_eq!((dead.sym, dead.vk), (OTHER, 0xdb));
        assert_eq!(
            key(18, SHIFT_FLAG, "1", "&"),
            MacKey { sym: '1' as i32, vk: 0x31, states: SHIFT, ..MacKey::default() }
        );
    }

    #[test]
    fn a_shift_is_down_or_up_by_its_own_bit() {
        let shift = |code, flags| mac_key(Press { modifier: true, ..press(code, flags, "", "") }, flags).unwrap();
        let all = |k: MacKey| (k.sym, k.up, k.states);
        assert_eq!(all(shift(56, SHIFT_FLAG | 0x2)), (0xffe1, false, 0));
        assert_eq!(all(shift(60, SHIFT_FLAG | 0x6)), (0xffe2, false, 0));
        // the left one up, the right one still down
        assert_eq!(all(shift(56, SHIFT_FLAG | 0x4)), (0xffe1, true, SHIFT));
        assert_eq!(all(shift(60, 0)), (0xffe2, true, SHIFT));
        // sent by a program, with no device's bits
        assert_eq!(all(shift(56, SHIFT_FLAG)), (0xffe1, false, 0));
        assert_eq!(all(shift(59, CTRL_FLAG | SHIFT_FLAG | 0x3)), (0xffe3, false, SHIFT));
        assert_eq!(mac_key(Press { modifier: true, ..press(57, CAPS_FLAG, "", "") }, 0), None);
        assert_eq!(mac_key(Press { modifier: true, ..press(63, 1 << 23, "", "") }, 0), None);
    }

    #[test]
    fn a_voice_key_nobody_holds_is_none() {
        let sym =
            |code, flags, held| mac_key(Press { modifier: true, ..press(code, flags, "", "") }, held).unwrap().sym;
        for (code, flags, key) in [(61, OPTION_FLAG | 0x40, 0xffea), (62, CTRL_FLAG | 0x2000, 0xffe4)] {
            assert_eq!(sym(code, flags, flags), key);
            assert_eq!(sym(code, flags, 0), OTHER);
            // the left one is down
            assert_eq!(sym(code, flags, OPTION_FLAG | CTRL_FLAG | 0x21), OTHER);
            assert_eq!(sym(code, 0, 0), key, "let go");
        }
        assert_eq!(sym(60, SHIFT_FLAG | 0x4, 0), 0xffe2, "a Shift let go before it is looked at is a tap still");
    }

    #[test]
    fn option_is_alt_only_where_it_types_nothing_of_its_own() {
        let a = key(0, OPTION_FLAG, "å", "a");
        assert_eq!((a.sym, a.states, a.alt_gr, a.vk), (0xe5, 0, true, 0x41));
        // a layout with nothing on that level
        let same = key(0, OPTION_FLAG, "a", "a");
        assert_eq!((same.states, same.alt_gr), (ALT, false));
        let shortcut = key(0, OPTION_FLAG | CTRL_FLAG, "å", "a");
        assert_eq!((shortcut.states, shortcut.alt_gr), (ALT | CTRL, false));
        let command = key(8, COMMAND_FLAG, "c", "c");
        assert_eq!((command.sym, command.states, command.vk), ('c' as i32, SUPER, 0x43));
    }

    #[test]
    fn keys_with_no_character_are_x11s() {
        for (code, sym, vk) in [
            (36, 0xff0d, 0x0d),
            (76, 0xff8d, 0x0d),
            (51, 0xff08, 0x08),
            (117, 0xffff, 0x2e),
            (49, 0x20, 0x20),
            (82, 0xffb0, 0x60),
            (89, 0xffb7, 0x67),
            (91, 0xffb8, 0x68),
            (92, 0xffb9, 0x69),
            (122, 0xffbe, 0x70),
            (111, 0xffc9, 0x7b),
            (90, 0xffd1, 0x83),
            (123, 0xff51, 0x25),
            (126, 0xff52, 0x26),
        ] {
            // AppKit gives an arrow as a character of its own
            let k = key(code, 0, "\u{f702}", "\u{f702}");
            assert_eq!((k.sym, k.vk), (sym, vk), "{code}");
        }
        assert_eq!(key(200, 0, "\u{f750}", "").sym, OTHER);
        assert_eq!(mac_key(press(104, 0, "", ""), 0), None);
    }

    #[test]
    fn caps_lock_and_a_held_key_are_told() {
        let k = mac_key(Press { repeat: true, time_ms: 7, ..press(0, CAPS_FLAG, "A", "a") }, 0).unwrap();
        assert_eq!((k.sym, k.states, k.repeat, k.time_ms), ('A' as i32, LOCK, true, 7));
    }
}
