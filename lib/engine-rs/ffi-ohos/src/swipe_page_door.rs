//! [SwipeDoor](crate::swipe_page::SwipeDoor) for ArkTS's 按键字符和快捷键 page. The undo step is kept here between
//! pages, as Android keeps it in the fragment's companion: the user leaves to try the keys and comes back to undo.

use std::collections::HashMap;
use std::sync::Mutex;

use napi_derive_ohos::napi;
use youmo_board::menu_editor::MenuKey;
use youmo_board::popup_layout::PopupKeysSize;
use youmo_board::shortcut::{Group, KeyCommand};
use youmo_board::swipe_editor::Step;
use youmo_scene::wire::LayoutText;

use crate::popups_door::PopupFrame;

use crate::swipe_page::{
    SwipeAdded, SwipeCommandGroup, SwipeDoor, SwipeEditorState, SwipeKeyOpen, SwipeMenuGrid, SwipeScrollRow,
    SwipeSlotData, SwipeStored, SwipeTab, SwipeVariables,
};

/// Of a command its key, name and short mark; of a group of them its key and name, no mark.
#[napi(object)]
#[derive(Clone, Debug, PartialEq)]
pub struct CommandName {
    pub key: String,
    pub name: String,
    pub mark: String,
}

#[napi(object)]
#[derive(Clone, Debug, PartialEq)]
pub struct CommandNames {
    pub commands: Vec<CommandName>,
    pub groups: Vec<CommandName>,
}

/// Every command there is, those not done here too, and the groups.
#[napi(catch_unwind)]
pub fn command_names() -> CommandNames {
    let named =
        |key: &str, name: &str, mark: &str| CommandName { key: key.into(), name: name.into(), mark: mark.into() };
    CommandNames {
        commands: KeyCommand::ALL.iter().map(|(_, key, _, name, mark)| named(key, name, mark)).collect(),
        groups: Group::ALL.iter().map(|g| named(g.key(), g.name(), "")).collect(),
    }
}

fn menu_key(outer: PopupFrame, trigger: PopupFrame, key_height: i32, lift: i32) -> MenuKey {
    MenuKey { outer: outer.into(), trigger: trigger.into(), size: PopupKeysSize { key_height, lift } }
}

/// A layout given a tab: its id (`luan17`, `stroke`, a user layout's), its name and its file's text; `user`: a layout of
/// the user's, what it includes the app's.
#[napi(object)]
#[derive(Clone, Debug, PartialEq)]
pub struct SwipeLayoutTab {
    pub id: String,
    pub name: String,
    pub text: String,
    pub user: bool,
}

static KEPT: Mutex<Option<Step>> = Mutex::new(None);

fn kept() -> std::sync::MutexGuard<'static, Option<Step>> {
    KEPT.lock().unwrap_or_else(|e| e.into_inner())
}

#[napi]
pub struct SwipePageDoor(SwipeDoor);

impl SwipePageDoor {
    // each action's step outlives the page
    fn did(&mut self, changed: bool) -> bool {
        *kept() = self.0.step();
        changed
    }
}

#[napi]
impl SwipePageDoor {
    /// `layouts`: each board's scene file by its name, `fragments` what they include; `tabs`: the layouts given a tab of
    /// their own, in order.
    #[napi(constructor, catch_unwind)]
    pub fn new(
        stored: SwipeStored,
        layouts: HashMap<String, String>,
        fragments: HashMap<String, String>,
        tabs: Option<Vec<SwipeLayoutTab>>,
    ) -> Self {
        let tabs = tabs
            .unwrap_or_default()
            .into_iter()
            .map(|t| {
                let text = if t.user { LayoutText::user(t.text) } else { LayoutText::new(t.text, fragments.clone()) };
                (t.id, t.name, text)
            })
            .collect();
        let layouts = layouts.into_iter().map(|(k, v)| (k, LayoutText::new(v, fragments.clone()))).collect();
        let door = SwipeDoor::open(&stored, kept().clone(), layouts, tabs);
        *kept() = door.step();
        SwipePageDoor(door)
    }

    /// What to write back after each action, key by key where changed.
    #[napi(catch_unwind)]
    pub fn stored(&self) -> SwipeStored {
        self.0.stored()
    }

    #[napi(catch_unwind)]
    pub fn tabs(&self) -> Vec<SwipeTab> {
        self.0.tabs()
    }

    /// The env's `marks` for a board's scene (`board` as a key's), its corners as the page's lists and swipes make them;
    /// null where it does not read.
    #[napi(catch_unwind)]
    pub fn marks(&self, board: String, clock: f64, punctuation: HashMap<String, String>) -> Option<String> {
        self.0.marks(&board, clock as i64, punctuation)
    }

    /// marks with the long press being edited as it is now.
    #[napi(catch_unwind)]
    pub fn marks_editing(&self, board: String, clock: f64, punctuation: HashMap<String, String>) -> Option<String> {
        self.0.marks_editing(&board, clock as i64, punctuation)
    }

    /// marks with the key dialog's ways as it holds them, not yet saved; null also where one is no slot yet.
    #[napi(catch_unwind)]
    pub fn marks_trying(
        &self,
        board: String,
        clock: f64,
        punctuation: HashMap<String, String>,
        slot_key: String,
        up: SwipeSlotData,
        down: SwipeSlotData,
    ) -> Option<String> {
        self.0.marks_trying(&board, clock as i64, punctuation, &slot_key, &up, &down)
    }

    #[napi(catch_unwind)]
    pub fn is_set(&self, slot_key: String, up: bool) -> bool {
        self.0.is_set(&slot_key, up)
    }

    #[napi(catch_unwind)]
    pub fn would_set(&self, slot_key: String, up: SwipeSlotData, down: SwipeSlotData) -> Vec<bool> {
        self.0.would_set(&slot_key, &up, &down)
    }

    #[napi(catch_unwind)]
    pub fn lists_newer(&self) -> bool {
        self.0.lists_newer()
    }

    #[napi(catch_unwind)]
    pub fn swipes_newer(&self) -> bool {
        self.0.swipes_newer()
    }

    #[napi(catch_unwind)]
    pub fn place_of(&self, name: String, layout: Option<String>) -> Option<Vec<u32>> {
        self.0.place_of(&name, layout.as_deref())
    }

    #[napi(catch_unwind)]
    pub fn open_key(&mut self, slot_key: String, long_press: String, board: String) -> SwipeKeyOpen {
        self.0.open_key(&slot_key, &long_press, &board)
    }

    #[napi(catch_unwind)]
    pub fn open_scroll(&mut self, id: String) -> bool {
        self.0.open_scroll(&id)
    }

    #[napi(catch_unwind)]
    pub fn close_editor(&mut self) {
        self.0.close_editor()
    }

    #[napi(catch_unwind)]
    pub fn editor_state(&self) -> Option<SwipeEditorState> {
        self.0.editor_state()
    }

    #[napi(catch_unwind)]
    pub fn editor_tap(&mut self, i: u32) {
        self.0.editor_tap(i)
    }

    #[napi(catch_unwind)]
    pub fn editor_make_first(&mut self) {
        self.0.editor_make_first()
    }

    #[napi(catch_unwind)]
    pub fn editor_step(&mut self, item: u32, toward: String) -> bool {
        self.0.editor_step(item, &toward)
    }

    #[napi(catch_unwind)]
    pub fn editor_can_step(&self, item: u32, toward: String) -> bool {
        self.0.editor_can_step(item, &toward)
    }

    #[napi(catch_unwind)]
    pub fn editor_drop(&mut self, from: u32, to: u32) -> bool {
        self.0.editor_drop(from, to)
    }

    #[napi(catch_unwind)]
    pub fn menu_columns(&mut self, outer: PopupFrame, trigger: PopupFrame, key_height: i32, lift: i32) -> u32 {
        self.0.menu_columns(&menu_key(outer, trigger, key_height, lift))
    }

    #[napi(catch_unwind)]
    pub fn menu_room(&mut self, outer: PopupFrame, trigger: PopupFrame, key_height: i32, lift: i32) -> Option<i32> {
        self.0.menu_room(&menu_key(outer, trigger, key_height, lift))
    }

    #[napi(catch_unwind)]
    pub fn menu_shown(&mut self, punctuation: HashMap<String, String>) -> Vec<String> {
        self.0.menu_shown(punctuation)
    }

    #[napi(catch_unwind)]
    pub fn menu_place(
        &mut self,
        outer: PopupFrame,
        trigger: PopupFrame,
        key_height: i32,
        lift: i32,
        key_width: f64,
    ) -> Option<SwipeMenuGrid> {
        self.0.menu_place(menu_key(outer, trigger, key_height, lift), key_width.round() as i32)
    }

    #[napi(catch_unwind)]
    pub fn editor_delete(&mut self) {
        self.0.editor_delete()
    }

    #[napi(catch_unwind)]
    pub fn editor_toggle(&mut self, mark: String) {
        self.0.editor_toggle(&mark)
    }

    #[napi(catch_unwind)]
    pub fn editor_add(&mut self, text: String, mark: String) -> SwipeAdded {
        self.0.editor_add(&text, &mark)
    }

    #[napi(catch_unwind)]
    pub fn editor_add_command(&mut self, command: String) -> bool {
        self.0.editor_add_command(&command)
    }

    #[napi(catch_unwind)]
    pub fn save_key(
        &mut self,
        slot_key: String,
        up: SwipeSlotData,
        down: SwipeSlotData,
        left: Option<SwipeSlotData>,
        right: Option<SwipeSlotData>,
    ) -> bool {
        let changed = self.0.save_key(&slot_key, &up, &down, left.as_ref(), right.as_ref());
        self.did(changed)
    }

    #[napi(catch_unwind)]
    pub fn take_scroll(&mut self, stored: String) {
        self.0.take_scroll(&stored);
    }

    #[napi(catch_unwind)]
    pub fn save_scroll(&mut self) -> bool {
        self.0.save_scroll()
    }

    #[napi(catch_unwind)]
    pub fn reset_scroll(&mut self, id: String) -> bool {
        self.0.reset_scroll(&id)
    }

    #[napi(catch_unwind)]
    pub fn scroll_newer(&self) -> bool {
        self.0.scroll_newer()
    }

    #[napi(catch_unwind)]
    pub fn scroll_rows(&self) -> Vec<SwipeScrollRow> {
        self.0.scroll_rows()
    }

    #[napi(catch_unwind)]
    pub fn swipe_commands(&self, stored: Option<String>) -> Vec<String> {
        SwipeDoor::swipe_commands(stored.as_deref())
    }

    #[napi(catch_unwind)]
    pub fn command_groups(&self, scroll: bool, stored: Option<String>) -> Vec<SwipeCommandGroup> {
        SwipeDoor::command_groups(scroll, stored.as_deref())
    }

    #[napi(catch_unwind)]
    pub fn can_undo(&self) -> bool {
        self.0.can_undo()
    }

    #[napi(catch_unwind)]
    pub fn too_long(&self) -> bool {
        self.0.too_long()
    }

    #[napi(catch_unwind)]
    pub fn undo(&mut self) -> bool {
        let changed = self.0.undo();
        self.did(changed)
    }

    #[napi(catch_unwind)]
    pub fn apply_preset(&mut self, first_up: bool) -> bool {
        let changed = self.0.apply_preset(first_up);
        self.did(changed)
    }

    #[napi(catch_unwind)]
    pub fn flip_all(&mut self) -> bool {
        let changed = self.0.flip_all();
        self.did(changed)
    }

    #[napi(catch_unwind)]
    pub fn flip(&mut self, keys: Vec<String>) -> bool {
        let changed = self.0.flip(&keys);
        self.did(changed)
    }

    #[napi(catch_unwind)]
    pub fn set_all(&mut self, keys: Vec<String>, way: i32, first: bool) -> bool {
        let changed = self.0.set_all(&keys, way, first);
        self.did(changed)
    }

    #[napi(catch_unwind)]
    pub fn reset_keys(&mut self, keys: Vec<String>) -> bool {
        let changed = self.0.reset_keys(&keys);
        self.did(changed)
    }

    #[napi(catch_unwind)]
    pub fn reset_key(&mut self, slot_key: String, long_press: String) -> bool {
        let changed = self.0.reset_key(&slot_key, &long_press);
        self.did(changed)
    }

    #[napi(catch_unwind)]
    pub fn can_reset_all(&self) -> bool {
        self.0.can_reset_all()
    }

    #[napi(catch_unwind)]
    pub fn reset_all_says(&self) -> String {
        self.0.reset_all_says()
    }

    #[napi(catch_unwind)]
    pub fn reset_all(&mut self) -> bool {
        let changed = self.0.reset_all();
        self.did(changed)
    }
}

/// What a text with 使用变量 types at `clock` (yyyyMMddHHmmss, local); `item`: a long press's item.
#[napi(catch_unwind)]
pub fn swipe_variables_now(text: String, clock: f64, item: bool) -> SwipeVariables {
    crate::swipe_page::variables_now(&text, clock as i64, item)
}

/// 滑动图标位置's nine places and which way on has each; free, as making a door would overwrite the kept undo step.
#[napi(catch_unwind)]
pub fn mark_places(on: Vec<bool>, positions: Vec<String>) -> Vec<crate::swipe_page::MarkPlace> {
    crate::swipe_page::mark_places(&on, &positions)
}
