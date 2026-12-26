//! Every key's long press, swipe first, corners and readings from the user's `key_lists` and `key_swipes` (board's
//! [KeyResolver], as Android's `KeyResolving` over ffi's `keys_door`), and the scroll columns from `scroll_lists`
//! (Android's `ScrollColumns`). The keyboard draws and types; the rules are board's and scene's.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};

use youmo_board::glide::Ways;
use youmo_board::key_lists::KeyLists;
use youmo_board::key_resolver::{BesideOne, KeyPopup, KeyResolver, KeyState};
use youmo_board::key_slots::{self, NAMES};
use youmo_board::scroll_list_store::{self, ScrollListStore};
use youmo_board::shortcut::KeyCommand;
use youmo_board::swipe_slots::{SwipeSlots, Way};
use youmo_engine::phrase::TextVariables;
use youmo_scene::engine::env::MarkSettings;
use youmo_scene::json::env_json::AT;
use youmo_scene::keys::scroll_defaults::{self, ScrollItem};
use youmo_scene::keys::scroll_lists::{self, Shown, Typed};
use youmo_scene::keys::{KeyId, default_marks};
use youmo_scene::kt::OMap;
use youmo_scene::rules::key_marks::{At, Spots};
use youmo_scene::wire::{LayoutText, layout_nodes};

use crate::scene::{KeyList, commit_name};
use crate::swipe_page::at_of;

/// What the keys depend on that changes while the keyboard shows. `up_at`/`down_at`: `KeyMarkPosition`'s names as
/// stored; `roots`: a table's roots by letter where the keys show them; `clock`: yyyyMMddHHmmss, now.
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(object))]
#[derive(Clone, Debug, Default)]
pub struct KeysState {
    pub caps: bool,
    pub punctuation: HashMap<String, String>,
    pub roots: Option<HashMap<String, String>>,
    pub letter_corners: bool,
    pub up: bool,
    pub down: bool,
    pub up_at: String,
    pub down_at: String,
    pub clock: f64,
    /// 左滑, 右滑 as they take effect (`Ways::effective`); none: off.
    pub left: Option<bool>,
    pub right: Option<bool>,
    /// As `up_at`; none: `Left`, `Right`.
    pub left_at: Option<String>,
    pub right_at: Option<String>,
    /// The nine keys' column, which 1 goes by: `scroll_lists` as stored, English's, the field (`url`, `email` or another).
    pub scroll_lists: Option<String>,
    pub english: Option<bool>,
    pub field: Option<String>,
}

/// One key's resolver over a layout, its state the last one told.
pub struct Keys {
    keys: KeyResolver,
    names: Vec<String>,
    state: KeyState,
    now: Arc<AtomicI64>,
}

impl Keys {
    /// None for a layout not read. `lists`: `key_lists` as stored (none: unset); `semicolon`: 双拼's scheme types `;`; `split`: the board
    /// is in halves;
    /// a swipe running a command not in `done` does nothing and draws nothing, as the keyboard's touches have it.
    pub fn new(
        layout: &LayoutText,
        lists: Option<&str>,
        swipes: &str,
        semicolon: bool,
        split: bool,
        done: &[KeyCommand],
    ) -> Option<Self> {
        let (variant, nodes) = layout_nodes(layout)?;
        let variant = youmo_scene::keys::KeyboardVariant { semicolon, split_semicolon: semicolon && split, ..variant };
        let lists = lists.and_then(|l| KeyLists::parse(l, true)).unwrap_or_default();
        let mut slots = SwipeSlots::parse(swipes);
        let names: Vec<String> = nodes.iter().map(|(name, _)| name.clone()).collect();
        for name in &names {
            let key = KeyId::of(name);
            for way in Way::ALL {
                let slot = key_slots::resolve_way(&slots, key.name(), way, done);
                if slot != slots.resolve_way(key.name(), way) {
                    slots.set_way(key.name(), way, slot);
                }
            }
        }
        let now = Arc::new(AtomicI64::new(0));
        let told = now.clone();
        let clock = Box::new(move || key_slots::now_of(told.load(Ordering::Relaxed)));
        let keys = KeyResolver::new(variant, lists, slots, nodes, clock);
        Some(Self { keys, names, state: KeyState::default(), now })
    }

    pub fn set_state(&mut self, s: KeysState) {
        let clock = s.clock as i64;
        self.now.store(clock, Ordering::Relaxed);
        let roots = s.roots.map(|r| {
            let mut by: OMap<char, String> = r.into_iter().filter_map(|(k, v)| Some((k.chars().next()?, v))).collect();
            by.sort();
            Arc::new(by)
        });
        let mut punctuation: OMap<String, String> = s.punctuation.into_iter().collect();
        punctuation.sort();
        let state = KeyState {
            caps: s.caps,
            roots,
            punctuation: Arc::new(punctuation),
            letter_corners: s.letter_corners,
            ways: Ways { up: s.up, down: s.down, left: s.left.unwrap_or(false), right: s.right.unwrap_or(false) },
            side_spots: (
                at_of(s.left_at.as_deref().unwrap_or_default(), At::Left),
                at_of(s.right_at.as_deref().unwrap_or_default(), At::Right),
            ),
            spots: Spots {
                symbol: at_of(&s.up_at, At::SYMBOL_DEFAULT),
                shortcut: at_of(&s.down_at, At::SHORTCUT_DEFAULT),
            },
            moment: self.keys.rate().moment(clock),
            // made once: the same Arc compares equal at once, as every redraw asks
            command_texts: if self.state.command_texts.is_empty() {
                Arc::new(NAMES.map(|(c, name)| (c, name.to_string())).into())
            } else {
                self.state.command_texts.clone()
            },
            beside_one: BesideOne {
                lists: s.scroll_lists.unwrap_or_default().into(),
                english: s.english.unwrap_or(false),
                field: s.field,
            },
        };
        // the same state kept, so the resolver's are kept with it
        if state != self.state {
            self.state = state;
        }
    }

    /// Each named key's long press (a table's roots are the keyboard's own), its first the item a swipe types.
    pub fn lists(&mut self) -> Vec<KeyList> {
        let mut out = Vec::new();
        for name in self.names.clone() {
            let r = self.keys.resolve(&KeyId::of(&name), &self.state);
            let Some(KeyPopup::Items { items, in_row, focus, templates, .. }) = &r.popup else {
                if let Some(first) = &r.first {
                    // a first and no list (a function key's): swiped only
                    out.push(KeyList {
                        name,
                        items: vec![first.text.clone()],
                        commits: vec![commit_name(&first.commit)],
                        row: 0,
                        first: 0,
                        focus: 0,
                        templates: r.first_template.as_ref().map(|t| vec![t.clone()]),
                    });
                }
                continue;
            };
            let first = r.first.as_ref().and_then(|f| items.iter().position(|i| i == f)).map_or(-1, |i| i as i32);
            out.push(KeyList {
                name,
                items: items.iter().map(|i| i.text.clone()).collect(),
                commits: items.iter().map(|i| commit_name(&i.commit)).collect(),
                row: (*in_row).max(0),
                first,
                focus: *focus as i32,
                templates: (!templates.is_empty())
                    .then(|| templates.iter().map(|t| t.clone().unwrap_or_default()).collect()),
            });
        }
        out
    }

    /// The variables texts of the marks drawn.
    pub fn drawn_templates(&mut self) -> Vec<String> {
        self.keys.drawn_templates(&self.state)
    }

    /// The env's `marks`.
    pub fn marks(&mut self) -> String {
        marks_json(&self.keys.marks(&self.state))
    }

    /// The characters its keys are set to press, for `tableExtra` and 微软's `;`.
    pub fn pressed(&mut self) -> String {
        self.keys.pressed(&self.state)
    }

    /// The env's `alts`: what a swipe or a long press types first, by key name.
    pub fn readings(&mut self) -> HashMap<String, String> {
        self.keys.readings(&self.state).iter().cloned().collect()
    }
}

/// Filled in again at `clock` (yyyyMMddHHmmss), so a value drawn before midnight types the date after.
pub fn fill_in(template: &str, clock: i64) -> String {
    TextVariables::expand(template, &key_slots::now_of(clock))
}

fn at_name(at: At) -> &'static str {
    AT.iter().find(|(_, a)| *a == at).map_or("none", |(name, _)| name)
}

/// [MarkSettings] as env_json reads it.
fn marks_json(m: &MarkSettings) -> String {
    let shortcuts = default_marks::json(&m.shortcuts);
    let shortcuts = shortcuts.trim_end().strip_suffix('}').unwrap_or("{");
    let quoted = |texts: &[String]| texts.iter().map(|t| default_marks::quote(t)).collect::<Vec<_>>().join(", ");
    format!(
        "{shortcuts}, \"upAt\": \"{}\", \"downAt\": \"{}\", \"leftAt\": \"{}\", \"rightAt\": \"{}\", \"charShortcuts\": {}, \"upOn\": {}, \"downOn\": {}, \"leftOn\": {}, \"rightOn\": {}, \"firstUp\": {}, \"user\": [{}], \"nineOne\": [{}]}}",
        at_name(m.up_at),
        at_name(m.down_at),
        at_name(m.left_at),
        at_name(m.right_at),
        m.char_shortcuts,
        m.up_on,
        m.down_on,
        m.left_on,
        m.right_on,
        m.first_up,
        quoted(&m.user),
        quoted(&m.nine_one)
    )
}

/// A scroll column's item: `label` as drawn (a command's short name), `how` what a tap does with `text`: `key` typed
/// as the key would (the engine converts it), `as-is`, `keypad` (the number pad's key of that face) or `command`.
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(object))]
#[derive(Clone, Debug, PartialEq)]
pub struct ScrollCell {
    pub label: String,
    pub text: String,
    pub how: String,
    /// The list it is in, and where in it: its menu's place, a command left out here (a password field's) counted.
    pub list: String,
    pub index: u32,
    /// The variables text `label` and `text` were filled in from, or empty: what a tap types is filled in then.
    pub template: String,
}

/// What a column of `kind` (`scroll`, `nine-side`) for the layout's `list` shows: None for the syllables, which are the
/// typing's. `store`: `scroll_lists` as stored; `field`: `url`, `email` or another; `password`: a command reading the
/// field is left out.
#[allow(clippy::too_many_arguments)]
pub fn scroll_cells(
    store: &str,
    kind: &str,
    list: Option<&str>,
    field: &str,
    ime: &str,
    composing: bool,
    punctuation: &HashMap<String, String>,
    password: bool,
    clock: i64,
) -> Option<Vec<ScrollCell>> {
    let list = list.map(|l| if scroll_defaults::MERGED.contains(&l) { scroll_defaults::NUMBER } else { l });
    let id = match scroll_lists::shown(kind, list, Some(field), Some(ime), composing) {
        Shown::Syllables => return None,
        Shown::Category(id) => id,
    };
    // the rule reads the input method by name; only English types differently here
    let english = (ime == "english").then_some("english");
    let marks: OMap<String, String> = punctuation.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
    let items = ScrollListStore::parse(store).get(&id);
    let filled = scroll_list_store::filled(&items, &key_slots::now_of(clock));
    let cells = filled.into_iter().enumerate().filter_map(|(index, item)| {
        let label = match &item {
            ScrollItem::Command(key) => {
                let c = KeyCommand::of_key(key)?;
                NAMES.iter().find(|(n, _)| *n == c).map_or(key.clone(), |(_, name)| name.to_string())
            }
            _ => scroll_lists::label(&id, &item, english, &marks).unwrap_or_default(),
        };
        let plain = match &item {
            ScrollItem::Text { text, .. } | ScrollItem::Variables(text) => text.clone(),
            ScrollItem::Command(key) => key.clone(),
        };
        let template = match &items[index] {
            ScrollItem::Variables(t) => t.clone(),
            _ => String::new(),
        };
        let (text, how) = match scroll_lists::typed(&id, &item, english, &marks) {
            Typed::Command(key) => {
                KeyCommand::of_key(&key).filter(|c| !(password && c.reads_field()))?;
                (key, "command")
            }
            Typed::Keypad(_) => (plain, "keypad"),
            Typed::English(text) => (text, "key"),
            // a mark the engine converts goes through it, its pairs and spaces with it
            Typed::Commit { punctuation: true, .. } => (plain, "key"),
            Typed::Commit { text, .. } => (text, "as-is"),
        };
        Some(ScrollCell { label, text, how: how.into(), list: id.clone(), index: index as u32, template })
    });
    Some(cells.collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use youmo_board::key_lists::{First, ItemMark, UserList};
    use youmo_scene::built_in;

    const CLOCK: i64 = 20_261_225_140_559;

    fn layout(id: &str) -> LayoutText {
        LayoutText::new(built_in::layout(id).unwrap().into(), HashMap::new())
    }

    fn state() -> KeysState {
        KeysState { up: true, down: true, ..Default::default() }
    }

    fn own(items: &[&str], first: First, variables: bool) -> String {
        let marks = if variables { vec![(items[0].to_string(), ItemMark::Variables)] } else { Vec::new() };
        let list =
            UserList { items: items.iter().map(|i| i.to_string()).collect(), first, marks, ..Default::default() };
        KeyLists::new([(KeyId::of("full/q"), list)]).serialize()
    }

    fn list<'a>(lists: &'a [KeyList], name: &str) -> &'a KeyList {
        lists.iter().find(|l| l.name == name).unwrap_or_else(|| panic!("{name}"))
    }

    #[test]
    fn the_users_list_is_the_long_press_and_its_first_the_swipe() {
        let own = own(&["7", "8", "9"], First::Literal("8".into()), false);
        let mut keys = Keys::new(&layout("qwerty"), Some(&own), "", false, false, &crate::scene::DONE).unwrap();
        keys.set_state(state());
        let lists = keys.lists();
        let q = list(&lists, "full/q");
        assert_eq!((q.items.clone(), q.first), (vec!["7".to_string(), "8".into(), "9".into()], 1));
        // with none of the user's, the built-in one
        assert_eq!(list(&lists, "full/w").items[list(&lists, "full/w").first as usize], "2");
        assert!(keys.marks().contains(r#""full/q:up": {"symbol": "8"}"#), "{}", keys.marks());
        assert_eq!(keys.readings().get("full/q").map(String::as_str), Some("8"));
    }

    #[test]
    fn a_key_set_to_press_another_draws_it_and_is_told() {
        let mut keys = Keys::new(
            &layout("qwerty"),
            None,
            "@1\tfirst-up\nfull/m.up\tpress_u003b",
            false,
            false,
            &crate::scene::DONE,
        )
        .unwrap();
        keys.set_state(state());
        assert_eq!(keys.pressed(), ";");
        assert!(keys.marks().contains(r#""full/m:up": {"symbol": ";"}"#), "{}", keys.marks());
    }

    #[test]
    fn positions_and_ways_go_to_the_scene() {
        let mut keys = Keys::new(&layout("qwerty"), None, "", false, false, &crate::scene::DONE).unwrap();
        keys.set_state(KeysState { up_at: "Bottom".into(), down: false, ..state() });
        let marks = keys.marks();
        assert!(marks.contains(r#""upAt": "bottom", "downAt": "top-left""#), "{marks}");
        assert!(marks.contains(r#""upOn": true, "downOn": false"#), "{marks}");
        assert!(marks.contains(r#""leftAt": "left", "rightAt": "right""#) && !marks.contains(":left"), "{marks}");
        let s = KeysState { left: Some(true), right_at: Some("Top".into()), ..state() };
        keys.set_state(s);
        let marks = keys.marks();
        assert!(
            marks.contains(r#""rightAt": "top""#) && marks.contains(r#""leftOn": true, "rightOn": false"#),
            "{marks}"
        );
        assert!(marks.contains(r#""full/q:left": {}"#) && !marks.contains("fn/space:left"), "{marks}");
    }

    #[test]
    fn a_swipe_of_a_command_not_done_draws_nothing() {
        let own = "@1\tfirst-up\nfull/d.down\tundo\nfull/f.down\tcopy\nfull/g.left\tredo";
        let mut keys = Keys::new(&layout("qwerty"), None, own, false, false, &crate::scene::DONE).unwrap();
        keys.set_state(KeysState { left: Some(true), ..state() });
        let marks = keys.marks();
        assert!(marks.contains(r#""full/d:down": {}"#), "{marks}");
        assert!(marks.contains(r#""full/g:left": {}"#), "{marks}");
        assert!(
            marks.contains(r#""full/f:down": {"text": "复制""#) || marks.contains(r#""full/f:down": {"icon""#),
            "{marks}"
        );
    }

    #[test]
    fn a_tables_roots_put_the_letter_in_the_corner() {
        let mut keys = Keys::new(&layout("qwerty"), None, "", false, false, &crate::scene::DONE).unwrap();
        let roots = HashMap::from([("q".to_string(), "金".to_string())]);
        keys.set_state(KeysState { roots: Some(roots), letter_corners: true, ..state() });
        let marks = keys.marks();
        assert!(marks.contains(r#""full/q:up": {"symbol": "q"}"#), "{marks}");
        assert!(marks.contains(r#""charShortcuts": false"#), "{marks}");
    }

    #[test]
    fn a_list_of_variables_is_filled_in_when_typed() {
        let own = own(&["$day"], First::Default, true);
        let mut keys = Keys::new(&layout("qwerty"), Some(&own), "", false, false, &crate::scene::DONE).unwrap();
        keys.set_state(KeysState { clock: 20261209101500.0, ..state() });
        assert_eq!(keys.drawn_templates(), ["$day"]);
        let mut plain = Keys::new(&layout("qwerty"), None, "", false, false, &crate::scene::DONE).unwrap();
        assert_eq!(plain.drawn_templates(), Vec::<String>::new());
        let lists = keys.lists();
        let q = list(&lists, "full/q");
        let template = q.templates.as_ref().map(|t| t[0].clone()).unwrap_or_default();
        assert_eq!(template, "$day", "{q:?}");
        assert_ne!(fill_in(&template, 20261210000000), q.items[0]);
    }

    #[test]
    fn scroll_columns_read_the_users_lists() {
        let none = HashMap::new();
        let cells = |store: &str, kind, list, field, ime, composing| {
            scroll_cells(store, kind, list, field, ime, composing, &none, false, CLOCK)
        };
        let number = cells("", "scroll", Some("phone"), "text", "pinyin", false).unwrap();
        assert_eq!((number[0].text.as_str(), number[0].how.as_str()), ("+", "keypad"));
        assert_eq!(cells("", "scroll", Some("number"), "url", "pinyin", false).unwrap()[0].text, "/");
        assert!(cells("", "nine-side", None, "text", "pinyin", true).is_none());
        let english = cells("", "nine-side", None, "text", "english", true).unwrap();
        assert_eq!((english[4].text.as_str(), english[4].how.as_str()), ("'", "key"));
        let own = "@1\nnine\tt|;\tt|#\tc|copy\n";
        let nine = cells(own, "nine-side", None, "text", "pinyin", false).unwrap();
        let shown: Vec<_> = nine.iter().map(|c| (c.label.as_str(), c.how.as_str())).collect();
        assert_eq!(shown, [(";", "key"), ("#", "key"), ("复制", "command")]);
        let password = scroll_cells(own, "nine-side", None, "text", "pinyin", false, &none, true, CLOCK).unwrap();
        assert_eq!(password.len(), 2);
    }
}
