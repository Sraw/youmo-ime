//! 按键字符和快捷键 for the app: board's [SwipePage] (Android's `PopupOverridesFragment` without its views), its keys'
//! long-press lists edited through [PopupEditor], each key's built-in list from the built-in board it is on.

use crate::panics::calm;
use crate::touch_door::{DONE, TouchBox};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, MutexGuard};
use youmo_board::key_lists::{ItemMark, KeyLists, can_press};
use youmo_board::key_resolver::{KeyEdit, KeyResolver};
use youmo_board::menu_editor::{ListEditing, MenuEditor, MenuKey, Toward};
use youmo_board::pet_stores::Gesture;
use youmo_board::popup_editor::{PopupEditor, key_code_in};
use youmo_board::popup_layout::PopupKeysSize;
use youmo_board::scroll_list_store::{self, MAX_ITEMS};
use youmo_board::shortcut::{self, Group, KeyCommand, offers_press, press_keys};
use youmo_board::shortcut_pages;
use youmo_board::swipe_editor::{self, LongPress, ResetAllSays, Step, Stored, SwipePage};
use youmo_board::swipe_fates;
use youmo_board::swipe_slots::{SwipeOrientation, SwipeSlot, SwipeSlots, Way};
use youmo_engine::phrase::{Now, TextVariables};
use youmo_scene::built_in;
use youmo_scene::keys::scroll_defaults::ScrollItem;
use youmo_scene::keys::{DefaultList, FUNCTION, KeyId, KeyboardVariant, key_defaults};
use youmo_scene::layout::{check, user};
use youmo_scene::rules::key_marks::{self, At};
use youmo_scene::scene::MarkFate;
use youmo_scene::wire::{self, LayoutText};

/// The settings the page edits, by their keys: `key_swipes`, `key_lists` (none where not stored), `swipe_up`,
/// `swipe_down`, `swipe_up_position`, `swipe_down_position`, `scroll_lists`, `pet_actions`.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct SwipeSettings {
    pub swipes: String,
    pub lists: Option<String>,
    pub up: bool,
    pub down: bool,
    pub up_at: String,
    pub down_at: String,
    pub scroll: String,
    pub pet: String,
}

/// One way of a key: `kind` first (长按首选), text, command (`command` its stored key), press (`key` the character of the
/// key tapped), or empty.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct SwipeWay {
    pub kind: String,
    pub text: String,
    pub variables: bool,
    pub command: String,
    pub key: String,
    pub as_text: bool,
    pub label: Option<String>,
}

/// A key as the page draws it: `marked` changed, `long_off` its long press off, `elsewhere` edited on the function
/// keys' tab, `hint` its long press's first where that is not its label.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct SwipeCap {
    pub label: String,
    pub slot_key: String,
    pub marked: bool,
    pub long_off: bool,
    pub elsewhere: bool,
    pub hint: String,
    pub up: SwipeWay,
    pub down: SwipeWay,
    pub left: SwipeWay,
    pub right: SwipeWay,
    /// A character key: it has a left and a right swipe.
    pub sideways: bool,
}

/// A tab: `form` names it (full, t9, g14, g18, zy9, zyfull, num, fn); `edited` keys changed; `keys` what 全选 takes.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct SwipeTab {
    pub form: String,
    /// A layout's name; "" for the app's tabs.
    pub title: String,
    pub rows: Vec<Vec<SwipeCap>>,
    pub left_aligned: bool,
    pub edited: u32,
    pub keys: Vec<String>,
}

/// A scroll list's row: `set` changed from the built-in one.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ScrollRow {
    pub id: String,
    pub count: u32,
    pub set: bool,
    pub keeps_as_is: bool,
}

/// An item of an editor: `mark` "v" (使用变量), "r" (不转中文标点) or "k" (按键), `command` the stored key of a scroll list's
/// command.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ListItem {
    pub text: String,
    pub first: bool,
    pub mark: Option<String>,
    pub command: Option<String>,
}

/// The step 撤销 takes back, kept past the page.
#[derive(uniffi::Object)]
pub struct SwipeUndo(Step);

fn at_of(name: &str, default: At) -> At {
    key_marks::stored_at(name).unwrap_or(default)
}

fn at_name(at: At) -> String {
    format!("{at:?}")
}

fn stored(s: SwipeSettings) -> Stored {
    Stored {
        swipes: s.swipes,
        lists: s.lists,
        up: s.up,
        down: s.down,
        up_at: at_of(&s.up_at, At::TopRight),
        down_at: at_of(&s.down_at, At::TopLeft),
        scroll: s.scroll,
        pet: s.pet,
    }
}

fn settings(s: &Stored) -> SwipeSettings {
    SwipeSettings {
        swipes: s.swipes.clone(),
        lists: s.lists.clone(),
        up: s.up,
        down: s.down,
        up_at: at_name(s.up_at),
        down_at: at_name(s.down_at),
        scroll: s.scroll.clone(),
        pet: s.pet.clone(),
    }
}

fn way(slot: &SwipeSlot) -> SwipeWay {
    let blank = |kind: &str| SwipeWay {
        kind: kind.into(),
        text: String::new(),
        variables: false,
        command: String::new(),
        key: "a".into(),
        as_text: false,
        label: None,
    };
    match slot {
        SwipeSlot::First => blank("first"),
        SwipeSlot::Empty => blank("empty"),
        SwipeSlot::Text { text, variables, label } => {
            SwipeWay { text: text.clone(), variables: *variables, label: label.clone(), ..blank("text") }
        }
        SwipeSlot::Press(c) => SwipeWay { key: c.to_string(), ..blank("press") },
        SwipeSlot::Command { command, as_text, label } => {
            SwipeWay { command: command.key().into(), as_text: *as_text, label: label.clone(), ..blank("command") }
        }
    }
}

// what the dialog's way holds; a text left blank or a command not known is empty
fn slot(w: &SwipeWay) -> SwipeSlot {
    let label = w.label.as_deref().and_then(youmo_board::swipe_slots::label_of);
    match w.kind.as_str() {
        "first" => SwipeSlot::First,
        "text" if !w.text.trim().is_empty() => SwipeSlot::text(w.text.clone(), w.variables, label),
        "press" if can_press(&w.key) => w.key.chars().next().map_or(SwipeSlot::Empty, SwipeSlot::Press),
        "command" => match KeyCommand::of_key(&w.command) {
            Some(command) => SwipeSlot::Command { command, as_text: w.as_text, label },
            None => SwipeSlot::Empty,
        },
        _ => SwipeSlot::Empty,
    }
}

/// One of 滑动图标位置's nine places: `way` the index (up, down, left, right) of the way on that has it, -1 for none.
#[derive(uniffi::Record)]
pub struct MarkPlace {
    pub position: String,
    pub way: i32,
}

/// `on`: up, down, left, right on; `positions`: their `swipe_*_position` values, in that order.
#[uniffi::export]
pub fn mark_places(on: Vec<bool>, positions: Vec<String>) -> Vec<MarkPlace> {
    let places = key_marks::mark_places_stored(&on, &positions);
    places.into_iter().map(|(position, way)| MarkPlace { position: position.into(), way }).collect()
}

// those done here, and the one `stored`: another platform's is kept, and shown as what it is
fn offered_here(commands: impl IntoIterator<Item = KeyCommand>, stored: Option<&str>) -> Vec<String> {
    let commands = commands.into_iter().filter(|c| DONE.contains(c) || Some(c.key()) == stored);
    commands.map(|c| c.key().to_string()).collect()
}

/// Every command a way can run, by its stored key, in the order offered; `stored` the way's own.
#[uniffi::export]
pub fn swipe_commands(stored: Option<String>) -> Vec<String> {
    offered_here(KeyCommand::ALL.into_iter().map(|c| c.0), stored.as_deref())
}

/// The commands a scroll list's 加命令… offers.
fn scroll_commands() -> Vec<String> {
    offered_here(scroll_list_store::commands(), None)
}

/// A group of commands: its key (`edit`, `cursor`, `panel`, `keyboard`, `switch`, `stroke`) and theirs, in the order
/// offered.
#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct CommandGroup {
    pub group: String,
    pub commands: Vec<String>,
}

/// Of a command its key and name, or of a group of them.
#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct CommandName {
    pub key: String,
    pub name: String,
}

/// Every command there is, those not done here too.
#[uniffi::export]
pub fn command_names() -> Vec<CommandName> {
    calm(Vec::new, || KeyCommand::ALL.iter().map(|c| CommandName { key: c.1.into(), name: c.3.into() }).collect())
}

#[uniffi::export]
pub fn command_group_names() -> Vec<CommandName> {
    calm(Vec::new, || Group::ALL.iter().map(|g| CommandName { key: g.key().into(), name: g.name().into() }).collect())
}

pub(crate) fn groups_of(keys: Vec<String>) -> Vec<CommandGroup> {
    let commands = keys.iter().filter_map(|k| KeyCommand::of_key(k));
    let groups = shortcut::grouped(commands);
    groups
        .into_iter()
        .map(|(g, c)| CommandGroup { group: g.key().into(), commands: c.into_iter().map(|c| c.key().into()).collect() })
        .collect()
}

/// [swipe_commands] under their groups, in the order shown.
#[uniffi::export]
pub fn swipe_command_groups(stored: Option<String>) -> Vec<CommandGroup> {
    groups_of(swipe_commands(stored))
}

/// [scroll_commands] under their groups, in the order shown.
#[uniffi::export]
pub fn scroll_command_groups() -> Vec<CommandGroup> {
    groups_of(scroll_commands())
}

// the marks fcitx's Chinese punctuation turns (punc.mb.zh_CN): an item of one may be kept as it is
fn punctuation_keys() -> HashSet<String> {
    ",.?!:;'\"()<>[]{}\\^_$~".chars().map(String::from).collect()
}

/// The built-in board a key's long press is read on (`KeyCaps.defaultBoard`).
fn board_of(id: &KeyId) -> &'static str {
    if id.is_function() {
        return match id.key() {
            "retype" | "zero" => "nine",
            "separator" => "k14",
            _ => "qwerty",
        };
    }
    match id.form() {
        "t9" => "nine",
        "g14" => "k14",
        "g18" => "k18",
        "zy9" => "zhuyin-nine",
        "zyfull" => "zhuyin",
        "num" => "number",
        "luan17" => "luan17",
        "stroke" => "stroke",
        _ => "qwerty",
    }
}

/// [board_of] a key's list, for the editor to draw it over; none for a key without one.
#[uniffi::export]
pub fn long_press_board(slot_key: String) -> Option<String> {
    long_press_id(&slot_key).map(|id| board_of(&id).to_string())
}

// a user's layout's tab, its keys the names it gives them
struct Own {
    page: shortcut_pages::Page,
    text: String,
}

fn built_in_page(id: &str) -> Option<Own> {
    let name = match id {
        "luan17" => "乱序17",
        "stroke" => "笔画",
        _ => return None,
    };
    let text = built_in::layout(id)?;
    let read = LayoutText::new(text.into(), Default::default());
    let page = wire::with_layout(&read, |held, f| shortcut_pages::of(id, name, held, f))?;
    Some(Own { page, text: text.into() })
}

fn own_pages(boards: &[String], layouts: &[String]) -> Vec<Own> {
    let mut out: Vec<Own> = boards.iter().filter_map(|id| built_in_page(id)).collect();
    for text in layouts {
        let Some(l) = user::read(text) else { continue };
        let page = wire::with_layout(&LayoutText::user(text.clone()), |held, f| {
            shortcut_pages::of(&l.id, &user::name(&l), held, f)
        });
        if let Some(page) = page.filter(|p| !p.rows.is_empty() && out.iter().all(|o| o.page.form != p.form)) {
            out.push(Own { page, text: text.clone() });
        }
    }
    out
}

/// The layout a key's long press is read on: the user's with a key of the name, else [board_of]'s.
#[derive(Clone, Copy, PartialEq)]
enum Board<'a> {
    BuiltIn(&'static str),
    Own(&'a str),
}

fn board_in<'a>(own: &'a [Own], id: &KeyId) -> Board<'a> {
    let of = own.iter().find(|o| !id.is_function() && o.page.names().any(|n| n == id.0));
    // a layout's key of the app's name is the app's
    of.filter(|_| !check::NAME_PREFIXES.contains(&id.form()))
        .map_or_else(|| Board::BuiltIn(board_of(id)), |o| Board::Own(&o.text))
}

fn resolver(board: Board, lists: &KeyLists, slots: &SwipeSlots) -> Option<KeyResolver> {
    let text = match board {
        Board::BuiltIn(id) => LayoutText::new(built_in::layout(id)?.into(), Default::default()),
        Board::Own(text) => LayoutText::user(text.into()),
    };
    let (variant, nodes) = wire::layout_nodes(&text)?;
    // a list is kept whole: what only a scheme with a semicolon shows is in it too
    let variant = KeyboardVariant { semicolon: true, ..variant };
    // the editor shows variables as their text: no time asked
    let clock = || Now { year: 1970, month: 1, day: 1, weekday: 4, hour: 0, minute: 0, second: 0 };
    Some(KeyResolver::new(variant, lists.clone(), slots.clone(), nodes, Box::new(clock)))
}

// the tab's key's name to edit its long press by, its slot key and its label (`pageKey`, `longPressOf`)
fn page_key(form: &str, key: &shortcut_pages::Key) -> (Option<KeyId>, String, String) {
    if form == FUNCTION {
        let id = key_defaults::function(&key.label).map(|_| KeyId::function(&key.label));
        (id, swipe_editor::function_key(&key.label), key.label.clone())
    } else {
        let label = if form == "full" { key.label.to_lowercase() } else { key.label.clone() };
        (Some(KeyId::of(&key.name)), key.name.clone(), label)
    }
}

/// The long press of one key, or a scroll list, being edited.
#[derive(uniffi::Object)]
pub struct ListEditor {
    editor: Mutex<ListEditing>,
    key: Option<(KeyId, KeyEdit, Option<DefaultList>)>,
    off: bool,
    layout: Option<String>,
}

impl ListEditor {
    fn lock(&self) -> MutexGuard<'_, ListEditing> {
        self.editor.lock().unwrap_or_else(|p| p.into_inner())
    }
}

/// What [ListEditor::add] did.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum ListAdded {
    Added,
    /// Some did not fit (`long_press_full`, `scroll_list_full`).
    Full,
    /// One is over 16 characters: none added.
    TooLong,
    /// One is a code the keyboard's own keys type: none added.
    KeyCode {
        code: String,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum Way4 {
    Left,
    Right,
    Up,
    Down,
}

impl From<Way4> for Toward {
    fn from(w: Way4) -> Self {
        match w {
            Way4::Left => Self::Left,
            Way4::Right => Self::Right,
            Way4::Up => Self::Up,
            Way4::Down => Self::Down,
        }
    }
}

/// The key a long press pops up over, in px of the page.
#[derive(Clone, Copy, uniffi::Record)]
pub struct MenuOn {
    pub outer: TouchBox,
    pub trigger: TouchBox,
    pub key_height: i32,
    pub lift: i32,
}

impl From<MenuOn> for MenuKey {
    fn from(m: MenuOn) -> Self {
        let size = PopupKeysSize { key_height: m.key_height, lift: m.lift };
        MenuKey { outer: m.outer.into(), trigger: m.trigger.into(), size }
    }
}

/// Where the long press being edited pops up, in px of the page: [rows] from the bottom, each place's item, -1 empty; each
/// item's row from the top and its place in it from the left, from 1.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct MenuPlaced {
    pub left: i32,
    pub top: i32,
    pub rows: Vec<Vec<i32>>,
    pub item_rows: Vec<u32>,
    pub item_places: Vec<u32>,
}

fn mark_of(name: &str) -> Option<ItemMark> {
    ItemMark::ALL.into_iter().find(|m| m.letter().to_string() == name)
}

/// The characters 按键 may be, in the order offered.
#[uniffi::export]
pub fn press_offered() -> Vec<String> {
    press_keys().map(String::from).collect()
}

/// How a keyboard draws a way of a key (youmo-scene's `MarkFate`).
#[derive(Clone, Debug, PartialEq, uniffi::Enum)]
pub enum SwipeFate {
    AsSet,
    Shortened { text: String },
    Sign,
    Dropped,
}

impl From<MarkFate> for SwipeFate {
    fn from(f: MarkFate) -> Self {
        match f {
            MarkFate::AsSet => Self::AsSet,
            MarkFate::Shortened(text) => Self::Shortened { text },
            MarkFate::Sign => Self::Sign,
            MarkFate::Dropped => Self::Dropped,
        }
    }
}

impl From<SwipeFate> for MarkFate {
    fn from(f: SwipeFate) -> Self {
        match f {
            SwipeFate::AsSet => Self::AsSet,
            SwipeFate::Shortened { text } => Self::Shortened(text),
            SwipeFate::Sign => Self::Sign,
            SwipeFate::Dropped => Self::Dropped,
        }
    }
}

/// A key's up and down, nil where its scene says nothing of the way.
#[derive(Clone, Debug, uniffi::Record)]
pub struct KeyFates {
    pub up: Option<SwipeFate>,
    pub down: Option<SwipeFate>,
}

/// [swipe_fates::Seen].
#[derive(Clone, Debug, uniffi::Record)]
pub struct KeyboardFates {
    pub label: String,
    pub upright: HashMap<String, KeyFates>,
    pub turned: HashMap<String, KeyFates>,
    pub roots: bool,
}

/// [swipe_fates::Note]; a way drawn as set is nil.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct SwipeFateNote {
    pub on: Option<String>,
    pub upright: Option<SwipeFate>,
    pub turned: Option<SwipeFate>,
    pub roots: bool,
}

#[derive(uniffi::Object)]
pub struct KeyboardsSeen(Vec<swipe_fates::Seen>);

#[uniffi::export]
impl KeyboardsSeen {
    #[uniffi::constructor]
    pub fn new(seen: Vec<KeyboardFates>) -> Arc<Self> {
        let keys = |m: HashMap<String, KeyFates>| {
            m.into_iter().map(|(name, f)| (name, [f.up.map(Into::into), f.down.map(Into::into)])).collect()
        };
        let of = |s: KeyboardFates| swipe_fates::Seen {
            label: s.label,
            upright: keys(s.upright),
            turned: keys(s.turned),
            roots: s.roots,
        };
        Arc::new(KeyboardsSeen(seen.into_iter().map(of).collect()))
    }

    /// [swipe_fates::note].
    pub fn note(&self, name: String, up: bool) -> Option<SwipeFateNote> {
        calm(
            || None,
            || {
                let n = swipe_fates::note(&self.0, &name, up)?;
                let of = |f: Option<MarkFate>| f.map(SwipeFate::from);
                Some(SwipeFateNote { on: n.on, upright: of(n.upright), turned: of(n.turned), roots: n.roots })
            },
        )
    }
}

/// 按键's character by its command's name (`press_z`), nil for any other.
#[uniffi::export]
pub fn press_of(name: String) -> Option<String> {
    calm(|| None, || shortcut::press_of(&name).map(Into::into))
}

/// Whether 按键 taps a key on the keyboard of `form`; else its character is typed as a swipe's is.
#[uniffi::export]
pub fn press_taps(form: String) -> bool {
    calm(|| false, || shortcut::taps(&form))
}

#[uniffi::export]
impl ListEditor {
    /// The text of the user's layout the key is on; nil for the app's boards.
    pub fn layout(&self) -> Option<String> {
        self.layout.clone()
    }

    pub fn items(&self) -> Vec<ListItem> {
        let list = self.lock();
        let e = list.editor();
        e.items()
            .iter()
            .map(|t| ListItem {
                text: t.clone(),
                first: self.key.is_some() && e.first() == Some(t.as_str()),
                mark: e.mark(t).map(|m| m.letter().to_string()),
                command: scroll_list_store::command_in(t).map(String::from),
            })
            .collect()
    }

    /// Where the key's long press was off (`long_press_off`): adding turns it on again.
    pub fn off(&self) -> bool {
        self.off
    }

    pub fn selected(&self) -> Option<u32> {
        self.lock().editor().selected().map(|i| i as u32)
    }

    pub fn tap(&self, index: u32) {
        self.lock().tap(index as usize)
    }

    /// What letting go of the long press at once types: the first, or with none the one it opens on.
    pub fn under(&self) -> Option<u32> {
        self.lock().under().map(|i| i as u32)
    }

    pub fn can_make_first(&self) -> bool {
        self.lock().can_make_first()
    }

    pub fn can_step(&self, item: u32, toward: Way4) -> bool {
        self.lock().can_step(item as usize, toward.into())
    }

    pub fn make_first(&self) {
        self.lock().make_first()
    }

    /// The item changes places with the one next to it that way; false where it cannot.
    pub fn step(&self, item: u32, toward: Way4) -> bool {
        self.lock().step(item as usize, toward.into())
    }

    /// An item dragged from [from] and let go on [to]: the two change places in a long press, false where they cannot; in a
    /// scroll list it is put there.
    pub fn drop_on(&self, from: u32, to: u32) -> bool {
        self.lock().drop_on(from as usize, to as usize)
    }

    /// `key_lists` ([lists]) with this long press as it is edited; as they are for a scroll list or one unchanged.
    pub fn edited_lists(&self, lists: String) -> String {
        let edited = |stored: KeyLists| {
            let (id, start, default) = self.key.as_ref()?;
            let editor = self.lock();
            LongPress { id: id.clone(), start, editor: editor.editor(), default: default.as_ref() }.lists(stored)
        };
        edited(KeyLists::parse(&lists, true).unwrap_or_default()).map_or(lists, |l| l.serialize())
    }

    /// How many columns the long press pops up in over [key], to size its keys by; 0 for a scroll list.
    pub fn menu_columns(&self, key: MenuOn) -> u32 {
        self.lock().menu().map_or(0, |m| m.columns(&key.into()) as u32)
    }

    /// What its keys share, and the items as the keyboard's popup shows them, both to size its keys by.
    pub fn menu_room(&self, key: MenuOn) -> Option<i32> {
        self.lock().menu().and_then(|m| m.room(&key.into()))
    }

    pub fn menu_shown(&self, punctuation: HashMap<String, String>) -> Vec<String> {
        let punctuation = punctuation.into_iter().collect();
        self.lock().menu().map(|m| m.shown(&punctuation)).unwrap_or_default()
    }

    /// The long press as it pops up over [key], its keys so wide; [items] after it: a list just added to or deleted from is
    /// put in the order that keeps what was seen.
    pub fn menu_place(&self, key: MenuOn, key_width: i32) -> Option<MenuPlaced> {
        let mut list = self.lock();
        let menu = list.menu()?;
        let grid = menu.place(key.into(), key_width);
        let spots = (0..menu.editor().items().len()).filter_map(|i| grid.spot(i));
        let (item_rows, item_places) = spots.map(|s| (s.row as u32, s.place as u32)).unzip();
        Some(MenuPlaced { left: grid.left, top: grid.top, rows: grid.rows, item_rows, item_places })
    }

    pub fn delete(&self) {
        self.lock().delete()
    }

    /// [text]'s items added, all or none where one of them no list keeps. Where the one too long names a variable,
    /// [text] is a variable text, which may be longer: 使用变量 is ticked for it.
    pub fn add(&self, text: String, mark: Option<String>) -> ListAdded {
        if let Some(code) = key_code_in(&text) {
            return ListAdded::KeyCode { code: format!("U+{:04X}", code.chars().next().map_or(0, u32::from)) };
        }
        let mut list = self.lock();
        let mut mark = mark.as_deref().and_then(mark_of);
        if let Some(long) = list.too_long_in(&text, mark) {
            if !TextVariables::fills_in(long) {
                return ListAdded::TooLong;
            }
            mark = Some(ItemMark::Variables);
        }
        if list.add(&text, mark, &punctuation_keys()) { ListAdded::Added } else { ListAdded::Full }
    }

    /// A scroll list's 加命令… ([scroll_commands]' key); false where it did not fit.
    pub fn add_command(&self, key: String) -> bool {
        let item = scroll_list_store::editor_item(&ScrollItem::Command(key));
        self.lock().add(&item, None, &punctuation_keys())
    }

    pub fn can_mark(&self, mark: String) -> bool {
        mark_of(&mark).is_some_and(|m| self.lock().can_mark(m, &punctuation_keys()))
    }

    pub fn toggle(&self, mark: String) {
        if let Some(m) = mark_of(&mark) {
            self.lock().toggle(m)
        }
    }
}

/// The page, opened on the settings as stored and the step kept from an earlier visit.
#[derive(uniffi::Object)]
pub struct SwipeEditor {
    page: Mutex<SwipePage>,
    boards: Vec<String>,
    layouts: Vec<String>,
    own: Vec<Own>,
}

impl SwipeEditor {
    fn page(&self) -> MutexGuard<'_, SwipePage> {
        self.page.lock().unwrap_or_else(|p| p.into_inner())
    }
}

fn keys(keys: &[String]) -> Vec<&str> {
    keys.iter().map(String::as_str).collect()
}

#[uniffi::export]
impl SwipeEditor {
    /// A tab each: [boards] ([crate::layouts_door::own_boards]), then [layouts], the texts of the user's typed on
    /// ([crate::layouts_door::layouts_typed_on]).
    #[uniffi::constructor]
    pub fn new(
        now: SwipeSettings,
        undo: Option<Arc<SwipeUndo>>,
        boards: Vec<String>,
        layouts: Vec<String>,
    ) -> Arc<Self> {
        let page = Mutex::new(SwipePage::open(stored(now), undo.map(|u| u.0.clone())));
        Arc::new(SwipeEditor { page, own: own_pages(&boards, &layouts), boards, layouts })
    }

    /// As [new] was given.
    pub fn boards(&self) -> Vec<String> {
        self.boards.clone()
    }

    /// Whether 按键 is offered on the key.
    pub fn presses(&self, slot_key: String) -> bool {
        let letters = |o: &Own| o.page.letters && o.page.names().any(|n| n == slot_key);
        offers_press(&slot_key, self.own.iter().any(letters))
    }

    /// `key_swipes` with the key's up and down as its dialog holds them, nothing saved.
    pub fn trying(&self, slot_key: String, up: SwipeWay, down: SwipeWay) -> String {
        let mut slots = self.page().slots();
        slots.set_way(&slot_key, Way::Up, slot(&up));
        slots.set_way(&slot_key, Way::Down, slot(&down));
        slots.serialize()
    }

    /// Whether the key's up or down is the user's, not the preset's: what is told of how it is drawn is of those alone.
    pub fn is_set(&self, slot_key: String, up: bool) -> bool {
        self.page().slots().is_set(&slot_key, up)
    }

    /// [is_set] of each, up first, with the two as the key's dialog holds them.
    pub fn would_set(&self, slot_key: String, up: SwipeWay, down: SwipeWay) -> Vec<bool> {
        let slots = SwipeSlots::parse(&self.trying(slot_key.clone(), up, down));
        vec![slots.is_set(&slot_key, true), slots.is_set(&slot_key, false)]
    }

    /// As [new] was given.
    pub fn layouts(&self) -> Vec<String> {
        self.layouts.clone()
    }

    /// What to write back after each action that returned true.
    pub fn settings(&self) -> SwipeSettings {
        settings(self.page().stored())
    }

    /// To keep past the page, for the next [new].
    pub fn undo_step(&self) -> Option<Arc<SwipeUndo>> {
        self.page().undo_step().map(|s| Arc::new(SwipeUndo(s.clone())))
    }

    pub fn can_undo(&self) -> bool {
        self.page().can_undo()
    }

    /// The last action was refused: `key_swipes` would have gone past what a backup restores.
    pub fn too_long(&self) -> bool {
        self.page().too_long()
    }

    pub fn undo(&self) -> bool {
        self.page().undo()
    }

    /// The long presses are a later version's: shown, not changed.
    pub fn lists_newer(&self) -> bool {
        self.page().lists_newer()
    }

    /// The swipes are: kept, not changed.
    pub fn swipes_newer(&self) -> bool {
        self.page().swipes_newer()
    }

    /// The app's tabs and the user's layouts', the function keys' last.
    pub fn tabs(&self) -> Vec<SwipeTab> {
        let page = self.page();
        let (slots, lists) = (page.slots(), page.lists());
        let mut boards: Vec<(Board, Option<KeyResolver>)> = Vec::new();
        let mut first_of = |id: &KeyId| {
            let board = board_in(&self.own, id);
            let at = match boards.iter().position(|(b, _)| *b == board) {
                Some(at) => at,
                None => {
                    boards.push((board, resolver(board, &lists, &slots)));
                    boards.len() - 1
                }
            };
            boards[at].1.as_mut().and_then(|r| r.edit(id).first)
        };
        let own: Vec<_> = self.own.iter().map(|o| o.page.clone()).collect();
        shortcut_pages::all(&own)
            .iter()
            .map(|p| {
                let rows = p
                    .rows
                    .iter()
                    .map(|row| {
                        // a function key's two names share one cap
                        let row: Vec<_> =
                            if p.form == FUNCTION { row.iter().take(1).collect() } else { row.iter().collect() };
                        row.into_iter()
                            .map(|k| {
                                let (id, slot_key, label) = page_key(&p.form, k);
                                let elsewhere = p.elsewhere(k);
                                let user = id.as_ref().and_then(|i| lists.get(i));
                                let first = if elsewhere { None } else { id.as_ref().and_then(&mut first_of) };
                                SwipeCap {
                                    hint: first.filter(|f| *f != label).unwrap_or_default(),
                                    label,
                                    marked: !elsewhere
                                        && (Way::ALL.into_iter().any(|w| slots.is_set_way(&slot_key, w))
                                            || user.is_some()),
                                    long_off: user.is_some_and(|u| u.off),
                                    elsewhere,
                                    up: way(&slots.resolve(&slot_key, true)),
                                    down: way(&slots.resolve(&slot_key, false)),
                                    left: way(&slots.resolve_way(&slot_key, Way::Left)),
                                    right: way(&slots.resolve_way(&slot_key, Way::Right)),
                                    sideways: !elsewhere && swipe_editor::sideways(&slot_key),
                                    slot_key,
                                }
                            })
                            .collect()
                    })
                    .collect();
                let keys: Vec<String> = if p.form == FUNCTION {
                    p.rows.iter().map(|r| swipe_editor::function_key(&r[0].label)).collect()
                } else {
                    p.names().map(String::from).collect()
                };
                SwipeTab {
                    form: p.form.clone(),
                    title: p.title.clone().unwrap_or_default(),
                    rows,
                    left_aligned: p.left_aligned,
                    edited: shortcut_pages::edited(p, &slots, &lists) as u32,
                    keys,
                }
            })
            .collect()
    }

    /// 预设: 上滑长按首选 ([first_up]) or 下滑.
    pub fn apply_preset(&self, first_up: bool) -> bool {
        self.page().apply_preset(if first_up { SwipeOrientation::FirstUp } else { SwipeOrientation::FirstDown })
    }

    pub fn flip_all(&self) -> bool {
        self.page().flip_all()
    }

    pub fn flip(&self, slot_keys: Vec<String>) -> bool {
        self.page().flip(&keys(&slot_keys))
    }

    /// 设为长按首选 ([first], one way) or 设为空 ([up] none for all four).
    pub fn set_all(&self, slot_keys: Vec<String>, up: Option<bool>, first: bool) -> bool {
        self.page().set_all(&keys(&slot_keys), up, if first { &SwipeSlot::First } else { &SwipeSlot::Empty })
    }

    pub fn reset_keys(&self, slot_keys: Vec<String>) -> bool {
        self.page().reset_keys(&keys(&slot_keys))
    }

    /// A key's long press, opened for its dialog; none for a key without one or while [lists_newer].
    pub fn key_editor(&self, slot_key: String) -> Option<Arc<ListEditor>> {
        let page = self.page();
        if page.lists_newer() {
            return None;
        }
        let id = long_press_id(&slot_key)?;
        let lists = page.lists();
        let board = board_in(&self.own, &id);
        let mut r = resolver(board, &lists, &page.slots())?;
        let start = r.edit(&id);
        let default = r.default_of(&id, false);
        let off = lists.get(&id).is_some_and(|u| u.off);
        let menu = MenuEditor::new(&start, default.as_ref(), youmo_board::key_lists::MAX_ITEMS);
        let editor = ListEditing::Menu(Box::new(menu.centred(youmo_scene::keys::nine_one::is(&id))));
        let layout = if let Board::Own(text) = board { Some(text.to_string()) } else { None };
        Some(Arc::new(ListEditor { editor: Mutex::new(editor), key: Some((id, start, default)), off, layout }))
    }

    pub fn can_reset_key(&self, slot_key: String) -> bool {
        self.page().can_reset_key(&slot_key, long_press_id(&slot_key).as_ref())
    }

    pub fn reset_key(&self, slot_key: String) -> bool {
        self.page().reset_key(&slot_key, long_press_id(&slot_key).as_ref())
    }

    /// The dialog's OK; [left] and [right] none where the dialog does not show them.
    pub fn save_key(
        &self,
        slot_key: String,
        up: SwipeWay,
        down: SwipeWay,
        left: Option<SwipeWay>,
        right: Option<SwipeWay>,
        editor: Option<Arc<ListEditor>>,
    ) -> bool {
        let held = editor.as_ref().map(|e| (e.lock(), e));
        let long_press = held.as_ref().and_then(|(guard, e)| {
            let (id, start, default) = e.key.as_ref()?;
            Some(LongPress { id: id.clone(), start, editor: guard.editor(), default: default.as_ref() })
        });
        let ways = [(Way::Up, Some(up)), (Way::Down, Some(down)), (Way::Left, left), (Way::Right, right)];
        let ways = ways.into_iter().filter_map(|(w, s)| Some((w, slot(&s?)))).collect();
        self.page().save_key(&slot_key, ways, long_press)
    }

    pub fn can_reset_all(&self) -> bool {
        self.page().can_reset_all()
    }

    /// all, scroll_lists (the long presses a later version's), long_presses (the scroll lists a later version's).
    pub fn reset_all_says(&self) -> String {
        match self.page().reset_all_says() {
            ResetAllSays::All => "all",
            ResetAllSays::ScrollLists => "scroll_lists",
            ResetAllSays::LongPresses => "long_presses",
        }
        .into()
    }

    pub fn reset_all(&self) -> bool {
        self.page().reset_all()
    }

    /// The scroll lists are a later version's: shown, not changed.
    pub fn scroll_newer(&self) -> bool {
        self.page().scroll_lists().newer()
    }

    pub fn scroll_rows(&self) -> Vec<ScrollRow> {
        let store = self.page().scroll_lists();
        youmo_scene::keys::scroll_defaults::IDS
            .iter()
            .map(|id| ScrollRow {
                id: id.to_string(),
                count: store.get(id).len() as u32,
                set: store.is_set(id),
                keeps_as_is: scroll_list_store::keeps_as_is(id),
            })
            .collect()
    }

    pub fn scroll_editor(&self, id: String) -> Arc<ListEditor> {
        let (items, marks) = scroll_list_store::editing(&self.page().scroll_items(&id));
        let editor = ListEditing::Scroll(PopupEditor::new(&items, None, &marks, MAX_ITEMS));
        Arc::new(ListEditor { editor: Mutex::new(editor), key: None, off: false, layout: None })
    }

    /// Its OK, no undo step; false where the list is a later version's or the editor empty.
    pub fn save_scroll(&self, id: String, editor: Arc<ListEditor>) -> bool {
        // the editor before the page, as save_key takes them
        let held = editor.lock();
        self.page().save_scroll(&id, held.editor())
    }

    pub fn reset_scroll(&self, id: String) -> bool {
        self.page().reset_scroll(&id)
    }

    /// 宠物's rows: what `tap`, `double` and `swipe` run, by their commands' keys, none for nothing.
    pub fn pet_rows(&self) -> Vec<PetRow> {
        let actions = self.page().pet_actions();
        Gesture::ALL
            .into_iter()
            .map(|g| PetRow { gesture: g.id().into(), command: actions.get(g).map(|c| c.key().into()) })
            .collect()
    }

    /// The pet's gestures are a later version's: shown, not changed.
    pub fn pet_newer(&self) -> bool {
        self.page().pet_actions().newer()
    }

    /// What `gesture` runs, picked (none: nothing); no undo step. False where they are a later version's.
    pub fn set_pet(&self, gesture: String, command: Option<String>) -> bool {
        let Some(g) = Gesture::ALL.into_iter().find(|g| g.id() == gesture) else { return false };
        let command = command.and_then(|c| KeyCommand::of_key(&c));
        self.page().set_pet(g, command)
    }
}

/// A row of 宠物's card.
#[derive(uniffi::Record, Debug, PartialEq)]
pub struct PetRow {
    pub gesture: String,
    pub command: Option<String>,
}

/// What a pet's gesture may run, in its picker's order; `stored` what it runs now.
#[uniffi::export]
pub fn pet_commands(stored: Option<String>) -> Vec<String> {
    offered_here(youmo_board::pet_stores::offered(), stored.as_deref())
}

// a function key's slot key has its long press under the key's name, where it has one
fn long_press_id(slot_key: &str) -> Option<KeyId> {
    let id = KeyId::of(slot_key);
    if id.is_function() { key_defaults::function(id.key()).map(|_| KeyId::function(id.key())) } else { Some(id) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layouts_door::own_boards;
    use crate::settings_door::SettingValue;

    fn fresh() -> SwipeSettings {
        SwipeSettings {
            swipes: String::new(),
            lists: None,
            up: true,
            down: true,
            up_at: "TopRight".into(),
            down_at: "TopLeft".into(),
            scroll: "@1".into(),
            pet: "@1".into(),
        }
    }

    #[test]
    fn the_tabs_are_androids_with_their_long_press_firsts() {
        let e = SwipeEditor::new(fresh(), None, Vec::new(), Vec::new());
        let tabs = e.tabs();
        let forms: Vec<_> = tabs.iter().map(|t| t.form.as_str()).collect();
        assert_eq!(forms, ["full", "t9", "g14", "g18", "zy9", "zyfull", "num", FUNCTION]);
        let q = &tabs[0].rows[0][0];
        assert_eq!((q.label.as_str(), q.slot_key.as_str(), q.marked), ("q", "full/q", false));
        assert!(!q.hint.is_empty(), "q has a long press first: {q:?}");
        assert_eq!(tabs[7].rows[0][0].slot_key, "fn/space");
        assert_eq!(tabs[0].keys.len(), 26);
    }

    // @Uat("ST-360")
    #[test]
    fn luan17_and_strokes_have_tabs_of_their_own_keys_while_typed_on() {
        let text = |t: &str| SettingValue::Text { text: t.into() };
        let on = |scheme: &str, methods: &[&str]| {
            let methods = methods.iter().map(|m| m.to_string()).collect();
            own_boards(methods, HashMap::from([("ShuangpinProfile".to_string(), text(scheme))]))
        };
        assert_eq!(on("Luan17", &["engine-pinyin", "engine-shuangpin", "engine-stroke"]), ["luan17", "stroke"]);
        assert!(on("Luan17", &["engine-pinyin"]).is_empty() && on("Xiaohe", &["engine-shuangpin"]).is_empty());

        let e = SwipeEditor::new(fresh(), None, vec!["luan17".into(), "stroke".into()], Vec::new());
        let tabs = e.tabs();
        let titles: Vec<_> = tabs[7..].iter().map(|t| (t.form.as_str(), t.title.as_str())).collect();
        assert_eq!(titles, [("layout:luan17", "乱序17"), ("layout:stroke", "笔画"), (FUNCTION, "")]);
        assert_eq!(tabs[7].keys.len(), 17);
        assert!(tabs[8].keys.contains(&"stroke/0".to_string()), "{:?}", tabs[8].keys);
        let ed = e.key_editor("luan17/h".into()).expect("乱序17's H has a long press");
        assert!(ed.layout().is_none() && long_press_board("luan17/h".into()).as_deref() == Some("luan17"));
        let full = e.key_editor("full/h".into()).unwrap().items();
        assert_eq!(ed.add("ä".into(), None), ListAdded::Added);
        let first = way(&SwipeSlot::First);
        let text = SwipeWay { kind: "text".into(), text: "你好".into(), ..first.clone() };
        assert!(e.save_key("luan17/h".into(), text, first, None, None, Some(ed)));
        let tabs = e.tabs();
        assert_eq!((tabs[0].edited, tabs[7].edited), (0, 1), "the 26 keys' H is its own");
        assert_eq!(e.key_editor("full/h".into()).unwrap().items(), full);
    }

    #[test]
    fn the_18_keys_l_keeps_its_colon_when_its_list_is_saved() {
        let listed = Some("@2\ng18/l\tset\t*\tl\t;\tL\t:\t★".to_string());
        for (lists, corner) in [(None, "-"), (listed, "l")] {
            let e = SwipeEditor::new(SwipeSettings { lists, ..fresh() }, None, Vec::new(), Vec::new());
            let texts = |ed: &ListEditor| ed.items().into_iter().map(|i| i.text).collect::<Vec<_>>();
            let ed = e.key_editor("g18/l".into()).expect("L has a long press");
            let was = texts(&ed);
            assert!(was.contains(&":".to_string()), "{was:?}");
            // the keyboard's corner is as without it
            let tabs = e.tabs();
            let cap = tabs[3].rows.iter().flatten().find(|c| c.slot_key == "g18/l").unwrap();
            assert_eq!(cap.hint, corner);
            assert_eq!(ed.add("ä".into(), None), ListAdded::Added);
            let first = way(&SwipeSlot::First);
            assert!(e.save_key("g18/l".into(), first.clone(), first, None, None, Some(ed)));
            assert!(e.settings().lists.is_some_and(|l| l.contains(':')), "{:?}", e.settings().lists);
            let now = texts(&e.key_editor("g18/l".into()).unwrap());
            assert!(was.iter().all(|t| now.contains(t)) && now.contains(&"ä".to_string()), "{was:?} {now:?}");
        }
    }

    // @Uat("ST-106")
    #[test]
    fn a_way_being_typed_is_tried_unsaved() {
        let e = SwipeEditor::new(fresh(), None, Vec::new(), Vec::new());
        let text = SwipeWay { kind: "text".into(), text: "你好".into(), ..way(&SwipeSlot::Empty) };
        let tried = e.trying("full/q".into(), text, way(&SwipeSlot::First));
        assert!(tried.contains("你好"), "{tried}");
        assert_eq!(e.settings().swipes, "");
    }

    #[test]
    fn an_item_no_list_keeps_is_said_and_nothing_of_its_text_added() {
        let e = SwipeEditor::new(fresh(), None, Vec::new(), Vec::new());
        let ed = e.key_editor("full/q".into()).expect("q has a long press");
        let was = ed.items().len();
        assert_eq!(ed.add("ä zhangsan1990@gmail.com".into(), None), ListAdded::TooLong);
        assert_eq!(ed.add("ä \u{f8c1}".into(), None), ListAdded::KeyCode { code: "U+F8C1".into() });
        assert_eq!(ed.items().len(), was);
        // sixteen are no more than one may be
        assert_eq!(ed.add("0123456789abcdef".into(), None), ListAdded::Added);
        // a variable text may be longer, as where 使用变量 is ticked first
        assert_eq!(ed.add("${year}，已经到了公司再过去".into(), None), ListAdded::Added);
        assert_eq!(ed.items().last().and_then(|i| i.mark.clone()).as_deref(), Some("v"));
        // the variable of another item makes no long one of it
        assert_eq!(ed.add("${day} zhangsan1990@gmail.com".into(), None), ListAdded::TooLong);
        // a scroll list's the same
        let nine = e.scroll_editor("nine".into());
        assert_eq!(nine.add("zhangsan1990@gmail.com".into(), None), ListAdded::TooLong);
        assert_eq!(nine.add("${year}，已经到了公司再过去".into(), None), ListAdded::Added);
        assert_eq!(nine.items().last().and_then(|i| i.mark.clone()).as_deref(), Some("v"));
    }

    #[test]
    fn a_key_saved_is_marked_kept_and_undone_after_the_page_closed() {
        let e = SwipeEditor::new(fresh(), None, Vec::new(), Vec::new());
        let text = SwipeWay { kind: "text".into(), text: "你好".into(), ..way(&SwipeSlot::Empty) };
        let ed = e.key_editor("full/q".into()).expect("q has a long press");
        assert_eq!(ed.add("ä".into(), None), ListAdded::Added);
        assert!(e.save_key("full/q".into(), text.clone(), way(&SwipeSlot::First), None, None, Some(ed)));
        let saved = e.settings();
        assert!(saved.lists.as_deref().is_some_and(|l| l.contains('ä')), "{saved:?}");
        let tab = &e.tabs()[0];
        assert!(tab.rows[0][0].marked);
        assert_eq!(tab.rows[0][0].up, text);
        assert_eq!(tab.edited, 1);
        let kept = e.undo_step();
        let again = SwipeEditor::new(saved, kept, Vec::new(), Vec::new());
        assert!(again.can_undo());
        assert!(again.undo());
        assert_eq!(again.settings().swipes, "");
        assert!(!again.tabs()[0].rows[0][0].marked);
    }

    // 360 points at 2 px each: the room that keeps the 1 in the middle, its keys sized by what they show
    #[test]
    fn the_nine_keys_one_is_sized_and_drawn_as_it_is_edited() {
        let e = SwipeEditor::new(fresh(), None, Vec::new(), Vec::new());
        let frame = |left, top, right, bottom| TouchBox { left, top, right, bottom };
        let (outer, trigger) = (frame(0.0, -400.0, 720.0, 400.0), frame(120.0, 0.0, 268.0, 100.0));
        let on = MenuOn { outer, trigger, key_height: 80, lift: 12 };
        let one = e.key_editor("t9/1".into()).unwrap();
        assert_eq!((one.menu_columns(on), one.menu_room(on)), (5, Some(385)));
        assert_eq!(e.key_editor("t9/2".into()).unwrap().menu_room(on), Some(720));
        let chinese: HashMap<String, String> = [("^".to_string(), "……".to_string())].into();
        assert!(one.menu_shown(chinese.clone()).contains(&"……".to_string()));
        let face = |lists: String| {
            crate::boards_door::nine_one(chinese.clone(), lists, String::new(), false, String::new()).concat()
        };
        assert_eq!((one.edited_lists(String::new()), face(String::new()).as_str()), (String::new(), ":;~……"));
        one.menu_place(on, 77);
        one.tap(one.items().iter().position(|i| i.text == ":").unwrap() as u32);
        one.delete();
        one.menu_place(on, 77);
        assert_eq!(face(one.edited_lists(String::new())), ";~…….");
    }

    // a drag off the letters' row springs back; one within it exchanges the two
    #[test]
    fn a_long_press_is_edited_where_it_pops_up() {
        let e = SwipeEditor::new(fresh(), None, Vec::new(), Vec::new());
        let ed = e.key_editor("t9/5".into()).expect("5 has a long press");
        let frame = |left, top, right, bottom| TouchBox { left, top, right, bottom };
        let on = MenuOn {
            outer: frame(0.0, 0.0, 1080.0, 900.0),
            trigger: frame(400.0, 500.0, 600.0, 650.0),
            key_height: 100,
            lift: 10,
        };
        assert_eq!(ed.menu_columns(on), 7);
        let grid = ed.menu_place(on, 90).unwrap();
        let at = |text: &str| ed.items().iter().position(|i| i.text == text).unwrap() as u32;
        let (k, five) = (at("k"), at("5"));
        assert_eq!((grid.item_rows[k as usize], grid.item_places[k as usize]), (2, 7));
        assert!(!ed.drop_on(k, at("#")));
        assert!(!ed.can_step(k, Way4::Right) && ed.can_step(k, Way4::Left));
        assert!(ed.can_step(five, Way4::Left), "the first as any other");
        assert!(ed.drop_on(k, five));
        assert!(ed.items()[at("k") as usize].first);
        let grid = ed.menu_place(on, 90).unwrap();
        assert_eq!(grid.item_places[at("5") as usize], 7);
        let scroll = e.scroll_editor("nine".into());
        assert!(scroll.menu_columns(on) == 0 && scroll.menu_place(on, 90).is_none());
    }

    #[test]
    fn a_step_is_dropped_where_the_settings_changed_elsewhere() {
        let e = SwipeEditor::new(fresh(), None, Vec::new(), Vec::new());
        assert!(e.flip_all());
        let mut now = e.settings();
        assert_eq!((now.up_at.as_str(), now.down_at.as_str()), ("TopLeft", "TopRight"));
        let a = vec!["full/a".to_string()];
        assert!(e.set_all(a.clone(), None, false));
        assert!(e.tabs()[0].rows[1][0].marked);
        e.apply_preset(true);
        assert!(!e.tabs()[0].rows[1][0].marked, "{:?}", e.settings());
        now = e.settings();
        now.up = !now.up;
        assert!(!SwipeEditor::new(now, e.undo_step(), Vec::new(), Vec::new()).can_undo());
    }

    // a document proxy selects and undoes nothing, and 手写 and 悬浮键盘 are not here
    // @Uat("KB-393")
    #[test]
    fn only_what_is_done_here_is_offered_and_one_stored_stays_shown() {
        let offered = [swipe_commands(None), scroll_commands(), pet_commands(None)];
        for key in ["handwriting", "floating", "select_all", "undo", "voice"] {
            assert!(offered.iter().all(|l| !l.iter().any(|c| c == key)), "{key}: {offered:?}");
        }
        assert_eq!(offered[0].len(), DONE.len());
        assert!(offered.iter().all(|l| l.iter().any(|c| c == "symbols")), "{offered:?}");
        let here = |l: Vec<String>| l.contains(&"handwriting".to_string());
        assert!(here(swipe_commands(Some("handwriting".into()))) && here(pet_commands(Some("handwriting".into()))));
    }

    // the same commands, under the board's groups: 光标与选择 has no 全选 here
    // @Uat("KB-394")
    #[test]
    fn the_pickers_commands_come_under_their_groups() {
        let flat = |g: Vec<CommandGroup>| g.into_iter().flat_map(|g| g.commands).collect::<Vec<_>>();
        let mut swipes = swipe_commands(Some("handwriting".into()));
        let groups = swipe_command_groups(Some("handwriting".into()));
        let names: Vec<&str> = groups.iter().map(|g| g.group.as_str()).collect();
        assert_eq!(names, ["edit", "cursor", "panel", "keyboard", "switch", "stroke"]);
        assert!(
            groups[4].commands.contains(&"handwriting".to_string())
                && !groups[1].commands.contains(&"select_all".into())
        );
        let mut grouped = flat(groups);
        swipes.sort();
        grouped.sort();
        assert_eq!(grouped, swipes);
        let scroll = scroll_command_groups();
        assert!(scroll.iter().all(|g| g.group != "stroke"), "{scroll:?}");
        assert_eq!(flat(scroll).len(), scroll_commands().len());
    }

    #[test]
    fn a_scroll_list_is_edited_and_reset() {
        let e = SwipeEditor::new(fresh(), None, Vec::new(), Vec::new());
        let rows = e.scroll_rows();
        assert_eq!(rows.len(), 5);
        assert!(rows.iter().all(|r| !r.set));
        let ed = e.scroll_editor("nine".into());
        ed.tap(0);
        ed.delete();
        assert!(ed.add_command("paste".into()));
        assert_eq!(ed.items().last().and_then(|i| i.command.clone()).as_deref(), Some("paste"));
        assert!(e.save_scroll("nine".into(), ed));
        assert!(e.scroll_rows()[0].set);
        assert!(e.can_reset_all());
        assert_eq!(e.reset_all_says(), "all");
        assert!(e.reset_scroll("nine".into()));
        assert!(!e.scroll_rows()[0].set);
    }

    #[test]
    fn a_character_keys_sides_are_saved_marked_and_reset() {
        let e = SwipeEditor::new(fresh(), None, Vec::new(), Vec::new());
        let q = &e.tabs()[0].rows[0][0];
        assert!(q.sideways && q.left.kind == "empty");
        assert!(!e.tabs()[7].rows[0][0].sideways, "a function key has no sides");
        let text = SwipeWay { kind: "text".into(), text: "左".into(), ..way(&SwipeSlot::Empty) };
        let first = way(&SwipeSlot::First);
        assert!(e.save_key("full/q".into(), first.clone(), q.down.clone(), Some(text.clone()), None, None));
        assert!(e.settings().swipes.contains("full/q.left"), "{:?}", e.settings());
        let tab = &e.tabs()[0];
        assert!(tab.rows[0][0].marked);
        assert_eq!((tab.rows[0][0].left.clone(), tab.edited), (text, 1));
        assert!(e.can_reset_key("full/q".into()));
        assert!(!e.save_key("full/q".into(), first.clone(), q.down.clone(), None, None, None), "nothing changed");
        assert!(e.set_all(vec!["full/q".into()], None, false));
        assert_eq!(e.tabs()[0].rows[0][0].left.kind, "empty");
        assert!(e.reset_keys(vec!["full/q".into()]));
        assert!(!e.can_reset_key("full/q".into()));
    }

    #[test]
    fn a_saved_side_is_taken_back_and_a_right_alone_is_counted_and_reset() {
        let e = SwipeEditor::new(fresh(), None, Vec::new(), Vec::new());
        let q = e.tabs()[0].rows[0][0].clone();
        let text = |t: &str| SwipeWay { kind: "text".into(), text: t.into(), ..way(&SwipeSlot::Empty) };
        assert!(e.save_key("full/q".into(), q.up.clone(), q.down.clone(), Some(text("左")), None, None));
        assert!(e.undo());
        assert_eq!(e.tabs()[0].rows[0][0].left.kind, "empty", "撤销 takes the left back");
        assert!(e.save_key("full/q".into(), q.up.clone(), q.down.clone(), None, Some(text("右")), None));
        assert_eq!(e.tabs()[0].edited, 1);
        assert!(e.can_reset_key("full/q".into()));
        assert!(e.reset_key("full/q".into()));
        assert_eq!((e.tabs()[0].rows[0][0].right.kind.as_str(), e.tabs()[0].edited), ("empty", 0));
        assert!(!e.can_reset_key("full/q".into()));
    }

    #[test]
    fn a_dialog_without_the_sides_keeps_them() {
        // 左滑/右滑 off: the dialog shows neither and saves none
        let e = SwipeEditor::new(fresh(), None, Vec::new(), Vec::new());
        let q = e.tabs()[0].rows[0][0].clone();
        let text = |t: &str| SwipeWay { kind: "text".into(), text: t.into(), ..way(&SwipeSlot::Empty) };
        assert!(e.save_key("full/q".into(), q.up.clone(), q.down.clone(), Some(text("左")), Some(text("右")), None));
        assert!(e.save_key("full/q".into(), text("上"), q.down.clone(), None, None, None));
        let q = &e.tabs()[0].rows[0][0];
        assert_eq!((q.up.clone(), q.left.clone(), q.right.clone()), (text("上"), text("左"), text("右")));
    }

    #[test]
    fn a_way_and_an_item_set_to_press_a_key_are_kept() {
        let e = SwipeEditor::new(fresh(), None, Vec::new(), Vec::new());
        let press = |c: &str| SwipeWay { kind: "press".into(), key: c.into(), ..way(&SwipeSlot::Empty) };
        let ed = e.key_editor("full/x".into()).expect("x has a long press");
        assert_eq!(ed.add("z".into(), Some("k".into())), ListAdded::Added);
        assert!(ed.items().iter().any(|i| i.text == "z" && i.mark.as_deref() == Some("k")));
        assert!(e.save_key("full/x".into(), press("z"), way(&SwipeSlot::First), None, None, Some(ed)));
        let x = |e: &SwipeEditor| e.tabs()[0].rows.iter().flatten().find(|k| k.slot_key == "full/x").unwrap().clone();
        assert_eq!(x(&e).up, press("z"));
        assert!(e.settings().swipes.contains("full/x.up\tpress_z"), "{:?}", e.settings());
        assert_eq!(x(&SwipeEditor::new(e.settings(), None, Vec::new(), Vec::new())).up, press("z"));
        assert_eq!(slot(&press("Z")), SwipeSlot::Empty);
    }

    #[test]
    fn a_key_is_pressed_where_the_keyboard_has_it() {
        assert_eq!((press_offered().len(), press_offered().last().map(String::as_str)), (30, Some("/")));
        let e = SwipeEditor::new(fresh(), None, vec!["luan17".into(), "stroke".into()], Vec::new());
        assert!(["full/x", "fn/space", "luan17/h"].iter().all(|k| e.presses(k.to_string())));
        assert!(["t9/2", "g14/qw", "stroke/1"].iter().all(|k| !e.presses(k.to_string())));
        assert_eq!((press_taps("luan17".into()), press_taps("zyfull".into())), (true, false));
        assert_eq!((press_of("press_u002a".into()).as_deref(), press_of("copy".into())), (Some("*"), None));
    }

    #[test]
    fn the_places_name_the_way_on_there() {
        let at = |v: [&str; 4]| v.map(String::from).to_vec();
        let places = mark_places(vec![true, true, false, true], at(["Left", "TopLeft", "Right", "Right"]));
        assert_eq!(places.len(), 9);
        let way = |p: &str| places.iter().find(|m| m.position == p).unwrap().way;
        assert_eq!((way("Left"), way("TopLeft"), way("Right"), way("None")), (0, 1, 3, -1));
    }
}
