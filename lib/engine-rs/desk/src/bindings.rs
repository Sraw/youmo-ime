//! A computer's shortcuts of its own, matched by the key pressed (Windows' virtual-key code), not by what the layout
//! types on it: `/` is another key on a German or French keyboard. Each is the user's to set in 快捷键; what is set is
//! the setting [DESK_SHORTCUTS], `id=Ctrl+Shift+222;…`, kept and backed up as any other.

use youmo_host::chttrans;
use youmo_host::key::{Key as HostKey, KeyStates, KeySyms};
use youmo_host::{punctuation, unicode_input};
use youmo_wire::message::Key;

pub const DESK_SHORTCUTS: &str = "desk_shortcuts";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Next,
    Quick,
    Wide,
    Forget,
    Marks,
    Chttrans,
    Unicode,
    UnicodeName,
    AddWord,
}

/// The modifiers held ([KeyStates]' Ctrl, Shift and Alt) and the key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Combo {
    pub held: i32,
    pub vk: u16,
}

const HELD: i32 = KeyStates::CTRL | KeyStates::SHIFT | KeyStates::ALT;
const CS: i32 = KeyStates::CTRL | KeyStates::SHIFT;

const fn combo(held: i32, vk: u16) -> Combo {
    Combo { held, vk }
}

/// Every act, its name in the setting, its default. Ctrl+Shift+/ comments a block out in most code editors and
/// Ctrl+Shift+; is Excel's time and VS Code's breadcrumbs: next and quick are on ' and \ instead.
pub const ALL: [(Act, &str, Combo); 9] = [
    (Act::Next, "next", combo(CS, 0xde)),
    (Act::Quick, "quick", combo(CS, 0xdc)),
    (Act::Wide, "wide", combo(KeyStates::SHIFT, 0x20)),
    (Act::Forget, "forget", combo(KeyStates::SHIFT, 0x2e)),
    (Act::Marks, "marks", combo(KeyStates::CTRL, 0xbe)),
    (Act::Chttrans, "chttrans", combo(CS, 0x46)),
    (Act::Unicode, "unicode", combo(CS, 0x55)),
    (Act::UnicodeName, "unicode_name", combo(HELD, 0x55)),
    (Act::AddWord, "add_word", combo(HELD, 0x41)),
];

/// The acts the host matches by character, and the key it knows each by.
fn host_key(act: Act) -> Option<HostKey> {
    match act {
        Act::Marks => Some(punctuation::HOTKEY),
        Act::Chttrans => Some(chttrans::HOTKEY),
        Act::Unicode => Some(unicode_input::DIRECT_KEY),
        Act::UnicodeName => Some(unicode_input::SEARCH_KEY),
        _ => None,
    }
}

/// Each act's key, in [ALL]'s order; None: the user took it off.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bindings(Vec<Option<Combo>>);

impl Default for Bindings {
    fn default() -> Bindings {
        Bindings(ALL.iter().map(|a| Some(a.2)).collect())
    }
}

/// What a key comes to with the user's shortcuts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Through {
    /// As it is.
    Itself,
    /// The program's: the host would take it for an act the user set on another key.
    Program,
    /// Told as the key the host knows the act by.
    As(Key),
}

impl Bindings {
    /// What can be read, and what could not, said.
    pub fn read(text: &str) -> (Bindings, Vec<String>) {
        let (mut out, mut wrong) = (Bindings::default(), Vec::new());
        for part in text.split(';').map(str::trim).filter(|p| !p.is_empty()) {
            let (name, value) = part.split_once('=').unwrap_or((part, "?"));
            let at = ALL.iter().position(|a| a.1 == name.trim());
            match (at, parse(value.trim())) {
                (Some(at), Some(combo)) => out.0[at] = combo,
                _ => wrong.push(format!("{DESK_SHORTCUTS}: {part}")),
            }
        }
        (out, wrong)
    }

    pub fn of(&self, act: Act) -> Option<Combo> {
        ALL.iter().position(|a| a.0 == act).and_then(|at| self.0[at])
    }

    /// The keys set that are pressed with Alt, each once, in order: some programs give those to a text service only where
    /// it asked for them ahead.
    pub fn with_alt(&self) -> Vec<Combo> {
        let mut out: Vec<Combo> = self.0.iter().flatten().filter(|c| c.held & KeyStates::ALT != 0).copied().collect();
        out.sort_by_key(|c| (c.vk, c.held));
        out.dedup();
        out
    }

    /// The act the key is set for; the first where two are set on one key.
    pub fn act(&self, key: &Key) -> Option<Act> {
        let pressed = pressed(key)?;
        ALL.iter().zip(&self.0).find(|(_, set)| **set == Some(pressed)).map(|(a, _)| a.0)
    }

    /// Whether the key is one of the acts' at all, held or let go: its id, for its release to go with its press.
    pub fn holds(&self, key: &Key) -> Option<i32> {
        let vk = vk(key)?;
        self.0.iter().flatten().any(|c| c.vk == vk).then_some(i32::from(vk))
    }

    /// The key set for an act of the host's is told as the key the host knows the act by, whether the user moved it
    /// or not: the host matches by character, which is another on a French keyboard. A key the host would take by its
    /// character for one of its acts, though no act is set on it, is the program's; but for the key set with a Shift,
    /// which the host does not count on a printable key, as on Android.
    pub fn through(&self, key: &Key) -> Through {
        if let Some(act) = self.act(key) {
            return match host_key(act) {
                Some(host) => Through::As(Key { sym: host.sym, states: host.states, ..*key }),
                None => Through::Itself,
            };
        }
        let (seen, pressed) = (HostKey::new(key.sym, key.states).normalize(), pressed(key));
        let shifted = |set: Combo| pressed == Some(combo(set.held | KeyStates::SHIFT, set.vk));
        let taken = ALL.iter().any(|a| host_key(a.0) == Some(seen) && !self.of(a.0).is_some_and(shifted));
        if taken { Through::Program } else { Through::Itself }
    }
}

fn pressed(key: &Key) -> Option<Combo> {
    let windows = KeyStates::SUPER | KeyStates::SUPER2 | KeyStates::META;
    let alt_gr = if key.alt_gr { KeyStates::CTRL | KeyStates::ALT } else { 0 };
    (key.states & windows == 0).then_some(combo(key.states & HELD | alt_gr, vk(key)?))
}

// a text service of the version before tells no key: the US layout's for what it typed
fn vk(key: &Key) -> Option<u16> {
    if key.vk != 0 {
        return Some(key.vk);
    }
    // by the keysym, not its character: the keypad's . is no Ctrl+.
    let vk = match key.sym {
        _ if key.sym == KeySyms::DELETE => 0x2e,
        c @ 0x30..=0x39 | c @ 0x41..=0x5a => c as u16,
        c @ 0x61..=0x7a => c as u16 - 0x20,
        0x20 => 0x20,
        0x3b | 0x3a => 0xba,
        0x3d | 0x2b => 0xbb,
        0x2c | 0x3c => 0xbc,
        0x2d | 0x5f => 0xbd,
        0x2e | 0x3e => 0xbe,
        0x2f | 0x3f => 0xbf,
        0x60 | 0x7e => 0xc0,
        0x5b | 0x7b => 0xdb,
        0x5c | 0x7c => 0xdc,
        0x5d | 0x7d => 0xdd,
        0x27 | 0x22 => 0xde,
        _ => return None,
    };
    Some(vk)
}

// `Ctrl+Shift+222`; empty: none
fn parse(text: &str) -> Option<Option<Combo>> {
    if text.is_empty() {
        return Some(None);
    }
    let mut parts: Vec<&str> = text.split('+').collect();
    let vk = parts.pop()?.parse::<u16>().ok().filter(|&v| v > 0 && v < 0xff)?;
    let mut held = 0;
    for part in parts {
        held |= match part {
            "Ctrl" => KeyStates::CTRL,
            "Shift" => KeyStates::SHIFT,
            "Alt" => KeyStates::ALT,
            _ => return None,
        };
    }
    Some(Some(combo(held, vk)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(sym: i32, states: i32, vk: u16) -> Key {
        Key { sym, states, vk, ..Key::default() }
    }

    #[test]
    fn the_keys_with_alt_are_those_set_now() {
        let (default, _) = Bindings::read("");
        assert_eq!(default.with_alt(), [combo(HELD, 0x41), combo(HELD, 0x55)]);
        let (set, wrong) = Bindings::read("add_word=;unicode_name=;next=Ctrl+Alt+78;quick=Ctrl+Alt+78");
        assert!(wrong.is_empty(), "{wrong:?}");
        assert_eq!(set.with_alt(), [combo(KeyStates::CTRL | KeyStates::ALT, 0x4e)]);
    }

    #[test]
    fn a_shortcut_is_its_key_on_any_layout() {
        let b = Bindings::default();
        // ' on a US keyboard, Ä on a German one: one key
        assert_eq!(b.act(&key('\'' as i32, CS, 0xde)), Some(Act::Next));
        assert_eq!(b.act(&key(0xc4, CS, 0xde)), Some(Act::Next));
        // / is Shift+7 on a German keyboard, and no shortcut of ours
        assert_eq!(b.act(&key('/' as i32, CS, 0x37)), None);
        assert_eq!(b.act(&key('/' as i32, CS, 0xbf)), None, "an editor's block comment");
        assert_eq!(b.act(&key(';' as i32, CS, 0xba)), None, "Excel's time");
        // the version before's text service tells no key
        assert_eq!(b.act(&key('\\' as i32, CS, 0)), Some(Act::Quick));
        assert_eq!(b.act(&key('\'' as i32, KeyStates::CTRL, 0xde)), None);
    }

    #[test]
    fn what_the_user_sets_is_read_and_what_is_not_said() {
        let (b, wrong) = Bindings::read("next=Ctrl+Alt+78; quick=; marks=Ctrl+Shift+190;wide=Win+32;nothing=Ctrl+65");
        assert_eq!(b.of(Act::Next), Some(combo(KeyStates::CTRL | KeyStates::ALT, 78)));
        assert_eq!(b.of(Act::Quick), None);
        assert_eq!(b.of(Act::Wide), Some(combo(KeyStates::SHIFT, 0x20)), "kept as it was");
        assert_eq!(wrong, ["desk_shortcuts: wide=Win+32", "desk_shortcuts: nothing=Ctrl+65"]);
        assert_eq!(Bindings::read(""), (Bindings::default(), Vec::new()));
    }

    #[test]
    fn the_hosts_acts_are_told_by_the_key_it_knows_them_by() {
        let (b, _) = Bindings::read("marks=Ctrl+Shift+190;chttrans=");
        let set = key('>' as i32, CS, 0xbe);
        assert_eq!(b.through(&set), Through::As(Key { sym: '.' as i32, states: KeyStates::CTRL, ..set }));
        // Ctrl+. is no longer the marks', nor is Ctrl+Shift+F traditional's
        assert_eq!(b.through(&key('.' as i32, KeyStates::CTRL, 0xbe)), Through::Program);
        assert_eq!(b.through(&key('F' as i32, CS, 0x46)), Through::Program);
        let unicode = key('U' as i32, CS, 0x55);
        assert_eq!(b.through(&unicode), Through::As(unicode));
        assert_eq!(b.through(&key('a' as i32, 0, 0x41)), Through::Itself);
    }

    #[test]
    fn a_key_the_host_let_go_is_the_act_the_user_set_on_it() {
        let (b, _) = Bindings::read("marks=;next=Ctrl+190;chttrans=Ctrl+Alt+70;quick=Ctrl+Shift+70");
        let dot = key('.' as i32, KeyStates::CTRL, 0xbe);
        assert_eq!((b.act(&dot), b.through(&dot)), (Some(Act::Next), Through::Itself));
        let f = key('F' as i32, CS, 0x46);
        assert_eq!((b.act(&f), b.through(&f)), (Some(Act::Quick), Through::Itself));
    }

    #[test]
    fn the_hosts_acts_are_their_keys_on_a_french_keyboard_too() {
        let b = Bindings::default();
        // AZERTY: the key of US . types ; and, with Shift, .
        let on_dot_key = key(';' as i32, KeyStates::CTRL, 0xbe);
        assert_eq!(b.through(&on_dot_key), Through::As(Key { sym: '.' as i32, ..on_dot_key }));
        assert_eq!(b.through(&key('.' as i32, KeyStates::CTRL, 0x34)), Through::Program, "a . not on the key set");
        let shifted = key('.' as i32, CS, 0xbe);
        assert_eq!(b.through(&shifted), Through::Itself, "the key set with a Shift, which the host does not count");
    }

    #[test]
    fn a_shortcut_set_with_alt_gr_is_pressed_with_it() {
        let (b, _) = Bindings::read("next=Ctrl+Alt+69");
        // German: AltGr+E types €, told without Ctrl and Alt
        let euro = Key { alt_gr: true, ..key(0x20ac, 0, 0x45) };
        assert_eq!(b.act(&euro), Some(Act::Next));
        assert_eq!(b.act(&Key { alt_gr: false, ..euro }), None);
        assert_eq!(b.act(&key('E' as i32, KeyStates::CTRL | KeyStates::ALT, 0x45)), Some(Act::Next), "left Ctrl+Alt");
    }
}
