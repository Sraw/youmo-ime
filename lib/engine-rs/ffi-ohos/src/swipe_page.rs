//! 按键字符和快捷键 (Android's `PopupOverridesFragment` and its `ScrollListsCard`) for the HarmonyOS page: board's
//! [SwipePage] with what ArkTS shows of it, a key's dialog and the one list editor open at a time. The page draws and
//! words; every rule is board's.

use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use youmo_board::glide::Ways;
use youmo_board::key_lists::{self, ItemMark, KeyLists};
use youmo_board::key_resolver::{BesideOne, KeyEdit, KeyResolver, KeyState};
use youmo_board::key_slots::now_of;
use youmo_board::menu_editor::{ListEditing, MenuEditor, MenuKey, Toward};
use youmo_board::popup_editor::{self, PopupEditor};
use youmo_board::scroll_list_store;
use youmo_board::shortcut::{self, KeyCommand, MAX_TEXT, clip};
use youmo_board::shortcut_pages::{self, Page};
use youmo_board::swipe_editor::{self, LongPress, ResetAllSays, Step, Stored, SwipePage, function_key};
use youmo_board::swipe_slots::{SwipeOrientation, SwipeSlot, SwipeSlots, Way, label_of};
use youmo_engine::phrase::{Now, TextVariables};
use youmo_scene::json::env_json::AT;
use youmo_scene::keys::default_marks;
use youmo_scene::keys::scroll_defaults::{self, ScrollItem};
use youmo_scene::keys::{DefaultList, FUNCTION, KeyId, key_defaults, nine_one};
use youmo_scene::rules::key_marks::{self, At, settled};
use youmo_scene::wire::{LayoutText, layout_nodes, with_layout};

/// The settings the page edits, as stored: `lists` None where `key_lists` is not; `up_at`/`down_at` by
/// `KeyMarkPosition`'s names.
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(object))]
#[derive(Clone, Debug, PartialEq)]
pub struct SwipeStored {
    pub swipes: String,
    pub lists: Option<String>,
    pub up: bool,
    pub down: bool,
    pub up_at: String,
    pub down_at: String,
    pub scroll: String,
    pub pet: String,
    /// 左滑, 右滑 as they take effect (`Ways::effective`) and their marks' places, for the keys drawn: read, handed back
    /// as given. None: off, `Left`, `Right`.
    pub left: Option<bool>,
    pub right: Option<bool>,
    pub left_at: Option<String>,
    pub right_at: Option<String>,
}

/// One way's slot: `kind` first, text, command, press or empty; `label` blank for none; `command` a `KeyCommand` key;
/// `key` the character 按键 taps the key of.
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(object))]
#[derive(Clone, Debug, PartialEq, Default)]
pub struct SwipeSlotData {
    pub kind: String,
    pub text: String,
    pub variables: bool,
    pub label: String,
    pub command: String,
    pub as_text: bool,
    pub key: String,
}

/// A key on a tab: `slot_key` its swipes' name, `long_press` its list's key (blank for none) on `board`; `elsewhere`
/// drawn here but edited on the function keys' tab; `hint` its long press's first where not its label; `shared` the
/// form of another tab with the same key (a layout's tab only; blank for none).
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(object))]
#[derive(Clone, Debug, PartialEq)]
pub struct SwipeKey {
    pub label: String,
    pub name: String,
    pub slot_key: String,
    pub long_press: String,
    pub board: String,
    pub elsewhere: bool,
    pub marked: bool,
    pub off: bool,
    pub hint: String,
    pub up: SwipeSlotData,
    pub down: SwipeSlotData,
    /// A character key's left and right (empty for another key); `sideways` whether it has them.
    pub left: SwipeSlotData,
    pub right: SwipeSlotData,
    pub sideways: bool,
    pub shared: String,
}

/// A tab: `form` as board's `shortcut_pages` names it; `title` a layout's name (blank for the app's tabs); `edited`
/// keys changed.
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(object))]
#[derive(Clone, Debug, PartialEq)]
pub struct SwipeTab {
    pub form: String,
    pub title: String,
    pub rows: Vec<Vec<SwipeKey>>,
    pub left_aligned: bool,
    pub edited: u32,
    /// A letters layout of the user's.
    pub letters: bool,
}

/// A key's dialog as it opens: `list` blank where the key has no long press here, `newer` where a later version's
/// lists are read-only, `edit` where the editor is open on it.
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(object))]
#[derive(Clone, Debug, PartialEq)]
pub struct SwipeKeyOpen {
    pub up: SwipeSlotData,
    pub down: SwipeSlotData,
    /// A character key's left and right (empty for another key); `sideways` whether it has them.
    pub left: SwipeSlotData,
    pub right: SwipeSlotData,
    pub sideways: bool,
    pub list: String,
    pub off: bool,
    pub can_reset: bool,
}

/// An item of a list editor or a scroll list: `command` a `KeyCommand` key (`text` blank then), `mark` `v` (使用变量),
/// `r` (不转中文标点) or blank.
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(object))]
#[derive(Clone, Debug, PartialEq)]
pub struct SwipeItem {
    pub text: String,
    pub command: String,
    pub mark: String,
}

/// The long press being edited where it pops up, in px of the page: `rows` from the bottom, each place's item, -1 empty;
/// each item's row from the top and its place in it from the left, from 1.
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(object))]
#[derive(Clone, Debug, PartialEq)]
pub struct SwipeMenuGrid {
    pub left: i32,
    pub top: i32,
    pub rows: Vec<Vec<i32>>,
    pub item_rows: Vec<u32>,
    pub item_places: Vec<u32>,
}

/// The open editor: `first`, `selected` and `under` (what letting go of the long press at once types, the first or with none
/// the one it opens on) indexes, -1 for none; which buttons act.
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(object))]
#[derive(Clone, Debug, PartialEq)]
pub struct SwipeEditorState {
    pub items: Vec<SwipeItem>,
    pub first: i32,
    pub under: i32,
    pub selected: i32,
    pub can_make_first: bool,
    pub can_left: bool,
    pub can_right: bool,
    pub can_delete: bool,
    pub can_variables: bool,
    pub can_as_is: bool,
    pub can_press: bool,
    pub max: u32,
}

/// What 添加 did: `code` the key code refused, `long` the item longer than one may be (nothing added for either), `full`
/// some did not fit.
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(object))]
#[derive(Clone, Debug, PartialEq)]
pub struct SwipeAdded {
    pub code: String,
    pub long: String,
    pub full: bool,
}

/// A command group's key (`edit`, `cursor`, `panel`, `keyboard`, `switch`, `stroke`) and its commands' keys.
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(object))]
#[derive(Clone, Debug, PartialEq)]
pub struct SwipeCommandGroup {
    pub group: String,
    pub commands: Vec<String>,
}

/// A scroll list's row: `set` where changed.
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(object))]
#[derive(Clone, Debug, PartialEq)]
pub struct SwipeScrollRow {
    pub id: String,
    pub set: bool,
    pub items: Vec<SwipeItem>,
}

/// A text's 使用变量 (TextVariableHelp): what it types at the clock, and each part that is not filled in (`dropped`:
/// an unknown name, gone; else a `$` typed as is).
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(object))]
#[derive(Clone, Debug, PartialEq)]
pub struct SwipeVariables {
    pub now: String,
    pub problems: Vec<SwipeVariableProblem>,
}

#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(object))]
#[derive(Clone, Debug, PartialEq)]
pub struct SwipeVariableProblem {
    pub written: String,
    pub dropped: bool,
}

/// [text] at `clock` (yyyyMMddHHmmss, local); `item`: a long press's item, read as it is stored (one line, trimmed).
pub fn variables_now(text: &str, clock: i64, item: bool) -> SwipeVariables {
    let template = if item { popup_editor::template(text) } else { text.to_string() };
    SwipeVariables {
        now: TextVariables::expand(&template, &now_of(clock)),
        problems: TextVariables::problems(&template)
            .into_iter()
            .map(|p| SwipeVariableProblem { written: p.written, dropped: p.dropped })
            .collect(),
    }
}

/// One of 滑动图标位置's nine places: `way` the index (up, down, left, right) of the way on that has it, -1 for none.
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(object))]
#[derive(Clone, Debug, PartialEq)]
pub struct MarkPlace {
    pub position: String,
    pub way: i32,
}

/// `on`: up, down, left, right on; `positions`: their `swipe_*_position` values, in that order.
pub fn mark_places(on: &[bool], positions: &[String]) -> Vec<MarkPlace> {
    let places = key_marks::mark_places_stored(on, positions);
    places.into_iter().map(|(position, way)| MarkPlace { position: position.into(), way }).collect()
}

pub(crate) fn at_of(name: &str, default: At) -> At {
    key_marks::stored_at(name).unwrap_or(default)
}

fn name_of(at: At) -> String {
    key_marks::stored_name(at).into()
}

impl SwipeStored {
    // a position not read is the default (AppPrefs'), written only where an action moves it
    fn board(&self) -> Stored {
        Stored {
            swipes: self.swipes.clone(),
            lists: self.lists.clone(),
            up: self.up,
            down: self.down,
            up_at: at_of(&self.up_at, At::SYMBOL_DEFAULT),
            down_at: at_of(&self.down_at, At::SHORTCUT_DEFAULT),
            scroll: self.scroll.clone(),
            pet: self.pet.clone(),
        }
    }

    fn of(s: &Stored, sides: &Sides) -> Self {
        SwipeStored {
            swipes: s.swipes.clone(),
            lists: s.lists.clone(),
            up: s.up,
            down: s.down,
            up_at: name_of(s.up_at),
            down_at: name_of(s.down_at),
            scroll: s.scroll.clone(),
            pet: s.pet.clone(),
            left: sides.left,
            right: sides.right,
            left_at: sides.left_at.clone(),
            right_at: sides.right_at.clone(),
        }
    }
}

impl SwipeSlotData {
    fn of(slot: &SwipeSlot) -> Self {
        let kind = |k: &str| SwipeSlotData { kind: k.into(), ..Default::default() };
        match slot {
            SwipeSlot::First => kind("first"),
            SwipeSlot::Empty => kind("empty"),
            SwipeSlot::Text { text, variables, label } => SwipeSlotData {
                text: text.clone(),
                variables: *variables,
                label: label.clone().unwrap_or_default(),
                ..kind("text")
            },
            SwipeSlot::Press(c) => SwipeSlotData { key: c.to_string(), ..kind("press") },
            SwipeSlot::Command { command, as_text, label } => SwipeSlotData {
                command: command.key().into(),
                as_text: *as_text,
                label: label.clone().unwrap_or_default(),
                ..kind("command")
            },
        }
    }

    /// None for an empty text or an unknown command: nothing saved then.
    fn slot(&self) -> Option<SwipeSlot> {
        match self.kind.as_str() {
            "first" => Some(SwipeSlot::First),
            "empty" => Some(SwipeSlot::Empty),
            "text" if !self.text.is_empty() => {
                Some(SwipeSlot::text(clip(&self.text, MAX_TEXT).into(), self.variables, label_of(&self.label)))
            }
            "press" if key_lists::can_press(&self.key) => self.key.chars().next().map(SwipeSlot::Press),
            "command" => KeyCommand::of_key(&self.command).map(|command| SwipeSlot::Command {
                command,
                as_text: self.as_text,
                // by the tick, as Android's: a label kept for a command that is not drawn as text is none
                label: if self.as_text { label_of(&self.label) } else { None },
            }),
            _ => None,
        }
    }
}

/// The app's boards a tab's key's long press is read from (KeyCaps' BOARDS), by HarmonyOS's scene file names.
fn board_of(form: &str, function: Option<&str>) -> &'static str {
    match function {
        Some("retype" | "zero") => "nine",
        Some("separator") => "k14",
        Some(_) => "qwerty",
        None => match form {
            "t9" => "nine",
            "g14" => "k14",
            "g18" => "k18",
            "zy9" => "zhuyin-nine",
            "zyfull" => "zhuyin",
            "num" => "number",
            _ => "qwerty",
        },
    }
}

/// Which marks the punctuation table converts (`PopupItemMarks.convertible`): what 不转中文标点 applies to.
static CONVERTIBLE: LazyLock<HashSet<String>> = LazyLock::new(|| {
    include_str!("../../../../app/src/main/host-assets/pkgdata/punctuation/punc.mb.zh_CN")
        .lines()
        .filter_map(|l| l.split_whitespace().next().map(String::from))
        .collect()
});

/// Private-use code points (双拼's 18 keys) said as U+F8C1: most fonts draw them blank.
fn shown_code(code: &str) -> String {
    match code.chars().next() {
        Some(c) if ('\u{E000}'..='\u{F8FF}').contains(&c) => format!("U+{:04X}", c as u32),
        _ => code.into(),
    }
}

struct Editing {
    editor: ListEditing,
    /// A key's long press: its id, how it started and its default.
    key: Option<(KeyId, KeyEdit, Option<DefaultList>)>,
    /// A scroll list's id.
    scroll: Option<String>,
}

impl Editing {
    fn long_press(&self) -> Option<LongPress<'_>> {
        let (id, start, default) = self.key.as_ref()?;
        Some(LongPress { id: id.clone(), start, editor: self.editor.editor(), default: default.as_ref() })
    }
}

/// [SwipeStored]'s left and right, as given.
#[derive(Clone, Debug, Default)]
struct Sides {
    left: Option<bool>,
    right: Option<bool>,
    left_at: Option<String>,
    right_at: Option<String>,
}

pub struct SwipeDoor {
    page: SwipePage,
    sides: Sides,
    /// The app's boards by scene file name, and each layout tab's by its form.
    layouts: HashMap<String, LayoutText>,
    /// A tab of each layout given that has character keys (乱序17's, 笔画's, the user's in use).
    own: Vec<Page>,
    editing: Option<Editing>,
}

impl SwipeDoor {
    /// `layouts`: the boards by scene file name, each with the fragments it includes.
    /// `tabs`: a layout's id, its name and itself, in the tabs' order (PopupOverridesFragment's layoutPages).
    pub fn open(
        stored: &SwipeStored,
        step: Option<Step>,
        mut layouts: HashMap<String, LayoutText>,
        tabs: Vec<(String, String, LayoutText)>,
    ) -> Self {
        let mut own = Vec::new();
        for (id, name, text) in tabs {
            let page = with_layout(&text, |l, f| shortcut_pages::of(&id, &name, l, f));
            if let Some(page) = page.filter(|p| !p.rows.is_empty() && !layouts.contains_key(&p.form)) {
                layouts.insert(page.form.clone(), text);
                own.push(page);
            }
        }
        let sides = Sides {
            left: stored.left,
            right: stored.right,
            left_at: stored.left_at.clone(),
            right_at: stored.right_at.clone(),
        };
        SwipeDoor { page: SwipePage::open(stored.board(), step), sides, layouts, own, editing: None }
    }

    pub fn step(&self) -> Option<Step> {
        self.page.undo_step().cloned()
    }

    pub fn stored(&self) -> SwipeStored {
        SwipeStored::of(self.page.stored(), &self.sides)
    }

    // board's KeyCaps.resolver: the user's lists and slots over the board's keys, 双拼's `;` on the 18 keys' L
    fn resolver(&self, board: &str) -> Option<KeyResolver> {
        // the editor shows a variable's text, never its value
        let clock = || Now { year: 1970, month: 1, day: 1, weekday: 4, hour: 0, minute: 0, second: 0 };
        self.resolver_at(board, Box::new(clock), self.page.slots(), self.page.lists())
    }

    fn resolver_at(
        &self,
        board: &str,
        clock: Box<dyn Fn() -> Now + Send>,
        slots: SwipeSlots,
        lists: KeyLists,
    ) -> Option<KeyResolver> {
        let (variant, nodes) = layout_nodes(self.layouts.get(board)?)?;
        let variant = youmo_scene::keys::KeyboardVariant { semicolon: true, ..variant };
        Some(KeyResolver::new(variant, lists, slots, nodes, clock))
    }

    /// The env's `marks` for `board`'s scene, its keys' corners as the page's lists and swipes make them (KeyCaps.onBoard):
    /// the ways as switched on and placed, a mark as
    /// `punctuation` has it typed (none in English), a variable as at `clock` (yyyyMMddHHmmss, local); None where it does not read.
    pub fn marks(&self, board: &str, clock: i64, punctuation: HashMap<String, String>) -> Option<String> {
        self.marks_of(board, clock, punctuation, self.page.slots(), self.page.lists())
    }

    /// [Self::marks] with the long press being edited as it is now.
    pub fn marks_editing(&self, board: &str, clock: i64, punctuation: HashMap<String, String>) -> Option<String> {
        let lists = self.editing.as_ref().and_then(|e| e.long_press()?.lists(self.page.lists()));
        self.marks_of(board, clock, punctuation, self.page.slots(), lists.unwrap_or_else(|| self.page.lists()))
    }

    /// [Self::marks] with `slot_key`'s ways as the key dialog holds them, not yet saved (PopupOverridesFragment.notes'
    /// peek), so it can tell as they are typed how they are drawn; None also where one of them is no slot yet.
    pub fn marks_trying(
        &self,
        board: &str,
        clock: i64,
        punctuation: HashMap<String, String>,
        slot_key: &str,
        up: &SwipeSlotData,
        down: &SwipeSlotData,
    ) -> Option<String> {
        let mut slots = self.page.slots();
        slots.set(slot_key, true, up.slot()?);
        slots.set(slot_key, false, down.slot()?);
        self.marks_of(board, clock, punctuation, slots, self.page.lists())
    }

    /// Whether the key's up or down is the user's, not the preset's: what is told of how it is drawn is of those alone.
    pub fn is_set(&self, slot_key: &str, up: bool) -> bool {
        self.page.slots().is_set(slot_key, up)
    }

    /// [Self::is_set] of each, up first, with the two as the key dialog holds them; none set where one is no slot yet.
    pub fn would_set(&self, slot_key: &str, up: &SwipeSlotData, down: &SwipeSlotData) -> Vec<bool> {
        let (Some(up), Some(down)) = (up.slot(), down.slot()) else { return vec![false, false] };
        let mut slots = self.page.slots();
        slots.set(slot_key, true, up);
        slots.set(slot_key, false, down);
        vec![slots.is_set(slot_key, true), slots.is_set(slot_key, false)]
    }

    fn marks_of(
        &self,
        board: &str,
        clock: i64,
        punctuation: HashMap<String, String>,
        slots: SwipeSlots,
        lists: KeyLists,
    ) -> Option<String> {
        let mut r = self.resolver_at(board, Box::new(move || now_of(clock)), slots, lists)?;
        let s = self.page.stored();
        let sides = &self.sides;
        let state = KeyState {
            punctuation: std::sync::Arc::new(punctuation.into_iter().collect()),
            ways: Ways {
                up: s.up,
                down: s.down,
                left: sides.left.unwrap_or(false),
                right: sides.right.unwrap_or(false),
            },
            spots: settled(s.up_at, s.down_at),
            side_spots: (
                at_of(sides.left_at.as_deref().unwrap_or_default(), At::Left),
                at_of(sides.right_at.as_deref().unwrap_or_default(), At::Right),
            ),
            command_texts: std::sync::Arc::new(KeyCommand::marks()),
            beside_one: BesideOne { lists: s.scroll.as_str().into(), ..BesideOne::default() },
            ..KeyState::default()
        };
        let m = r.marks(&state);
        let at = |a: At| AT.iter().find(|p| p.1 == a).map_or("none", |p| p.0);
        let shortcuts = default_marks::json(&m.shortcuts);
        let quoted = |t: &[String]| t.iter().map(|n| default_marks::quote(n)).collect::<Vec<_>>().join(", ");
        Some(format!(
            "{}, \"upAt\": \"{}\", \"downAt\": \"{}\", \"leftAt\": \"{}\", \"rightAt\": \"{}\", \"upOn\": {}, \"downOn\": {}, \"leftOn\": {}, \"rightOn\": {}, \"firstUp\": {}, \"charShortcuts\": {}, \"user\": [{}], \"nineOne\": [{}]}}",
            shortcuts.trim_end().strip_suffix('}')?,
            at(m.up_at),
            at(m.down_at),
            at(m.left_at),
            at(m.right_at),
            m.up_on,
            m.down_on,
            m.left_on,
            m.right_on,
            m.first_up,
            m.char_shortcuts,
            quoted(&m.user),
            quoted(&m.nine_one)
        ))
    }

    pub fn tabs(&self) -> Vec<SwipeTab> {
        let slots = self.page.slots();
        let lists = self.page.lists();
        let mut resolvers: HashMap<String, Option<KeyResolver>> = HashMap::new();
        let pages = shortcut_pages::all(&self.own);
        pages
            .iter()
            .map(|page| {
                let function = page.form == FUNCTION;
                let rows = page
                    .rows
                    .iter()
                    .map(|row| {
                        let keys = if function { &row[..1] } else { &row[..] };
                        keys.iter().map(|k| self.key(page, k, &pages, &slots, &lists, &mut resolvers)).collect()
                    })
                    .collect();
                SwipeTab {
                    form: page.form.clone(),
                    title: page.title.clone().unwrap_or_default(),
                    rows,
                    left_aligned: page.left_aligned,
                    edited: shortcut_pages::edited(page, &slots, &lists) as u32,
                    letters: page.letters,
                }
            })
            .collect()
    }

    fn key(
        &self,
        page: &Page,
        key: &shortcut_pages::Key,
        pages: &[Page],
        slots: &youmo_board::swipe_slots::SwipeSlots,
        lists: &key_lists::KeyLists,
        resolvers: &mut HashMap<String, Option<KeyResolver>>,
    ) -> SwipeKey {
        let function = page.form == FUNCTION;
        let (slot_key, label) = if function {
            (function_key(&key.label), key.label.clone())
        } else if page.form == "full" {
            (key.name.clone(), key.label.to_lowercase())
        } else {
            (key.name.clone(), key.label.clone())
        };
        let elsewhere = page.elsewhere(key);
        let long_press = if elsewhere {
            None
        } else if !function {
            Some(KeyId::of(&key.name))
        } else {
            key_defaults::function(&key.label).map(|_| KeyId::function(&key.label))
        };
        // a layout's key whose name an app tab has too is the app's key, on the app's board (longPressOf)
        let shared = page.layout().and_then(|_| shortcut_pages::shared_with(page, &key.name, pages));
        let board = if function {
            board_of(&page.form, Some(&key.label)).to_string()
        } else if page.layout().is_some() && shared.is_none_or(|s| s.layout().is_some()) {
            page.form.clone()
        } else {
            board_of(KeyId::of(&key.name).form(), None).to_string()
        };
        let set = long_press.as_ref().and_then(|id| lists.get(id));
        let first = long_press.as_ref().and_then(|id| {
            let r = resolvers.entry(board.clone()).or_insert_with(|| self.resolver(&board));
            r.as_mut().and_then(|r| r.edit(id).first)
        });
        SwipeKey {
            label: label.clone(),
            name: key.name.clone(),
            marked: !elsewhere && (Way::ALL.into_iter().any(|w| slots.is_set_way(&slot_key, w)) || set.is_some()),
            off: set.is_some_and(|l| l.off),
            hint: first.filter(|f| *f != label).unwrap_or_default(),
            up: SwipeSlotData::of(&slots.resolve(&slot_key, true)),
            down: SwipeSlotData::of(&slots.resolve(&slot_key, false)),
            left: SwipeSlotData::of(&slots.resolve_way(&slot_key, Way::Left)),
            right: SwipeSlotData::of(&slots.resolve_way(&slot_key, Way::Right)),
            sideways: !elsewhere && swipe_editor::sideways(&slot_key),
            long_press: long_press.map(|id| id.0).unwrap_or_default(),
            board,
            elsewhere,
            slot_key,
            shared: shared.map(|s| s.form.clone()).unwrap_or_default(),
        }
    }

    /// Where in [tabs] the key `name` is opened from the keyboard: its tab, row and place there ([shortcut_pages::place_of]).
    pub fn place_of(&self, name: &str, layout: Option<&str>) -> Option<Vec<u32>> {
        let (tab, row, key) = shortcut_pages::place_of(&shortcut_pages::all(&self.own), name, layout)?;
        Some(vec![tab as u32, row as u32, key as u32])
    }

    /// A key's dialog: the editor opened on its long press where it has one to edit.
    pub fn open_key(&mut self, slot_key: &str, long_press: &str, board: &str) -> SwipeKeyOpen {
        let slots = self.page.slots();
        let id = (!long_press.is_empty()).then(|| KeyId::of(long_press));
        self.editing = None;
        let mut list = "";
        let mut off = false;
        if let Some(id) = &id {
            if self.page.lists_newer() {
                list = "newer";
            } else if let Some(mut r) = self.resolver(board) {
                let start = r.edit(id);
                off = start.user.as_ref().is_some_and(|u| u.off);
                let default = r.default_of(id, false);
                let menu = MenuEditor::new(&start, default.as_ref(), key_lists::MAX_ITEMS).centred(nine_one::is(id));
                let editor = ListEditing::Menu(Box::new(menu));
                self.editing = Some(Editing { editor, key: Some((id.clone(), start, default)), scroll: None });
                list = "edit";
            }
        }
        SwipeKeyOpen {
            up: SwipeSlotData::of(&slots.resolve(slot_key, true)),
            down: SwipeSlotData::of(&slots.resolve(slot_key, false)),
            left: SwipeSlotData::of(&slots.resolve_way(slot_key, Way::Left)),
            right: SwipeSlotData::of(&slots.resolve_way(slot_key, Way::Right)),
            sideways: swipe_editor::sideways(slot_key),
            list: list.into(),
            off,
            can_reset: self.page.can_reset_key(slot_key, id.as_ref()),
        }
    }

    /// A scroll list's editor; false where the lists are a later version's.
    pub fn open_scroll(&mut self, id: &str) -> bool {
        self.editing = None;
        if self.page.scroll_lists().newer() {
            return false;
        }
        let (items, marks) = scroll_list_store::editing(&self.page.scroll_items(id));
        let editor = ListEditing::Scroll(PopupEditor::new(&items, None, &marks, scroll_list_store::MAX_ITEMS));
        self.editing = Some(Editing { editor, key: None, scroll: Some(id.into()) });
        true
    }

    pub fn close_editor(&mut self) {
        self.editing = None;
    }

    pub fn editor_state(&self) -> Option<SwipeEditorState> {
        let e = self.editing.as_ref()?;
        let ed = e.editor.editor();
        let can = |toward| ed.selected().is_some_and(|at| e.editor.can_step(at, toward));
        let scroll = e.scroll.as_deref();
        let index = |i: Option<usize>| i.map_or(-1, |i| i as i32);
        Some(SwipeEditorState {
            items: ed.items().iter().map(|t| item_of_editor(t, ed.mark(t))).collect(),
            first: index(ed.first().and_then(|f| ed.items().iter().position(|t| t == f))),
            under: index(e.editor.under()),
            selected: index(ed.selected()),
            can_make_first: e.editor.can_make_first(),
            can_left: can(Toward::Left),
            can_right: can(Toward::Right),
            can_delete: ed.selected().is_some(),
            can_variables: e.editor.can_mark(ItemMark::Variables, &CONVERTIBLE),
            can_as_is: scroll.is_none_or(scroll_list_store::keeps_as_is) && ed.can_mark(ItemMark::AsIs, &CONVERTIBLE),
            can_press: scroll.is_none() && ed.can_mark(ItemMark::Press, &CONVERTIBLE),
            max: if scroll.is_some() { scroll_list_store::MAX_ITEMS } else { key_lists::MAX_ITEMS } as u32,
        })
    }

    fn editor(&mut self) -> Option<&mut ListEditing> {
        self.editing.as_mut().map(|e| &mut e.editor)
    }

    pub fn editor_tap(&mut self, i: u32) {
        if let Some(e) = self.editor() {
            e.tap(i as usize);
        }
    }

    pub fn editor_make_first(&mut self) {
        if let Some(e) = self.editor() {
            e.make_first();
        }
    }

    /// The item changes places with the one next to it `toward` `left`, `right`, `up` or `down`; false where it cannot.
    pub fn editor_step(&mut self, item: u32, toward: &str) -> bool {
        toward_of(toward).is_some_and(|t| self.editor().is_some_and(|e| e.step(item as usize, t)))
    }

    pub fn editor_can_step(&self, item: u32, toward: &str) -> bool {
        toward_of(toward).is_some_and(|t| self.editing.as_ref().is_some_and(|e| e.editor.can_step(item as usize, t)))
    }

    /// An item dragged from `from` and let go on `to`; false where the two cannot change places.
    pub fn editor_drop(&mut self, from: u32, to: u32) -> bool {
        self.editor().is_some_and(|e| e.drop_on(from as usize, to as usize))
    }

    /// How many columns the long press being edited pops up in over `key`, to size its keys by; 0 for none.
    pub fn menu_columns(&mut self, key: &MenuKey) -> u32 {
        self.editor().and_then(ListEditing::menu).map_or(0, |m| m.columns(key) as u32)
    }

    /// What its keys share, and the items as the keyboard sizes its keys by them: 1's as shown, any other's as stored.
    pub fn menu_room(&mut self, key: &MenuKey) -> Option<i32> {
        self.editor()?.menu()?.room(key)
    }

    pub fn menu_shown(&mut self, punctuation: HashMap<String, String>) -> Vec<String> {
        let one = |e: &Editing| matches!(&e.key, Some((id, ..)) if nine_one::is(id));
        let one = self.editing.as_ref().is_some_and(one);
        let punctuation = punctuation.into_iter().filter(|_| one).collect();
        self.editor().and_then(ListEditing::menu).map(|m| m.shown(&punctuation)).unwrap_or_default()
    }

    /// The long press being edited as it pops up over `key`, its keys so wide; [editor_state] after it: a list just added
    /// to or deleted from is put in the order that keeps what was seen.
    pub fn menu_place(&mut self, key: MenuKey, key_width: i32) -> Option<SwipeMenuGrid> {
        let menu = self.editor()?.menu()?;
        let grid = menu.place(key, key_width);
        let spots = (0..menu.editor().items().len()).filter_map(|i| grid.spot(i));
        let (item_rows, item_places) = spots.map(|s| (s.row as u32, s.place as u32)).unzip();
        Some(SwipeMenuGrid { left: grid.left, top: grid.top, rows: grid.rows, item_rows, item_places })
    }

    pub fn editor_delete(&mut self) {
        if let Some(e) = self.editor() {
            e.delete();
        }
    }

    /// `mark` `v` or `r`, on the selected item.
    pub fn editor_toggle(&mut self, mark: &str) {
        if let (Some(m), Some(e)) = (mark_of(mark), self.editor()) {
            e.toggle(m);
        }
    }

    /// What was typed in the field, `mark` as the check boxes by it say (blank for none).
    pub fn editor_add(&mut self, text: &str, mark: &str) -> SwipeAdded {
        if let Some(code) = popup_editor::key_code_in(text) {
            return SwipeAdded { code: shown_code(code), long: String::new(), full: false };
        }
        let mark = mark_of(mark);
        if let Some(long) = self.editing.as_ref().and_then(|e| e.editor.too_long_in(text, mark)) {
            return SwipeAdded { code: String::new(), long: long.into(), full: false };
        }
        let fits = match self.editor() {
            Some(e) => e.add(text, mark, &CONVERTIBLE),
            None => true,
        };
        SwipeAdded { code: String::new(), long: String::new(), full: !fits }
    }

    /// 加命令…'s pick, in a scroll list; false where the list is full.
    pub fn editor_add_command(&mut self, command: &str) -> bool {
        let item = scroll_list_store::editor_item(&ScrollItem::Command(command.into()));
        self.editor().is_none_or(|e| e.add(&item, None, &HashSet::new()))
    }

    /// The key dialog's OK: false where nothing changed or a slot is no slot; `left`, `right` none where the dialog
    /// does not show them.
    pub fn save_key(
        &mut self,
        slot_key: &str,
        up: &SwipeSlotData,
        down: &SwipeSlotData,
        left: Option<&SwipeSlotData>,
        right: Option<&SwipeSlotData>,
    ) -> bool {
        let (Some(up), Some(down)) = (up.slot(), down.slot()) else { return false };
        let side = |s: Option<&SwipeSlotData>| s.map(|d| d.slot().ok_or(())).transpose();
        let (Ok(left), Ok(right)) = (side(left), side(right)) else { return false };
        let editing = self.editing.take();
        let long_press = editing.as_ref().and_then(Editing::long_press);
        let ways = [(Way::Up, Some(up)), (Way::Down, Some(down)), (Way::Left, left), (Way::Right, right)];
        let saved =
            self.page.save_key(slot_key, ways.into_iter().filter_map(|(w, s)| Some((w, s?))).collect(), long_press);
        // refused as too long, the dialog stays open: its long-press edits stay with it for the next OK
        if self.page.too_long() {
            self.editing = editing;
        }
        saved
    }

    /// The scroll lists as `stored` now; the editor open keeps its own.
    pub fn take_scroll(&mut self, stored: &str) {
        self.page.take_scroll(stored);
    }

    /// The scroll list editor's OK: false where the list is empty (OK is not offered) or a later version's.
    pub fn save_scroll(&mut self) -> bool {
        let Some(Editing { editor, scroll: Some(id), .. }) = self.editing.take() else { return false };
        self.page.save_scroll(&id, editor.editor())
    }

    pub fn reset_scroll(&mut self, id: &str) -> bool {
        self.editing = None;
        self.page.reset_scroll(id)
    }

    pub fn scroll_newer(&self) -> bool {
        self.page.scroll_lists().newer()
    }

    pub fn scroll_rows(&self) -> Vec<SwipeScrollRow> {
        let store = self.page.scroll_lists();
        scroll_defaults::IDS
            .iter()
            .map(|id| SwipeScrollRow {
                id: (*id).into(),
                set: store.is_set(id),
                items: store
                    .get(id)
                    .iter()
                    .map(|i| item_of_editor(&scroll_list_store::editor_item(i), scroll_list_store::mark_of(i)))
                    .collect(),
            })
            .collect()
    }

    /// What 加命令… offers, as `KeyCommand` keys.
    pub fn scroll_commands() -> Vec<String> {
        crate::scene::offered_here(scroll_list_store::commands(), None)
    }

    /// What a way's 命令 offers, in `KeyCommand::ALL`'s order; `stored` the way's own as its dialog opened.
    pub fn swipe_commands(stored: Option<&str>) -> Vec<String> {
        crate::scene::offered_here(youmo_board::shortcut::KeyCommand::ALL.into_iter().map(|c| c.0), stored)
    }

    /// [Self::swipe_commands] (or, `scroll`, [Self::scroll_commands]) under their groups, in the order shown.
    pub fn command_groups(scroll: bool, stored: Option<&str>) -> Vec<SwipeCommandGroup> {
        let offered = if scroll { Self::scroll_commands() } else { Self::swipe_commands(stored) };
        let groups = shortcut::grouped(offered.iter().filter_map(|k| KeyCommand::of_key(k)));
        groups
            .into_iter()
            .map(|(g, c)| SwipeCommandGroup {
                group: g.key().into(),
                commands: c.iter().map(|c| c.key().into()).collect(),
            })
            .collect()
    }

    pub fn lists_newer(&self) -> bool {
        self.page.lists_newer()
    }

    pub fn swipes_newer(&self) -> bool {
        self.page.swipes_newer()
    }

    pub fn can_undo(&self) -> bool {
        self.page.can_undo()
    }

    /// The last action was refused: `key_swipes` would have gone past what a backup restores.
    pub fn too_long(&self) -> bool {
        self.page.too_long()
    }

    pub fn undo(&mut self) -> bool {
        self.page.undo()
    }

    /// 预设: `first_up` 上滑长按首选.
    pub fn apply_preset(&mut self, first_up: bool) -> bool {
        self.page.apply_preset(if first_up { SwipeOrientation::FirstUp } else { SwipeOrientation::FirstDown })
    }

    pub fn flip_all(&mut self) -> bool {
        self.page.flip_all()
    }

    pub fn flip(&mut self, keys: &[String]) -> bool {
        self.page.flip(&refs(keys))
    }

    /// 设为长按首选 (`first`) or 设为空; `way` 1 上滑, 0 下滑, else all four.
    pub fn set_all(&mut self, keys: &[String], way: i32, first: bool) -> bool {
        let up = match way {
            1 => Some(true),
            0 => Some(false),
            _ => None,
        };
        self.page.set_all(&refs(keys), up, if first { &SwipeSlot::First } else { &SwipeSlot::Empty })
    }

    pub fn reset_keys(&mut self, keys: &[String]) -> bool {
        self.page.reset_keys(&refs(keys))
    }

    pub fn reset_key(&mut self, slot_key: &str, long_press: &str) -> bool {
        self.editing = None;
        let id = (!long_press.is_empty()).then(|| KeyId::of(long_press));
        self.page.reset_key(slot_key, id.as_ref())
    }

    pub fn can_reset_all(&self) -> bool {
        self.page.can_reset_all()
    }

    /// `all`, `scroll` (a later version's long presses left) or `press` (a later version's scroll lists left).
    pub fn reset_all_says(&self) -> String {
        match self.page.reset_all_says() {
            ResetAllSays::All => "all",
            ResetAllSays::ScrollLists => "scroll",
            ResetAllSays::LongPresses => "press",
        }
        .into()
    }

    pub fn reset_all(&mut self) -> bool {
        self.page.reset_all()
    }
}

fn refs(keys: &[String]) -> Vec<&str> {
    keys.iter().map(String::as_str).collect()
}

fn toward_of(name: &str) -> Option<Toward> {
    match name {
        "left" => Some(Toward::Left),
        "right" => Some(Toward::Right),
        "up" => Some(Toward::Up),
        "down" => Some(Toward::Down),
        _ => None,
    }
}

fn mark_of(mark: &str) -> Option<ItemMark> {
    ItemMark::ALL.into_iter().find(|m| m.letter().to_string() == mark)
}

fn item_of_editor(text: &str, mark: Option<ItemMark>) -> SwipeItem {
    let command = scroll_list_store::command_in(text);
    SwipeItem {
        text: if command.is_some() { String::new() } else { text.into() },
        command: command.unwrap_or_default().into(),
        mark: mark.map(|m| m.letter().to_string()).unwrap_or_default(),
    }
}

#[cfg(test)]
#[path = "swipe_page_tests.rs"]
mod tests;
