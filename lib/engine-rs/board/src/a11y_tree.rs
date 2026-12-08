// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! What a screen reader finds on a drawn keyboard or popup (ime-core's `SceneA11y`): a node a key, its box, its words, what it
//! does. With touch exploration on, the platform moves the focus to the node [at] the finger and asks for its click or long
//! click, the key's own; a popup's keys are picked as the finger lifts, so their nodes do nothing.

use youmo_scene::kt::{oget, round_int};
use youmo_scene::rules::key_names::{BOARD_RESOURCES, PANEL_LOCK, RESOURCES};
use youmo_scene::scene::{KeyNode, KeyState, Op, Scene};
use youmo_scene::shape::Rect;

/// Shift's, once or locked, and that of a key held to lock (`long-press="panel-lock"`) while locked.
pub const SHIFT_ONCE: &str = "a11y_state_shift_once";
pub const CAPS_LOCK: &str = "a11y_state_caps_lock";
pub const LOCKED: &str = "a11y_state_locked";

/// All from the scene's key; `resource_name` UAT's (None for a letter); `alt` the corner, not read out; `long_click` what
/// holding it does where that has words (the number pad's 返回 locks), else None.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeySpeech {
    pub text: String,
    pub description: String,
    pub resource_name: Option<&'static str>,
    pub state: Option<String>,
    pub alt: Option<String>,
    pub id: String,
    pub enabled: bool,
    pub long_click: Option<String>,
}

// an app string's name
fn is_resource(a11y: &str) -> bool {
    let name = a11y.strip_prefix("a11y_").unwrap_or("");
    !name.is_empty() && name.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

/// Where the layout names an app string (`a11y_key_shift`), that string, else the label; nothing at all, the label.
fn spoken(a11y: &str, label: Option<&str>, string: impl Fn(&str) -> Option<String>) -> String {
    match a11y {
        "" => label.unwrap_or_default().into(),
        a11y if is_resource(a11y) => string(a11y).unwrap_or_else(|| label.unwrap_or(a11y).into()),
        a11y => a11y.into(),
    }
}

/// The name of its state; None for none and for every other key (a press is no state to tell).
pub fn state(key: &KeyNode) -> Option<&'static str> {
    let locked = key.states.contains(&KeyState::Locked);
    match key.role.as_deref() {
        _ if locked && holds_to_lock(key) => Some(LOCKED),
        Some("shift") if locked => Some(CAPS_LOCK),
        Some("shift") if key.states.contains(&KeyState::Shifted) => Some(SHIFT_ONCE),
        _ => None,
    }
}

fn holds_to_lock(key: &KeyNode) -> bool {
    oget(&key.actions, "long-press").is_some_and(|a| a == PANEL_LOCK)
}

// what holding a lock key does (锁定 / 解锁), in its board's words; none, the plain long click
fn long_click(key: &KeyNode, string: impl Fn(&str) -> Option<String>) -> Option<String> {
    let on = key.states.contains(&KeyState::Locked);
    holds_to_lock(key).then(|| string(if on { "a11y_key_panel_lock_on" } else { "a11y_key_panel_lock_off" })).flatten()
}

// a toggle's (the symbol panel's lock) words with its state; a name that is no app string as is
fn on_or_off(key: &KeyNode) -> String {
    if key.role.as_deref() != Some("lock") || !is_resource(&key.a11y) {
        return key.a11y.clone();
    }
    let on = key.states.contains(&KeyState::On) || key.states.contains(&KeyState::Locked);
    format!("{}{}", key.a11y, if on { "_on" } else { "_off" })
}

/// The app string its description is, where it names one.
pub fn named(key: &KeyNode) -> Option<String> {
    Some(on_or_off(key)).filter(|a| is_resource(a))
}

/// `string`: the platform's, by the name of Android's; its resource name may be its `board`'s ([BOARD_RESOURCES]).
pub fn speech(key: &KeyNode, board: Option<&str>, string: impl Fn(&str) -> Option<String>) -> KeySpeech {
    let named = |all: &[(&str, &'static str)], name: &str| all.iter().find(|r| r.0 == name).map(|r| r.1);
    let of_board = board.and_then(|b| named(&BOARD_RESOURCES, &format!("{b}/{}", key.id)));
    KeySpeech {
        text: key.label.clone().unwrap_or_default(),
        description: spoken(&on_or_off(key), key.label.as_deref(), &string),
        resource_name: of_board.or_else(|| named(&RESOURCES, key.role.as_deref()?)),
        state: state(key).map(|s| string(s).unwrap_or_else(|| s.into())),
        alt: key.alt.clone().filter(|a| !a.is_empty()),
        id: key.id.clone(),
        enabled: !key.states.contains(&KeyState::Disabled),
        long_click: long_click(key, &string),
    }
}

/// What the keyboard has of a drawn key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyTaps {
    pub enabled: bool,
    pub long_clickable: bool,
}

/// `bounds`: left, top, right and bottom in the keyboard's pixels.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyA11y {
    pub said: KeySpeech,
    pub bounds: [i32; 4],
    pub enabled: bool,
    pub clickable: bool,
    pub long_clickable: bool,
}

impl KeyA11y {
    /// `taps` None: a key that does nothing.
    pub fn of(
        key: &KeyNode,
        board: Option<&str>,
        taps: Option<KeyTaps>,
        string: impl Fn(&str) -> Option<String>,
    ) -> Self {
        let said = speech(key, board, string);
        Self {
            bounds: rounded(&key.bounds),
            enabled: said.enabled && taps.is_none_or(|t| t.enabled),
            clickable: taps.is_some(),
            long_clickable: taps.is_some_and(|t| t.long_clickable),
            said,
        }
    }

    /// Whether the click offered is done; none on a disabled one.
    pub fn clicks(&self) -> bool {
        self.enabled && self.clickable
    }

    pub fn long_clicks(&self) -> bool {
        self.enabled && self.long_clickable
    }
}

fn rounded(b: &Rect) -> [i32; 4] {
    [b.left, b.top, b.right, b.bottom].map(round_int)
}

/// The key under the finger: its place among the scene's, its node's number.
pub fn at(scene: &Scene, x: f64, y: f64) -> Option<usize> {
    let key = scene.key_at(x, y)?;
    scene.keys.iter().position(|k| std::ptr::eq(k, key))
}

/// What was told of a key, to tell a change once its scene is made again.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Told {
    pub id: String,
    pub copy: i32,
    pub state: Option<&'static str>,
    pub description: String,
}

/// The nodes whose state changed, and those whose words did: read out on the key in focus. A key new to the keyboard is
/// neither.
pub fn changed(was: &[Told], now: &[Told]) -> (Vec<usize>, Vec<usize>) {
    let same = |a: &Told, b: &Told| a.id == b.id && a.copy == b.copy;
    let both = now.iter().enumerate().filter_map(|(i, n)| Some((i, was.iter().find(|w| same(w, n))?, n)));
    let both: Vec<_> = both.collect();
    let of = |differs: fn(&Told, &Told) -> bool| both.iter().filter(|(_, w, n)| differs(w, n)).map(|b| b.0).collect();
    (of(|w, n| w.state != n.state), of(|w, n| w.description != n.description))
}

/// A popup's key, its bounds in its view's pixels.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PopupA11y {
    /// Its place among the scene's keys.
    pub key: usize,
    pub words: String,
    pub text: String,
    pub bounds: [i32; 4],
    /// The one in focus.
    pub selected: bool,
    pub enabled: bool,
    /// An icon, not words.
    pub image: bool,
}

/// Every key that has words; `outset`: the room left and top of the scene ([crate::ink_extent::popup_outset]).
pub fn popup_nodes(scene: &Scene, outset: (i32, i32)) -> Vec<PopupA11y> {
    let node = |(key, k): (usize, &KeyNode)| {
        let [left, top, right, bottom] = rounded(&k.bounds);
        PopupA11y {
            key,
            words: k.a11y.clone(),
            text: k.label.clone().unwrap_or_default(),
            bounds: [left + outset.0, top + outset.1, right + outset.0, bottom + outset.1],
            selected: k.states.contains(&KeyState::Selected),
            enabled: !k.states.contains(&KeyState::Disabled),
            image: k.ops(false).iter().any(|op| matches!(op, Op::Icon { .. })),
        }
    };
    scene.keys.iter().enumerate().filter(|(_, k)| !k.a11y.is_empty()).map(node).collect()
}

/// The popup key with words under the finger.
pub fn popup_at(scene: &Scene, outset: (i32, i32), x: f64, y: f64) -> Option<usize> {
    let (x, y) = (x - f64::from(outset.0), y - f64::from(outset.1));
    scene.keys.iter().position(|k| !k.a11y.is_empty() && k.bounds.contains(x, y))
}
