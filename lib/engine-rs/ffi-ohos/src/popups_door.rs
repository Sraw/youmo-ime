//! [popup_open](youmo_board::popup_open), Shift's rules and long-press Return's 换行 through N-API.

use napi_derive_ohos::napi;
use youmo_board::auto_caps::{AutoCaps, Caps};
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
    ) -> Self {
        let list = Listed { count: count as usize, row: row as usize, first, focus: focus as usize };
        let trigger = trigger.into();
        PopupKeys { inner: KeysLayout::new(list, PopupKeysSize { key_height, lift }, outer.into(), trigger), trigger }
    }

    #[napi(catch_unwind)]
    pub fn columns(&self) -> u32 {
        self.inner.columns() as u32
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

    /// Each row's items by column, -1 for none; the bottom one first.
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
        let on = self.0.selected.and_then(|i| labels.get(i as usize));
        youmo_board::a11y_words::popup_said(on.map(String::as_str), self.0.picked().is_some())
    }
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

/// Whether a field of IME Kit's capitalizeMode [mode] wants a capital after [before] under 句首自动大写: one asking
/// none starts sentences too (the board's `english_field`); ArkTS keeps code fields (password, email, URI) out.
#[napi(catch_unwind)]
pub fn caps_wanted(mode: i32, before: String) -> bool {
    crate::caps::wanted_at(mode, &before)
}

/// Whether a field of IME Kit's inputPattern [pattern] may hold lines. IME Kit tells a keyboard no more than the
/// pattern and Return, and ArkUI's TextArea (a chat's, Return 发送, too) and its one-line TextInput both tell NONE (-1):
/// any field of text may, only one of code (number, phone, email, address, password, name) is known to be one line.
#[napi(catch_unwind)]
pub fn field_takes_lines(pattern: i32) -> bool {
    // NONE, TEXT, MULTILINE
    matches!(pattern, -1..=1)
}

/// Long-press Return's 换行 (and the clipboard's ⏎) in a field of [pattern] whose Return is a new line or not:
/// [newline_commits](youmo_board::field::newline_commits)'s line break where the field takes lines, never the field's
/// action, what is typed committed first. `key`: Return's key, where Return is the new line (ArkWeb drops an inserted
/// '\n' and takes the key); `text`: '\n' typed, where Return acts (a chat's 发送); `return`: Return's own, in a field
/// of one line. HarmonyOS tells a keyboard of no terminal's raw keys.
#[napi(catch_unwind)]
pub fn newline_by(pattern: i32, return_is_newline: bool) -> String {
    let lines = field_takes_lines(pattern) || return_is_newline;
    let commits = youmo_board::field::newline_commits(&youmo_board::field::EditorTraits {
        is_multi_line: lines,
        ..Default::default()
    });
    match (commits, return_is_newline) {
        (false, _) => "return",
        (true, true) => "key",
        (true, false) => "text",
    }
    .into()
}

#[napi(object)]
pub struct MethodMenu {
    pub methods: Vec<String>,
    pub start: i32,
    pub current: Option<i32>,
}

/// 选输入法's cells, at most `fit` with 更多… after them, the finger on `toward` (where 🌐 goes now).
#[napi(catch_unwind)]
pub fn method_menu(enabled: Vec<String>, current: String, fit: i32, toward: Option<String>) -> MethodMenu {
    let menu = youmo_board::finger_menu::InputMethodMenu::of(&enabled, &current, fit.max(0) as usize)
        .toward(toward.as_deref());
    MethodMenu { methods: menu.methods, start: menu.start as i32, current: menu.current.map(|c| c as i32) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chat_box_breaks_the_line_and_never_sends() {
        // ArkUI's TextArea with enterKeyType(Send): NONE, Return 发送 (KB-370 on the emulator)
        assert_eq!("text", newline_by(-1, false));
        assert!(field_takes_lines(-1));
        // its TextArea of lines, Return a new line: Return's key, which ArkWeb takes as it drops a '\n'
        assert_eq!("key", newline_by(-1, true));
        assert_eq!("text", newline_by(1, false));
        assert_eq!("text", newline_by(0, false));
        // email (5), address (6), number (2), password (7): one line, Return's own
        for one_line in [2, 3, 5, 6, 7, 8, 10, 13] {
            assert!(!field_takes_lines(one_line));
            assert_eq!("return", newline_by(one_line, false));
        }
    }
}
