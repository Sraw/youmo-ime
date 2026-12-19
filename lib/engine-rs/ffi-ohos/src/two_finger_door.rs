//! 手势's page (Android's GestureSettingsFragment): what each way of a two-finger swipe runs (`two_finger_gestures`),
//! by board's two_finger so the keyboard reads the same.
use crate::scene::DONE;
use crate::swipe_page::SwipeCommandGroup;
use youmo_board::shortcut;
use youmo_board::swipe_slots::Way;
use youmo_board::two_finger::{self, Gestures};

/// `two_finger_gestures` read: on or off, then each way (up, down, left, right) as shown: a command's key, `none`, or
/// a later version's.
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(object))]
pub struct TwoFingerShown {
    pub on: bool,
    pub ways: Vec<String>,
}

#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(catch_unwind))]
pub fn two_finger_shown(stored: String) -> TwoFingerShown {
    let g = Gestures::parse(&stored);
    TwoFingerShown { on: g.on, ways: Way::ALL.iter().map(|w| g.shown(*w).to_string()).collect() }
}

/// [stored] with [way] (`up` and the others) set to the command of [key] (`none`: none); [way] '': turned on or off by
/// [key] `on`/`off`.
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(catch_unwind))]
pub fn two_finger_with(stored: String, way: String, key: String) -> String {
    two_finger::with(&stored, &way, &key)
}

/// The commands a way may run here ([DONE]'s), under the key swipes' groups, in the picker's order after 无.
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(catch_unwind))]
pub fn two_finger_offered() -> Vec<SwipeCommandGroup> {
    let here = two_finger::offered().into_iter().filter(|c| DONE.contains(c));
    shortcut::grouped(here)
        .into_iter()
        .map(|(g, c)| SwipeCommandGroup { group: g.key().into(), commands: c.iter().map(|c| c.key().into()).collect() })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use youmo_board::two_finger::DEFAULT;

    #[test]
    fn a_way_is_set_and_read_back() {
        let shown = two_finger_shown(String::new());
        assert!(shown.on);
        let g = Gestures::default();
        assert_eq!(shown.ways, Way::ALL.map(|w| g.shown(w).to_string()));
        let none = two_finger_with(DEFAULT.into(), "down".into(), "none".into());
        assert_eq!(two_finger_shown(none.clone()).ways[1], "none");
        let off = two_finger_with(none, String::new(), "off".into());
        assert!(!two_finger_shown(off).on);
    }

    #[test]
    fn what_this_keyboard_cannot_do_is_not_offered() {
        let offered: Vec<String> = two_finger_offered().into_iter().flat_map(|g| g.commands).collect();
        assert!(offered.iter().all(|k| DONE.iter().any(|c| c.key() == k)));
        assert!(offered.contains(&"filter_kind".to_string()) && !offered.contains(&"swipe_select".to_string()));
    }

    #[test]
    fn the_commands_are_offered_under_the_key_swipes_groups() {
        let groups = two_finger_offered();
        let keys: Vec<&str> = groups.iter().map(|g| g.group.as_str()).collect();
        assert_eq!(keys, ["edit", "cursor", "panel", "keyboard", "switch", "stroke"]);
        let stroke = &groups[5].commands;
        assert!(stroke.contains(&"tone_1".to_string()) && stroke.contains(&"filter_kind".to_string()), "{stroke:?}");
        assert!(groups[3].commands.contains(&"toolbar".to_string()));
    }
}
