//! 按键字符和快捷键's 宠物 card (Android's PetActionsCard): what tapping, double-tapping and swiping the pet run
//! (`pet_actions`), and forgetting where it was dragged (`pet_spots`), by board's pet stores so the keyboard reads the same.
use youmo_board::pet_stores::{Gesture, PetActions, PetSpots, offered};
use youmo_board::shortcut::KeyCommand;

/// `pet_actions` read: each gesture's command key (`tap`, `double`, `swipe` in turn), '' for none; newer, a later
/// version's, kept as it is and not edited.
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(object))]
pub struct PetActionsRead {
    pub commands: Vec<String>,
    pub newer: bool,
}

#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(catch_unwind))]
pub fn pet_actions_read(text: String) -> PetActionsRead {
    let a = PetActions::parse(&text);
    PetActionsRead {
        commands: Gesture::ALL.iter().map(|g| a.get(*g).map_or("", KeyCommand::key).to_string()).collect(),
        newer: a.newer(),
    }
}

/// `pet_actions` with gesture [index] (0 tap, 1 double, 2 swipe) running [command] ('' for none); unchanged where it
/// is a later version's.
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(catch_unwind))]
pub fn pet_actions_set(text: String, index: u32, command: String) -> String {
    let mut a = PetActions::parse(&text);
    let Some(g) = usize::try_from(index).ok().and_then(|i| Gesture::ALL.get(i)) else { return text };
    if a.newer() {
        return text;
    }
    a.set(*g, KeyCommand::of_key(&command));
    a.serialize()
}

/// The commands a pet can run here, as keys, in the picker's order; `stored` the gesture's own.
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(catch_unwind))]
pub fn pet_actions_offered(stored: Option<String>) -> Vec<String> {
    crate::scene::offered_here(offered(), stored.as_deref())
}

/// Whether `pet_spots` holds a place the pet was dragged to (宠物位置恢复默认 then does something).
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(catch_unwind))]
pub fn pet_spots_set(text: String) -> bool {
    !PetSpots::parse(&text).is_empty()
}

/// `pet_spots` with every place forgotten; unchanged where it is a later version's.
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(catch_unwind))]
pub fn pet_spots_cleared(text: String) -> String {
    let mut s = PetSpots::parse(&text);
    if s.newer() {
        return text;
    }
    s.clear();
    s.serialize()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_gesture_is_set_and_read_back() {
        let none = pet_actions_read(String::new());
        assert_eq!(none.commands, ["", "", ""]);
        let first = pet_actions_offered(None)[0].clone();
        let set = pet_actions_set(String::new(), 1, first.clone());
        assert_eq!(pet_actions_read(set.clone()).commands, ["".to_string(), first, "".to_string()]);
        assert_eq!(pet_actions_read(pet_actions_set(set, 1, String::new())).commands, ["", "", ""]);
    }

    #[test]
    fn a_later_versions_text_is_kept() {
        let later = "@9\nwhatever".to_string();
        assert!(pet_actions_read(later.clone()).newer);
        assert_eq!(pet_actions_set(later.clone(), 0, pet_actions_offered(None)[0].clone()), later);
        assert_eq!(pet_spots_cleared(later.clone()), later);
    }

    // IME Kit undoes nothing: neither offered, one stored still shown; voice is here
    // @Uat("KB-393")
    #[test]
    fn only_what_is_done_here_is_offered_and_one_stored_stays_shown() {
        use crate::swipe_page::SwipeDoor;
        let offered = [SwipeDoor::swipe_commands(None), SwipeDoor::scroll_commands(), pet_actions_offered(None)];
        for key in ["undo", "redo"] {
            assert!(offered.iter().all(|l| !l.iter().any(|c| c == key)), "{key}: {offered:?}");
        }
        assert_eq!(offered[0].len(), crate::scene::DONE.len());
        assert!(offered.iter().all(|l| l.iter().any(|c| c == "voice")), "{offered:?}");
        let here = |l: Vec<String>| l.contains(&"undo".to_string());
        assert!(here(SwipeDoor::swipe_commands(Some("undo"))) && here(pet_actions_offered(Some("undo".into()))));
    }

    #[test]
    fn spots_are_forgotten() {
        assert!(!pet_spots_set(String::new()));
        assert!(!pet_spots_set(pet_spots_cleared("@1".into())));
    }
}
