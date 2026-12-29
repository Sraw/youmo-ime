//! A key's popups, the preview's words and the emoji and symbol panels for Android (the board crate's `popup_layout`,
//! `popup_focus`, `preview_label`, `picker`, `emoji_tones`) through [crate::policy_door]; the preview's place, asked at every
//! key, through plain JNI on Kotlin's `RustPreview`. Nothing calls back.

use jni_sys::{JNIEnv, jclass, jint, jlong};
use std::cell::RefCell;
use std::collections::HashSet;
use std::ffi::c_void;
use youmo_board::emoji_tones;
use youmo_board::key_lists::{ItemMark, UserList};
use youmo_board::key_resolver::KeyEdit;
use youmo_board::menu_editor::{ListEditing, MenuEditor, MenuKey, Toward};
use youmo_board::motion::Settings;
use youmo_board::notice_place::Frame;
use youmo_board::picker::{self, EmojiSearchQuery, Outcome, PickerSections, RecentItems, SymbolPanel};
use youmo_board::popup_editor::PopupEditor;
use youmo_board::popup_focus::PopupFocus;
use youmo_board::popup_layout::{self as popup, FixedMenu, Placed, PopupKeysLayout, PopupKeysSize, PopupMenuLayout};
use youmo_board::popup_motion::{self, Move, Popup};
use youmo_board::preview_label;
use youmo_board::shortcut::KeyCommand;
use youmo_board::shortcut_pages;
use youmo_scene::engine::popups::PopupMotion;
use youmo_scene::keys::{Commit, DefaultList, Item, KeyId, nine_one};
use youmo_scene::theme::{Appear, Transition};

use crate::jni_door::method;
use crate::policy_door::{In, Out};
use crate::swipe_page_door;
use crate::touch_door::bind;

/// RustPopupLayout's, RustPreview's and RustPicker's ops.
pub(crate) fn answer(op: jint, i: &mut In) -> Out {
    let o = Out::default();
    match op {
        80 => {
            let keys = i.popup_keys();
            o.number(keys.columns as i32).number(keys.room().unwrap_or(-1))
        }
        81 => o.flag(preview_label::is_words(&i.text())),
        82 => {
            let (label, size, least, width, padding) = (i.text(), i.float(), i.float(), i.float(), i.float());
            let known: Vec<(String, f32, f32)> = i.many(|i| (i.text(), i.float(), i.float()));
            let lacking = RefCell::new(None);
            let room = preview_label::room(width, size, padding);
            // a width not told yet ends the search: Kotlin measures it and asks again
            let fit = preview_label::fit(&label, size, least, room, |text, size| {
                let told = known.iter().find(|k| k.0 == text && k.1 == size).map(|k| k.2);
                told.unwrap_or_else(|| {
                    *lacking.borrow_mut() = Some((text.to_owned(), size));
                    0.0
                })
            });
            match lacking.into_inner() {
                Some((text, size)) => o.flag(false).text(&text).text(&size.to_string()),
                None => o.flag(true).text(&fit.text).text(&fit.size.to_string()),
            }
        }
        83 => {
            let (from, as_is) = (i.number() as usize, i.flag());
            let items = i.texts();
            o.all(items.iter().enumerate(), |o, (at, item)| o.flag(popup::maps(at, item, from, as_is)))
        }
        84 => o.flag(popup::types_as_key(&i.text())),
        85 => {
            let only = usize::try_from(i.number()).ok();
            // the texts stay with Kotlin
            let lists = i.many(|i| vec![String::new(); i.number() as usize]);
            let sections = PickerSections::new(&lists, only);
            let ends = sections.starts.iter().skip(1).copied().chain([sections.rows.len()]);
            o.all(sections.starts.iter().zip(ends), |o, (start, end)| {
                let headed = sections.rows[*start..end].first().is_some_and(|r| r.text.is_none());
                o.number(*start as i32).flag(headed).flag(end > *start)
            })
        }
        86 => {
            let (limit, stored) = (i.number() as usize, i.texts());
            let at = i.many(In::number);
            let mut items = RecentItems::new(limit, stored, &at);
            let changed = match i.number() {
                0 => true,
                1 => items.use_item(&i.text(), i.number(), true),
                _ => items.clear_since(i.number()),
            };
            o.flag(changed).all(items.stored(), |o, (text, at)| o.text(text).text(&at.to_string()))
        }
        87 => o.all(picker::long_press(&i.text()).unwrap_or_default(), |o, s| o.text(s)),
        // whether it draws as one emoji is Kotlin's to see
        88 => o.text(&emoji_tones::preferred(&i.text(), i.number() as usize, |_| true)),
        91 => {
            let popup = Popup::of(&i.text()).expect("a popup");
            let appear = i.maybe().map(|kind| Appear { kind, ms: i.number() as i32 });
            let going = i.maybe().map(|easing| Transition { ms: i.number() as i32, easing });
            let motion = PopupMotion { appear, going };
            let since = i.number();
            let settings = Settings { system_scale: i.float(), disabled: i.flag() };
            let moves = popup_motion::shown(popup, Some(&motion), since, &settings);
            o.motion(moves.coming).motion(moves.going)
        }
        90 => o.flag(shortcut_pages::edits_list(&i.text(), i.flag())),
        _ => {
            let others = emoji_tones::others(&i.text(), i.number() as usize, |_| true);
            o.all(others.unwrap_or_default(), |o, e| o.text(&e))
        }
    }
}

impl Out {
    fn motion(self, m: Option<Move>) -> Self {
        let Some(m) = m else { return self.flag(false) };
        self.flag(true).number(m.ms).all([m.scale, m.rise_dp].into_iter().chain(m.curve), |o, f| o.text(&f.to_string()))
    }
}

impl In<'_> {
    fn frame(&mut self) -> Frame {
        let mut side = || self.number() as i32;
        Frame { left: side(), top: side(), right: side(), bottom: side() }
    }

    pub(crate) fn item_mark(&mut self) -> Option<ItemMark> {
        match self.number() {
            0 => Some(ItemMark::Variables),
            1 => Some(ItemMark::AsIs),
            2 => Some(ItemMark::Press),
            _ => None,
        }
    }

    // RustListEditor's: the texts are all the layout asks of a default's items
    fn list_editing(&mut self) -> ListEditing {
        let (items, first, max) = (self.texts(), self.maybe(), self.number() as usize);
        let marks: Vec<(String, ItemMark)> =
            self.many(|i| (i.text(), i.item_mark())).into_iter().filter_map(|(t, m)| Some((t, m?))).collect();
        if !self.flag() {
            return ListEditing::Scroll(PopupEditor::new(&items, first.as_deref(), &marks, max));
        }
        let own = self.flag();
        let default = self.default_list();
        let user = own.then(|| UserList { marks, ..Default::default() });
        let menu = MenuEditor::new(&KeyEdit { items, first, user }, default.as_ref(), max);
        ListEditing::Menu(Box::new(menu.centred(nine_one::is(&KeyId::of(&self.text())))))
    }

    pub(crate) fn default_list(&mut self) -> Option<DefaultList> {
        let item = |text| Item { text, commit: Commit::AsKey };
        self.flag().then(|| {
            let row = self.texts().into_iter().map(item).collect();
            let symbols = self.texts().into_iter().map(item).collect();
            DefaultList::new(row, symbols, self.maybe().map(item))
        })
    }

    fn menu_key(&mut self) -> MenuKey {
        let (outer, trigger) = (self.frame(), self.frame());
        let size = PopupKeysSize { key_height: self.number() as i32, lift: self.number() as i32 };
        MenuKey { outer, trigger, size }
    }

    fn popup_keys(&mut self) -> PopupKeysLayout {
        let (outer, trigger) = (self.frame(), self.frame());
        let size = PopupKeysSize { key_height: self.number() as i32, lift: self.number() as i32 };
        let (count, split, in_row) = (self.number() as usize, self.number() as usize, self.number() as i32);
        PopupKeysLayout::new(outer, trigger, size, count, split, in_row).pencil(self.flag()).centred(self.flag())
    }
}

/// What RustPopupLayout.kt's and RustPicker.kt's classes keep here.
pub(crate) enum Kept {
    Popup(Placed, PopupFocus),
    Search(EmojiSearchQuery),
    Symbols(SymbolPanel),
    List(ListEditing),
}

const TOWARD: [Toward; 4] = [Toward::Left, Toward::Right, Toward::Up, Toward::Down];

/// RustListEditor's calls; each answers its own, then the list as it is after.
fn edited(list: &mut ListEditing, op: jint, i: &mut In) -> Out {
    let o = Out::default();
    let o = match op {
        1 => {
            list.tap(i.number() as usize);
            o
        }
        2 => {
            list.make_first();
            o
        }
        3 => {
            let (item, toward) = (i.number() as usize, TOWARD[i.number() as usize]);
            o.flag(list.step(item, toward))
        }
        4 => o.flag(list.drop_on(i.number() as usize, i.number() as usize)),
        5 => {
            list.delete();
            o
        }
        6 => {
            let (text, mark) = (i.text(), i.item_mark());
            let keys: HashSet<String> = i.texts().into_iter().collect();
            o.flag(list.add(&text, mark, &keys))
        }
        7 => {
            if let Some(mark) = i.item_mark() {
                list.toggle(mark);
            }
            o
        }
        8 => {
            let mark = i.item_mark();
            let keys: HashSet<String> = i.texts().into_iter().collect();
            return o.flag(mark.is_some_and(|m| list.can_mark(m, &keys)));
        }
        9 => {
            let key = i.menu_key();
            let asked = list.menu().map(|m| (m.columns(&key) as i32, m.room(&key)));
            let (columns, room) = asked.unwrap_or((1, None));
            return o.number(columns).number(room.unwrap_or(-1));
        }
        10 => {
            let (key, width) = (i.menu_key(), i.number() as i32);
            let Some(grid) = list.menu().map(|m| m.place(key, width)) else { return o };
            let o = o.number(grid.left).number(grid.top).number(grid.start.0 as i32).number(grid.start.1 as i32);
            let o = o
                .number(grid.rows.len() as i32)
                .all(&grid.rows, |o, row| o.number(row.len() as i32).all(row, |o, slot| o.number(*slot)));
            // each item's row and place, as read
            let count = list.editor().items().len();
            o.number(count as i32).all(0..count, |o, item| {
                let spot = grid.spot(item);
                o.number(spot.map_or(0, |s| s.row) as i32).number(spot.map_or(0, |s| s.place) as i32)
            })
        }
        11 => {
            let item = i.number() as usize;
            return o.all(TOWARD, |o, toward| o.flag(list.can_step(item, toward)));
        }
        13 => {
            let punctuation = i.many(|i| (i.text(), i.text())).into_iter().collect();
            return o.all(list.menu().map(|m| m.shown(&punctuation)).unwrap_or_default(), |o, t| o.text(&t));
        }
        12 => return swipe_page_door::saved(i, Some(list.editor())),
        _ => o,
    };
    let e = list.editor();
    let index = |at: Option<usize>| at.map_or(-1, |at| at as i32);
    let o = o.number(e.items().len() as i32).all(e.items(), |o, item| {
        let mark = e.mark(item).map_or(-1, |m| m as i32);
        o.text(item).number(mark)
    });
    o.number(index(e.selected()))
        .maybe(e.first())
        .number(index(list.under()))
        .flag(list.can_make_first())
        .all([Toward::Left, Toward::Right], |o, t| o.flag(e.selected().is_some_and(|s| list.can_step(s, t))))
}

impl Kept {
    pub(crate) fn new(kind: jint, i: &mut In) -> Self {
        match kind {
            40 => {
                let keys = i.popup_keys();
                let placed = keys.place(i.number() as i32, i.number() as i32);
                let focus = keys.focus(&placed);
                Self::Popup(placed, focus)
            }
            41 => {
                let (outer, trigger) = (i.frame(), i.frame());
                let mut number = || i.number() as i32;
                let (cell, count, lift) = ((number(), number()), number() as usize, number());
                let start = usize::try_from(number()).ok();
                let (over, at) = (number() != 0, (number(), number()));
                let down = number() != 0;
                let fixed = start.map(|start| FixedMenu { start, at: over.then_some(at), down });
                let menu = PopupMenuLayout { count, cell, lift, fixed };
                let placed = menu.place(&outer, &trigger);
                let focus = menu.focus(&placed, &trigger);
                Self::Popup(placed, focus)
            }
            42 => Self::Search(EmojiSearchQuery::default()),
            44 => Self::List(i.list_editing()),
            _ => {
                let (categories, first) = (i.number() as usize, i.number() as usize);
                Self::Symbols(SymbolPanel::new(categories, first, usize::try_from(i.number()).ok()))
            }
        }
    }

    pub(crate) fn call(&mut self, op: jint, i: &mut In) -> Out {
        let o = Out::default();
        match self {
            Self::Popup(p, _) => {
                let o = o.number(p.x).number(p.y).number(p.start.0 as i32).number(p.start.1 as i32);
                o.all(&p.rows, |o, row| o.number(row.len() as i32).all(row, |o, slot| o.number(*slot)))
            }
            Self::Search(q) => {
                let outcome = match op {
                    0 => q.type_letters(&i.text()),
                    1 => q.backspace(i.flag()),
                    2 => KeyCommand::of_key(&i.text()).map_or(Outcome::Passed, |c| q.command(c)),
                    _ => {
                        q.clear();
                        Outcome::Changed
                    }
                };
                o.number(outcome as i32).text(q.text())
            }
            Self::Symbols(_) => o,
            Self::List(list) => edited(list, op, i),
        }
    }

    pub(crate) fn tell(&mut self, op: jint, a: i64) -> i64 {
        match self {
            Self::Popup(_, focus) => {
                let (x, y) = floats(a);
                focus.move_to(x, y).map_or(-1, i64::from)
            }
            Self::Symbols(panel) => {
                match op {
                    0 => {}
                    1 => panel.open(a != 0),
                    2 => panel.select(a as usize),
                    _ => return panel.shows(a as usize, op == 4).into(),
                }
                panel.selected() as i64
            }
            Self::Search(_) | Self::List(_) => 0,
        }
    }
}

/// Two floats' bits in a long, the first above.
pub(crate) fn floats(both: i64) -> (f32, f32) {
    (f32::from_bits((both >> 32) as u32), f32::from_bits(both as u32))
}

/// Two ints in a long, the first above.
pub(crate) fn ints(a: i32, b: i32) -> jlong {
    i64::from(a) << 32 | i64::from(b as u32)
}

/// The key's left, right and bottom; the bubble's left and top.
extern "system" fn preview_at(
    _: *mut JNIEnv,
    _: jclass,
    left: jint,
    right: jint,
    bottom: jint,
    width: jint,
    height: jint,
    gap: jint,
    keyboard: jint,
) -> jlong {
    let (left, top) = popup::preview_at(&Frame { left, top: 0, right, bottom }, (width, height), gap, keyboard);
    ints(left, top)
}

extern "system" fn preview_left(_: *mut JNIEnv, _: jclass, since: jlong) -> jlong {
    popup::preview_left(since).unwrap_or(0)
}

/// # Safety
/// As [crate::touch_door::register].
pub(crate) unsafe fn register(env: *mut JNIEnv) -> bool {
    let door = [
        method(b"place\0", b"(IIIIIII)J\0", preview_at as *mut c_void),
        method(b"rest\0", b"(J)J\0", preview_left as *mut c_void),
    ];
    // SAFETY: as above
    unsafe { bind(env, c"org/fcitx/fcitx5/android/engine/rs/RustPreview", &door).is_some() }
}
