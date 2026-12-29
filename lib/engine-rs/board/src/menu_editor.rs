// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! A key's long press edited where it stands: the rows it pops up in over its key ([popup_layout](crate::popup_layout)),
//! each action told by what is seen and turned back into the one list that is stored. The list fills its places nearest
//! the finger first, right and left by turns, so an item moved in it would send every one after it to the other side.

use std::collections::HashSet;

use youmo_engine::phrase::TextVariables;
use youmo_scene::keys::{DefaultList, Item};
use youmo_scene::kt::{OMap, oget};

use crate::key_lists::ItemMark;
use crate::key_resolver::{KeyEdit, in_row, leading_row};
use crate::notice_place::Frame;
use crate::popup_editor::{self, PopupEditor};
use crate::popup_layout::PopupKeysSize;
use crate::popup_open::{KeysLayout, Listed};

/// The key on the board, in px: `outer` the room its popup has.
#[derive(Clone, Copy, Debug)]
pub struct MenuKey {
    pub outer: Frame,
    pub trigger: Frame,
    pub size: PopupKeysSize,
}

/// As the list pops up: `rows` from the bottom, each place's item, -1 empty; `start` the place under the finger.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuGrid {
    pub left: i32,
    pub top: i32,
    pub rows: Vec<Vec<i32>>,
    pub start: (usize, usize),
    /// How many of the lowest rows are the finger's own row's (letters and digits); 0, no row apart.
    own_rows: usize,
}

/// Where an item stands, as a screen reader says it: both from 1, the row from the top, the place from the left.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MenuSpot {
    pub row: usize,
    pub place: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Toward {
    Left,
    Right,
    Up,
    Down,
}

type Place = (usize, usize);

impl MenuGrid {
    fn at(&self, (row, column): Place) -> Option<usize> {
        usize::try_from(*self.rows.get(row)?.get(column)?).ok()
    }

    fn place_of(&self, item: usize) -> Option<Place> {
        self.places().find(|p| self.at(*p) == Some(item))
    }

    /// Those with an item, from the bottom row up, left to right.
    fn places(&self) -> impl Iterator<Item = Place> + '_ {
        let every = self.rows.iter().enumerate().flat_map(|(r, row)| (0..row.len()).map(move |c| (r, c)));
        every.filter(|p| self.at(*p).is_some())
    }

    /// The symbols' rows, not the row's own.
    fn above(&self, (row, _): Place) -> bool {
        row >= self.own_rows
    }

    /// The place its group's keys go round.
    fn home(&self, above: bool) -> Place {
        (if above { self.own_rows } else { 0 }, self.start.1)
    }

    pub fn spot(&self, item: usize) -> Option<MenuSpot> {
        let (r, c) = self.place_of(item)?;
        let before = (0..c).filter(|c| self.at((r, *c)).is_some()).count();
        Some(MenuSpot { row: self.rows.len() - r, place: before + 1 })
    }

    /// The item at a point of the page.
    pub fn item_at(&self, x: f64, y: f64, key_width: f64, key_height: f64) -> Option<usize> {
        let column = ((x - f64::from(self.left)) / key_width).floor();
        let row = self.rows.len() as f64 - 1.0 - ((y - f64::from(self.top)) / key_height).floor();
        if column < 0.0 || row < 0.0 { None } else { self.at((row as usize, column as usize)) }
    }
}

/// A list after an item came or went, to be laid out again: its items as they were seen, from the bottom row up and left to
/// right, then those just added.
#[derive(Clone, Debug)]
struct Change {
    seen: Vec<Seen>,
    /// One went, from the row or from above it: the others there close up, left to right as they were.
    closes: Option<bool>,
}

#[derive(Clone, Debug)]
struct Seen {
    item: String,
    /// One of the row's own.
    own: bool,
    /// Where it stood, from its group's home; none for one just added.
    from: Option<(i32, i32)>,
}

/// How a list pops up: how many of its items are the row's (0, no row) and the one under the finger.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Arranged {
    row: usize,
    focus: usize,
}

#[derive(Clone, Debug)]
pub struct MenuEditor {
    editor: PopupEditor,
    /// The key's default row.
    row: Vec<Item>,
    /// The default list, laid out by its own row while nothing is changed.
    untouched: Option<(KeyEdit, Arranged)>,
    seen: Option<(MenuGrid, MenuKey, i32)>,
    change: Option<Change>,
    centred: bool,
}

impl MenuEditor {
    /// `start` and `default` as [crate::swipe_editor::LongPress] has them. The one under the finger is selected: drawn in the
    /// accent with nothing selected it looked so, and 删除 off beside it as if a first could not be deleted.
    pub fn new(start: &KeyEdit, default: Option<&DefaultList>, max: usize) -> Self {
        let marks = start.user.as_ref().map(|u| u.marks.to_vec()).unwrap_or_default();
        let untouched = default.filter(|d| start.user.is_none() && start.items.len() == d.items().len()).map(|d| {
            let first = d.first.as_ref().and_then(|f| d.items().iter().position(|i| i == f));
            (start.clone(), Arranged { row: d.row.len(), focus: first.unwrap_or(d.focus.max(0) as usize) })
        });
        let mut menu = Self {
            editor: PopupEditor::new(&start.items, start.first.as_deref(), &marks, max),
            row: default.map(|d| d.row.clone()).unwrap_or_default(),
            untouched,
            seen: None,
            change: None,
            centred: false,
        };
        menu.select_under();
        menu
    }

    /// Its key's popup is [centred](crate::popup_layout::PopupKeysLayout::centred).
    pub fn centred(self, on: bool) -> Self {
        Self { centred: on, ..self }
    }

    fn select_under(&mut self) {
        let under = self.under().map(|i| self.editor.items()[i].clone());
        self.editor.select(under.as_deref());
    }

    pub fn editor(&self) -> &PopupEditor {
        &self.editor
    }

    fn arranged(&self) -> Arranged {
        let unchanged = |start: &KeyEdit| {
            self.editor.items() == start.items
                && self.editor.first() == start.first.as_deref()
                && self.editor.marks().is_empty()
        };
        match &self.untouched {
            Some((start, as_default)) if unchanged(start) => *as_default,
            _ => self.stored_as(self.editor.items(), self.editor.first()),
        }
    }

    // as the keyboard lays out the user's list
    fn stored_as(&self, items: &[String], first: Option<&str>) -> Arranged {
        Arranged {
            row: leading_row(&self.row, items.iter().map(String::as_str)),
            focus: first.and_then(|f| items.iter().position(|i| i == f)).unwrap_or(0),
        }
    }

    fn layout(&self, of: Arranged, key: &MenuKey) -> KeysLayout {
        let list = Listed { count: self.editor.items().len(), row: of.row, first: of.focus as i32, focus: of.focus };
        KeysLayout::new(list, key.size, key.outer, key.trigger).centred(self.centred)
    }

    /// Laid out over its key at least once; until then (its key on no board here) it is edited in its own order.
    fn placed(&self) -> bool {
        self.seen.is_some() || self.change.is_some()
    }

    /// The one letting go picks at once: the first, or with none the one the popup opens on.
    pub fn under(&self) -> Option<usize> {
        (!self.editor.items().is_empty()).then(|| self.arranged().focus)
    }

    /// For the engine to size the keys, before [place].
    pub fn columns(&self, key: &MenuKey) -> usize {
        self.layout(self.arranged(), key).columns()
    }

    /// What the keys share, as [Self::columns].
    pub fn room(&self, key: &MenuKey) -> Option<i32> {
        self.layout(self.arranged(), key).room()
    }

    /// The items as the keyboard's popup shows them, which sizes its keys; one of variables as its text, as it is drawn.
    pub fn shown(&self, punctuation: &OMap<String, String>) -> Vec<String> {
        let shown = |i: &String| oget(punctuation, i).filter(|_| self.editor.mark(i).is_none()).unwrap_or(i).clone();
        self.editor.items().iter().map(shown).collect()
    }

    fn grid(&self, of: Arranged, key: &MenuKey, key_width: i32) -> MenuGrid {
        let count = self.editor.items().len();
        let layout = self.layout(of, key);
        let placed = layout.place(key_width);
        // a row of one alone goes in with the rest, as does none
        let apart = of.row > 0 && of.row < count && of.row != 1;
        let (left, top) = (key.trigger.left + placed.x, key.trigger.top + placed.y);
        let own_rows = if apart { of.row.div_ceil(layout.columns()) } else { 0 };
        MenuGrid { left, top, rows: placed.rows, start: placed.start, own_rows }
    }

    /// The list as it pops up over `key` with its keys so wide; the list just added to or deleted from is put in the order
    /// that keeps what was seen.
    pub fn place(&mut self, key: MenuKey, key_width: i32) -> MenuGrid {
        if let Some(change) = self.change.take() {
            let deleted = change.closes.is_some();
            self.settle(change, &key, key_width);
            // with no first another item may lead the list now
            if deleted {
                self.select_under();
            }
        }
        let grid = self.grid(self.arranged(), &key, key_width);
        self.seen = Some((grid.clone(), key, key_width));
        grid
    }

    // the list and its first that pop up as the seen one with places `a` and `b` exchanged and the finger on `start`; none
    // where no list does
    fn exchanged(&self, a: Place, b: Place, start: Place) -> Option<(Vec<String>, Option<String>)> {
        let (grid, key, key_width) = self.seen.as_ref()?;
        let items = self.editor.items();
        let mut rows: Vec<Vec<Option<&String>>> =
            grid.rows.iter().map(|r| r.iter().map(|i| items.get(usize::try_from(*i).ok()?)).collect()).collect();
        let held = rows[a.0][a.1];
        rows[a.0][a.1] = rows[b.0][b.1];
        rows[b.0][b.1] = held;
        let under = rows[start.0][start.1]?;
        let first = self.editor.first().map(|_| under.clone());
        let now = self.arranged();
        // the item under the finger may stand anywhere in its group's part of the list: where it stood, else the first
        // place that keeps the row whole; with no first it leads the list
        let part = if grid.own_rows == 0 {
            0..items.len()
        } else if grid.above(start) {
            now.row..items.len()
        } else {
            0..now.row
        };
        let focuses: Vec<usize> = if first.is_none() {
            vec![0]
        } else {
            std::iter::once(now.focus).filter(|f| part.contains(f)).chain(part.clone()).collect()
        };
        focuses.into_iter().find_map(|focus| {
            let laid = self.grid(Arranged { row: now.row, focus }, key, *key_width);
            let mut list = vec![None; items.len()];
            for place in laid.places() {
                list[laid.at(place)?] = *rows.get(place.0)?.get(place.1)?;
            }
            let list = list.into_iter().map(|i| i.cloned()).collect::<Option<Vec<String>>>()?;
            // laid out again as it would be stored
            let stored = self.stored_as(&list, first.as_deref());
            // a list of one group can look the same where the letters' row fills its columns; the row would be lost
            if grid.own_rows > 0 && stored.row != now.row {
                return None;
            }
            let again = self.grid(stored, key, *key_width);
            let shown = |g: &MenuGrid| -> Vec<Vec<Option<String>>> {
                g.rows
                    .iter()
                    .map(|r| r.iter().map(|i| list.get(usize::try_from(*i).ok()?).cloned()).collect())
                    .collect()
            };
            let wanted: Vec<Vec<Option<String>>> =
                rows.iter().map(|r| r.iter().map(|i| i.cloned()).collect()).collect();
            (again.start == start && shown(&again) == wanted).then_some((list, first.clone()))
        })
    }

    fn swapped(&self, from: usize, to: usize) -> Option<(Vec<String>, Option<String>)> {
        let (grid, ..) = self.seen.as_ref().filter(|_| from != to)?;
        self.exchanged(grid.place_of(from)?, grid.place_of(to)?, grid.start)
    }

    pub fn can_swap(&self, from: usize, to: usize) -> bool {
        self.swapped(from, to).is_some()
    }

    /// `from` dragged onto `to`: the two change places and nothing else moves, on the first the one dragged is the first
    /// then. False, and nothing done, where no list pops up so (a letter among the symbols, a symbol in the letters' row).
    pub fn swap(&mut self, from: usize, to: usize) -> bool {
        let Some((items, first)) = self.swapped(from, to) else { return false };
        let dragged = self.editor.items()[from].clone();
        self.editor.arrange(items, first);
        self.editor.select(Some(&dragged));
        true
    }

    // the next item that way; none at the end, or where the two cannot change places
    fn neighbor(&self, item: usize, toward: Toward) -> Option<usize> {
        let (grid, ..) = self.seen.as_ref()?;
        let (r, c) = grid.place_of(item)?;
        let next = |i: usize| -> Option<Place> {
            Some(match toward {
                Toward::Left => (r, c.checked_sub(i)?),
                Toward::Right => (r, c + i),
                Toward::Up => (r + i, c),
                Toward::Down => (r.checked_sub(i)?, c),
            })
        };
        let other = (1..).map_while(next).take_while(|p| grid.rows.get(p.0).is_some_and(|r| p.1 < r.len()));
        other.filter_map(|p| grid.at(p)).next().filter(|to| self.can_swap(item, *to))
    }

    pub fn can_step(&self, item: usize, toward: Toward) -> bool {
        self.neighbor(item, toward).is_some()
    }

    /// Changes places with the item next to it that way, as a drag onto it does: the one then under the finger is the first.
    pub fn step(&mut self, item: usize, toward: Toward) -> bool {
        self.neighbor(item, toward).is_some_and(|to| self.swap(item, to))
    }

    /// The selected one under the finger, the one there in its place; a symbol above the row stays above it, the first
    /// from its own group's middle.
    pub fn make_first(&mut self) {
        if !self.editor.can_make_first() {
            return;
        }
        let made = self.seen.as_ref().zip(self.editor.selected()).and_then(|((grid, ..), item)| {
            let place = grid.place_of(item)?;
            let home = grid.home(grid.above(place));
            // no first yet: the one made it is named so by the finger's place alone
            let mut with = self.clone();
            if with.editor.first().is_none() {
                with.editor.make_first();
            }
            with.exchanged(place, home, home)
        });
        match made {
            Some((items, first)) => self.editor.arrange(items, first),
            None => self.editor.make_first(),
        }
    }

    fn now_seen(&self) -> Option<Vec<Seen>> {
        let (grid, ..) = self.seen.as_ref()?;
        let row = self.arranged().row;
        let seen = |place: Place| {
            let item = grid.at(place)?;
            let home = grid.home(grid.above(place));
            let from = (place.0 as i32 - home.0 as i32, place.1 as i32 - home.1 as i32);
            Some(Seen { item: self.editor.items()[item].clone(), own: item < row, from: Some(from) })
        };
        grid.places().map(seen).collect()
    }

    /// The selected one gone, the others left to right as they were about the first; the one under the finger is selected then.
    pub fn delete(&mut self) {
        let Some(at) = self.editor.selected() else { return };
        let gone = self.editor.items()[at].clone();
        let own = at < self.arranged().row;
        let seen = self.now_seen();
        self.editor.delete();
        self.change = seen.map(|mut seen| {
            seen.retain(|s| s.item != gone);
            Change { seen, closes: Some(own) }
        });
        self.seen = None;
        self.select_under();
    }

    /// As [PopupEditor::add]; a letter, a digit or one of the key's own goes to the row's end, all else to the end of the
    /// rows above, and the last is selected.
    pub fn add(&mut self, text: &str, mark: Option<ItemMark>, keys: &HashSet<String>) -> bool {
        let was = self.editor.items().to_vec();
        let first = self.editor.first().map(String::from);
        let row = self.arranged().row;
        let seen = self.now_seen();
        let fits = self.editor.add(text, mark, keys);
        let added = &self.editor.items()[was.len()..];
        // a list with a symbol in front has no row to add to
        let to_row = |i: &String| (row > 0 || was.is_empty()) && !self.row.is_empty() && in_row(&self.row, i);
        let (own, above): (Vec<String>, Vec<String>) = added.iter().cloned().partition(to_row);
        let last = added.last().cloned();
        if let Some(last) = &last {
            self.change = seen.map(|mut seen| {
                seen.extend(own.iter().map(|i| Seen { item: i.clone(), own: true, from: None }));
                seen.extend(above.iter().map(|i| Seen { item: i.clone(), own: false, from: None }));
                Change { seen, closes: None }
            });
            let items = [&was[..row], &own, &was[row..], &above].concat();
            let first = if was.is_empty() { self.editor.first().map(String::from) } else { first };
            self.editor.arrange(items, first);
            self.editor.select(Some(last));
            self.seen = None;
        }
        fits
    }

    // the list in the order that pops up as `change` has it
    fn settle(&mut self, change: Change, key: &MenuKey, key_width: i32) {
        let Change { mut seen, closes } = change;
        let first = self.editor.first().map(String::from);
        // an item of the row's kind left in front of those above joins the row: once more for each
        loop {
            let row = seen.iter().filter(|s| s.own).count();
            let grid = self.grid(Arranged { row, ..self.arranged() }, key, key_width);
            let apart = grid.own_rows > 0;
            let mut list = vec![None; self.editor.items().len()];
            for above in [false, true].into_iter().take(1 + usize::from(apart)) {
                let group: Vec<&Seen> = seen.iter().filter(|s| !apart || s.own != above).collect();
                let places: Vec<Place> = grid.places().filter(|p| !apart || grid.above(*p) == above).collect();
                let home = grid.home(above);
                let fixed = first.as_deref().filter(|_| home == grid.start);
                let closes = closes.is_some_and(|own| !apart || own != above);
                for (place, item) in filled(&group, closes, &places, home, fixed) {
                    if let Some(at) = grid.at(place) {
                        list[at] = Some(item.to_string());
                    }
                }
            }
            let Some(list) = list.into_iter().collect::<Option<Vec<String>>>() else { return };
            let again = self.stored_as(&list, first.as_deref()).row;
            if again <= row {
                self.editor.arrange(list, first);
                return;
            }
            for s in seen.iter_mut().filter(|s| !s.own && list[..again].contains(&s.item)) {
                (s.own, s.from) = (true, None);
            }
            // in that order meanwhile, for the first's place in its own part
            let (own, above): (Vec<&Seen>, Vec<&Seen>) = seen.iter().partition(|s| s.own);
            let items = own.iter().chain(&above).map(|s| s.item.clone()).collect();
            self.editor.arrange(items, first.clone());
        }
    }
}

// a group's items in its `places`: each where it stood from `home` where all still can, a new one in the places left,
// nearest first; else, or where one `closes` up, left to right as they were about `fixed` at home
fn filled<'a>(
    group: &[&'a Seen],
    closes: bool,
    places: &[Place],
    home: Place,
    fixed: Option<&str>,
) -> Vec<(Place, &'a str)> {
    let fixed = fixed.and_then(|f| group.iter().find(|s| s.item == f)).map(|s| s.item.as_str());
    let (stood, new): (Vec<&Seen>, Vec<&Seen>) = group.iter().partition(|s| s.from.is_some());
    let kept = stood.iter().map(|s| {
        let from = s.from?;
        let place = (home.0.checked_add_signed(from.0 as isize)?, home.1.checked_add_signed(from.1 as isize)?);
        places.contains(&place).then_some((place, s.item.as_str()))
    });
    if let Some(mut all) = kept.collect::<Option<Vec<_>>>().filter(|_| !closes) {
        let held: HashSet<Place> = all.iter().map(|(p, _)| *p).collect();
        if held.len() == all.len() && fixed.is_none_or(|f| all.contains(&(home, f))) {
            let mut left: Vec<Place> = places.iter().copied().filter(|p| !held.contains(p)).collect();
            left.sort_by_key(|p| (p.0, p.1.abs_diff(home.1), p.1 < home.1));
            all.extend(left.into_iter().zip(new.iter().map(|s| s.item.as_str())));
            return all;
        }
    }
    let rest = group.iter().map(|s| s.item.as_str()).filter(|i| Some(*i) != fixed);
    let round = places.iter().copied().filter(|p| fixed.is_none() || *p != home);
    fixed.map(|f| (home, f)).into_iter().chain(round.zip(rest)).collect()
}

// a column keeps 使用变量 only where it fills something in
fn column_mark(text: &str, mark: Option<ItemMark>) -> Option<ItemMark> {
    mark.filter(|m| *m != ItemMark::Variables || TextVariables::fills_in(&popup_editor::template(text)))
}

/// A list its page edits: a key's long press as it pops up, or a scroll list, a column edited in its own order.
#[derive(Clone, Debug)]
pub enum ListEditing {
    Menu(Box<MenuEditor>),
    Scroll(PopupEditor),
}

impl ListEditing {
    pub fn editor(&self) -> &PopupEditor {
        match self {
            Self::Menu(m) => &m.editor,
            Self::Scroll(e) => e,
        }
    }

    fn editor_mut(&mut self) -> &mut PopupEditor {
        match self {
            Self::Menu(m) => &mut m.editor,
            Self::Scroll(e) => e,
        }
    }

    /// [MenuEditor::under]; none in a column.
    pub fn under(&self) -> Option<usize> {
        match self {
            Self::Menu(m) => m.under(),
            Self::Scroll(_) => None,
        }
    }

    /// Selects it; in a column nothing if it was selected already.
    pub fn tap(&mut self, item: usize) {
        if matches!(self, Self::Scroll(_)) || self.editor().selected() != Some(item) {
            self.editor_mut().tap(item);
        }
    }

    /// Off where it has it.
    pub fn toggle(&mut self, mark: ItemMark) {
        self.editor_mut().toggle(mark);
    }

    pub fn can_make_first(&self) -> bool {
        matches!(self, Self::Menu(m) if m.editor.can_make_first())
    }

    pub fn make_first(&mut self) {
        if let Self::Menu(m) = self {
            m.make_first();
        }
    }

    pub fn can_step(&self, item: usize, toward: Toward) -> bool {
        match self {
            Self::Menu(m) if m.placed() => m.can_step(item, toward),
            _ => beside(self.editor(), item, toward).is_some(),
        }
    }

    pub fn step(&mut self, item: usize, toward: Toward) -> bool {
        match self {
            Self::Menu(m) if m.placed() => m.step(item, toward),
            _ => beside(self.editor(), item, toward).map(|to| self.editor_mut().shift(item, to)).is_some(),
        }
    }

    /// `from` let go on `to`: the two change places in a menu, false where they cannot; in a column it is put there.
    pub fn drop_on(&mut self, from: usize, to: usize) -> bool {
        match self {
            Self::Menu(m) if m.placed() => m.swap(from, to),
            _ => {
                self.editor_mut().shift(from, to);
                true
            }
        }
    }

    pub fn delete(&mut self) {
        match self {
            Self::Menu(m) => m.delete(),
            Self::Scroll(e) => e.delete(),
        }
    }

    pub fn add(&mut self, text: &str, mark: Option<ItemMark>, keys: &HashSet<String>) -> bool {
        match self {
            Self::Menu(m) => m.add(text, mark, keys),
            Self::Scroll(e) => e.add(text, column_mark(text, mark), keys),
        }
    }

    /// [popup_editor::too_long_in], as [ListEditing::add] takes `mark`.
    pub fn too_long_in<'t>(&self, text: &'t str, mark: Option<ItemMark>) -> Option<&'t str> {
        let mark = if let Self::Scroll(_) = self { column_mark(text, mark) } else { mark };
        popup_editor::too_long_in(text, mark)
    }

    /// [PopupEditor::can_mark]; in a column 使用变量 only where the item holds one, which is all it keeps.
    pub fn can_mark(&self, mark: ItemMark, keys: &HashSet<String>) -> bool {
        let e = self.editor();
        let holds = |item: usize| TextVariables::fills_in(&e.items()[item]);
        let column = matches!(self, Self::Scroll(_)) && mark == ItemMark::Variables;
        e.can_mark(mark, keys) && (!column || e.selected().is_some_and(holds))
    }

    /// None in a column, which no key pops up.
    pub fn menu(&mut self) -> Option<&mut MenuEditor> {
        match self {
            Self::Menu(m) => Some(m),
            Self::Scroll(_) => None,
        }
    }
}

// a column's left and up are the one before
fn beside(e: &PopupEditor, item: usize, toward: Toward) -> Option<usize> {
    let to = match toward {
        Toward::Left | Toward::Up => item.checked_sub(1)?,
        Toward::Right | Toward::Down => item.checked_add(1)?,
    };
    (to < e.items().len()).then_some(to)
}

#[cfg(test)]
#[path = "menu_editor_tests.rs"]
mod tests;
