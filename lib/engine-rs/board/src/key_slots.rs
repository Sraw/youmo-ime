// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The user's `key_swipes` (a restored backup's): what each key's swipes do and draw on it, where a platform does it.

use std::collections::HashMap;
use std::sync::Arc;

use crate::glide::Ways;
use crate::key_lists::KeyLists;
use crate::key_resolver::{BesideOne, KeyResolver, KeyState, ResolvedKey, on_a_letter};
use crate::shortcut::KeyCommand;
use crate::slot_marks;
use crate::swipe_slots::{SwipeOrientation, SwipeSlot, SwipeSlots, Way as SlotWay};
use youmo_engine::phrase::Now;
use youmo_scene::engine::mark_content::MarkContent;
use youmo_scene::keys::default_marks::{self, Way};
use youmo_scene::keys::key_defaults::NodeFacts;
use youmo_scene::keys::{Form, KeyId, KeyboardVariant, nine_one};
use youmo_scene::kt::OMap;
use youmo_scene::layout::model::Popup;
use youmo_scene::wire::{self, LayoutText};

/// yyyyMMddHHmmss, the local time.
pub fn now_of(clock: i64) -> Now {
    let two = |from: i64| (clock / from % 100) as i32;
    Now::new((clock / 10_000_000_000) as i32, two(100_000_000), two(1_000_000), two(10_000), two(100), two(1))
}

/// What `key`'s swipe does, nothing where that is a command not `done`.
pub fn resolve(slots: &SwipeSlots, key: &str, up: bool, done: &[KeyCommand]) -> SwipeSlot {
    resolve_way(slots, key, SlotWay::of_up(up), done)
}

pub fn resolve_way(slots: &SwipeSlots, key: &str, way: SlotWay, done: &[KeyCommand]) -> SwipeSlot {
    match slots.resolve_way(key, way) {
        SwipeSlot::Command { command, .. } if !done.contains(&command) => SwipeSlot::Empty,
        slot => slot,
    }
}

/// The user's `key_lists` (the app's editor's, a restored backup's): each named key of `layout` they set, as its list
/// has it at `clock`, `caps` as Shift has the letters; none where nothing is set.
pub fn listed(
    layout: &LayoutText,
    lists: &str,
    caps: bool,
    punctuation: &HashMap<String, String>,
    clock: i64,
) -> Vec<(String, Arc<ResolvedKey>)> {
    let lists = KeyLists::parse(lists, true).unwrap_or_default();
    if lists.lists().is_empty() {
        return Vec::new();
    }
    let Some((variant, nodes)) = wire::layout_nodes(layout) else { return Vec::new() };
    let set: Vec<String> =
        nodes.iter().map(|(name, _)| name.clone()).filter(|n| lists.get(&KeyId::of(n)).is_some()).collect();
    let mut keys = KeyResolver::new(variant, lists, SwipeSlots::parse(""), nodes, Box::new(move || now_of(clock)));
    let punctuation = Arc::new(punctuation.iter().map(|(k, v)| (k.clone(), v.clone())).collect());
    let state = KeyState { caps, punctuation, moment: clock, ..Default::default() };
    set.into_iter().map(|name| (name.clone(), keys.resolve(&KeyId::of(&name), &state))).collect()
}

/// The env's `marks`, none drawn for a command not `done` nor for a way (`ways`: up, down) switched off, whose swipe
/// does nothing; None for a layout not read.
pub fn marks(
    layout: &LayoutText,
    punctuation: HashMap<String, String>,
    swipes: &str,
    clock: i64,
    ways: (bool, bool),
    done: &[KeyCommand],
) -> Option<String> {
    marks_listed(layout, punctuation, swipes, "", clock, false, ways, done)
}

/// What the keys of `layout` are set to press ([KeyResolver::pressed]), `on` the ways up, down, left and right.
pub fn pressed(layout: &LayoutText, swipes: &str, lists: &str, on: [bool; 4]) -> String {
    let Some((variant, nodes)) = wire::layout_nodes(layout) else { return String::new() };
    let lists = KeyLists::parse(lists, true).unwrap_or_default();
    // what a text of variables shows is no key: any time does
    let mut keys = KeyResolver::new(variant, lists, SwipeSlots::parse(swipes), nodes, Box::new(|| now_of(0)));
    let [up, down, left, right] = on;
    keys.pressed(&KeyState { ways: Ways { up, down, left, right }, ..KeyState::default() })
}

/// The variables texts drawn on them ([KeyResolver::drawn_templates]), `on` as [pressed]'s.
pub fn drawn_templates(layout: &LayoutText, swipes: &str, lists: &str, on: [bool; 4]) -> Vec<String> {
    let Some((variant, nodes)) = wire::layout_nodes(layout) else { return Vec::new() };
    let lists = KeyLists::parse(lists, true).unwrap_or_default();
    let mut keys = KeyResolver::new(variant, lists, SwipeSlots::parse(swipes), nodes, Box::new(|| now_of(0)));
    let [up, down, left, right] = on;
    keys.drawn_templates(&KeyState { ways: Ways { up, down, left, right }, ..KeyState::default() })
}

/// What the nine keys' 1 shows and types ([KeyResolver::nine_one]) with the user's `lists`, for a keyboard that keeps no
/// resolver.
pub fn nine_one(lists: &str, punctuation: OMap<String, String>, beside_one: BesideOne) -> Vec<String> {
    let state = KeyState { punctuation: Arc::new(punctuation), beside_one, ..KeyState::default() };
    nine_ones_key(lists).nine_one(&state)
}

/// [KeyResolver::ones_offers] with the user's `lists`.
pub fn ones_offers(lists: &str, punctuation: OMap<String, String>) -> Vec<String> {
    nine_ones_key(lists).ones_offers(&KeyState { punctuation: Arc::new(punctuation), ..KeyState::default() })
}

fn nine_ones_key(lists: &str) -> KeyResolver {
    let popup = Popup { from: "nine".into(), preset: None, items: Vec::new(), options: Vec::new() };
    let node = (nine_one::NAME.to_string(), NodeFacts { popup: Some(popup), place: -1, ..Default::default() });
    let lists = KeyLists::parse(lists, true).unwrap_or_default();
    let clock = Box::new(|| now_of(0));
    KeyResolver::new(KeyboardVariant::new(Form::Nine), lists, SwipeSlots::default(), vec![node], clock)
}

/// As [marks], a key's first as the user's `lists` has it where they set one; with `letter_corners` a letter key's is the
/// letter ([KeyState::letter_corners]).
pub fn marks_listed(
    layout: &LayoutText,
    punctuation: HashMap<String, String>,
    swipes: &str,
    lists: &str,
    clock: i64,
    letter_corners: bool,
    (up, down): (bool, bool),
    done: &[KeyCommand],
) -> Option<String> {
    let slots = SwipeSlots::parse(swipes);
    let texts: OMap<KeyCommand, String> = KeyCommand::marks();
    let corners: HashMap<KeyId, Option<String>> = listed(layout, lists, false, &punctuation, clock)
        .into_iter()
        .map(|(name, key)| (KeyId::of(&name), key.corner.clone()))
        .collect();
    let shown = wire::layout_marks_by(layout, &punctuation.into_iter().collect(), &|id: &KeyId, up| match resolve(
        &slots,
        id.name(),
        up,
        done,
    ) {
        SwipeSlot::First if letter_corners && on_a_letter(id) => Way::Mark(slot_marks::symbol(id.key())),
        SwipeSlot::First => match corners.get(id) {
            None => Way::First,
            Some(Some(corner)) => Way::Mark(slot_marks::symbol(corner)),
            Some(None) => Way::Mark(MarkContent::Empty),
        },
        slot => Way::Mark(slot_marks::of(&slot, &texts, &|| now_of(clock))),
    })?;
    let off = |name: &str| (!up && name.ends_with(":up")) || (!down && name.ends_with(":down"));
    let shown: OMap<_, _> = shown
        .into_iter()
        .map(|(name, mark)| {
            let mark = if off(&name) { MarkContent::Empty } else { mark };
            (name, mark)
        })
        .collect();
    let user = shown.iter().map(|(name, _)| name).filter(|name| {
        name.rsplit_once(':').is_some_and(|(key, way)| slots.is_set(KeyId::of(key).name(), way == "up"))
    });
    let user: Vec<String> = user.map(|name| default_marks::quote(name)).collect();
    let first_up = slots.orientation() == SwipeOrientation::FirstUp;
    let shortcuts = default_marks::json(&shown);
    let shortcuts = shortcuts.trim_end().strip_suffix('}')?;
    Some(format!("{shortcuts}, \"firstUp\": {first_up}, \"user\": [{}]}}", user.join(", ")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use youmo_scene::built_in;

    const DONE: [KeyCommand; 2] = [KeyCommand::Copy, KeyCommand::SwipeSelect];
    const BOTH: (bool, bool) = (true, true);

    #[test]
    fn a_variables_text_is_drawn_only_where_its_way_is_on() {
        let l = LayoutText::new(built_in::layout("qwerty").unwrap().into(), HashMap::new());
        let own = "@1\tfirst-up\nfull/a.down\tvtext:$minute\nfull/s.down\ttext:$minute\nfull/d.right\tvtext:$5";
        assert_eq!(drawn_templates(&l, own, "", [true; 4]), ["$minute"]);
        assert!(drawn_templates(&l, own, "", [true, false, true, true]).is_empty());
        assert!(drawn_templates(&l, "", "", [true; 4]).is_empty());
    }

    #[test]
    fn the_users_swipes_draw_theirs() {
        let l = LayoutText::new(built_in::layout("qwerty").unwrap().into(), HashMap::new());
        let own = "@1\tfirst-down\nfull/a.up\tswipe_select\nfull/s.up\tvoice\nfull/d.up\tcopy\nfull/d.up.look\ttext";
        let marks = marks(&l, HashMap::new(), own, 0, BOTH, &DONE).unwrap();
        for drawn in [
            r#""full/q:down": {"symbol": "1"}"#,
            &format!(r#""full/a:up": {{"icon": "{}"}}"#, youmo_scene::keys::slot_defaults::icon("swipe_select")),
            r#""full/s:up": {}"#,
            r#""full/d:up": {"text": "复制""#,
            r#""firstUp": false, "user": ["full/a:up", "full/s:up", "full/d:up"]}"#,
        ] {
            assert!(marks.contains(drawn), "{drawn} in {marks}");
        }
    }

    // @Uat("ST-21")
    #[test]
    fn the_users_lists_draw_their_firsts() {
        let l = LayoutText::new(built_in::layout("qwerty").unwrap().into(), HashMap::new());
        let lists = "@2\nfull/q\tset\t:Q\tq\tQ\nfull/w\toff";
        let drawn = marks_listed(&l, HashMap::new(), "", lists, 0, false, BOTH, &DONE).unwrap();
        for mark in [r#""full/q:up": {"symbol": "Q"}"#, r#""full/w:up": {}"#, r#""full/e:up": {"symbol": "3"}"#] {
            assert!(drawn.contains(mark), "{mark} in {drawn}");
        }
        assert_eq!(
            marks_listed(&l, HashMap::new(), "", "", 0, false, BOTH, &DONE),
            marks(&l, HashMap::new(), "", 0, BOTH, &DONE)
        );
        let q = listed(&l, lists, false, &HashMap::new(), 0);
        assert_eq!(q.iter().map(|(name, _)| name.as_str()).collect::<Vec<_>>(), ["full/q", "full/w"]);
        assert!(q[1].1.popup.is_none());
    }

    #[test]
    fn a_letters_corner_is_the_letter_where_the_face_is_not() {
        let l = LayoutText::new(built_in::layout("qwerty").unwrap().into(), HashMap::new());
        // Q's up presses /, W's first is off
        let own = "@1\tfirst-up\nfull/q.up\tpress_u002f";
        let drawn = marks_listed(&l, HashMap::new(), own, "@2\nfull/w\toff", 0, true, BOTH, &DONE).unwrap();
        for mark in
            [r#""full/q:up": {"symbol": "/"}"#, r#""full/w:up": {"symbol": "w"}"#, r#""full/e:up": {"symbol": "e"}"#]
        {
            assert!(drawn.contains(mark), "{mark} in {drawn}");
        }
    }

    #[test]
    fn a_way_switched_off_draws_no_mark_and_stays_the_users() {
        let l = LayoutText::new(built_in::layout("qwerty").unwrap().into(), HashMap::new());
        let own = "@1\tfirst-down\nfull/d.up\tcopy";
        let of = |ways| marks(&l, HashMap::new(), own, 0, ways, &DONE).unwrap();
        let on = of(BOTH);
        for (ways, drawn) in [
            (
                (true, false),
                [r#""full/q:down": {}"#, r#""full/d:up": {"icon": "content-copy"}"#, r#""full/x:down": {}"#],
            ),
            (
                (false, true),
                [r#""full/q:down": {"symbol": "1"}"#, r#""full/d:up": {}"#, r#""full/x:down": {"symbol": ":"}"#],
            ),
        ] {
            let shown = of(ways);
            for d in drawn.iter().chain([&r#""user": ["full/d:up"]"#]) {
                assert!(shown.contains(d), "{d} in {shown}");
            }
            assert_ne!(shown, on);
        }
    }

    #[test]
    fn a_later_versions_are_the_defaults() {
        let l = LayoutText::new(built_in::layout("qwerty").unwrap().into(), HashMap::new());
        let of = |own: &str| marks(&l, HashMap::new(), own, 0, BOTH, &DONE).unwrap();
        assert_eq!(of("@2\tfirst-down\nfull/a.up\toff"), of(""));
    }
}
