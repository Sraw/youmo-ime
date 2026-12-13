// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Every key's two swipes as the user set them (ime-core's `SwipeSlot`), and 0.5's settings as these (`SwipeMigration`).

use std::collections::{HashMap, HashSet};

use youmo_engine::phrase::TextVariables;
use youmo_scene::keys::FUNCTION;
use youmo_scene::kt::{OBuild, OMap, is_whitespace, oget, oput};
use youmo_scene::rules::key_marks::{At, settled};
use youmo_scene::skin::text::lines;

use crate::shortcut::{
    DOWN, KeyCommand, KeyShortcut, KeyShortcuts, MAX_TEXT, NONE, TEXT, UP, before_dot, clip, escape, form_of, preset,
    text_of, unescape,
};

/// What one way of a key's swipe reaches: every key has an up and a down slot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SwipeSlot {
    /// 长按首选: the key's long-press first (its corner); nothing where that is off.
    First,
    /// Never empty. `label`: drawn on the key instead of the text, its variables filled in as the text's are.
    Text { text: String, variables: bool, label: Option<String> },
    /// `as_text`: drawn as text, the user's `label` if any, else the command's short name, not its icon.
    Command { command: KeyCommand, as_text: bool, label: Option<String> },
    /// A character key's swipe this way is its tap; a function key's does nothing.
    Empty,
}

impl SwipeSlot {
    /// 使用变量 `ticked`: of variables only where they type the text or draw the label differently.
    pub fn text(text: String, ticked: bool, label: Option<String>) -> Self {
        let variables =
            ticked && (TextVariables::fills_in(&text) || label.as_deref().is_some_and(TextVariables::fills_in));
        Self::Text { text, variables, label }
    }

    /// 显示为: the key's face alone; what the swipe does, its bubble and what is said are `shortcut`'s.
    pub fn label(&self) -> Option<&str> {
        match self {
            Self::Text { label, .. } | Self::Command { label, .. } => label.as_deref(),
            Self::First | Self::Empty => None,
        }
    }

    pub fn shortcut(&self) -> KeyShortcut {
        match self {
            Self::Text { text, variables, .. } => KeyShortcut::Text { text: text.clone(), variables: *variables },
            Self::Command { command, .. } => KeyShortcut::Command(*command),
            Self::First | Self::Empty => KeyShortcut::None,
        }
    }
}

impl From<KeyShortcut> for SwipeSlot {
    fn from(shortcut: KeyShortcut) -> Self {
        match shortcut {
            KeyShortcut::Text { text, variables } => Self::Text { text, variables, label: None },
            KeyShortcut::Command(command) => Self::Command { command, as_text: false, label: None },
            KeyShortcut::None => Self::Empty,
        }
    }
}

/// As typed in 显示为: blank is none, the rest clipped as a text slot's.
pub fn label_of(typed: &str) -> Option<String> {
    let label = clip(typed, MAX_TEXT);
    (!label.chars().all(is_whitespace)).then(|| label.into())
}

/// Which way a character key's preset reaches its long-press first; function keys' presets follow neither.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SwipeOrientation {
    #[default]
    FirstUp,
    FirstDown,
}

impl SwipeOrientation {
    pub fn key(self) -> &'static str {
        if self == Self::FirstUp { "first-up" } else { "first-down" }
    }

    pub fn of_key(key: &str) -> Option<Self> {
        [Self::FirstUp, Self::FirstDown].into_iter().find(|o| o.key() == key)
    }

    pub fn flipped(self) -> Self {
        if self == Self::FirstUp { Self::FirstDown } else { Self::FirstUp }
    }
}

/// The slot before the user sets any; keys named as the layout's `shortcut=` names them (`full/a`, `t9/2`, `fn/<name>`).
pub fn slot_preset(key: &str, up: bool, orientation: SwipeOrientation) -> SwipeSlot {
    if is_function(key) {
        return preset(&way_name(key, up)).into();
    }
    if up == (orientation == SwipeOrientation::FirstUp) { SwipeSlot::First } else { preset(key).into() }
}

pub fn is_function(key: &str) -> bool {
    form_of(key) == FUNCTION
}

/// The comma and full stop are function keys that type one (swiped to nothing, they are tapped); 笔画's 0 is not a
/// function key but types none, as the nine keys' 0 it stands for.
pub fn types_a_char(key: &str) -> bool {
    (!is_function(key) && key != "stroke/0") || key == "fn/comma" || key == "fn/period"
}

fn way_name(key: &str, up: bool) -> String {
    format!("{key}{}", if up { UP } else { DOWN })
}

const VERSION: char = '@';
const HEADER: &str = "@1";
const FIRST: &str = "first";
const VARIABLES_TEXT: &str = "vtext:";
const LOOK: &str = ".look";
const AS_TEXT: &str = "text";
const LABEL: &str = ".label";

/// The key lists' too: no `/`, so 0.6.x skips the line.
pub(crate) const COPIED: &str = "#copied";

/// As Kotlin sorts them: by UTF-16 unit.
pub(crate) fn sorted<'a>(marks: impl IntoIterator<Item = &'a String>) -> Vec<&'a String> {
    let mut sorted: Vec<&String> = marks.into_iter().collect();
    sorted.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
    sorted
}

/// The user's slots over [slot_preset]'s. Stored as text: `@1<TAB>orientation`, then `key.up|down<TAB>value` (`first`,
/// `none`, `text:`…, `vtext:`…, or a command's key), a command drawn as text followed by `key.up|down.look<TAB>text`,
/// and a text or such a command with its own label by `key.up|down.label<TAB>`…. A slot at its preset is not stored; a
/// line that does not parse is skipped.
#[derive(Clone, Debug, Default)]
pub struct SwipeSlots {
    orientation: SwipeOrientation,
    table: OMap<String, SwipeSlot>,
    // one-time copies done ([COPIED] lines, which older builds skip); kept by every change
    copied: HashSet<String>,
}

// the marks are no setting: a list reset is the default with them or without
impl PartialEq for SwipeSlots {
    fn eq(&self, other: &Self) -> bool {
        self.orientation == other.orientation && same_entries(&self.table, &other.table)
    }
}

/// Whatever their order.
pub(crate) fn same_entries<K: Eq + std::hash::Hash, V: PartialEq>(a: &[(K, V)], b: &[(K, V)]) -> bool {
    let b_map: HashMap<&K, &V> = b.iter().map(|(k, v)| (k, v)).collect();
    a.len() == b.len() && a.iter().all(|(k, v)| b_map.get(k) == Some(&v))
}

impl SwipeSlots {
    pub fn orientation(&self) -> SwipeOrientation {
        self.orientation
    }

    pub fn is_copied(&self, mark: &str) -> bool {
        self.copied.contains(mark)
    }

    pub fn resolve(&self, key: &str, up: bool) -> SwipeSlot {
        let set = oget(&self.table, way_name(key, up).as_str());
        set.cloned().unwrap_or_else(|| slot_preset(key, up, self.orientation))
    }

    pub fn is_set(&self, key: &str, up: bool) -> bool {
        oget(&self.table, way_name(key, up).as_str()).is_some()
    }

    /// Then its marks are drawn anew each minute.
    pub fn fills_in(&self) -> bool {
        self.table.iter().any(|(_, slot)| matches!(slot, SwipeSlot::Text { variables: true, .. }))
    }

    /// 首页单字 then reorders what one filters too.
    pub fn strokes(&self) -> bool {
        self.table.iter().any(|(_, s)| matches!(s, SwipeSlot::Command { command, .. } if command.stroke().is_some()))
    }

    /// Those set, each once.
    pub fn keys(&self) -> Vec<&str> {
        let mut seen = HashSet::new();
        self.table.iter().map(|(name, _)| before_dot(name)).filter(|key| seen.insert(*key)).collect()
    }

    /// The preset is no setting of the user's, so not kept.
    pub fn set(&mut self, key: &str, up: bool, slot: SwipeSlot) {
        let name = way_name(key, up);
        if slot == slot_preset(key, up, self.orientation) {
            self.table.retain(|(n, _)| *n != name);
        } else {
            oput(&mut self.table, name, slot);
        }
    }

    /// 恢复默认.
    pub fn reset(&mut self, keys: &[&str]) {
        let names: HashSet<String> = keys.iter().flat_map(|k| [way_name(k, true), way_name(k, false)]).collect();
        self.table.retain(|(name, _)| !names.contains(name));
    }

    /// `up` None both: 设为长按首选、设为空.
    pub fn set_all(&mut self, keys: &[&str], up: Option<bool>, slot: &SwipeSlot) {
        for key in keys {
            for way in [true, false] {
                if up.is_none_or(|up| up == way) {
                    self.set(key, way, slot.clone());
                }
            }
        }
    }

    pub fn flip(&mut self, keys: &[&str]) {
        for key in keys {
            let (up, down) = (self.resolve(key, true), self.resolve(key, false));
            self.set(key, true, down);
            self.set(key, false, up);
        }
    }

    /// Character keys by flipping the orientation; `function_keys` each swapped explicitly (their presets have their own
    /// ways).
    pub fn flip_all(&mut self, function_keys: &[&str]) {
        let mut seen = HashSet::new();
        let set = self.keys().into_iter().filter(|k| is_function(k));
        let functions: Vec<(String, SwipeSlot, SwipeSlot)> = function_keys
            .iter()
            .copied()
            .chain(set)
            .filter(|k| seen.insert(*k))
            .map(|k| (k.to_string(), self.resolve(k, true), self.resolve(k, false)))
            .collect();
        self.orientation = self.orientation.flipped();
        self.table.retain(|(name, _)| !is_function(before_dot(name)));
        for (name, _) in &mut self.table {
            *name = way_name(before_dot(name), !name.ends_with(UP));
        }
        for (key, up, down) in functions {
            self.set(&key, true, down);
            self.set(&key, false, up);
        }
    }

    /// No slot set.
    pub fn apply(&mut self, orientation: SwipeOrientation) {
        self.orientation = orientation;
        self.table.clear();
    }

    pub fn mark_copied(&mut self, mark: &str) {
        self.copied.insert(mark.into());
    }

    pub fn serialize(&self) -> String {
        let mut out = format!("{HEADER}\t{}", self.orientation.key());
        for mark in sorted(&self.copied) {
            out += &format!("\n{COPIED}\t{mark}");
        }
        for (name, slot) in &self.table {
            out += &format!("\n{name}\t{}", value_of(slot));
            // a line of its own: 0.6.3 reads only lines ending in .up or .down, so it keeps the command and draws its icon
            if matches!(slot, SwipeSlot::Command { as_text: true, .. }) {
                out += &format!("\n{name}{LOOK}\t{AS_TEXT}");
            }
            // apart from .look: a build that knows .look alone still draws the command's short name
            if let Some(label) = slot.label() {
                out += &format!("\n{name}{LABEL}\t{}", escape(label));
            }
        }
        out
    }

    /// Another version's, which `parse` reads as the default and which is not this version's to write over.
    pub fn is_later(text: &str) -> bool {
        let head = lines(text).next().and_then(|l| l.split('\t').next()).unwrap_or("");
        head.starts_with(VERSION) && head != HEADER
    }

    /// A missing or unknown header is `FirstUp`; another version's (`@2`) is the default whole, its lines may mean
    /// something else. Reading never rewrites the stored text, so a newer app finds its own.
    pub fn parse(text: &str) -> Self {
        let mut orientation = SwipeOrientation::FirstUp;
        let mut table = OBuild::new();
        let mut as_text = HashSet::new();
        let mut labels = HashMap::new();
        let mut copied = HashSet::new();
        // lines end at \n alone: a text's \r is stored escaped
        for line in text.split('\n') {
            let line = line.strip_suffix('\r').unwrap_or(line);
            let (name, value) = line.split_once('\t').unwrap_or((line, ""));
            if name == HEADER {
                orientation = SwipeOrientation::of_key(value).unwrap_or(orientation);
            } else if name == COPIED && !value.is_empty() {
                copied.insert(value.to_string());
            } else if name.starts_with(VERSION) {
                return Self::default();
            } else if !name.contains('/') {
                continue;
            } else if name.ends_with(UP) || name.ends_with(DOWN) {
                if let Some(slot) = parse_value(value) {
                    table.put(name.to_string(), slot);
                }
            } else if let Some(of) = name.strip_suffix(LOOK) {
                if value == AS_TEXT {
                    as_text.insert(of);
                }
            } else if let Some(of) = name.strip_suffix(LABEL)
                && let Some(label) = label_of(&unescape(value))
            {
                labels.insert(of, label);
            }
        }
        let mut table = table.done();
        // before the preset is dropped: a preset's command drawn as text is a setting
        for (name, slot) in &mut table {
            // a label is kept on a text, or on a command drawn as text, alone
            match slot {
                SwipeSlot::Text { label, .. } => *label = labels.remove(name.as_str()),
                SwipeSlot::Command { as_text: drawn, label, .. } if as_text.contains(name.as_str()) => {
                    *drawn = true;
                    *label = labels.remove(name.as_str());
                }
                _ => {}
            }
        }
        // a line at its preset (a backup edited by hand) is no setting
        table.retain(|(name, slot)| *slot != slot_preset(before_dot(name), name.ends_with(UP), orientation));
        Self { orientation, table, copied }
    }
}

fn value_of(slot: &SwipeSlot) -> String {
    match slot {
        SwipeSlot::First => FIRST.into(),
        SwipeSlot::Empty => NONE.into(),
        SwipeSlot::Text { text, variables, .. } => {
            format!("{}{}", if *variables { VARIABLES_TEXT } else { TEXT }, escape(text))
        }
        SwipeSlot::Command { command, .. } => command.key().into(),
    }
}

fn parse_value(value: &str) -> Option<SwipeSlot> {
    let text = |stored, variables| Some(SwipeSlot::Text { text: text_of(stored)?, variables, label: None });
    if value == FIRST {
        Some(SwipeSlot::First)
    } else if value == NONE {
        Some(SwipeSlot::Empty)
    } else if let Some(stored) = value.strip_prefix(TEXT) {
        text(stored, false)
    } else if let Some(stored) = value.strip_prefix(VARIABLES_TEXT) {
        text(stored, true)
    } else {
        Some(KeyShortcut::Command(KeyCommand::of_key(value)?).into())
    }
}

/// 0.5's 滑动: up and down never reach the same layer unless off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SwipeLayers {
    pub up: Layer,
    pub down: Layer,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layer {
    Symbol,
    Shortcut,
    Off,
}

impl Default for SwipeLayers {
    fn default() -> Self {
        Self { up: Layer::Shortcut, down: Layer::Symbol }
    }
}

impl SwipeLayers {
    /// The old `Down`/`Up`/`Disabled`: symbol that way, shortcuts the other; disabled, both off (a swiped backspace must
    /// not start clearing fields).
    pub fn from_legacy(value: Option<&str>) -> Self {
        match value {
            Some("Up") => Self { up: Layer::Symbol, down: Layer::Shortcut },
            Some("Disabled") => Self { up: Layer::Off, down: Layer::Off },
            _ => Self::default(),
        }
    }
}

/// 0.5's swipe settings as 0.6's two slots a key: what a swipe did on every key it does after; long presses stay.
#[derive(Clone, Debug, PartialEq)]
pub struct Migrated {
    pub slots: SwipeSlots,
    pub up: bool,
    pub down: bool,
    pub up_at: At,
    pub down_at: At,
}

impl Migrated {
    /// A new install's.
    pub fn fresh() -> Self {
        let slots = SwipeSlots::default();
        Self { slots, up: true, down: true, up_at: At::SYMBOL_DEFAULT, down_at: At::SHORTCUT_DEFAULT }
    }

    /// `layers` None and not `upgraded`: a new install, [Migrated::fresh].
    pub fn of(
        layers: Option<SwipeLayers>,
        upgraded: bool,
        shortcuts: &KeyShortcuts,
        symbol_at: At,
        shortcut_at: At,
    ) -> Self {
        let old = layers.or_else(|| upgraded.then(SwipeLayers::default));
        let places_as_new = symbol_at == At::SYMBOL_DEFAULT && shortcut_at == At::SHORTCUT_DEFAULT;
        if old.is_none() && shortcuts.is_empty() && places_as_new {
            return Self::fresh();
        }
        let l = old.unwrap_or(SwipeLayers { up: Layer::Symbol, down: Layer::Shortcut });
        // the symbol up (or the shortcut down): the long press's first up; else down, 0.5's default and both off too
        let first_up = l.up == Layer::Symbol || l.down == Layer::Shortcut;
        let orientation = if first_up { SwipeOrientation::FirstUp } else { SwipeOrientation::FirstDown };
        let mut slots = SwipeSlots { orientation, ..Default::default() };
        // each character key's shortcut the way its preset's shortcut is now
        put_shortcuts(&mut slots, shortcuts, !first_up);
        // the two places apart as 0.5 read them: the symbol yielding to the shortcut
        let spots = settled(symbol_at, shortcut_at);
        let (up_at, down_at) = if first_up { (spots.symbol, spots.shortcut) } else { (spots.shortcut, spots.symbol) };
        Self { slots, up: l.up != Layer::Off, down: l.down != Layer::Off, up_at, down_at }
    }
}

/// A character key's on `shortcut_up`'s way, a function key's (`fn/space.up`) its own way.
pub fn put_shortcuts(slots: &mut SwipeSlots, shortcuts: &KeyShortcuts, shortcut_up: bool) {
    for name in shortcuts.names() {
        let slot = shortcuts.resolve(name).into();
        if is_function(name) {
            slots.set(before_dot(name), name.ends_with(UP), slot);
        } else {
            slots.set(name, shortcut_up, slot);
        }
    }
}
