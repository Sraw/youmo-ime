use super::*;
use std::cell::RefCell;
use std::collections::HashMap;
use youmo_engine::phrase::Now;
use youmo_scene::built_in;
use youmo_scene::keys::key_defaults::NodeFacts;
use youmo_scene::keys::{KeyId, KeyboardVariant};
use youmo_scene::wire::{LayoutText, layout_nodes};

use crate::key_lists::{First, KeyLists, MAX_ITEMS, UserList};
use crate::key_resolver::KeyResolver;
use crate::swipe_slots::SwipeSlots;

const W: i32 = 100;
const H: i32 = 120;
/// (a board, a key of it)
const KEYS: [(&str, &str); 8] = [
    ("nine", "t9/5"),
    ("nine", "t9/1"),
    ("nine", "t9/3"),
    ("qwerty", "full/a"),
    ("qwerty", "full/g"),
    ("qwerty", "fn/comma"),
    ("k14", "g14/qw"),
    ("k18", "g18/l"),
];

type Nodes = (KeyboardVariant, Vec<(String, NodeFacts)>);

// read once a board: the random lists ask for thousands
fn nodes(board: &str) -> Nodes {
    thread_local!(static READ: RefCell<HashMap<String, Nodes>> = RefCell::default());
    READ.with_borrow_mut(|read| {
        let of = || {
            let text = built_in::layout(board).unwrap_or_else(|| panic!("no {board}"));
            layout_nodes(&LayoutText::new(text.into(), Default::default())).expect(board)
        };
        read.entry(board.into()).or_insert_with(of).clone()
    })
}

fn resolver(board: &str, lists: KeyLists) -> KeyResolver {
    let (variant, nodes) = nodes(board);
    let clock = || Now { year: 1970, month: 1, day: 1, weekday: 4, hour: 0, minute: 0, second: 0 };
    let variant = KeyboardVariant { semicolon: true, ..variant };
    KeyResolver::new(variant, lists, SwipeSlots::default(), nodes, Box::new(clock))
}

/// A key at `x` of a board 1080 wide.
fn key(x: i32) -> MenuKey {
    MenuKey {
        outer: Frame { left: 0, top: 0, right: 1080, bottom: 2000 },
        trigger: Frame { left: x, top: 1500, right: x + 100, bottom: 1650 },
        size: PopupKeysSize { key_height: H, lift: 10 },
    }
}

struct Open {
    menu: MenuEditor,
    id: KeyId,
    board: &'static str,
    at: MenuKey,
}

impl Open {
    fn new((board, id): (&'static str, &str), list: Option<UserList>, x: i32) -> Self {
        let id = KeyId::of(id);
        let lists = KeyLists::new(list.map(|l| (id.clone(), l)));
        let mut r = resolver(board, lists);
        let (start, default) = (r.edit(&id), r.default_of(&id, false));
        let mut menu = MenuEditor::new(&start, default.as_ref(), MAX_ITEMS);
        menu.place(key(x), W);
        Open { menu, id, board, at: key(x) }
    }

    fn of(id: (&'static str, &str), items: &str, first: &str) -> Self {
        Self::new(id, Some(user(items, first)), 490)
    }

    /// Placed again, as the page draws after every action.
    fn grid(&mut self) -> MenuGrid {
        self.menu.place(self.at, W)
    }

    /// The rows from the top, as read.
    fn seen(&mut self) -> String {
        let grid = self.grid();
        rows(&grid, self.menu.editor().items())
    }

    /// The keyboard's own popup of the list as it is stored.
    fn popped(&self) -> (String, Option<String>) {
        let e = self.menu.editor();
        let first = First::to_store(e.first(), e.items());
        let list = UserList { marks: e.marks().into_iter().collect(), ..UserList::set(e.items().to_vec(), first) };
        let default = resolver(self.board, KeyLists::default()).default_of(&self.id, false);
        let mut lists = KeyLists::default();
        lists.set(self.id.clone(), Some(&list), default.as_ref());
        let lists = KeyLists::parse(&lists.serialize(), true).expect("reads");
        let mut r = resolver(self.board, lists);
        let state = Default::default();
        let resolved = r.resolve(&self.id, &state);
        let Some(crate::key_resolver::KeyPopup::Items { items, in_row, focus, .. }) = &resolved.popup else {
            return (String::new(), None);
        };
        let list = Listed { count: items.len(), row: (*in_row).max(0) as usize, first: *focus as i32, focus: *focus };
        let placed = KeysLayout::new(list, self.at.size, self.at.outer, self.at.trigger).place(W);
        let texts: Vec<String> = items.iter().map(|i| i.text.clone()).collect();
        let grid = MenuGrid { left: 0, top: 0, rows: placed.rows, start: placed.start, own_rows: 0 };
        (rows(&grid, &texts), resolved.first.as_ref().map(|f| f.text.clone()))
    }

    fn index(&self, item: &str) -> usize {
        self.menu.editor().items().iter().position(|i| i == item).unwrap_or_else(|| panic!("no {item}"))
    }

    fn pick(&mut self, item: &str) {
        self.menu.editor.select(Some(item));
        assert!(self.menu.editor().selected().is_some());
    }

    fn drag(&mut self, from: &str, to: &str) -> bool {
        self.menu.swap(self.index(from), self.index(to))
    }
}

fn user(items: &str, first: &str) -> UserList {
    let items: Vec<String> = items.split(' ').map(String::from).collect();
    let first = if first == "-" { None } else { Some(first) };
    UserList::set(items.clone(), First::to_store(first, &items))
}

/// `[x]` the one under the finger, `.` an empty place.
fn rows(grid: &MenuGrid, items: &[String]) -> String {
    let row = |(r, row): (usize, &Vec<i32>)| {
        let cell = |(c, i): (usize, &i32)| {
            let text = usize::try_from(*i).map_or(".", |i| items[i].as_str());
            if (r, c) == grid.start { format!("[{text}]") } else { text.to_string() }
        };
        row.iter().enumerate().map(cell).collect::<Vec<_>>().join(" ")
    };
    grid.rows.iter().enumerate().rev().map(row).collect::<Vec<_>>().join(" / ")
}

const FIVE: (&str, &str) = ("nine", "t9/5");

// the pictures of 081-menu-editor.md
#[test]
fn the_nine_keys_five_is_edited_as_it_pops_up() {
    let mut five = Open::new(FIVE, None, 490);
    let start = ". . ) # ( . . / l j K [5] J L k";
    assert_eq!(five.seen(), start);
    five.pick("K");
    five.menu.make_first();
    assert_eq!(five.seen(), ". . ) # ( . . / l j 5 [K] J L k");
    assert_eq!(five.menu.editor().first(), Some("K"));

    let mut five = Open::new(FIVE, None, 490);
    assert!(five.menu.step(five.index("j"), Toward::Right));
    assert_eq!(five.seen(), ". . ) # ( . . / l K j [5] J L k");
    // under the finger it is the first, and the first too goes on as any other
    assert!(five.menu.step(five.index("j"), Toward::Right));
    assert_eq!((five.seen().as_str(), five.menu.editor().first()), (". . ) # ( . . / l K 5 [j] J L k", Some("j")));
    assert!(five.menu.step(five.index("j"), Toward::Right));
    assert_eq!((five.seen().as_str(), five.menu.editor().first()), (". . ) # ( . . / l K 5 [J] j L k", Some("J")));
    assert!(!five.menu.can_step(five.index("k"), Toward::Right));

    let mut five = Open::new(FIVE, None, 490);
    five.pick("L");
    five.menu.delete();
    assert_eq!(five.menu.editor().selected(), Some(five.index("5")));
    assert_eq!(five.seen(), ". ) # ( . . / l j [5] K J k");

    let mut five = Open::new(FIVE, None, 490);
    assert!(five.menu.add("★", None, &HashSet::new()));
    assert_eq!(five.seen(), ". . ) # ( ★ . / l j K [5] J L k");
    assert_eq!(five.menu.editor().selected(), Some(five.index("★")));
    assert!(five.menu.add("x", None, &HashSet::new()));
    assert_eq!(five.seen(), ". . ) # ( ★ . . / l j K [5] J L k x");

    let mut five = Open::new(FIVE, None, 490);
    assert!(five.drag("k", "K"));
    assert_eq!(five.seen(), ". . ) # ( . . / l j k [5] J L K");
}

#[test]
fn letters_and_symbols_do_not_change_rows() {
    let mut five = Open::new(FIVE, None, 490);
    let start = five.seen();
    for (a, b) in [("K", "#"), ("(", "5"), ("k", ")")] {
        assert!(!five.drag(a, b), "{a} on {b}");
        assert_eq!(five.seen(), start);
    }
    assert!(five.drag(")", "("));
    assert_eq!(five.seen(), ". . ( # ) . . / l j K [5] J L k");
}

#[test]
fn a_symbol_made_the_first_stays_above_the_letters() {
    let mut five = Open::new(FIVE, None, 490);
    five.pick("(");
    five.menu.make_first();
    assert_eq!(five.seen(), ". . ) [(] # . . / l j K 5 J L k");
    assert_eq!(five.popped(), (". . ) [(] # . . / l j K 5 J L k".into(), Some("(".into())));
    // and a letter again
    five.pick("j");
    five.menu.make_first();
    assert_eq!(five.seen(), ". . ) ( # . . / l 5 K [j] J L k");
}

#[test]
fn a_key_by_the_edge_is_edited_inwards() {
    let mut a = Open::new(("qwerty", "full/a"), None, 0);
    let start = a.seen();
    assert!(start.ends_with("/ [@] A â ä"), "{start}");
    // one group: letters and marks change places freely
    assert!(a.drag("@", "A"));
    assert!(a.seen().ends_with("/ [A] @ â ä"));
    assert_eq!(a.menu.editor().first(), Some("A"));
    let up = a.index("@");
    assert!(a.menu.step(up, Toward::Up));
    assert_eq!(a.grid().spot(a.index("@")), Some(MenuSpot { row: 2, place: 2 }));
}

// stored by an earlier version with a symbol before the letters: one group, shown and edited as it stands
#[test]
fn a_list_with_no_row_of_its_own_still_works() {
    let mut five = Open::of(FIVE, "# 5 J K ( )", "#");
    assert_eq!(five.seen(), five.popped().0);
    assert!(five.drag("(", "5"));
    assert_eq!(five.seen(), five.popped().0);
}

#[test]
fn an_empty_list_takes_letters_below_and_symbols_above() {
    let mut five = Open::of(FIVE, "5", "5");
    five.pick("5");
    five.menu.delete();
    assert!(five.menu.editor().items().is_empty());
    five.seen();
    assert!(five.menu.add("★ a b", None, &HashSet::new()));
    assert_eq!(five.seen(), five.popped().0);
    assert_eq!(five.seen(), "[★] . / a b");
    assert_eq!(five.menu.editor().first(), Some("★"));
    // turned off, it is as empty
    let mut off = Open::new(FIVE, Some(UserList { off: true, ..user("", "") }), 490);
    assert!(off.menu.editor().items().is_empty());
    assert!(off.menu.add("a ★", None, &HashSet::new()));
    assert_eq!(off.seen(), off.popped().0);
    // Android's door tells one turned off as none
    let r = resolver(FIVE.0, KeyLists::new(None));
    let id = KeyId::of(FIVE.1);
    let start = KeyEdit { items: Vec::new(), first: None, user: None };
    let mut none = MenuEditor::new(&start, r.default_of(&id, false).as_ref(), MAX_ITEMS);
    assert!(none.add("a", None, &HashSet::new()));
}

#[test]
fn an_item_is_found_under_the_finger() {
    let mut five = Open::new(FIVE, None, 490);
    let grid = five.grid();
    let at = |x: i32, y: i32| grid.item_at(f64::from(x), f64::from(y), f64::from(W), f64::from(H));
    assert_eq!(at(540, 1480), Some(five.index("5")));
    assert_eq!(at(540, 1360), Some(five.index("#")));
    assert_eq!(at(grid.left + 10, grid.top + 10), None);
    assert_eq!(at(grid.left - 1, grid.top + 10), None);
    assert_eq!(at(540, 1500), None);
}

/// The same lists every run.
struct Rng(u64);

impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.0 >> 33) as usize % n
    }
}

fn cells(grid: &MenuGrid, items: &[String]) -> Vec<Vec<Option<String>>> {
    let text = |i: &i32| usize::try_from(*i).ok().map(|i| items[i].clone());
    grid.rows.iter().map(|r| r.iter().map(text).collect()).collect()
}

/// Bottom row up, left to right, those `own` in the row apart, without `but`.
fn reading(grid: &MenuGrid, items: &[String], but: &[&str]) -> [Vec<String>; 2] {
    let mut groups = [Vec::new(), Vec::new()];
    for (r, row) in cells(grid, items).into_iter().enumerate() {
        let above = grid.own_rows > 0 && r >= grid.own_rows;
        groups[usize::from(above)].extend(row.into_iter().flatten().filter(|i| !but.contains(&i.as_str())));
    }
    groups
}

// every action on random lists: stored, read back and laid out by the keyboard's own resolver, only what it should moved
// @Uat("ST-543")
#[test]
fn an_action_moves_only_what_it_should() {
    let pool =
        ["1", "5", "J", "K", "L", "j", "k", "l", "x", "#", "(", ")", "。", ".", "★", "℃", "你好", "ä", "$year", "@"];
    let mut rng = Rng(81);
    let mut done = [0usize; 6];
    for round in 0..1500 {
        let of = KEYS[rng.below(KEYS.len())];
        let mut bag = pool.to_vec();
        let mut items = Vec::new();
        for _ in 0..rng.below(17) {
            items.push(bag.remove(rng.below(bag.len())).to_string());
        }
        // mostly as the editor makes them: letters first
        if rng.below(4) > 0 {
            items.sort_by_key(|i| !(i.len() == 1 && i.as_bytes()[0].is_ascii_alphanumeric()));
        }
        let first = match rng.below(5) {
            0 => First::None,
            1 | 2 => First::Default,
            _ => First::Literal(items.get(rng.below(17)).cloned().unwrap_or_default()),
        };
        let list = (rng.below(6) > 0 && !items.is_empty()).then(|| UserList::set(items, first));
        let mut open = Open::new(of, list, rng.below(11) as i32 * 98);
        for _ in 0..4 {
            let was = open.grid();
            let had = open.menu.editor().items().to_vec();
            let had_first = open.menu.editor().first().map(String::from);
            let said = || format!("round {round} {of:?} {had:?} first {had_first:?}");
            if had.is_empty() {
                break;
            }
            let (a, b) = (rng.below(had.len()), rng.below(had.len()));
            let own = |i: usize| i < open.menu.arranged().row;
            let whole = had[open.menu.arranged().row..].iter().all(|i| !in_row(&open.menu.row, i));
            let act = rng.below(4);
            match act {
                0 => {
                    let can = open.menu.can_swap(a, b);
                    let apart = was.own_rows > 0 && own(a) != own(b);
                    if whole && a != b && had_first.is_some() && was.own_rows > 0 {
                        assert_eq!(can, !apart, "{} {a} on {b}", said());
                    }
                    assert_eq!(open.menu.swap(a, b), can);
                    let now = open.grid();
                    let mut wanted = cells(&was, &had);
                    if can {
                        let (p, q) = (was.place_of(a).unwrap(), was.place_of(b).unwrap());
                        wanted[p.0][p.1] = Some(had[b].clone());
                        wanted[q.0][q.1] = Some(had[a].clone());
                    }
                    assert_eq!(cells(&now, open.menu.editor().items()), wanted, "{} {a} on {b}", said());
                    assert_eq!(now.start, was.start);
                    let under = now.at(now.start).map(|i| open.menu.editor().items()[i].clone());
                    assert_eq!(open.menu.editor().first(), had_first.as_ref().and(under.as_deref()), "{}", said());
                    done[usize::from(can)] += 1;
                }
                1 => {
                    open.menu.editor.select(Some(&had[a]));
                    open.menu.make_first();
                    let now = open.grid();
                    assert_eq!(open.menu.editor().first(), Some(had[a].as_str()));
                    if whole {
                        let (p, home) = (was.place_of(a).unwrap(), was.home(was.above(was.place_of(a).unwrap())));
                        let mut wanted = cells(&was, &had);
                        wanted[p.0][p.1] = wanted[home.0][home.1].clone();
                        wanted[home.0][home.1] = Some(had[a].clone());
                        assert_eq!(cells(&now, open.menu.editor().items()), wanted, "{} {a} first", said());
                        assert_eq!(now.start, home);
                    }
                    done[2] += 1;
                }
                2 => {
                    open.menu.editor.select(Some(&had[a]));
                    open.menu.delete();
                    let now = open.grid();
                    let first = open.menu.editor().first().unwrap_or("").to_string();
                    if had_first.as_deref() != Some(&had[a]) {
                        assert_eq!(open.menu.editor().first(), had_first.as_deref());
                    }
                    if whole && (was.own_rows > 0) == (now.own_rows > 0) {
                        let but = [had[a].as_str(), first.as_str()];
                        assert_eq!(
                            reading(&now, open.menu.editor().items(), &but),
                            reading(&was, &had, &but),
                            "{} {a} gone",
                            said()
                        );
                    }
                    done[3] += 1;
                }
                _ => {
                    let new = bag[rng.below(bag.len())];
                    if had.len() == MAX_ITEMS || had.iter().any(|i| i == new) {
                        continue;
                    }
                    assert!(open.menu.add(new, None, &HashSet::new()));
                    let now = open.grid();
                    let items = open.menu.editor().items().to_vec();
                    assert_eq!(open.menu.editor().first(), had_first.as_deref());
                    assert_eq!(open.menu.editor().selected(), items.iter().position(|i| i == new));
                    let first = had_first.as_deref().unwrap_or("");
                    if whole && (was.own_rows > 0) == (now.own_rows > 0) {
                        let but = [new, first];
                        assert_eq!(reading(&now, &items, &but), reading(&was, &had, &but), "{} {new} added", said());
                    }
                    if whole && now.own_rows > 0 {
                        let above = now.above(now.place_of(items.iter().position(|i| i == new).unwrap()).unwrap());
                        assert_eq!(above, !in_row(&open.menu.row, new), "{} {new} added", said());
                    }
                    done[4] += 1;
                }
            }
            // what the page draws is what the keyboard pops up of the stored list
            let shown = open.seen();
            let (popped, first) = open.popped();
            if !open.menu.editor().items().is_empty() {
                assert_eq!(shown, popped, "{} after {act}", said());
                assert_eq!(first.as_deref(), open.menu.editor().first(), "{}", said());
                let grid = open.grid();
                assert_eq!(grid.at(grid.start), open.menu.under(), "{}", said());
            }
            done[5] += 1;
        }
    }
    assert!(done.iter().all(|n| *n > 150), "{done:?}");
}

// untouched, every built-in list is drawn by its own row and nothing is written
#[test]
fn an_untouched_list_is_drawn_as_the_keyboard_has_it() {
    for board in ["qwerty", "nine", "k14", "k18", "zhuyin", "zhuyin-nine", "number", "luan17", "stroke"] {
        let mut r = resolver(board, KeyLists::default());
        for (name, _) in nodes(board).1 {
            let id = KeyId::of(&name);
            let start = r.edit(&id);
            if start.items.is_empty() {
                continue;
            }
            let default = r.default_of(&id, false);
            let mut menu = MenuEditor::new(&start, default.as_ref(), MAX_ITEMS);
            let grid = menu.place(key(490), W);
            assert_eq!(menu.editor().items(), start.items);
            assert_eq!(grid.at(grid.start), menu.under(), "{board} {name}");
            // the same list as the user's own: no action on it moves what it did not touch
            assert_eq!(menu.arranged(), menu.stored_as(&start.items, start.first.as_deref()), "{board} {name}");
            assert_eq!(grid, menu.place(key(490), W));
        }
    }
}

// a layout's own keyboard may hide the key, or have none of it: its list is edited in its own order
// @Uat("ST-544")
#[test]
fn a_list_drawn_over_no_key_is_edited_in_its_own_order() {
    let id = KeyId::of("fn/comma");
    let lists = KeyLists::new([(id.clone(), user("a b c", "a"))]);
    let start = resolver("qwerty", lists).edit(&id);
    let mut list = ListEditing::Menu(Box::new(MenuEditor::new(&start, None, MAX_ITEMS)));
    assert_eq!(list.under(), Some(0));
    list.tap(2);
    assert!(list.can_step(2, Toward::Left) && !list.can_step(2, Toward::Right));
    assert!(list.step(2, Toward::Left));
    assert!(list.drop_on(0, 2));
    assert_eq!(list.editor().items(), ["c", "b", "a"]);
    assert_eq!((list.editor().first(), list.under()), (Some("a"), Some(2)));
    // the reader's own ids may be of no item
    assert!(!list.can_step(usize::MAX, Toward::Right) && !list.step(usize::MAX, Toward::Right));
}

// opened, its first is the one 删除 takes, and so on to none
#[test]
fn every_item_is_deleted_from_the_first_on() {
    let mut five = Open::new(FIVE, None, 490);
    for left in (0..five.menu.editor().items().len()).rev() {
        assert_eq!(five.menu.editor().selected(), five.menu.under());
        five.menu.delete();
        assert_eq!(five.menu.editor().items().len(), left);
        if left > 0 {
            five.seen();
        }
    }
    assert_eq!((five.menu.editor().selected(), five.menu.editor().first()), (None, None));
}

// with no first the list may be led by another once it closes up: that one is under the finger
#[test]
fn the_one_under_the_finger_is_selected_after_a_deletion_with_no_first() {
    let mut open = Open::of(FIVE, "a b c d e", "-");
    open.pick("a");
    open.menu.delete();
    let seen = open.seen();
    let e = open.menu.editor();
    assert!(seen.contains(&format!("[{}]", e.items()[e.selected().unwrap()])), "{seen}");
    assert_eq!((e.selected(), e.first()), (open.menu.under(), None));
}
