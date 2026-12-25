// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Every key's two swipes as the user set them (ime-core's `SwipeSlot`), and 0.5's settings as these
//! (`SwipeMigration`).

use std::collections::{HashMap, HashSet};

use youmo_engine::phrase::{Rate, TextVariables};
use youmo_scene::keys::FUNCTION;
use youmo_scene::kt::{OBuild, OMap, is_whitespace, oget, oput};
use youmo_scene::layout::check::NAME_PREFIXES;
use youmo_scene::rules::key_marks::{At, settled};
use youmo_scene::skin::text::lines;

use crate::shortcut::{
    KeyCommand, KeyShortcut, KeyShortcuts, MAX_TEXT, NONE, TEXT, UP, before_dot, clip, escape, form_of, preset,
    press_key, press_of, text_of, unescape,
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
    /// 按键: the key of this character tapped.
    Press(char),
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
            Self::First | Self::Press(_) | Self::Empty => None,
        }
    }

    pub fn shortcut(&self) -> KeyShortcut {
        match self {
            Self::Text { text, variables, .. } => KeyShortcut::Text { text: text.clone(), variables: *variables },
            Self::Command { command, .. } => KeyShortcut::Command(*command),
            Self::Press(c) => KeyShortcut::Press(*c),
            Self::First | Self::Empty => KeyShortcut::None,
        }
    }
}

impl From<KeyShortcut> for SwipeSlot {
    fn from(shortcut: KeyShortcut) -> Self {
        match shortcut {
            KeyShortcut::Text { text, variables } => Self::Text { text, variables, label: None },
            KeyShortcut::Command(command) => Self::Command { command, as_text: false, label: None },
            KeyShortcut::Press(c) => Self::Press(c),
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

/// A way a key is swiped.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Way {
    Up,
    Down,
    Left,
    Right,
}

impl Way {
    pub const ALL: [Self; 4] = [Self::Up, Self::Down, Self::Left, Self::Right];

    pub fn of_up(up: bool) -> Self {
        if up { Self::Up } else { Self::Down }
    }

    /// Up and down's slots flip with the orientation; left and right have no preset to flip.
    pub fn vertical(self) -> bool {
        matches!(self, Self::Up | Self::Down)
    }

    /// The stored name's end, and the marks' (`name:up`).
    pub fn key(self) -> &'static str {
        match self {
            Self::Up => "up",
            Self::Down => "down",
            Self::Left => "left",
            Self::Right => "right",
        }
    }

    pub fn of_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|w| w.key() == key)
    }

    /// 0 to 3 in [Way::ALL]'s order, as the doors pass it.
    pub fn index(self) -> i32 {
        self as i32
    }

    pub fn of_index(i: i32) -> Option<Self> {
        usize::try_from(i).ok().and_then(|i| Self::ALL.get(i).copied())
    }

    fn of_name(name: &str) -> Option<Self> {
        name.rsplit_once('.').and_then(|(_, end)| Self::of_key(end))
    }
}

/// The slot before the user sets any; keys named as the layout's `shortcut=` names them (`full/a`, `t9/2`,
/// `fn/<name>`).
/// Left and right have none: a character key's types it, a function key has no such swipe.
pub fn slot_preset(key: &str, up: bool, orientation: SwipeOrientation) -> SwipeSlot {
    preset_of(key, Way::of_up(up), orientation)
}

pub fn preset_of(key: &str, way: Way, orientation: SwipeOrientation) -> SwipeSlot {
    match way {
        Way::Left | Way::Right => SwipeSlot::Empty,
        _ if is_function(key) => preset(&way_name(key, way)).into(),
        _ if (way == Way::Up) == (orientation == SwipeOrientation::FirstUp) => SwipeSlot::First,
        _ => preset(key).into(),
    }
}

pub fn is_function(key: &str) -> bool {
    form_of(key) == FUNCTION
}

/// The comma and full stop are function keys that type one (swiped to nothing, they are tapped); 笔画's 0 is not a
/// function key but types none, as the nine keys' 0 it stands for.
pub fn types_a_char(key: &str) -> bool {
    (!is_function(key) && key != "stroke/0") || key == "fn/comma" || key == "fn/period"
}

pub(crate) fn way_name(key: &str, way: Way) -> String {
    format!("{key}.{}", way.key())
}

// up for down and down for up; left and right their own
fn flipped(name: &str) -> String {
    match Way::of_name(name) {
        Some(Way::Up) => way_name(before_dot(name), Way::Down),
        Some(Way::Down) => way_name(before_dot(name), Way::Up),
        _ => name.into(),
    }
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

/// The user's slots over [slot_preset]'s. Stored as text: `@1<TAB>orientation`, then `key.up|down|left|right<TAB>value`
/// (`first`, `none`, `text:`…, `vtext:`…, or a command's key), a command drawn as text followed by
/// `key.up|down.look<TAB>text`, and a text or such a command with its own label by `key.up|down.label<TAB>`…. A slot at
/// its preset is not stored; a line that does not parse is skipped, a command this version does not know kept as it is
/// and read as the preset.
#[derive(Clone, Debug, Default)]
pub struct SwipeSlots {
    orientation: SwipeOrientation,
    table: OMap<String, SwipeSlot>,
    // one-time copies done ([COPIED] lines, which older builds skip); kept by every change
    copied: HashSet<String>,
    // a later version's commands, as stored (the line's value, as text or not, its label), till the way is set
    later: OMap<String, LaterCommand>,
}

type LaterCommand = (String, bool, Option<String>);

// the marks are no setting: a list reset is the default with them or without
impl PartialEq for SwipeSlots {
    fn eq(&self, other: &Self) -> bool {
        self.orientation == other.orientation
            && same_entries(&self.table, &other.table)
            && same_entries(&self.later, &other.later)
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

    /// No slot of the user's, a later version's among them.
    pub fn is_empty(&self) -> bool {
        self.table.is_empty() && self.later.is_empty()
    }

    pub fn is_copied(&self, mark: &str) -> bool {
        self.copied.contains(mark)
    }

    pub fn resolve(&self, key: &str, up: bool) -> SwipeSlot {
        self.resolve_way(key, Way::of_up(up))
    }

    /// A function key's left and right are none, whatever a backup says.
    pub fn resolve_way(&self, key: &str, way: Way) -> SwipeSlot {
        if !way.vertical() && is_function(key) {
            return SwipeSlot::Empty;
        }
        let set = oget(&self.table, way_name(key, way).as_str());
        set.cloned().unwrap_or_else(|| preset_of(key, way, self.orientation))
    }

    pub fn is_set(&self, key: &str, up: bool) -> bool {
        self.is_set_way(key, Way::of_up(up))
    }

    pub fn is_set_way(&self, key: &str, way: Way) -> bool {
        oget(&self.table, way_name(key, way).as_str()).is_some()
    }

    /// A later version's command is kept on one of `key`'s ways.
    pub fn holds_later(&self, key: &str) -> bool {
        Way::ALL.into_iter().any(|way| oget(&self.later, way_name(key, way).as_str()).is_some())
    }

    /// Then its marks are drawn anew each minute.
    /// Of the quickest variable a slot types or shows.
    pub fn rate(&self) -> Rate {
        let of = |slot: &SwipeSlot| match slot {
            SwipeSlot::Text { variables: true, text, label } => {
                TextVariables::rate(text).max(label.as_deref().map_or(Rate::Still, TextVariables::rate))
            }
            _ => Rate::Still,
        };
        self.table.iter().map(|(_, slot)| of(slot)).max().unwrap_or_default()
    }

    /// `<key>.<way>` of each way set, and the keys a later version's command is kept on, for one who asks of many keys.
    pub fn taken(&self) -> (HashSet<String>, HashSet<String>) {
        let set = self.table.iter().map(|(name, _)| name.clone()).collect();
        (set, self.later.iter().map(|(name, _)| before_dot(name).to_string()).collect())
    }

    /// Ways set that are not yet ([SwipeSlots::taken]'s names), which the caller looked up: no scan for each.
    pub fn add_new(&mut self, ways: Vec<(String, SwipeSlot)>) {
        self.table.extend(ways);
    }

    /// Those set, each once.
    pub fn keys(&self) -> Vec<&str> {
        let mut seen = HashSet::new();
        self.table.iter().map(|(name, _)| before_dot(name)).filter(|key| seen.insert(*key)).collect()
    }

    /// The preset is no setting of the user's, so not kept.
    pub fn set(&mut self, key: &str, up: bool, slot: SwipeSlot) {
        self.set_way(key, Way::of_up(up), slot);
    }

    pub fn set_way(&mut self, key: &str, way: Way, slot: SwipeSlot) {
        let name = way_name(key, way);
        self.later.retain(|(n, _)| *n != name);
        if slot == preset_of(key, way, self.orientation) {
            self.table.retain(|(n, _)| *n != name);
        } else {
            oput(&mut self.table, name, slot);
        }
    }

    /// `new`'s way as `from` has `old`'s set, a later version's command too; none over the user's.
    pub fn copy_way(&mut self, from: &Self, old: &str, new: &str, way: Way) {
        let (of, to) = (way_name(old, way), way_name(new, way));
        if self.is_set_way(new, way) || oget(&self.later, to.as_str()).is_some() {
            return;
        }
        if from.is_set_way(old, way) {
            self.set_way(new, way, from.resolve_way(old, way));
        } else if let Some(kept) = oget(&from.later, of.as_str()) {
            oput(&mut self.later, to, kept.clone());
        }
    }

    /// 恢复默认.
    pub fn reset(&mut self, keys: &[&str]) {
        let names: HashSet<String> = keys.iter().flat_map(|k| Way::ALL.map(|w| way_name(k, w))).collect();
        self.table.retain(|(name, _)| !names.contains(name));
        self.later.retain(|(name, _)| !names.contains(name));
    }

    /// `up` None all four, as ime-core's `withAll`: 设为长按首选、设为空.
    pub fn set_all(&mut self, keys: &[&str], up: Option<bool>, slot: &SwipeSlot) {
        self.set_all_ways(keys, up.map(Way::of_up), slot);
    }

    /// `way` None all four; a function key's left and right left alone (it has none).
    pub fn set_all_ways(&mut self, keys: &[&str], way: Option<Way>, slot: &SwipeSlot) {
        for key in keys {
            for w in Way::ALL {
                if way.is_none_or(|way| way == w) && (w.vertical() || !is_function(key)) {
                    self.set_way(key, w, slot.clone());
                }
            }
        }
    }

    pub fn flip(&mut self, keys: &[&str]) {
        for key in keys {
            let (up, down) = (self.resolve(key, true), self.resolve(key, false));
            let later = self.take_later(|k| k == *key);
            self.set(key, true, down);
            self.set(key, false, up);
            self.put_later(later);
        }
    }

    // a later version's commands of the keys `of` says, taken out and named for the other way
    fn take_later(&mut self, of: impl Fn(&str) -> bool) -> OMap<String, LaterCommand> {
        let (taken, kept): (Vec<_>, Vec<_>) =
            std::mem::take(&mut self.later).into_iter().partition(|(name, _)| of(before_dot(name)));
        self.later = kept;
        taken.into_iter().map(|(name, command)| (flipped(&name), command)).collect()
    }

    // a way with one has no slot set: it reads as its preset
    fn put_later(&mut self, later: OMap<String, LaterCommand>) {
        for (name, command) in later {
            self.table.retain(|(n, _)| *n != name);
            oput(&mut self.later, name, command);
        }
    }

    /// Character keys by flipping the orientation; `function_keys` each swapped explicitly (their presets have their
    /// own ways).
    pub fn flip_all(&mut self, function_keys: &[&str]) {
        let mut seen = HashSet::new();
        let later = self.take_later(is_function);
        let vertical = |name: &str| Way::of_name(name).is_some_and(Way::vertical);
        let held = later.iter().filter(|(name, _)| vertical(name)).map(|(name, _)| before_dot(name));
        let set = self.keys().into_iter().chain(held).filter(|k| is_function(k));
        let functions: Vec<(String, SwipeSlot, SwipeSlot)> = function_keys
            .iter()
            .copied()
            .chain(set)
            .filter(|k| seen.insert(*k))
            .map(|k| (k.to_string(), self.resolve(k, true), self.resolve(k, false)))
            .collect();
        self.orientation = self.orientation.flipped();
        self.table.retain(|(name, _)| !is_function(before_dot(name)));
        for name in self.table.iter_mut().map(|s| &mut s.0).chain(self.later.iter_mut().map(|s| &mut s.0)) {
            *name = flipped(name);
        }
        for (key, up, down) in functions {
            self.set(&key, true, down);
            self.set(&key, false, up);
        }
        self.put_later(later);
    }

    /// No slot set.
    pub fn apply(&mut self, orientation: SwipeOrientation) {
        self.orientation = orientation;
        self.table.clear();
        self.later.clear();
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
            // a line of its own: 0.6.3 reads only lines ending in .up or .down, so it keeps the command and draws its
            // icon
            if matches!(slot, SwipeSlot::Command { as_text: true, .. }) {
                out += &format!("\n{name}{LOOK}\t{AS_TEXT}");
            }
            // apart from .look: a build that knows .look alone still draws the command's short name
            if let Some(label) = slot.label() {
                out += &format!("\n{name}{LABEL}\t{}", escape(label));
            }
        }
        for (name, (value, as_text, label)) in &self.later {
            out += &format!("\n{name}\t{value}");
            if *as_text {
                out += &format!("\n{name}{LOOK}\t{AS_TEXT}");
            }
            if let Some(label) = label {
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
        let mut later = OBuild::new();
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
            } else if Way::of_name(name).is_some() {
                if let Some(slot) = parse_value(value) {
                    table.put(name.to_string(), slot);
                } else if is_command_key(value) {
                    later.put(name.to_string(), value.to_string());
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
        // a way both know and do not is this version's
        let later = later.done().into_iter().filter(|(name, _)| oget(&table, name.as_str()).is_none());
        let later = later
            .map(|(name, value)| {
                let (drawn, label) = (as_text.contains(name.as_str()), labels.remove(name.as_str()));
                (name, (value, drawn, label))
            })
            .collect();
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
        // a line at its preset (a backup edited by hand) is no setting, nor a function key's left or right: it has none
        table.retain(|(name, slot)| {
            Way::of_name(name).is_some_and(|way| {
                // 空 on a key of a layout's own name is kept as the user's, though it is the default there
                let own = *slot == SwipeSlot::Empty && way.vertical() && !NAME_PREFIXES.contains(&form_of(name));
                (own || *slot != preset_of(before_dot(name), way, orientation))
                    && (way.vertical() || !is_function(before_dot(name)))
            })
        });
        Self { orientation, table, copied, later }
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
        SwipeSlot::Press(c) => press_key(*c),
    }
}

/// Of a command's shape: what a later version may store where this one knows none.
fn is_command_key(value: &str) -> bool {
    !value.is_empty() && value.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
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
    } else if let Some(c) = press_of(value) {
        Some(SwipeSlot::Press(c))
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
    /// The old `Down`/`Up`/`Disabled`: symbol that way, shortcuts the other; disabled, both off (a swiped backspace
    /// must not start clearing fields).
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

#[cfg(test)]
mod tests {
    use super::*;

    // @Uat("KB-393")
    #[test]
    fn every_command_is_read_back_as_stored() {
        for (command, key, _) in KeyCommand::ALL {
            let stored = format!("@1\tfirst-up\nfull/q.up\t{key}\nfull/q.up.look\ttext\nfull/w.down\t{key}");
            let slots = SwipeSlots::parse(&stored);
            assert_eq!(slots.resolve("full/q", true), SwipeSlot::Command { command, as_text: true, label: None });
            assert_eq!(slots.resolve("full/w", false), SwipeSlot::from(KeyShortcut::Command(command)));
            assert_eq!(slots.serialize(), stored);
        }
    }

    #[test]
    fn a_later_versions_command_is_kept_till_its_way_is_set() {
        let stored =
            "@1\tfirst-up\nfull/a.up\tnext_thing\nfull/a.up.look\ttext\nfull/a.up.label\t新\nfull/b.left\tthing2";
        let slots = || SwipeSlots::parse(stored);
        assert_eq!(slots().resolve("full/a", true), SwipeSlot::First, "read as the preset");
        assert!(!slots().is_set("full/a", true));
        assert_eq!(slots().serialize(), stored);
        let other = |edit: &dyn Fn(&mut SwipeSlots)| {
            let mut s = slots();
            edit(&mut s);
            s.serialize()
        };
        assert_eq!(
            other(&|s| s.set("full/c", true, SwipeSlot::Empty)),
            "@1\tfirst-up\nfull/c.up\tnone\nfull/a.up\tnext_thing\nfull/a.up.look\ttext\nfull/a.up.label\t新\nfull/b.left\tthing2"
        );
        assert_eq!(other(&|s| s.set("full/a", true, SwipeSlot::First)), "@1\tfirst-up\nfull/b.left\tthing2");
        assert_eq!(other(&|s| s.reset(&["full/a", "full/b"])), "@1\tfirst-up");
        assert_eq!(other(&|s| s.apply(SwipeOrientation::FirstDown)), "@1\tfirst-down");
        assert!(other(&|s| s.flip_all(&[])).contains("\nfull/a.down\tnext_thing"), "turned with its key");
    }
}
