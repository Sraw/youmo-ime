//! The user's `key_lists` (按键字符和快捷键's long-press characters, a restored backup's) over the built-in lists; a scroll
//! column's fingers and the menu of a held item, which changes `scroll_lists`.

use crate::panics::calm;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};

use youmo_board::key_resolver::KeyPopup;
use youmo_board::posted::NEVER;
use youmo_board::scroll_column::ScrollColumnTouch;
use youmo_board::scroll_list_menu::{Op, ScrollListMenu, Undo};
use youmo_board::scroll_list_store::ScrollListStore;

use crate::scene::{KeyList, SceneLayout, commit_of};

#[uniffi::export]
impl SceneLayout {
    /// Each named key the user's [lists] set, as [key_lists](SceneLayout::key_lists) has a built-in one: no items where
    /// switched off; [punctuation] the engine's now, [clock] (yyyyMMddHHmmss) filling in variables.
    pub fn user_key_lists(
        &self,
        caps: bool,
        lists: String,
        punctuation: HashMap<String, String>,
        clock: i64,
    ) -> Vec<KeyList> {
        calm(Vec::new, || {
            youmo_board::key_slots::listed(&self.0, &lists, caps, &punctuation, clock)
                .into_iter()
                .map(|(name, key)| {
                    let (items, row, focus, templates, centred) = match &key.popup {
                        Some(KeyPopup::Items { items, in_row, focus, templates, centred, .. }) => {
                            let templates = templates.iter().map(|t| t.clone().unwrap_or_default()).collect();
                            (items.clone(), (*in_row).max(0), *focus as i32, templates, *centred)
                        }
                        _ => (Vec::new(), 0, 0, Vec::new(), false),
                    };
                    let first =
                        key.first.as_ref().and_then(|f| items.iter().position(|i| i == f)).map_or(-1, |i| i as i32);
                    KeyList {
                        name,
                        commits: items.iter().map(|i| commit_of(&i.commit)).collect(),
                        items: items.into_iter().map(|i| i.text).collect(),
                        row,
                        first,
                        focus,
                        templates,
                        centred,
                    }
                })
                .collect()
        })
    }
}

/// The fingers on a scroll column, whose own view scrolls and taps its items ([ScrollColumnTouch]); in points.
#[derive(uniffi::Object)]
pub struct ColumnTouch(Mutex<ScrollColumnTouch<String>>);

impl ColumnTouch {
    fn inner(&self) -> MutexGuard<'_, ScrollColumnTouch<String>> {
        self.0.lock().unwrap_or_else(|p| p.into_inner())
    }
}

#[uniffi::export]
impl ColumnTouch {
    #[uniffi::constructor]
    pub fn new(slop: i32) -> Arc<Self> {
        Arc::new(ColumnTouch(Mutex::new(ScrollColumnTouch::new(slop))))
    }

    /// The first finger, on the [index]th item, [item]; nil: on none, or a syllable. When to [wake](Self::wake) it, -1
    /// for never.
    #[allow(clippy::too_many_arguments)]
    pub fn down(
        &self,
        now: i64,
        x: f32,
        y: f32,
        scrolled: i32,
        index: u32,
        item: Option<String>,
        long_press_ms: i64,
    ) -> i64 {
        calm(
            || -1,
            || {
                let mut touch = self.inner();
                touch.down(now, x, y, scrolled, item.map(|i| (index as usize, i)), long_press_ms);
                Some(touch.wake_at()).filter(|&at| at != NEVER).unwrap_or(-1)
            },
        )
    }

    /// Whether a press still waits for its menu.
    pub fn moved(&self, x: f32, y: f32, scrolled: i32) -> bool {
        calm(
            || false,
            || {
                let mut touch = self.inner();
                touch.moved(x, y, scrolled);
                touch.wake_at() != NEVER
            },
        )
    }

    pub fn up(&self) {
        calm(|| (), || self.inner().up());
    }

    /// The item whose menu is due, [items] the column's now.
    pub fn wake(&self, now: i64, items: Vec<String>) -> Option<u32> {
        calm(|| None, || self.inner().wake(now, |i| items.get(i).cloned()).map(|i| i as u32))
    }

    pub fn menu_opened(&self) {
        calm(|| (), || self.inner().menu_opened());
    }

    /// Another finger landed: whether the first's press goes too.
    pub fn crowded(&self, scrolled: i32) -> bool {
        calm(|| false, || self.inner().crowded(scrolled))
    }
}

/// `op`: `front`, `edit` or `remove`; not `enabled`: shown faded.
#[derive(uniffi::Record, Clone, Debug, PartialEq, Eq)]
pub struct ColumnEntry {
    pub op: String,
    pub enabled: bool,
}

const OPS: [(Op, &str); 3] = [(Op::ToFront, "front"), (Op::Edit, "edit"), (Op::Remove, "remove")];

/// The menu of a column's held item ([ScrollListMenu]).
#[derive(uniffi::Object)]
pub struct ColumnMenu {
    menu: ScrollListMenu,
    entries: Vec<ColumnEntry>,
}

/// Of the [index]th item of [list] in `scroll_lists` as stored; nil where it is gone.
#[uniffi::export]
pub fn column_menu(lists: String, list: String, index: u32) -> Option<Arc<ColumnMenu>> {
    calm(
        || None,
        || {
            let store = ScrollListStore::parse(&lists);
            let index = index as usize;
            let item = store.get(&list).into_iter().nth(index)?;
            let menu = ScrollListMenu { list, index, item };
            let entry = |e: youmo_board::scroll_list_menu::Entry| {
                let op = OPS.iter().find(|(op, _)| *op == e.op)?.1;
                Some(ColumnEntry { op: op.into(), enabled: e.enabled })
            };
            let entries = menu.entries(&store, store.newer())?.into_iter().filter_map(entry).collect();
            Some(Arc::new(ColumnMenu { menu, entries }))
        },
    )
}

#[uniffi::export]
impl ColumnMenu {
    pub fn entries(&self) -> Vec<ColumnEntry> {
        self.entries.clone()
    }

    /// [op] done on the lists as they are [now], the column showing [shows]; nil where it changes nothing.
    pub fn change(&self, now: String, shows: String, op: String) -> Option<Arc<ColumnChange>> {
        calm(
            || None,
            || {
                let op = OPS.iter().find(|(_, name)| *name == op)?.0;
                let mut store = ScrollListStore::parse(&now);
                let read_only = store.newer();
                let undo = self.menu.change(&mut store, Some(&shows), op, read_only)?;
                Some(Arc::new(ColumnChange { lists: store.serialize(), undo }))
            },
        )
    }
}

/// A change made, and its undo.
#[derive(uniffi::Object)]
pub struct ColumnChange {
    lists: String,
    undo: Undo,
}

#[uniffi::export]
impl ColumnChange {
    /// What to store as `scroll_lists`.
    pub fn lists(&self) -> String {
        self.lists.clone()
    }

    /// The lists as they are [now] with the change taken back; nil where its list changed since.
    pub fn undone(&self, now: String) -> Option<String> {
        calm(
            || None,
            || {
                let mut store = ScrollListStore::parse(&now);
                let read_only = store.newer();
                self.undo.undo(&mut store, read_only).then(|| store.serialize())
            },
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use youmo_scene::built_in;

    #[test]
    fn a_users_list_is_the_keys_and_off_is_none() {
        let l = SceneLayout::new(built_in::layout("qwerty").unwrap().into(), HashMap::new());
        let lists = l.user_key_lists(false, "@2\nfull/q\tset\t:Q\tq\tQ\nfull/w\toff".into(), HashMap::new(), 0);
        assert_eq!(lists.len(), 2);
        let (q, w) = (&lists[0], &lists[1]);
        assert_eq!((q.name.as_str(), q.items.clone(), q.first), ("full/q", vec!["q".to_string(), "Q".into()], 1));
        assert_eq!(q.commits.len(), 2);
        assert!(w.name == "full/w" && w.items.is_empty() && w.first == -1);
        assert!(l.user_key_lists(false, String::new(), HashMap::new(), 0).is_empty());
    }

    #[test]
    fn a_held_items_menu_changes_its_list_and_undoes_it() {
        let lists = "@1\nnine\tt|a\tt|b".to_string();
        let ops = |lists: &str, i| {
            let m = column_menu(lists.into(), "nine".into(), i).unwrap();
            m.entries().into_iter().map(|e| e.op).collect::<Vec<_>>()
        };
        assert_eq!(ops(&lists, 1), ["front", "edit", "remove"]);
        assert_eq!(ops(&lists, 0), ["edit", "remove"]);
        assert_eq!(ops("@1\nnine\tt|a", 0), ["edit"], "the only one stays");
        assert!(column_menu(lists.clone(), "nine".into(), 2).is_none());
        let menu = column_menu(lists.clone(), "nine".into(), 1).unwrap();
        assert!(menu.change(lists.clone(), "url".into(), "front".into()).is_none(), "another list shown");
        let moved = menu.change(lists.clone(), "nine".into(), "front".into()).unwrap();
        assert_eq!(ops(&moved.lists(), 0), ["edit", "remove"]);
        assert_ne!(moved.lists(), lists);
        assert_eq!(moved.undone(moved.lists()).as_deref(), Some(lists.as_str()));
        assert!(moved.undone("@1\nnine\tt|c".into()).is_none(), "changed since");
    }

    #[test]
    fn a_column_is_held_by_one_finger_that_stays() {
        let items = || vec!["a".to_string(), "b".into()];
        let t = ColumnTouch::new(8);
        assert_eq!(t.down(0, 5.0, 5.0, 0, 1, Some("b".into()), 300), 300);
        assert!(t.moved(9.0, 9.0, 0));
        assert_eq!(t.wake(300, items()), Some(1));
        let t = ColumnTouch::new(8);
        t.down(0, 5.0, 5.0, 0, 1, Some("b".into()), 300);
        assert!(!t.moved(5.0, 20.0, 0));
        let t = ColumnTouch::new(8);
        t.down(0, 5.0, 5.0, 0, 1, Some("b".into()), 300);
        assert!(t.crowded(0));
        assert_eq!(t.wake(300, items()), None);
        let t = ColumnTouch::new(8);
        t.down(0, 5.0, 5.0, 0, 1, Some("b".into()), 300);
        assert!(!t.crowded(12), "the drag goes on");
        assert_eq!(ColumnTouch::new(8).down(0, 5.0, 5.0, 0, 0, None, 300), -1);
    }
}
