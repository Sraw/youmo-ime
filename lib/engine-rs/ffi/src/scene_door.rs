// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! What a drawn key does, what a screen reader is told of it, a layout's letter groups and a theme's scenes for Android (the
//! board crate's `scene_behavior`, `a11y_tree`, `scene_groups`, `scene_typing`) through [crate::policy_door]: Kotlin's
//! `RustScene.kt`. A key comes as the facts these rules read; Kotlin keeps the drawn one.

use jni_sys::jint;
use std::cell::RefCell;
use std::collections::BTreeMap;
use youmo_board::a11y_tree::{self as a11y, KeyA11y, KeyTaps};
use youmo_board::field::EditorTraits;
use youmo_board::key_output::SceneAction;
use youmo_board::scene_behavior::{self as behavior, LongPopup, SceneBehavior};
use youmo_board::scene_groups::{self as groups, Group, Taken, Typist};
use youmo_board::scene_typing;
use youmo_scene::layout::model::{Face, Letters, MenuItem, Popup};
use youmo_scene::scene::{KeyNode, KeyState, Op, Scene, States};
use youmo_scene::shape::{Point, Rect, Shape};
use youmo_scene::theme::Argb;

use crate::convert::{RsNineKeys, nine_keys};
use crate::policy_door::{In, Out};

impl In<'_> {
    pub(crate) fn pairs(&mut self) -> Vec<(String, String)> {
        self.many(|i| (i.text(), i.text()))
    }

    /// `RustScene.kt`'s `Packed.key`.
    fn key(&mut self) -> KeyNode {
        let (id, copy, kind, role) = (self.text(), self.number() as i32, self.text(), self.maybe());
        let (label, alt, a11y) = (self.maybe(), self.maybe(), self.text());
        let states = self.number();
        let states: States = KeyState::ALL.into_iter().filter(|&s| states >> s as i64 & 1 != 0).collect();
        let bounds = Rect::new(self.double(), self.double(), self.double(), self.double());
        let icon =
            Op::Icon { name: String::new(), bx: bounds, tint: Argb(0), rotation: 0.0, raster: false, tint_mask: false };
        let ops = if self.flag() { vec![icon] } else { vec![] };
        let actions = self.pairs();
        let letters = self.maybe().map(|l| Letters::of(&l));
        let popup = self.maybe().map(|from| Popup {
            from,
            preset: self.maybe(),
            items: self.many(|i| (i.text(), None)),
            options: self.pairs(),
        });
        let menu = self.many(|i| MenuItem { label: i.text(), icon: i.maybe(), action: i.text() });
        let (sound, shortcut) = (self.text(), self.maybe());
        KeyNode {
            id,
            copy,
            kind,
            role,
            shape: Shape::rect(bounds),
            hit: Shape::rect(bounds),
            anchor: Point { x: 0.0, y: 0.0 },
            up: Point { x: 0.0, y: 0.0 },
            faces: BTreeMap::from([(states.clone(), ops)]),
            states,
            a11y,
            actions,
            label,
            alt,
            alt_raw: None,
            popup,
            menu,
            sound,
            own_sound: None,
            shortcut,
            letters,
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

    fn popup_scene(&mut self) -> (Scene, (i32, i32)) {
        let outset = (self.number() as i32, self.number() as i32);
        let keys = self.many(Self::key);
        let board = Rect::new(0.0, 0.0, 0.0, 0.0);
        let (base, slots, warnings) = (vec![], vec![], vec![]);
        (Scene { width: 0.0, height: 0.0, base, keys, slots, board, preview: true, popups: true, warnings }, outset)
    }

    fn typist(&mut self) -> Typist {
        match self.number() {
            // 3: a table's, whose keys were asked as the layout was chosen
            0 | 3 => Typist::Pinyin,
            n => Typist::Shuangpin { semicolon: n == 2 },
        }
    }

    /// Kotlin's `NineKeyLetters`: built in by its name, else its groups and whether a layout's own.
    pub(crate) fn nine_keys(&mut self) -> youmo_engine::pinyin::NineKeyLetters {
        nine_keys(&match self.maybe() {
            Some(name) => RsNineKeys::Named { name },
            None if self.flag() => RsNineKeys::Custom { groups: self.texts() },
            None => RsNineKeys::Nine { groups: self.texts() },
        })
    }

    pub(crate) fn groups(&mut self) -> Vec<Group> {
        self.many(|i| Group { id: i.text(), letters: i.text(), written: i.text(), leans: i.flag() })
    }

    fn strings(&mut self) -> Vec<(String, String)> {
        self.pairs()
    }
}

fn string(strings: &[(String, String)]) -> impl Fn(&str) -> Option<String> {
    |name| strings.iter().find(|s| s.0 == name).map(|s| s.1.clone())
}

impl Out {
    fn action(self, action: Option<&SceneAction>) -> Self {
        let Some(action) = action else { return self.number(0) };
        match action {
            SceneAction::Key(text) => self.number(1).text(text),
            SceneAction::Sym(name) => self.number(2).text(name),
            SceneAction::Layout(name) => self.number(3).text(name),
            SceneAction::Picker(name) => self.number(4).maybe(name.as_deref()),
            SceneAction::Commit(text) => self.number(5).text(text),
            SceneAction::Code(code) => self.number(6).number(*code as i32),
            SceneAction::Keypad(digit) => self.number(7).number(*digit),
            SceneAction::Caps { lock } => self.number(8).flag(*lock),
            SceneAction::Shortcut(name) => self.number(9).text(name),
            SceneAction::EmojiSearch { on } => self.number(10).flag(*on),
            SceneAction::Command(name) => self.number(11).text(name),
            SceneAction::Placeholder(name) => self.number(12).text(name),
            SceneAction::Group(letters) => self.number(13).text(letters),
        }
    }

    /// The last in its answer: a list of any length in it.
    fn popup(self, popup: Option<&LongPopup>) -> Self {
        match popup {
            None => self.number(0),
            Some(LongPopup::Preset { label, transform_punctuation }) => {
                self.number(1).text(label).flag(*transform_punctuation)
            }
            Some(LongPopup::Listed { items, as_is }) => self.number(2).flag(*as_is).all(items, |o, i| o.text(i)),
            Some(LongPopup::Letters(letters)) => self.number(3).text(letters),
            Some(LongPopup::Composed(from)) => self.number(4).text(from),
        }
    }

    fn behavior(self, b: &SceneBehavior) -> Self {
        let acts = [&b.press, &b.long_press, &b.swipe, &b.double_tap];
        let typed = b.swipe.as_ref().and_then(behavior::typed);
        let o = self.all(acts, |o, a| o.action(a.as_ref())).flag(b.repeat).flag(b.both_ways).maybe(typed.as_deref());
        let o = o.maybe(b.bubble.as_ref().map(|b| b.content.as_str()));
        let o = o.maybe(b.bubble.as_ref().and_then(|b| b.corner.as_deref()));
        let o = o.number(b.sound as i32).number(b.system_sound as i32);
        let o = o.number(b.menu.len() as i32).all(&b.menu, |o, m| o.action(m.action.as_ref()));
        o.popup(b.popup.as_ref())
    }

    fn bounds(self, b: [i32; 4]) -> Self {
        self.all(b, Self::number)
    }
}

/// RustScene.kt's ops.
pub(crate) fn answer(op: jint, i: &mut In) -> Out {
    let o = Out::default();
    match op {
        120 => o.behavior(&SceneBehavior::of(&i.key())),
        // the app strings these keys' words are made of
        121 => {
            let (board, asked) = (i.maybe(), RefCell::new(Vec::new()));
            for key in i.many(In::key) {
                a11y::speech(&key, board.as_deref(), |name| {
                    asked.borrow_mut().push(name.to_owned());
                    None
                });
            }
            let mut asked = asked.into_inner();
            asked.sort();
            asked.dedup();
            o.all(&asked, |o, name| o.text(name))
        }
        122 => {
            let (board, strings) = (i.maybe(), i.strings());
            let taps = i.flag().then(|| KeyTaps { enabled: i.flag(), long_clickable: i.flag() });
            let node = KeyA11y::of(&i.key(), board.as_deref(), taps, string(&strings));
            let said = &node.said;
            let o = o.text(&said.text).text(&said.description).maybe(said.resource_name).maybe(said.state.as_deref());
            let o = o.maybe(said.alt.as_deref()).flag(said.enabled).maybe(said.long_click.as_deref());
            o.bounds(node.bounds).flag(node.enabled).flag(node.clickable).flag(node.long_clickable)
        }
        // what a screen reader is told of each key: its state, the app string it says, its words without one
        123 => {
            let keys = i.many(In::key);
            o.all(&keys, |o, key| {
                let plain = a11y::speech(key, None, |_| None).description;
                o.maybe(a11y::state(key)).maybe(a11y::named(key).as_deref()).text(&plain)
            })
        }
        124 => {
            let (scene, outset) = i.popup_scene();
            o.all(a11y::popup_nodes(&scene, outset), |o, n| {
                let o = o.number(n.key as i32).text(&n.words).text(&n.text).bounds(n.bounds);
                o.flag(n.selected).flag(n.enabled).flag(n.image)
            })
        }
        125 => {
            let (x, y) = (i.double(), i.double());
            let (scene, outset) = i.popup_scene();
            o.number(a11y::popup_at(&scene, outset, x, y).map_or(-1, |k| k as i32))
        }
        126 => match groups::taken(&i.groups(), &i.nine_keys(), i.typist()) {
            Taken::BuiltIn => o.number(0),
            Taken::Own(_) => o.number(1),
            Taken::Refused(why) => o.number(2 + why as i32),
        },
        127 => {
            let layout = i.flag().then(|| i.groups());
            o.all(groups::leaning(&i.nine_keys(), layout.as_deref()), |o, g| o.text(&g))
        }
        128 => o.all(scene_typing::scenes(i.maybe().as_deref(), i.maybe().as_deref()), |o, s| o.text(&s)),
        _ => {
            let (is_uri, is_email, is_number) = (i.flag(), i.flag(), i.flag());
            let traits = EditorTraits { is_uri, is_email, is_number, ..EditorTraits::default() };
            o.maybe(scene_typing::field(&traits, i.flag()))
        }
    }
}
