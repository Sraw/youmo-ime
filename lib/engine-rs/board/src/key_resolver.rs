// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Every key from its defaults and the user's lists and slots, one rule for all (ime-core's `KeyResolver`): its long
//! press, its first, its swipes and what is drawn of them.

use std::cell::LazyCell;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::Arc;

use youmo_engine::phrase::{Now, Rate, TextVariables};
use youmo_scene::categories::is_letter;
use youmo_scene::engine::env::MarkSettings;
use youmo_scene::engine::mark_content::MarkContent;
use youmo_scene::keys::key_defaults::{self, NodeFacts};
use youmo_scene::keys::{
    Commit, DefaultList, Form, Item, KeyId, KeyboardVariant, default_marks, nine_one, scroll_lists,
};
use youmo_scene::kt::{OMap, len16, oget};
use youmo_scene::rules::key_marks::{At, Spots};

use crate::glide::Ways;
use crate::key_lists::{First, ItemMark, KeyLists, UserList};
use crate::key_output::KeyOutput;
use crate::key_swipe::SwipedKey;
use crate::popup_open::Listed;
use crate::scroll_list_store::ScrollListStore;
use crate::shortcut::{KeyCommand, press_key, press_of};
use crate::slot_marks;
use crate::swipe_editor;
use crate::swipe_slots::{SwipeOrientation, SwipeSlot, SwipeSlots, Way, types_a_char};

/// What a key's long press, swipes and marks depend on that changes while a keyboard shows. Compared at each call: its
/// maps are kept and shared, so the same one is equal at once.
#[derive(Clone, Debug, PartialEq)]
pub struct KeyState {
    pub caps: bool,
    /// A table's roots by letter, shown in a long press's place.
    pub roots: Option<Arc<OMap<char, String>>>,
    /// The punctuation the engine types now (`.` 。): an item typed as a key is shown as it would be typed.
    pub punctuation: Arc<OMap<String, String>>,
    /// A table's keys labelled with its roots: a letter's corner the letter.
    pub letter_corners: bool,
    pub ways: Ways,
    pub spots: Spots,
    /// Where left's and right's marks go.
    pub side_spots: (At, At),
    /// By [KeyResolver::rate]: another moment is a new state.
    pub moment: i64,
    /// A command's short name by the app's language, for a slot drawn as text.
    pub command_texts: Arc<OMap<KeyCommand, String>>,
    pub beside_one: BesideOne,
}

/// The nine keys' left column, which 1 shows what it lacks of: `lists` the stored `scroll_lists`; `field` as the lists'
/// rule reads it (`url`, `email`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BesideOne {
    pub lists: Arc<str>,
    pub english: bool,
    pub field: Option<String>,
}

impl BesideOne {
    fn has_the_marks(&self) -> bool {
        let ime = self.english.then_some("english");
        let field = self.field.as_deref();
        let side = scroll_lists::NINE_SIDE;
        nine_one::is_column(side, None, field)
            && matches!(scroll_lists::shown(side, None, field, ime, false), scroll_lists::Shown::Category(id)
                if nine_one::beside(&ScrollListStore::parse(&self.lists).get(&id)))
    }
}

impl KeyState {
    fn draws(&self, way: Way) -> bool {
        let at = match way {
            Way::Up => self.spots.symbol,
            Way::Down => self.spots.shortcut,
            Way::Left => self.side_spots.0,
            Way::Right => self.side_spots.1,
        };
        self.ways.on(way) && at != At::None
    }
}

impl Default for KeyState {
    fn default() -> Self {
        Self {
            caps: false,
            roots: None,
            punctuation: Arc::default(),
            letter_corners: false,
            ways: Ways::BOTH,
            spots: Spots { symbol: At::SYMBOL_DEFAULT, shortcut: At::SHORTCUT_DEFAULT },
            side_spots: (At::Left, At::Right),
            moment: 0,
            command_texts: Arc::default(),
            beside_one: BesideOne::default(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum KeyPopup {
    Items {
        items: Vec<Item>,
        labels: Vec<String>,
        /// -1 with no row.
        in_row: i32,
        /// The first item, under the finger.
        focus: usize,
        /// The row's middle (-1 with no row), where the row centres when the first is not in it.
        own: i32,
        /// By item, the variables text it was filled in from (None: none; empty: no item has any).
        templates: Vec<Option<String>>,
        /// [PopupKeysLayout::centred](crate::popup_layout::PopupKeysLayout::centred).
        centred: bool,
    },
    Roots(String),
}

/// As the settings' editor starts it: `first` None for none, `user` None when unset.
#[derive(Clone, Debug, PartialEq)]
pub struct KeyEdit {
    pub items: Vec<String>,
    pub first: Option<String>,
    pub user: Option<UserList>,
}

/// `first`: what 长按首选 types, the corner shows and the long press opens on; `corner` as a screen reader says it.
#[derive(Clone, Debug, PartialEq)]
pub struct ResolvedKey {
    pub popup: Option<KeyPopup>,
    pub first: Option<Item>,
    pub first_shown: Option<String>,
    pub swipe: SwipedKey,
    pub up_mark: MarkContent,
    pub down_mark: MarkContent,
    pub corner: Option<String>,
    pub first_template: Option<String>,
}

type Clock = Box<dyn Fn() -> Now + Send>;

/// [KeyState] laid on per call.
pub struct KeyResolver {
    variant: KeyboardVariant,
    lists: KeyLists,
    slots: SwipeSlots,
    nodes: Arc<[(String, KeyId)]>,
    facts: HashMap<KeyId, NodeFacts>,
    clock: Clock,
    rate: Rate,
    made_moment: i64,
    // by the key, then Shift: fixed while the keyboard shows
    made: HashMap<(KeyId, bool), Option<Arc<Made>>>,
    // what follows is each made again only for another state
    resolved_for: Option<KeyState>,
    resolved: HashMap<KeyId, Arc<ResolvedKey>>,
    marks: Option<(KeyState, Arc<MarkSettings>)>,
    readings: Option<(KeyState, Arc<OMap<String, String>>)>,
}

impl KeyResolver {
    pub fn new(
        variant: KeyboardVariant,
        lists: KeyLists,
        slots: SwipeSlots,
        nodes: Vec<(String, NodeFacts)>,
        clock: Clock,
    ) -> Self {
        Self {
            rate: lists.lists().iter().map(|(_, l)| rate_of(l)).max().unwrap_or_default().max(slots.rate()),
            nodes: nodes.iter().map(|(name, _)| (name.clone(), KeyId::of(name))).collect(),
            facts: nodes.into_iter().map(|(name, facts)| (KeyId::of(&name), facts)).collect(),
            variant,
            lists,
            slots,
            clock,
            made_moment: 0,
            made: HashMap::new(),
            resolved_for: None,
            resolved: HashMap::new(),
            marks: None,
            readings: None,
        }
    }

    /// [KeyState::moment] is the second or the minute it is by this, of the user's lists and slots; `Still`: 0 for good.
    pub fn rate(&self) -> Rate {
        self.rate
    }

    /// The variables texts of the marks drawn, each once.
    pub fn drawn_templates(&mut self, state: &KeyState) -> Vec<String> {
        let mut drawn: Vec<String> = Vec::new();
        if self.rate == Rate::Still {
            return drawn;
        }
        for (_, id) in self.nodes.clone().iter() {
            let r = self.resolve(id, state);
            for way in Way::ALL.into_iter().filter(|&w| state.draws(w) && (w.vertical() || r.swipe.sideways)) {
                let template = match r.swipe.slot(way) {
                    SwipeSlot::First => r.first_template.as_ref().filter(|_| r.corner == r.first_shown),
                    SwipeSlot::Text { variables: true, text, label } => Some(label.as_ref().unwrap_or(text)),
                    _ => None,
                };
                let live = template.filter(|t| TextVariables::rate(t) != Rate::Still && !drawn.contains(t));
                drawn.extend(live.cloned());
            }
        }
        drawn
    }

    /// With no user setting (the editor's start, [KeyLists::set]'s).
    pub fn default_of(&self, id: &KeyId, caps: bool) -> Option<DefaultList> {
        let none = NodeFacts { place: -1, ..Default::default() };
        key_defaults::of(Some(id), &self.variant, self.facts.get(id).unwrap_or(&none), caps && of_a_letter(id))
    }

    /// As the key pops up with no Shift, the user's own where set, items of variables as their text.
    pub fn edit(&mut self, id: &KeyId) -> KeyEdit {
        let user = self.lists.get(id).cloned();
        if let Some(user) = user.as_ref().filter(|u| !u.off) {
            let items = self.texts(id, user);
            return KeyEdit { first: user.first.of(&items).map(String::from), items, user: Some(user.clone()) };
        }
        let (items, first) = match self.made(id, false) {
            Some(m) => (m.items.iter().map(|i| i.text.clone()).collect(), m.first.as_ref().map(|f| f.text.clone())),
            None => (Vec::new(), None),
        };
        KeyEdit { items, first, user }
    }

    /// Filled in again now from `template`, so a value drawn before midnight types the date after.
    pub fn output(&self, item: &Item, template: Option<&str>) -> String {
        template.map_or_else(|| item.text.clone(), |t| TextVariables::expand(t, &(self.clock)()))
    }

    pub fn resolve(&mut self, id: &KeyId, state: &KeyState) -> Arc<ResolvedKey> {
        if self.resolved_for.as_ref() != Some(state) {
            self.resolved.clear();
            self.resolved_for = Some(state.clone());
        }
        if let Some(r) = self.resolved.get(id) {
            return r.clone();
        }
        let r = Arc::new(self.resolved(id, state));
        self.resolved.insert(id.clone(), r.clone());
        r
    }

    fn resolved(&mut self, id: &KeyId, state: &KeyState) -> ResolvedKey {
        if state.moment != self.made_moment {
            let lists = &self.lists;
            self.made.retain(|(key, _), _| !lists.get(key).is_some_and(of_variables));
            self.made_moment = state.moment;
        }
        let m = self.made(id, state.caps && of_a_letter(id));
        let letter = single(id.key());
        let roots = (state.roots.as_ref().filter(|_| id.form() == FULL))
            .and_then(|r| oget(r, &letter?))
            .filter(|roots| !roots.is_empty());
        let items = m.as_ref().map_or_else(Vec::new, |m| m.items(&state.punctuation));
        let shown = |item: &Item| default_marks::shown(item, &state.punctuation);
        // a first KeyOutput cannot make is none for the corner and swipes; one the app cannot map still shows a corner,
        // its swipe typing nothing
        let first = (m.as_ref())
            .and_then(|m| items.get(position(&m.items, m.first.as_ref()?)?))
            .filter(|f| KeyOutput::of(f).is_some())
            .cloned();
        let first_template = first.as_ref().and_then(|f| m.as_ref()?.templates.get(position(&items, f)?)?.clone());
        let first_shown = first.as_ref().map(shown).filter(|s| !s.is_empty());
        let popup = match (roots, &m) {
            (Some(roots), _) => Some(KeyPopup::Roots(roots.clone())),
            (None, None) => None,
            (None, Some(m)) => Some(KeyPopup::Items {
                labels: items.iter().map(shown).collect(),
                items,
                in_row: m.in_row,
                focus: m.focus,
                own: m.own,
                templates: m.templates.clone(),
                centred: nine_one::is(id),
            }),
        };
        let swipe = SwipedKey {
            char: types_a_char(id.name()),
            sideways: swipe_editor::sideways(id.name()),
            up: self.slots.resolve(id.name(), true),
            down: self.slots.resolve(id.name(), false),
            left: self.slots.resolve_way(id.name(), Way::Left),
            right: self.slots.resolve_way(id.name(), Way::Right),
            has_first: first.is_some(),
        };
        // looking up roots, the corner is the letter the roots are of
        let letter_corner = roots.is_some() || state.letter_corners && on_a_letter(id);
        let corner = if letter_corner {
            Some(id.key().to_string())
        } else {
            first_shown.clone().filter(|_| !self.first_hidden(id))
        };
        let mark = |slot: &SwipeSlot| match (slot, &corner) {
            (SwipeSlot::First, Some(corner)) => slot_marks::symbol(corner),
            _ => slot_marks::of(slot, &state.command_texts, &*self.clock),
        };
        let (up_mark, down_mark) = (mark(&swipe.up), mark(&swipe.down));
        ResolvedKey { popup, first, first_shown, swipe, up_mark, down_mark, corner, first_template }
    }

    /// The characters any key of the keyboard is set to 按键 of, by a swipe that is on or in its long press: what no key
    /// need be shown for (`table_extra`, `semicolon_key`).
    pub fn pressed(&mut self, state: &KeyState) -> String {
        // the key of `;` itself pressing `;` would hide itself
        let other = |id: &KeyId, c: &char| single(id.key()) != Some(*c);
        let pressed_by = |item: &Item| match &item.commit {
            Commit::Action(send) => send.strip_prefix("shortcut:").and_then(press_of),
            _ => None,
        };
        let mut pressed = BTreeSet::new();
        for (_, id) in self.nodes.clone().iter() {
            let r = self.resolve(id, state);
            let ways = Way::ALL.into_iter().filter(|&w| state.ways.on(w) && (w.vertical() || r.swipe.sideways));
            pressed.extend(ways.filter_map(|w| match r.swipe.slot(w) {
                SwipeSlot::Press(c) => Some(*c).filter(|c| other(id, c)),
                _ => None,
            }));
            if let Some(KeyPopup::Items { items, .. }) = &r.popup {
                pressed.extend(items.iter().filter_map(pressed_by).filter(|c| other(id, c)));
            }
        }
        pressed.into_iter().collect()
    }

    /// Every drawn corner by key name, as the scene's texts read them for a screen reader.
    pub fn readings(&mut self, state: &KeyState) -> Arc<OMap<String, String>> {
        if let Some((_, readings)) = self.readings.as_ref().filter(|(of, _)| of == state) {
            return readings.clone();
        }
        let (up, down) = (state.draws(Way::Up), state.draws(Way::Down));
        let mut readings = OMap::new();
        for (name, id) in self.nodes.clone().iter() {
            let r = self.resolve(id, state);
            if let Some(corner) = &r.corner
                && (up && r.swipe.up == SwipeSlot::First || down && r.swipe.down == SwipeSlot::First)
            {
                readings.push((name.clone(), corner.clone()));
            }
        }
        self.readings.insert((state.clone(), Arc::new(readings))).1.clone()
    }

    /// [MarkSettings::char_shortcuts] is only "no roots shown": the keyboard's rule is laid over it.
    pub fn marks(&mut self, state: &KeyState) -> Arc<MarkSettings> {
        if let Some((_, marks)) = self.marks.as_ref().filter(|(of, _)| of == state) {
            return marks.clone();
        }
        let mut shortcuts = OMap::new();
        // the ways the user set: their marks kept over a built-in one they meet, and told on the settings page
        let mut user = Vec::new();
        for (name, id) in self.nodes.clone().iter() {
            let r = self.resolve(id, state);
            for (up, way, mark) in [(true, "up", &r.up_mark), (false, "down", &r.down_mark)] {
                let way = format!("{name}:{way}");
                if self.slots.is_set(name, up) {
                    user.push(way.clone());
                }
                shortcuts.push((way, mark.clone()));
            }
            // a character key's sideways marks only while that way is on: off, the env is as before them
            for way in [Way::Left, Way::Right].into_iter().filter(|&w| r.swipe.sideways && state.ways.on(w)) {
                let named = format!("{name}:{}", way.key());
                if self.slots.is_set_way(name, way) {
                    user.push(named.clone());
                }
                shortcuts.push((named, slot_marks::of(r.swipe.slot(way), &state.command_texts, &*self.clock)));
            }
        }
        let marks = MarkSettings {
            up_at: state.spots.symbol,
            down_at: state.spots.shortcut,
            // a table's roots take a letter's room: its shortcut not drawn there
            char_shortcuts: state.roots.is_none(),
            up_on: state.ways.up,
            down_on: state.ways.down,
            left_on: state.ways.left,
            right_on: state.ways.right,
            left_at: state.side_spots.0,
            right_at: state.side_spots.1,
            first_up: self.slots.orientation() == SwipeOrientation::FirstUp,
            shortcuts,
            user,
            nine_one: self.nine_one(state),
            ..Default::default()
        };
        self.marks.insert((state.clone(), Arc::new(marks))).1.clone()
    }

    /// What 1 shows and types with nothing typed, where its key and the column beside it are the nine keys'; empty: ，。？！.
    pub fn nine_one(&mut self, state: &KeyState) -> Vec<String> {
        let there = self.nodes.iter().any(|(_, n)| *n == KeyId::of(nine_one::NAME));
        if !there || !state.beside_one.has_the_marks() {
            return Vec::new();
        }
        nine_one::face(self.ones_items(state).iter(), &state.punctuation)
    }

    /// [nine_one::offers] of the key's long press.
    pub fn ones_offers(&mut self, state: &KeyState) -> Vec<String> {
        nine_one::offers(self.ones_items(state).iter(), &state.punctuation)
    }

    // as they pop up, which is how the page that edits them draws them; the list's own order nobody sees
    fn ones_items(&mut self, state: &KeyState) -> Vec<Item> {
        let Some(m) = self.made(&KeyId::of(nine_one::NAME), false) else { return Vec::new() };
        // a value filled in from variables is no mark, and another by the time it is typed
        let plain = |i: usize| !matches!(m.templates.get(i), Some(Some(_)));
        let items = m.items(&state.punctuation);
        let list = Listed { count: items.len(), row: m.in_row.max(0) as usize, first: m.focus as i32, focus: m.focus };
        list.seen().into_iter().filter(|i| plain(*i)).map(|i| items[i].clone()).collect()
    }

    // a character key of `mark="false"` (注音's) draws and says no default first; a user list's still shows
    fn first_hidden(&self, id: &KeyId) -> bool {
        self.facts.get(id).is_some_and(|f| f.mark_off) && !id.is_function() && self.lists.get(id).is_none()
    }

    fn made(&mut self, id: &KeyId, caps: bool) -> Option<Arc<Made>> {
        let key = (id.clone(), caps);
        if let Some(made) = self.made.get(&key) {
            return made.clone();
        }
        let made = self.make(id, caps).map(Arc::new);
        self.made.insert(key, made.clone());
        made
    }

    fn make(&self, id: &KeyId, caps: bool) -> Option<Made> {
        let mut d = self.default_of(id, caps);
        let Some(user) = self.lists.get(id) else {
            return d.map(Made::default_list).filter(|m| !m.items.is_empty());
        };
        // the user's `;` is the character, 按键 where they said so
        for i in d.iter_mut().flat_map(|d| d.row.iter_mut().chain(&mut d.symbols)) {
            if i.commit == Commit::Action(key_defaults::PRESS_SEMICOLON.into()) {
                i.commit = Commit::AsKey;
            }
        }
        if user.off {
            return None;
        }
        let (row, symbols) = d.map_or_else(Default::default, |d| (d.row, d.symbols));
        let commit =
            if symbols.first().is_some_and(|i| i.commit == Commit::AsIs) { Commit::AsIs } else { Commit::AsKey };
        // committed as the default's item of its text, else as its symbols are
        let plain = |text: String| {
            let default = row.iter().chain(&symbols).find(|i| i.text == text).cloned();
            default.unwrap_or_else(|| Item { text, commit: commit.clone() })
        };
        let texts = self.texts(id, user);
        let marks: HashMap<&str, ItemMark> = user.marks.iter().map(|(t, m)| (t.as_str(), *m)).collect();
        let now = LazyCell::new(|| (self.clock)());
        let as_is = |text| Item { text, commit: Commit::AsIs };
        // stored lower case: Shift's list has its capitals, one of variables as written
        let shown = |t: &str| if caps { upper(t) } else { t.into() };
        let all: Vec<Option<Item>> = (texts.iter())
            .map(|t| match marks.get(t.as_str()) {
                Some(ItemMark::Variables) => {
                    Some(TextVariables::expand(t, &now)).filter(|value| !value.is_empty()).map(as_is)
                }
                Some(ItemMark::AsIs) => Some(as_is(shown(t))),
                Some(ItemMark::Press) => Some(Item { text: shown(t), commit: Commit::Action(press_send(t)) }),
                None => Some(plain(shown(t))),
            })
            .collect();
        let first_text = match &user.first {
            First::Default => None,
            first => first.of(&texts).and_then(|f| all[texts.iter().position(|t| t == f)?].as_ref()),
        };
        // one text once (Shift's capitals of two, a value of variables the same as another item's): the first kept
        let mut seen = HashSet::new();
        let (mut items, mut templates, mut unmarked) = (Vec::new(), Vec::new(), Vec::new());
        for (t, item) in texts.iter().zip(&all) {
            let Some(item) = item.as_ref().filter(|i| seen.insert(i.text.as_str())) else { continue };
            let mark = marks.get(t.as_str());
            templates.push((mark == Some(&ItemMark::Variables)).then(|| t.clone()));
            if mark == Some(&ItemMark::AsIs) {
                unmarked.push((items.len(), plain(item.text.clone())));
            }
            items.push(item.clone());
        }
        if templates.iter().all(Option::is_none) {
            templates.clear();
        }
        let first = match user.first {
            First::Default => Some(items.first()?.clone()),
            _ => first_text.and_then(|f| items.iter().find(|i| i.text == f.text)).cloned(),
        };
        let focus = first.as_ref().and_then(|f| position(&items, f)).unwrap_or(0);
        let in_row = leading_row(&row, items.iter().map(|i| i.text.as_str()));
        let own = match in_row {
            0 => -1,
            _ if first.is_some() && focus < in_row => focus as i32,
            _ => in_row as i32 / 2,
        };
        let in_row = if in_row == 0 { -1 } else { in_row as i32 };
        (!items.is_empty()).then_some(Made { items, in_row, first, focus, own, templates, unmarked })
    }

    // the one left out: the 18 keys' L group types `;` only where the scheme does, and shows `:` only there
    fn texts(&self, id: &KeyId, user: &UserList) -> Vec<String> {
        let no_colon = self.variant.form == Form::Grouped18
            && !self.variant.semicolon
            && self.facts.get(id).and_then(|f| f.letters.as_ref()).is_some_and(|l| l.contains(';'));
        user.items.iter().filter(|t| !no_colon || *t != ":").cloned().collect()
    }
}

/// A key's long press with no state laid on.
struct Made {
    items: Vec<Item>,
    in_row: i32,
    first: Option<Item>,
    focus: usize,
    own: i32,
    templates: Vec<Option<String>>,
    /// What an as-is item is where the engine would not convert it anyway (English, punctuation off).
    unmarked: Vec<(usize, Item)>,
}

impl Made {
    fn default_list(d: DefaultList) -> Self {
        let (row, items, focus) = (d.row.len(), d.items(), d.focus as usize);
        Self {
            in_row: if row == 0 { -1 } else { row as i32 },
            own: match row {
                0 => -1,
                _ if focus < row => focus as i32,
                _ => row as i32 / 2,
            },
            focus: (d.first.as_ref().and_then(|f| position(&items, f))).unwrap_or(if focus < items.len() {
                focus
            } else {
                0
            }),
            first: d.first,
            items,
            templates: Vec::new(),
            unmarked: Vec::new(),
        }
    }

    /// One marked as it is stays itself only where its text is converted.
    fn items(&self, punctuation: &OMap<String, String>) -> Vec<Item> {
        let mut items = self.items.clone();
        for (i, plain) in &self.unmarked {
            if oget(punctuation, items[*i].text.as_str()).is_none() {
                items[*i] = plain.clone();
            }
        }
        items
    }
}

// a layout's `send=` for 按键; [text] one the list's mark holds
fn press_send(text: &str) -> String {
    format!("shortcut:{}", text.chars().next().map(press_key).unwrap_or_default())
}

const FULL: &str = "full";

// whose list Shift makes capitals
fn of_a_letter(id: &KeyId) -> bool {
    id.form() == FULL || id.own_letter().is_some()
}
const LUAN17: &str = "luan17";

/// Whose corner [KeyState::letter_corners] makes the letter.
pub fn on_a_letter(id: &KeyId) -> bool {
    [FULL, LUAN17].contains(&id.form()) && single(id.key()).is_some_and(is_letter)
}

fn of_variables(list: &UserList) -> bool {
    list.marks.iter().any(|(_, m)| *m == ItemMark::Variables)
}

fn rate_of(list: &UserList) -> Rate {
    let marked = list.marks.iter().filter(|(_, m)| *m == ItemMark::Variables);
    marked.map(|(t, _)| TextVariables::rate(t)).max().unwrap_or_default()
}

fn position(items: &[Item], item: &Item) -> Option<usize> {
    items.iter().position(|i| i == item)
}

/// The text's only character, of one UTF-16 unit.
fn single(text: &str) -> Option<char> {
    let mut chars = text.chars();
    chars.next().filter(|c| c.len_utf16() == 1 && chars.next().is_none())
}

/// How many of a user's `items` make the row under the finger: the default `row`'s leading items, or a single ASCII letter
/// or digit; none, all as symbols.
pub(crate) fn leading_row<'a>(row: &[Item], items: impl Iterator<Item = &'a str>) -> usize {
    if row.is_empty() { 0 } else { items.take_while(|t| in_row(row, t)).count() }
}

/// An item that stands in the row where it leads the list.
pub(crate) fn in_row(row: &[Item], text: &str) -> bool {
    row.iter().any(|r| r.text == text) || is_own(text)
}

fn is_own(text: &str) -> bool {
    text.len() == 1 && text.as_bytes()[0].is_ascii_alphanumeric()
}

// Shift shows a lower case list in capitals; "ß" in capitals is "SS": such an item kept as typed
fn upper(item: &str) -> String {
    Some(item.to_uppercase()).filter(|u| len16(u) == len16(item)).unwrap_or_else(|| item.into())
}
