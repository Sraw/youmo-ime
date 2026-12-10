//! A scroll column's long press menu on the keyboard (Android's ScrollColumn through RustScrollMenu): board's
//! [ScrollListMenu] over `scroll_lists` as stored, the text in and out, as the keyboard writes the setting itself.

use youmo_board::scroll_list_menu::{Op, ScrollListMenu, Undo};
use youmo_board::scroll_list_store::ScrollListStore;

/// `op`: `front`, `edit` or `remove`; `enabled` false shown faded.
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(object))]
#[derive(Clone, Debug, PartialEq)]
pub struct ScrollMenuEntry {
    pub op: String,
    pub enabled: bool,
}

/// A pick's result: `store` to write as `scroll_lists`; `before` and `after` the whole text either side, for its undo.
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(object))]
#[derive(Clone, Debug, PartialEq)]
pub struct ScrollMenuChange {
    pub store: String,
    pub before: String,
    pub after: String,
}

const OPS: [(Op, &str); 3] = [(Op::ToFront, "front"), (Op::Edit, "edit"), (Op::Remove, "remove")];

fn op_of(name: &str) -> Option<Op> {
    OPS.iter().find(|(_, n)| *n == name).map(|(op, _)| *op)
}

fn name_of(op: Op) -> &'static str {
    OPS.iter().find(|(o, _)| *o == op).map_or("", |(_, n)| n)
}

// on the item at `index` of `list` as `opened` (the text when the menu opened) had it
fn menu(opened: &str, list: &str, index: u32) -> Option<ScrollListMenu> {
    let item = ScrollListStore::parse(opened).get(list).into_iter().nth(index as usize)?;
    Some(ScrollListMenu { list: list.into(), index: index as usize, item })
}

/// What the menu offers; empty where the item is gone. `read_only`: not readable or written by a later version.
pub fn entries(store: &str, list: &str, index: u32, read_only: bool) -> Vec<ScrollMenuEntry> {
    let lists = ScrollListStore::parse(store);
    let entries = menu(store, list, index).and_then(|m| m.entries(&lists, read_only || lists.newer()));
    entries
        .unwrap_or_default()
        .into_iter()
        .map(|e| ScrollMenuEntry { op: name_of(e.op).into(), enabled: e.enabled })
        .collect()
}

/// `op` on the menu opened over `opened`, done on `now`; None where nothing changes (moved, gone, `edit`, or the
/// column `shows` another list now).
pub fn change(
    opened: &str,
    now: &str,
    list: &str,
    index: u32,
    shows: Option<&str>,
    op: &str,
    read_only: bool,
) -> Option<ScrollMenuChange> {
    let m = menu(opened, list, index)?;
    let mut lists = ScrollListStore::parse(now);
    m.change(&mut lists, shows, op_of(op)?, read_only)?;
    let store = lists.serialize();
    Some(ScrollMenuChange { store: store.clone(), before: now.into(), after: store })
}

/// `before`'s list again in `now`; None where it changed since `after`.
pub fn undone(now: &str, list: &str, before: &str, after: &str, read_only: bool) -> Option<String> {
    let undo = Undo {
        list: list.into(),
        before: ScrollListStore::parse(before).stored(list),
        after: ScrollListStore::parse(after).stored(list),
    };
    let mut lists = ScrollListStore::parse(now);
    undo.undo(&mut lists, read_only).then(|| lists.serialize())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ops(e: &[ScrollMenuEntry]) -> Vec<&str> {
        e.iter().map(|e| e.op.as_str()).collect()
    }

    #[test]
    fn the_first_has_no_front_and_a_later_one_moves_there_and_back() {
        assert_eq!(ops(&entries("", "number", 0, false)), ["edit", "remove"]);
        assert_eq!(ops(&entries("", "number", 3, false)), ["front", "edit", "remove"]);
        let c = change("", "", "number", 3, Some("number"), "front", false).unwrap();
        let moved = ScrollListStore::parse(&c.store).get("number");
        assert_eq!(format!("{:?}", moved[0]), format!("{:?}", ScrollListStore::parse("").get("number")[3]));
        let back = undone(&c.store, "number", &c.before, &c.after, false).unwrap();
        assert_eq!(ScrollListStore::parse(&back).get("number"), ScrollListStore::parse("").get("number"));
    }

    #[test]
    fn a_removed_item_is_gone_and_nothing_is_done_where_the_list_moved_on() {
        let c = change("", "", "number", 0, Some("number"), "remove", false).unwrap();
        assert_eq!(
            ScrollListStore::parse(&c.store).get("number").len(),
            ScrollListStore::parse("").get("number").len() - 1
        );
        // the menu opened on the old list: its item is no longer at 0
        assert_eq!(change("", &c.store, "number", 0, Some("number"), "remove", false), None);
        // another field's column, edit, read only: nothing
        assert_eq!(change("", "", "number", 0, Some("url"), "remove", false), None);
        assert_eq!(change("", "", "number", 0, Some("number"), "edit", false), None);
        assert_eq!(change("", "", "number", 0, Some("number"), "remove", true), None);
        assert!(entries("", "number", 0, true).iter().all(|e| !e.enabled));
        // changed since: the undo does nothing
        let again = change(&c.store, &c.store, "number", 0, Some("number"), "remove", false).unwrap();
        assert_eq!(undone(&again.store, "number", &c.before, &c.after, false), None);
    }
}
