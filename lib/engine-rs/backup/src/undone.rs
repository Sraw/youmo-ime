//! What a restore brought that this platform's keyboard does not do, told once it is over: the commands are kept as they
//! were, and work again on a platform that does them.

use crate::Platform;
use serde_json::Value;
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use youmo_board::custom_layouts::valid_id;
use youmo_board::layout_page;
use youmo_board::pet_stores::{Gesture, PetActions};
use youmo_board::scroll_list_store::ScrollListStore;
use youmo_board::shortcut::KeyCommand;
use youmo_board::swipe_slots::{SwipeOrientation, SwipeSlot, SwipeSlots, Way, preset_of};
use youmo_board::toolbar::{Button, Place, ToolbarConfig};
use youmo_board::two_finger::Gestures;
use youmo_scene::keys::scroll_defaults::{self, ScrollItem};
use youmo_scene::layout::user;

/// What this platform does, by the lists its settings pages leave commands out by.
pub struct Does<'a> {
    pub commands: &'a [KeyCommand],
    /// The bar's, by their keys.
    pub buttons: &'a [String],
    /// Of `space_long_press_behavior`'s values, but for None.
    pub space: &'a [&'a str],
}

const SPACE: &str = "space_long_press_behavior";

/// The commands a restore brought that this keyboard does not do.
#[derive(Debug, Default, PartialEq)]
pub struct Undone {
    /// Each once: a command's or a bar button's key, or `space:` and the long press's value; in the commands' order,
    /// then the bar's.
    pub commands: Vec<String>,
    /// Whose keyboard does them all: the backup's own, else Android's.
    pub works_on: &'static str,
}

/// What Android's keyboard alone does: the others' `DONE` and bar lack it.
pub fn android_alone(key: &str) -> bool {
    matches!(key, "undo" | "redo") || key.strip_prefix("space:").is_some_and(|v| v != "Voice")
}

fn on_bar(place: Place) -> bool {
    matches!(place, Place::Toolbar | Place::Left | Place::Right)
}

/// Of the settings restored ([Pending::settings_json](crate::Pending::settings_json)) of a backup `from` wrote, only
/// what the user set: a default, which every backup writes too, is nobody's choice. `layouts`: where the user's own are,
/// whose keys count in one chosen.
pub fn undone(settings_json: &str, from: &str, layouts: &Path, does: &Does) -> Undone {
    let read: Value = serde_json::from_str(settings_json).unwrap_or_default();
    let values = &read["values"];
    let text = |key: &str| values[key].as_str();
    let on = |key: &str| values[key].as_bool().unwrap_or(false);
    let mut commands: Vec<KeyCommand> = Vec::new();
    if let Some(stored) = text("key_swipes") {
        let slots = SwipeSlots::parse(stored);
        for way in Way::ALL.into_iter().filter(|w| on(&format!("swipe_{}", w.key()))) {
            for key in slots.keys().into_iter().filter(|k| slots.is_set_way(k, way)) {
                if let SwipeSlot::Command { command, .. } = slots.resolve_way(key, way)
                    && !is_preset(key, command)
                {
                    commands.push(command);
                }
            }
        }
    }
    if let Some(stored) = text("scroll_lists") {
        let (lists, own) = (ScrollListStore::parse(stored), ScrollListStore::default());
        for id in scroll_defaults::IDS {
            let was = own.get(id);
            for item in lists.get(id).into_iter().filter(|i| !was.contains(i)) {
                if let ScrollItem::Command(key) = item {
                    commands.extend(KeyCommand::of_key(&key));
                }
            }
        }
    }
    if let Some(stored) = text("two_finger_gestures") {
        let (set, own) = (Gestures::parse(stored).commands(), Gestures::default().commands());
        commands.extend(set.into_iter().zip(own).filter(|(now, was)| now != was).filter_map(|(now, _)| now));
    }
    if let Some(stored) = text("pet_actions") {
        let (pet, own) = (PetActions::parse(stored), PetActions::default());
        commands.extend(Gesture::ALL.into_iter().filter(|g| pet.get(*g) != own.get(*g)).filter_map(|g| pet.get(g)));
    }
    for id in layout_page::KEYS.into_iter().filter(|k| k.ends_with("_layout")).filter_map(text) {
        commands.extend(layout_commands(layouts, id));
    }
    let mut keys: BTreeSet<&str> = commands.iter().filter(|c| !does.commands.contains(c)).map(|c| c.key()).collect();
    if let Some(stored) = text("toolbar_buttons") {
        let (bar, own) = (ToolbarConfig::parse(stored), ToolbarConfig::default());
        let put = |b: Button| match (bar.place(b), own.place(b)) {
            (now, was) if on_bar(now) => !on_bar(was),
            (now, was) => now == Place::Panel && was != Place::Panel,
        };
        let here = |b: Button| b == Button::More || does.buttons.iter().any(|k| k == b.key());
        keys.extend(Button::settable().filter(|b| !here(*b) && put(*b)).map(Button::key));
    }
    let order = KeyCommand::ALL.iter().map(|c| c.1).chain(Button::ALL.into_iter().map(Button::key));
    let mut commands: Vec<String> = Vec::new();
    for key in order {
        if keys.remove(key) {
            commands.push(key.into());
        }
    }
    // Voice is what it does unset
    let space = text(SPACE).filter(|v| !v.is_empty() && !["None", "Voice"].contains(v) && !does.space.contains(v));
    commands.extend(space.map(|v| format!("space:{v}")));
    let theirs = from == Platform::Ohos.name() && !commands.iter().any(|c| android_alone(c));
    Undone { commands, works_on: if theirs { Platform::Ohos.name() } else { Platform::Android.name() } }
}

/// Android's own on `key`, whichever way it is swiped: turning all of them over is no choice of a command.
fn is_preset(key: &str, command: KeyCommand) -> bool {
    [Way::Up, Way::Down].into_iter().any(|w| {
        let own = [SwipeOrientation::FirstUp, SwipeOrientation::FirstDown].map(|o| preset_of(key, w, o));
        own.iter().any(|s| matches!(s, SwipeSlot::Command { command: c, .. } if *c == command))
    })
}

/// The commands on the keys of the user's layout `id` beyond its base's; none of a built-in one, or of one that does
/// not read.
fn layout_commands(layouts: &Path, id: &str) -> Vec<KeyCommand> {
    if !valid_id(id) {
        return Vec::new();
    }
    let Ok(source) = fs::read_to_string(layouts.join(format!("{id}.xml"))) else { return Vec::new() };
    let acts = user::read(&source).map(|l| user::new_acts(&l)).unwrap_or_default();
    acts.iter().filter_map(|a| KeyCommand::of_key(a.action.strip_prefix("shortcut:")?)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Map, json};
    use youmo_settings::schema::{Value as Setting, schema};

    const IOS: &[KeyCommand] = &[
        KeyCommand::Copy,
        KeyCommand::Cut,
        KeyCommand::Paste,
        KeyCommand::Clear,
        KeyCommand::Restore,
        KeyCommand::EditMenu,
        KeyCommand::Panel,
        KeyCommand::FilterKind,
    ];

    /// A backup's settings: every one at its default but [set].
    fn settings(set: &[(&str, serde_json::Value)]) -> String {
        let mut values = Map::new();
        for d in schema() {
            match d.default {
                Some(Setting::Bool(b)) => _ = values.insert(d.key.into(), b.into()),
                Some(Setting::Text(t)) => _ = values.insert(d.key.into(), t.into()),
                _ => {}
            }
        }
        values.extend(set.iter().map(|(k, v)| ((*k).to_owned(), v.clone())));
        json!({"v": 1, "values": values}).to_string()
    }

    fn told_in(layouts: &Path, set: &[(&str, serde_json::Value)]) -> Vec<String> {
        let buttons = ["emoji", "hide", "globe", "cursor_move", "clipboard"].map(String::from);
        undone(&settings(set), "android", layouts, &Does { commands: IOS, buttons: &buttons, space: &[] }).commands
    }

    fn told(key: &str, value: &str) -> Vec<String> {
        let ways = ["swipe_up", "swipe_down", "swipe_left", "swipe_right"].map(|w| (w, json!(true)));
        told_in(Path::new("none"), &[&ways[..], &[(key, json!(value))]].concat())
    }

    // @Uat("PR-143")
    #[test]
    fn a_backup_nobody_set_anything_in_says_nothing() {
        assert!(told_in(Path::new("none"), &[]).is_empty());
        let does = Does { commands: &[], buttons: &[], space: &[] };
        for none in [r#"{"v":1,"values":{}}"#, "", "[]"] {
            assert!(undone(none, "android", Path::new("none"), &does).commands.is_empty(), "{none}");
        }
        // every one of Android's own written out, turned over or as it was
        for orientation in [SwipeOrientation::FirstUp, SwipeOrientation::FirstDown] {
            let mut slots = SwipeSlots::default();
            for key in ["full/a", "full/z", "full/y", "t9/2", "fn/space", "fn/backspace"] {
                for way in [Way::Up, Way::Down] {
                    slots.set_way(key, way, preset_of(key, way, orientation));
                }
            }
            assert!(told("key_swipes", &slots.serialize()).is_empty(), "{orientation:?}");
        }
        assert!(told(SPACE, "Voice").is_empty(), "as it does unset");
        assert!(told("toolbar_buttons", "redo,undo,globe,|,handwriting,voice,emoji,hide").is_empty(), "only moved");
    }

    // @Uat("PR-143")
    #[test]
    fn each_list_the_user_set_is_looked_into() {
        assert_eq!(told("key_swipes", "@1\tfirst-up\nfull/q.up\tselect_to_end"), ["select_to_end"]);
        assert_eq!(told("key_swipes", "@1\tfirst-up\nfull/q.up\tselect_all"), ["select_all"], "another key's own");
        assert_eq!(told("key_swipes", "@1\tfirst-up\nfn/enter.up\tfloating"), ["floating"], "a function key");
        assert_eq!(
            told("key_swipes", "@1\tfirst-up\nmy-board/k1.up\tswipe_select"),
            ["swipe_select"],
            "a layout's key"
        );
        assert_eq!(told("scroll_lists", "@1\nnine\tt|，\tc|undo\tc|copy"), ["undo"]);
        assert_eq!(told("two_finger_gestures", "on;up=floating;down=panel"), ["floating"]);
        assert!(told("two_finger_gestures", "off;up=floating").is_empty());
        assert_eq!(told("pet_actions", "@1\ntap\tselect_all\nswipe\tcopy"), ["select_all"]);
        assert_eq!(told("toolbar_buttons", "undo,redo,theme,|,emoji"), ["theme"]);
        assert_eq!(told("toolbar_buttons", "-undo,-redo,|,emoji,+,+voice"), ["voice"], "put in the panel");
        assert_eq!(told(SPACE, "Enumerate"), ["space:Enumerate"]);
        let off = [("key_swipes", json!("@1\tfirst-up\nfull/q.up\tselect_to_end")), ("swipe_up", json!(false))];
        assert!(told_in(Path::new("none"), &off).is_empty(), "a way turned off");
        // each once, in the commands' order
        let twice =
            [("pet_actions", json!("@1\ntap\tundo\ndouble\tselect_all")), ("two_finger_gestures", json!("on;up=undo"))];
        assert_eq!(told_in(Path::new("none"), &twice), ["select_all", "undo"]);
    }

    // @Uat("PR-143")
    #[test]
    fn the_keys_of_a_layout_chosen_are_looked_into() {
        let dir = tempfile::TempDir::new().unwrap();
        let azerty =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../web/theme-maker/examples/layouts/azerty.layout");
        let text = fs::read_to_string(azerty).unwrap().replace("\r\n", "\n");
        let at = text.rfind("</row>").unwrap();
        let own =
            r#"<key id="undo" label="撤" send="shortcut:undo"/><key id="paste" label="贴" send="shortcut:paste"/>"#;
        let layout = format!("{}{own}{}", &text[..at], &text[at..]);
        fs::write(dir.path().join("mine.xml"), layout).unwrap();
        for key in ["pinyin_keyboard_layout", "table_keyboard_layout", "number_keyboard_layout"] {
            assert_eq!(told_in(dir.path(), &[(key, json!("mine"))]), ["undo"], "{key}");
        }
        assert!(told_in(dir.path(), &[]).is_empty(), "not chosen");
        for gone in ["other", "../mine", ""] {
            assert!(told_in(dir.path(), &[("pinyin_keyboard_layout", json!(gone))]).is_empty(), "{gone}");
        }
    }

    // @Uat("PR-143")
    #[test]
    fn it_works_on_the_phone_it_is_from_or_on_android() {
        let does = Does { commands: IOS, buttons: &[], space: &[] };
        let on = |from: &str, pet: &str| {
            undone(&settings(&[("pet_actions", json!(pet))]), from, Path::new("none"), &does).works_on
        };
        let (select, undo) = ("@1\ntap\tselect_all", "@1\ntap\tselect_all\nswipe\tundo");
        assert_eq!([on("android", select), on("ohos", select), on("ios", select)], ["android", "ohos", "android"]);
        assert_eq!(on("ohos", undo), "android", "no undo on HarmonyOS");
        let bar = [("toolbar_buttons", json!("key_settings,|,emoji"))];
        let told = undone(&settings(&bar), "ohos", Path::new("none"), &does);
        assert_eq!((told.commands, told.works_on), (vec!["key_settings".to_string()], "ohos"), "按键设置 is there too");
    }
}
