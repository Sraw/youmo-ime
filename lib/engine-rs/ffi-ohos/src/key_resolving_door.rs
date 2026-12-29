//! [crate::key_resolving] for ArkTS: the keyboard's keys from the user's lists and swipes, its scroll columns' items.
use std::collections::HashMap;

use napi_derive_ohos::napi;

use crate::key_resolving::{self, Keys, KeysState, ScrollCell};
use crate::ohos::SceneLayout;
use crate::scene::{DONE, KeyList};

/// The keyboard's thread alone; made anew for another layout, `key_lists` or `key_swipes`.
#[napi]
pub struct KeyResolving(Keys);

#[napi]
impl KeyResolving {
    #[napi(catch_unwind)]
    pub fn set_state(&mut self, state: KeysState) {
        self.0.set_state(state);
    }

    #[napi(catch_unwind)]
    pub fn lists(&mut self) -> Vec<KeyList> {
        self.0.lists()
    }

    #[napi(catch_unwind)]
    pub fn drawn_templates(&mut self) -> Vec<String> {
        self.0.drawn_templates()
    }

    #[napi(catch_unwind)]
    pub fn marks(&mut self) -> String {
        self.0.marks()
    }

    #[napi(catch_unwind)]
    pub fn readings(&mut self) -> HashMap<String, String> {
        self.0.readings()
    }

    #[napi(catch_unwind)]
    pub fn pressed(&mut self) -> String {
        self.0.pressed()
    }
}

/// [layout]'s keys with `key_lists` ([lists], none where unset) and `key_swipes` ([swipes]); null for a layout not
/// read. [semicolon]: 双拼's scheme types `;`; [split]: the letters are in halves.
#[napi(catch_unwind)]
pub fn key_resolving(
    layout: &SceneLayout,
    lists: Option<String>,
    swipes: String,
    semicolon: bool,
    split: bool,
) -> Option<KeyResolving> {
    Keys::new(&layout.0, lists.as_deref(), &swipes, semicolon, split, &DONE).map(KeyResolving)
}

/// An item of variables' [template] filled in at [clock] (yyyyMMddHHmmss) as it is typed.
#[napi(catch_unwind)]
pub fn fill_in(template: String, clock: f64) -> String {
    key_resolving::fill_in(&template, clock as i64)
}

/// A scroll column's items from `scroll_lists` ([store]); null for the syllables. [kind]: `scroll` or `nine-side`;
/// [list] the layout's; [ime] by name (`english` types differently).
#[napi(catch_unwind)]
#[allow(clippy::too_many_arguments)]
pub fn scroll_cells(
    store: String,
    kind: String,
    list: Option<String>,
    field: String,
    ime: String,
    composing: bool,
    punctuation: HashMap<String, String>,
    password: bool,
    clock: f64,
) -> Option<Vec<ScrollCell>> {
    key_resolving::scroll_cells(
        &store,
        &kind,
        list.as_deref(),
        &field,
        &ime,
        composing,
        &punctuation,
        password,
        clock as i64,
    )
}

/// A scroll column's long press menu on `list`'s item at `index` of [store]: `front`, `edit`, `remove`.
#[napi(catch_unwind)]
pub fn scroll_menu(
    store: String,
    list: String,
    index: u32,
    read_only: bool,
) -> Vec<crate::scroll_menu::ScrollMenuEntry> {
    crate::scroll_menu::entries(&store, &list, index, read_only)
}

/// [op] picked in the menu opened over [opened], on [now]; null where nothing changes.
#[napi(catch_unwind)]
#[allow(clippy::too_many_arguments)]
pub fn scroll_menu_change(
    opened: String,
    now: String,
    list: String,
    index: u32,
    shows: Option<String>,
    op: String,
    read_only: bool,
) -> Option<crate::scroll_menu::ScrollMenuChange> {
    crate::scroll_menu::change(&opened, &now, &list, index, shows.as_deref(), &op, read_only)
}

/// The item a scroll column comes to rest on, its first in view: the nearest whole one.
#[napi(catch_unwind)]
pub fn scroll_rest_item(scrolled: f64, item_size: f64, count: u32, show: u32) -> u32 {
    youmo_board::scroll_column::rest_item(scrolled as f32, item_size as f32, count as usize, show as usize) as u32
}

/// The change's undo on [now]; null where the list changed since.
#[napi(catch_unwind)]
pub fn scroll_menu_undone(now: String, list: String, before: String, after: String, read_only: bool) -> Option<String> {
    crate::scroll_menu::undone(&now, &list, &before, &after, read_only)
}
