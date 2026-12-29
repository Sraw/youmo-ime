//! [popup_open](youmo_board::popup_open), Shift's rules and long-press Return's 换行 through N-API.

use napi_derive_ohos::napi;
use youmo_board::auto_caps::{AutoCaps, Caps};
use youmo_board::hold::SpaceHold;
use youmo_board::notice_place::Frame;
use youmo_board::popup_layout::PopupKeysSize;
use youmo_board::popup_open::{KeysLayout, Listed, Popup, fixed};

/// A key or the page in px.
#[napi(object)]
#[derive(Clone, Copy)]
pub struct PopupFrame {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

impl From<PopupFrame> for Frame {
    fn from(f: PopupFrame) -> Self {
        let px = |v: f64| v.round() as i32;
        Frame { left: px(f.left), top: px(f.top), right: px(f.right), bottom: px(f.bottom) }
    }
}

/// A long press's keys before their width is known ([scene_popup_keys](crate::ohos::scene_popup_keys) asks the columns).
#[napi]
pub struct PopupKeys {
    inner: KeysLayout,
    trigger: Frame,
}

#[napi]
impl PopupKeys {
    /// `pencil`: with the pencil that edits the list, where it has room; `centred`: the same keys left to right on every
    /// screen (a KeyList's).
    #[napi(constructor, catch_unwind)]
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        count: u32,
        row: u32,
        first: i32,
        focus: u32,
        key_height: i32,
        lift: i32,
        outer: PopupFrame,
        trigger: PopupFrame,
        pencil: bool,
        centred: bool,
    ) -> Self {
        let list = Listed { count: count as usize, row: row as usize, first, focus: focus as usize };
        let trigger = trigger.into();
        let inner = KeysLayout::new(list, PopupKeysSize { key_height, lift }, outer.into(), trigger);
        let inner = inner.pencil(pencil).centred(centred);
        PopupKeys { inner, trigger }
    }

    #[napi(catch_unwind)]
    pub fn columns(&self) -> u32 {
        self.inner.columns() as u32
    }

    /// What its keys share, for the engine to size them; null where the page is empty.
    #[napi(catch_unwind)]
    pub fn room(&self) -> Option<i32> {
        self.inner.room()
    }

    #[napi(catch_unwind)]
    pub fn open(&self, key_width: f64) -> PopupOpen {
        PopupOpen(self.inner.open(key_width.round() as i32, self.trigger))
    }
}

/// A popup under the finger that opened it.
#[napi]
pub struct PopupOpen(Popup);

#[napi]
impl PopupOpen {
    /// A row of cells, the [start]th over the key; [down]: a swipe down opened it.
    #[napi(factory, catch_unwind)]
    #[allow(clippy::too_many_arguments)]
    pub fn menu(
        count: u32,
        cell_width: f64,
        cell_height: f64,
        lift: i32,
        start: u32,
        down: bool,
        outer: PopupFrame,
        trigger: PopupFrame,
        disabled: Vec<i32>,
    ) -> Self {
        let cell = (cell_width.round() as i32, cell_height.round() as i32);
        let menu = fixed(count as usize, cell, lift, start as usize, down);
        PopupOpen(Popup::menu(menu, outer.into(), trigger.into(), disabled))
    }

    #[napi(catch_unwind)]
    pub fn left(&self) -> i32 {
        self.0.left
    }

    #[napi(catch_unwind)]
    pub fn top(&self) -> i32 {
        self.0.top
    }

    /// Each row's items by column, -1 for none; the bottom one first, the pencil's ([popup_pencil] alone) last.
    #[napi(catch_unwind)]
    pub fn rows(&self) -> Vec<Vec<i32>> {
        self.0.rows().to_vec()
    }

    /// The finger in the page's px; true where another item is in focus now.
    #[napi(catch_unwind)]
    pub fn moved(&mut self, x: f64, y: f64) -> bool {
        self.0.moved(x as f32, y as f32)
    }

    /// The item in focus, -1 for none.
    #[napi(catch_unwind)]
    pub fn selected(&self) -> i32 {
        self.0.selected.unwrap_or(-1)
    }

    /// What a lift here picks, -1 for nothing.
    #[napi(catch_unwind)]
    pub fn picked(&self) -> i32 {
        self.0.picked().unwrap_or(-1)
    }

    /// What to announce of it, [labels] its items'.
    #[napi(catch_unwind)]
    pub fn said(&self, labels: Vec<String>) -> String {
        self.0.said(&labels)
    }
}

/// The pencil among [PopupOpen]'s items.
#[napi(catch_unwind)]
pub fn popup_pencil() -> i32 {
    youmo_scene::engine::popups::EDIT
}

/// Whether the lists stored are a later version's, which nothing may change.
#[napi(catch_unwind)]
pub fn key_lists_newer(lists: String) -> bool {
    youmo_board::key_lists::KeyLists::newer(&lists)
}

/// What a screen reader offers the pencil by on its key.
#[napi(catch_unwind)]
pub fn popup_pencil_words() -> String {
    youmo_scene::engine::popups::EDIT_SAID.into()
}

/// [edits_list](youmo_board::shortcut_pages::edits_list).
#[napi(catch_unwind)]
pub fn edits_list(name: String, tabbed: bool) -> bool {
    youmo_board::shortcut_pages::edits_list(&name, tabbed)
}

/// Shift as a field's capitals turn it on and off; `none`, `once` or `lock`.
#[napi]
#[derive(Default)]
pub struct ShiftRules(AutoCaps);

#[napi]
impl ShiftRules {
    #[napi(constructor, catch_unwind)]
    pub fn new() -> Self {
        Self::default()
    }

    /// [wants]: the field wants a capital where the cursor is.
    #[napi(catch_unwind)]
    pub fn next(&mut self, shift: String, wants: bool) -> String {
        let caps = match shift.as_str() {
            "once" => Caps::Once,
            "lock" => Caps::Lock,
            _ => Caps::None,
        };
        match self.0.next(caps, wants) {
            Caps::None => "none",
            Caps::Once => "once",
            Caps::Lock => "lock",
        }
        .into()
    }

    /// A letter used it up, or the user pressed it.
    #[napi(catch_unwind)]
    pub fn changed(&mut self) {
        self.0.changed();
    }
}

/// Whether a field of capitalizeMode [mode] (numbered as ArkUI's AutoCapitalizationMode, [crate::caps]) wants a capital
/// after [before] under 句首自动大写: one asking none starts sentences too (the board's `english_field`); ArkTS keeps
/// code fields (password, email, URI) out.
#[napi(catch_unwind)]
pub fn caps_wanted(mode: i32, before: String) -> bool {
    crate::caps::wanted_at(mode, &before)
}

/// [crate::newline::sends].
#[napi(catch_unwind)]
pub fn return_sends(pattern: i32, app: String, placeholder: String) -> Option<i32> {
    crate::newline::sends(pattern, &app, &placeholder)
}

/// Long-press Return's 换行 and the clipboard's ⏎: [crate::newline::by].
#[napi(catch_unwind)]
pub fn newline_by(pattern: i32, return_is_newline: bool, sends: bool, terminal: bool) -> String {
    crate::newline::by(pattern, return_is_newline, sends, terminal).into()
}

#[napi(object)]
pub struct MethodMenu {
    pub methods: Vec<String>,
    pub start: i32,
    pub current: Option<i32>,
}

/// What holding the space does now, of `space_long_press_behavior` as stored; null where the hold is not taken.
#[napi(catch_unwind)]
pub fn space_held(stored: String, talks: bool) -> Option<String> {
    SpaceHold::of(&stored).taken(talks).map(|h| h.key().into())
}

/// 选输入法's cells, at most `fit` with 更多… after them, the finger on `toward` (where 🌐 goes now).
#[napi(catch_unwind)]
pub fn method_menu(enabled: Vec<String>, current: String, fit: i32, toward: Option<String>) -> MethodMenu {
    let menu = youmo_board::finger_menu::InputMethodMenu::of(&enabled, &current, fit.max(0) as usize)
        .toward(toward.as_deref());
    MethodMenu { methods: menu.methods, start: menu.start as i32, current: menu.current.map(|c| c as i32) }
}

/// [crate::newline::terminal].
#[napi(catch_unwind)]
pub fn field_is_terminal(pattern: i32, app: String, placeholder: String) -> bool {
    crate::newline::terminal(pattern, &app, &placeholder)
}
