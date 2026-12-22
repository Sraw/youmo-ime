//! What the screen reader finds on the drawn keys: youmo-board's `a11y_tree` in the app's Chinese words.

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;
use youmo_board::a11y_tree::{KeyA11y, KeyTaps};
use youmo_board::a11y_words::word;
use youmo_board::glide::Ways;
use youmo_board::key_resolver::{KeyResolver, KeyState as Keys};
use youmo_board::swipe_slots::SwipeSlots;
use youmo_engine::phrase::Now;
use youmo_scene::layout::model::Face;
use youmo_scene::scene::{KeyNode, KeyState};
use youmo_scene::shape::{Point, Rect, Shape};
use youmo_scene::wire::{LayoutText, layout_nodes};

/// A key as the scene's bytes have it, `states` in `KeyState::ALL`'s order.
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(object))]
#[derive(Clone, Debug, Default)]
pub struct DrawnKey {
    pub id: String,
    pub role: Option<String>,
    pub label: Option<String>,
    /// The layout's `a11y=`; napi would spell that a11Y.
    pub named: String,
    pub states: Vec<u32>,
    pub bounds: Vec<f64>,
    pub long_press: Option<String>,
}

#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(object))]
#[derive(Clone, Debug, PartialEq)]
pub struct KeySaid {
    pub words: String,
    pub state: String,
    pub bounds: Vec<i32>,
    pub clicks: bool,
}

fn node(k: DrawnKey) -> KeyNode {
    let side = |i: usize| k.bounds.get(i).copied().unwrap_or_default();
    let bounds = Rect::new(side(0), side(1), side(2), side(3));
    let at = || Point { x: 0.0, y: 0.0 };
    KeyNode {
        id: k.id,
        copy: 0,
        kind: String::new(),
        role: k.role,
        shape: Shape::rect(bounds),
        hit: Shape::rect(bounds),
        anchor: at(),
        up: at(),
        states: k.states.iter().filter_map(|&s| KeyState::ALL.get(s as usize).copied()).collect(),
        faces: BTreeMap::new(),
        a11y: k.named,
        actions: k.long_press.map(|does| ("long-press".into(), does)).into_iter().collect(),
        label: k.label,
        alt: None,
        alt_raw: None,
        popup: None,
        menu: vec![],
        sound: String::new(),
        own_sound: None,
        shortcut: None,
        letters: None,
        lean: false,
        face: Face::Default,
        margin: true,
        motion: None,
        fates: vec![],
        head: bounds,
        content: bounds,
        bounds,
    }
}

pub fn said(keys: Vec<DrawnKey>, number_pad: bool) -> Vec<KeySaid> {
    let said = |k: DrawnKey| {
        // a double tap held reaches the canvas as a finger: no long click is offered
        let taps = KeyTaps { enabled: true, long_clickable: false };
        let a = KeyA11y::of(&node(k), None, Some(taps), |name| word(name, number_pad));
        let clicks = a.clicks();
        KeySaid { words: a.said.description, state: a.said.state.unwrap_or_default(), bounds: a.bounds.into(), clicks }
    };
    keys.into_iter().map(said).collect()
}

/// What a swipe or a long press types first by key name, as the env's `alts` (BaseKeyboard.keyReadings), with the user's
/// `key_swipes`; `letters`: a table's names or roots are on the keys, a corner the letter.
pub fn readings(
    layout: &LayoutText,
    punctuation: HashMap<String, String>,
    swipes: &str,
    caps: bool,
    letters: bool,
    ways: Ways,
) -> HashMap<String, String> {
    let Some((variant, nodes)) = layout_nodes(layout) else { return HashMap::new() };
    // a reading is a corner: no variable asks the time
    let clock = || Now { year: 1970, month: 1, day: 1, weekday: 4, hour: 0, minute: 0, second: 0 };
    let mut keys = KeyResolver::new(variant, Default::default(), SwipeSlots::parse(swipes), nodes, Box::new(clock));
    let punctuation = Arc::new(punctuation.into_iter().collect());
    let state = Keys { caps, punctuation, letter_corners: letters, ways, ..Default::default() };
    keys.readings(&state).iter().cloned().collect()
}

#[cfg(target_env = "ohos")]
#[napi_derive_ohos::napi(catch_unwind)]
pub fn keys_said(keys: Vec<DrawnKey>, number_pad: bool) -> Vec<KeySaid> {
    said(keys, number_pad)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(role: &str, a11y: &str, states: &[KeyState]) -> DrawnKey {
        let at = |s: &KeyState| KeyState::ALL.iter().position(|a| a == s).unwrap() as u32;
        DrawnKey {
            id: role.into(),
            role: Some(role.into()),
            named: a11y.into(),
            states: states.iter().map(at).collect(),
            bounds: vec![1.4, 2.0, 30.6, 40.0],
            ..Default::default()
        }
    }

    // @Uat("AX-25")
    #[test]
    fn a_key_is_read_with_what_its_swipe_types() {
        let layout = |id: &str| LayoutText::new(youmo_scene::built_in::layout(id).unwrap().into(), HashMap::new());
        let read = |id: &str, letters, ways| readings(&layout(id), HashMap::new(), "", false, letters, ways);
        let up = Ways::vertical(true, false);
        let of = |r: HashMap<String, String>, name: &str| r.get(name).cloned().unwrap_or_default();
        assert_eq!(of(read("qwerty", false, up), "full/q"), "1");
        assert_eq!(of(read("qwerty", true, up), "full/q"), "q");
        assert_eq!(of(read("nine", false, Ways::BOTH), "t9/2"), "2");
        assert!(read("qwerty", false, Ways::vertical(false, true)).is_empty());
        let own = readings(&layout("qwerty"), HashMap::new(), "@1\tfirst-up\nfull/q.up\tnone", false, false, up);
        assert_eq!((of(own.clone(), "full/q"), of(own, "full/w")), (String::new(), "2".into()));
    }

    #[test]
    fn keys_are_said_in_the_apps_words_with_their_state() {
        let all = said(
            vec![
                key("shift", "a11y_key_shift", &[KeyState::Locked]),
                key("letter", "q，1", &[]),
                key("backspace", "a11y_key_backspace", &[KeyState::Disabled]),
                key("lock", "a11y_key_panel_lock", &[KeyState::Locked]),
            ],
            false,
        );
        let words = |i: usize| (all[i].words.as_str(), all[i].state.as_str(), all[i].clicks);
        assert_eq!(words(0), ("大小写", "大写锁定", true));
        assert_eq!(words(1), ("q，1", "", true));
        assert_eq!(words(2), ("退格", "", false));
        assert_eq!(words(3).0, "选完符号后返回");
        assert_eq!(all[0].bounds, [1, 2, 31, 40]);
    }
}
