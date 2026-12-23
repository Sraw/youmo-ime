//! The user's `key_lists` (按键字符和快捷键's long-press characters, a restored backup's) over the built-in lists.

use crate::panics::calm;
use std::collections::HashMap;

use youmo_board::key_resolver::KeyPopup;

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
                    let (items, row, focus) = match &key.popup {
                        Some(KeyPopup::Items { items, in_row, focus, .. }) => {
                            (items.clone(), (*in_row).max(0), *focus as i32)
                        }
                        _ => (Vec::new(), 0, 0),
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
                    }
                })
                .collect()
        })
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
}
