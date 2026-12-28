//! What a key's long press and swipes type and show, the users' settings of them moved from older versions, a scroll
//! column's menu, the lines a slide sends, a quick second space and a field's capitals (the board crate's `key_resolver`,
//! `key_lists_migration`, `renamed_keys`, `swipe_slots`, `scroll_list_menu`, `space_cursor`, `double_space`,
//! `english_field`) for Android, over [crate::policy_door].

use jni_sys::jint;
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};
use youmo_board::auto_caps::CapsMode;
use youmo_board::double_space;
use youmo_board::glide::Ways;
use youmo_board::key_lists::KeyLists;
use youmo_board::key_resolver::{BesideOne, KeyPopup, KeyResolver, KeyState};
use youmo_board::letter_keys::table_extra;
use youmo_board::quick_switch::QuickSwitch;
use youmo_board::renamed_keys::KeyCopy;
use youmo_board::scroll_list_menu::{Op, ScrollListMenu, Undo};
use youmo_board::scroll_list_store::{self, ScrollListStore};
use youmo_board::shortcut::{self, KeyCommand, KeyShortcuts};
use youmo_board::space_cursor::{self, Line, LineRush};
use youmo_board::swipe_slots::{Layer, Migrated, SwipeLayers, SwipeSlots};
use youmo_board::{english_field, file_gestures, key_lists_migration, pending_input, renamed_keys};
use youmo_scene::engine::mark_content::MarkContent;
use youmo_scene::keys::key_defaults::NodeFacts;
use youmo_scene::keys::scroll_defaults::ScrollItem;
use youmo_scene::keys::{Commit, Form, Item, KeyId, KeyboardVariant};
use youmo_scene::layout::model::Popup;
use youmo_scene::rules::key_marks::{self, At, Spots};

use crate::policy_door::{In, Out};
use crate::swipe_door::now_of;

/// KeyMarks.At's ordinals.
pub(crate) const AT: [At; 9] =
    [At::TopRight, At::BottomRight, At::TopLeft, At::BottomLeft, At::Top, At::Bottom, At::None, At::Left, At::Right];

impl In<'_> {
    fn at(&mut self) -> At {
        AT[self.number() as usize]
    }

    fn letters(&mut self) -> Vec<(char, String)> {
        self.many(|i| (i.text().chars().next().expect("a key"), i.text()))
    }

    fn facts(&mut self) -> NodeFacts {
        NodeFacts {
            text: self.maybe(),
            label: self.maybe(),
            typing: self.flag(),
            popup: self.maybe().map(|from| Popup {
                from,
                preset: self.maybe(),
                items: self.many(|i| (i.text(), i.maybe())),
                options: self.many(|i| (i.text(), i.text())),
            }),
            letters: self.maybe(),
            layout_first: self.maybe(),
            place: self.number() as i32,
            function: self.flag(),
            mark_off: self.flag(),
        }
    }

    fn state(&mut self) -> KeyState {
        KeyState {
            caps: self.flag(),
            roots: self.flag().then(|| Arc::new(self.letters())),
            punctuation: Arc::new(self.many(|i| (i.text(), i.text()))),
            letter_corners: self.flag(),
            ways: Ways { up: self.flag(), down: self.flag(), left: self.flag(), right: self.flag() },
            spots: Spots { symbol: self.at(), shortcut: self.at() },
            side_spots: (self.at(), self.at()),
            moment: self.number(),
            // a key Kotlin names that Rust does not is left out, not every key's state with it
            command_texts: Arc::new(
                self.many(|i| (KeyCommand::of_key(&i.text()), i.text()))
                    .into_iter()
                    .filter_map(|(c, text)| Some((c?, text)))
                    .collect(),
            ),
            beside_one: BesideOne { lists: self.text().into(), english: self.flag(), field: self.maybe() },
        }
    }

    fn scroll_item(&mut self) -> ScrollItem {
        match self.number() {
            2 => ScrollItem::Command(self.text()),
            3 => ScrollItem::Variables(self.text()),
            as_is => ScrollItem::Text { text: self.text(), as_is: as_is == 1 },
        }
    }

    fn line(&mut self) -> Line {
        if self.flag() { Line::Down } else { Line::Up }
    }
}

impl Out {
    fn item(self, item: &Item) -> Self {
        let o = self.text(&item.text);
        match &item.commit {
            Commit::AsKey => o.number(0),
            Commit::AsIs => o.number(1),
            Commit::Keypad(digit) => o.number(2).text(&digit.to_string()),
            Commit::Action(send) => o.number(3).text(send),
        }
    }

    fn items(self, items: &[Item]) -> Self {
        self.number(items.len() as i32).all(items, Self::item)
    }

    fn maybe_item(self, item: Option<&Item>) -> Self {
        match item {
            Some(item) => self.flag(true).item(item),
            None => self.flag(false),
        }
    }

    fn mark(self, mark: &MarkContent) -> Self {
        match mark {
            MarkContent::Empty => self.number(0),
            MarkContent::Symbol(text) => self.number(1).text(text),
            MarkContent::Icon(name) => self.number(2).text(name),
            MarkContent::Text { text, shorter, shortest, sign, named } => {
                let o = self.number(3).text(text).maybe(shorter.as_deref()).maybe(shortest.as_deref());
                o.text(sign).flag(*named)
            }
        }
    }

    fn scroll_item(self, item: &ScrollItem) -> Self {
        match item {
            ScrollItem::Text { text, as_is } => self.number(*as_is as i32).text(text),
            ScrollItem::Command(key) => self.number(2).text(key),
            ScrollItem::Variables(text) => self.number(3).text(text),
        }
    }

    fn scroll_items(self, items: &[ScrollItem]) -> Self {
        self.number(items.len() as i32).all(items, Self::scroll_item)
    }
}

fn op_of(op: i64) -> Op {
    [Op::ToFront, Op::Edit, Op::Remove][op as usize]
}

// RustKeySettings', RustScrollMenu's and RustLineRush's ops, after KeyPolicyDoor's own
pub(crate) fn answer(op: jint, i: &mut In) -> Out {
    let o = Out::default();
    match op {
        20 => {
            let moved = key_lists_migration::migrate(&i.text(), &i.text());
            o.text(&key_lists_migration::upgrade(&moved.text, &i.letters())).all(moved.lost, |o, l| o.text(&l))
        }
        21 => o.maybe(renamed_keys::key_lists(&i.text(), &i.many(|i| (i.text(), i.text()))).as_deref()),
        22 => o.maybe(renamed_keys::key_swipes(&i.text(), &i.many(|i| (i.text(), i.text()))).as_deref()),
        // one keyboard's keys' settings copied once: the lists, none where none are stored, and the swipes
        550 => {
            let copy = KeyCopy::ALL[i.number() as usize];
            o.maybe(i.maybe().and_then(|t| copy.lists(&t)).as_deref()).maybe(copy.swipes(&i.text()).as_deref())
        }
        23 => {
            let layer = |i: &mut In| [Layer::Symbol, Layer::Shortcut, Layer::Off][i.number() as usize];
            let layers = i.flag().then(|| SwipeLayers { up: layer(i), down: layer(i) });
            let m = Migrated::of(layers, i.flag(), &KeyShortcuts::parse(&i.text()), i.at(), i.at());
            o.text(&m.slots.serialize()).flag(m.up).flag(m.down).number(m.up_at as i32).number(m.down_at as i32)
        }
        24 | 25 => {
            let menu = ScrollListMenu { list: i.text(), index: i.number() as usize, item: i.scroll_item() };
            let (mut store, read_only) = (ScrollListStore::parse(&i.text()), i.flag());
            if op == 24 {
                return match menu.entries(&store, read_only) {
                    Some(entries) => o.flag(true).all(entries, |o, e| o.number(e.op as i32).flag(e.enabled)),
                    None => o.flag(false),
                };
            }
            match menu.change(&mut store, i.maybe().as_deref(), op_of(i.number()), read_only) {
                Some(undo) => {
                    let o = o.flag(true).text(&store.serialize()).text(&undo.list);
                    o.scroll_items(&undo.before).scroll_items(&undo.after)
                }
                None => o.flag(false),
            }
        }
        26 => {
            let (mut store, read_only) = (ScrollListStore::parse(&i.text()), i.flag());
            let undo = Undo { list: i.text(), before: i.many(In::scroll_item), after: i.many(In::scroll_item) };
            let undone = undo.undo(&mut store, read_only);
            o.maybe(undone.then(|| store.serialize()).as_deref())
        }
        27 => o.flag(space_cursor::sendable(i.line(), i.units().as_deref(), i.units().as_deref(), i.number() as i32)),
        28 => {
            let (line, before, after) = (i.line(), i.units(), i.units());
            o.flag(space_cursor::to_edge(line, before.as_deref(), after.as_deref(), i.number() as i32, i.flag()))
        }
        29 => quick_switch(i),
        // 连按两下空格: 0 whether a space is a pair's second, 1 what that second does, 2 a choice's text
        30 => match i.number() {
            0 => o.flag(double_space::twice(i.number(), i.flag(), i.flag(), i.flag(), i.flag())),
            1 => {
                let composing = i.flag();
                let before = u16::try_from(i.number()).ok();
                o.number(double_space::second(composing, before) as i32)
            }
            _ => o.maybe(double_space::text_of(&i.text(), i.flag())),
        },
        31 => {
            let (code, asked) = (english_field::is_code(i.number()), i.number() as i32);
            o.number(caps_bits(english_field::caps_mode(code, caps_of(asked))))
        }
        35 => o.flag(pending_input::picked_as_is(&i.text())),
        36 => o.flag(shortcut::offers_press(&i.text(), i.flag())),
        37 => {
            let command = KeyCommand::of_key(&i.text());
            o.number(command.and_then(|c| shortcut::picks(c, i.flag(), i.flag())).unwrap_or(-1))
        }
        34 => o.all(table_extra(&i.text(), &i.text(), i.flag()), Out::text),
        // 滑动图标位置: the four ways on and their places in; each of the nine places and its way, or -1, out
        32 => {
            let on: [bool; 4] = std::array::from_fn(|_| i.flag());
            let at: [At; 4] = std::array::from_fn(|_| i.at());
            o.all(key_marks::mark_places(on, at), |o, (place, way)| {
                o.number(place as i32).number(way.map_or(-1, |w| w as i32))
            })
        }
        // the commands a way (or a scroll list's 加命令…) offers under their groups: each group's key, how many, their keys
        33 => {
            let offered = if i.flag() { scroll_list_store::commands() } else { KeyCommand::ALL.map(|c| c.0).to_vec() };
            o.all(shortcut::grouped(offered), |o, (g, commands)| {
                o.text(g.key()).number(commands.len() as i32).all(commands, |o, c| o.text(c.key()))
            })
        }
        // a user's layouts' long presses and swipes made the user's: whether done, then the two texts to store
        38 => o.flag(file_gestures::done(&i.text(), &i.text())),
        39 => match file_gestures::moved(&i.text(), &i.text(), &i.texts()) {
            Some((lists, swipes)) => o.flag(true).text(&lists).text(&swipes),
            None => o.flag(false),
        },
        _ => unreachable!("KeyPolicyDoor's op {op}"),
    }
}

// RustQuickSwitch's: the state crosses each way, the platform keeps it
fn quick_switch(i: &mut In) -> Out {
    let kind = i.number();
    let mut q = QuickSwitch::decode(&i.text());
    let (im, now, quick) = (i.text(), i.text().parse::<i64>().expect("a time"), i.flag());
    let enabled = i.texts();
    let to = match kind {
        0 => {
            q.changed(&im);
            None
        }
        1 => q.press(&im, &enabled, now, quick).map(str::to_owned),
        3 => {
            q.field_put(&im);
            None
        }
        4 => {
            q = q.for_password();
            None
        }
        _ => q.target(&im, &enabled, now, quick).map(str::to_owned),
    };
    Out::default().maybe(to.as_deref()).maybe(q.previous.as_deref()).text(&q.encode())
}

/// A [KeyResolver], the state its keys were last asked for and the time of the call, which its clock tells.
pub(crate) struct Resolver {
    keys: KeyResolver,
    state: KeyState,
    now: Arc<AtomicI64>,
}

impl Resolver {
    pub(crate) fn new(i: &mut In) -> Self {
        use Form::*;
        let form = [Full, Nine, Grouped14, Grouped18, ZhuyinFull, ZhuyinNine, Number, Panel][i.number() as usize];
        let variant =
            KeyboardVariant { form, nine_letters: i.letters(), semicolon: i.flag(), split_semicolon: i.flag() };
        let (lists, slots) = (KeyLists::parse(&i.text(), true).unwrap_or_default(), SwipeSlots::parse(&i.text()));
        let nodes = i.many(|i| (i.text(), i.facts()));
        let now = Arc::new(AtomicI64::new(0));
        let told = now.clone();
        let clock = Box::new(move || now_of(told.load(Ordering::Relaxed)));
        Self { keys: KeyResolver::new(variant, lists, slots, nodes, clock), state: KeyState::default(), now }
    }

    // RustKeyResolver's ops, each with the time first
    pub(crate) fn call(&mut self, op: jint, i: &mut In) -> Out {
        self.now.store(i.number(), Ordering::Relaxed);
        let o = Out::default();
        match op {
            0 => {
                self.state = i.state();
                o
            }
            1 => self.resolve(&KeyId::of(&i.text())),
            2 => {
                let marks = self.keys.marks(&self.state);
                let o = o.flag(marks.first_up).number(marks.user.len() as i32).all(&marks.user, |o, u| o.text(u));
                let o = o.number(marks.nine_one.len() as i32).all(&marks.nine_one, |o, m| o.text(m));
                o.all(&marks.shortcuts, |o, (name, mark)| o.text(name).mark(mark))
            }
            3 => o.all(&*self.keys.readings(&self.state), |o, (name, corner)| o.text(name).text(corner)),
            4 => {
                let edit = self.keys.edit(&KeyId::of(&i.text()));
                o.maybe(edit.first.as_deref()).all(&edit.items, |o, t| o.text(t))
            }
            5 => match self.keys.default_of(&KeyId::of(&i.text()), i.flag()) {
                Some(d) => o.flag(true).items(&d.row).items(&d.symbols).maybe_item(d.first.as_ref()).number(d.focus),
                None => o.flag(false),
            },
            6 => o.text(&self.keys.output(&Item::new(String::new()), Some(&i.text()))),
            8 => o.text(&self.keys.pressed(&self.state)),
            9 => o.all(&self.keys.drawn_templates(&self.state), |o, t| o.text(t)),
            _ => o.number(self.keys.rate() as i32),
        }
    }

    fn resolve(&mut self, id: &KeyId) -> Out {
        let k = self.keys.resolve(id, &self.state);
        let o = match &k.popup {
            None => Out::default().number(0),
            Some(KeyPopup::Roots(text)) => Out::default().number(1).text(text),
            Some(KeyPopup::Items { items, labels, in_row, focus, own, templates, centred }) => Out::default()
                .number(2)
                .items(items)
                .all(labels, |o, l| o.text(l))
                .number(*in_row)
                .number(*focus as i32)
                .number(*own)
                .number(templates.len() as i32)
                .all(templates, |o, t| o.maybe(t.as_deref()))
                .flag(*centred),
        };
        let o = o.maybe_item(k.first.as_ref()).maybe(k.first_shown.as_deref()).mark(&k.up_mark).mark(&k.down_mark);
        o.maybe(k.corner.as_deref()).maybe(k.first_template.as_deref()).flag(k.swipe.char)
    }
}

// RustLineRush's
pub(crate) fn rushed(rush: &mut LineRush, op: jint, i: &mut In) -> Out {
    let (line, now, o) = (i.line(), i.number(), Out::default());
    match op {
        0 => o.number(rush.unlanded(line, now, i.units().as_deref())),
        1 => o.flag(rush.unmoved(line, now, i.number() as i32)),
        _ => {
            rush.sent(line, now, i.number() as i32, i.number() as i32);
            o
        }
    }
}

// TextUtils' CAP_MODE_CHARACTERS, _WORDS, _SENTENCES, the same bits as InputType's CAP flags
const CAPS: [(i32, CapsMode); 3] =
    [(0x1000, CapsMode::Characters), (0x2000, CapsMode::Words), (0x4000, CapsMode::Sentences)];

fn caps_of(bits: i32) -> Option<CapsMode> {
    CAPS.iter().find(|(b, _)| bits & b != 0).map(|&(_, m)| m)
}

fn caps_bits(mode: Option<CapsMode>) -> i32 {
    CAPS.iter().find(|(_, m)| Some(*m) == mode).map_or(0, |&(b, _)| b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fields_capitals_go_by_the_board_whatever_capitals_it_asks() {
        assert_eq!(youmo_host::input_context::Capability::NO_WORD_HINTS, english_field::CODE_FIELD);
        let caps = |capabilities: i64, asked: i32| {
            caps_bits(english_field::caps_mode(english_field::is_code(capabilities), caps_of(asked)))
        };
        assert_eq!(0x4000, caps(0, 0), "a field asking none starts sentences");
        assert_eq!(0x2000, caps(0, 0x2000));
        assert_eq!(0x1000, caps(0, 0x1000 | 0x4000));
        for code in [
            youmo_host::input_context::Capability::PASSWORD,
            youmo_host::input_context::Capability::URL,
            youmo_host::input_context::Capability::EMAIL,
            1 << 17,
        ] {
            assert_eq!(0, caps(code, 0x4000), "{code:#x}");
        }
    }

    fn packed(values: &[&str]) -> Vec<u16> {
        values
            .iter()
            .flat_map(|v| [&[0, v.encode_utf16().count() as u16][..], &v.encode_utf16().collect::<Vec<_>>()].concat())
            .collect()
    }

    #[test]
    fn a_command_key_rust_does_not_know_is_left_out_not_the_whole_state() {
        let known = KeyCommand::ALL[0];
        // caps, no roots, no punctuation, corners, four ways, the two spots and the two sides', the minute, two command
        // keys, then the nine keys' column: the lists, English's, no field's own
        let units = [
            "1",
            "0",
            "0",
            "0",
            "0",
            "0",
            "0",
            "1",
            "0",
            "6",
            "8",
            "7",
            "0",
            "2",
            "no such key",
            "?",
            known.1,
            "shown",
            "@1",
            "1",
        ];
        let state = In(&[packed(&units), vec![0xffff; 2]].concat()).state();
        assert!(state.caps);
        assert_eq!((state.ways.right, state.ways.left, state.side_spots), (true, false, (At::Right, At::Left)));
        assert_eq!((&*state.beside_one.lists, state.beside_one.english), ("@1", true));
        assert_eq!(*state.command_texts, vec![(known.0, "shown".to_string())]);
    }
}
