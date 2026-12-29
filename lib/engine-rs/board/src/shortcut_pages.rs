// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The 按键字符和快捷键 page's tabs (ime-core's `KeyShortcutPages` and `PageRowPlaces`): each keyboard's character keys as
//! drawn, the function keys with their two ways, and a tab of each user layout in use.

use std::collections::HashSet;
use std::sync::LazyLock;

use youmo_engine::english::chars::equals_ignore_case;
use youmo_engine::pinyin::{GROUP_SYMBOLS, NineKeyLetters};
use youmo_scene::keys::{FUNCTION, KeyId, default_marks, key_defaults};
use youmo_scene::kt::{OMap, oget, trim};
use youmo_scene::layout::model::{Cell, Fragment, KeyAttrs, Layout, Text, text};

use crate::key_lists::KeyLists;
use crate::shortcut::{DOWN, UP};
use crate::swipe_slots::{SwipeSlots, Way};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Key {
    pub label: String,
    pub name: String,
}

/// `form`: a keyboard's (`full`), [FUNCTION], or `layout:<id>`; a short row `left_aligned` or centred.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Page {
    pub form: String,
    pub rows: Vec<Vec<Key>>,
    pub left_aligned: bool,
    pub title: Option<String>,
    /// A letters layout of the user's: its keys have 按键 as the app's do.
    pub letters: bool,
}

const LAYOUT: &str = "layout:";

/// 笔画's layout.
const STROKE: &str = "stroke";

impl Page {
    fn new(form: &str, rows: Vec<Vec<Key>>) -> Self {
        Self { form: form.into(), rows, left_aligned: false, title: None, letters: false }
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.rows.iter().flatten().filter(|k| !self.elsewhere(k)).map(|k| k.name.as_str())
    }

    /// None for the app's.
    pub fn layout(&self) -> Option<&str> {
        self.form.strip_prefix(LAYOUT)
    }

    /// Drawn on a keyboard's tab but edited on the function keys' (注音九键's ，).
    pub fn elsewhere(&self, key: &Key) -> bool {
        self.form != FUNCTION && KeyId::of(&key.name).is_function()
    }
}

/// In the page's order.
pub const FUNCTION_KEYS: [&str; 12] = [
    "space",
    "backspace",
    "return",
    "shift",
    "comma",
    "period",
    "symbols",
    "numbers",
    "lang",
    "retype",
    "zero",
    "separator",
];

// 大千's keys by the QWERTY key each sits on: its symbol shown, its letter its name
const ZHUYIN_ROWS: [(&str, &str); 4] = [
    ("1234567890-", "ㄅㄉˇˋㄓˊ˙ㄚㄞㄢㄦ"),
    ("qwertyuiop", "ㄆㄊㄍㄐㄔㄗㄧㄛㄟㄣ"),
    ("asdfghjkl;", "ㄇㄋㄎㄑㄕㄘㄨㄜㄠㄤ"),
    ("zxcvbnm,./", "ㄈㄌㄏㄒㄖㄙㄩㄝㄡㄥ"),
];

fn key(label: impl Into<String>, form: &str, name: impl std::fmt::Display) -> Key {
    Key { label: label.into(), name: format!("{form}/{name}") }
}

fn keys(form: &str, rows: &[(&str, &str)]) -> Page {
    let row =
        |(names, labels): &(&str, &str)| names.chars().zip(labels.chars()).map(|(n, l)| key(l, form, n)).collect();
    Page::new(form, rows.iter().map(row).collect())
}

// a key's name as the keyboard's: its letters, the `;` left off
fn grouped(form: &str, letters: &NineKeyLetters, sizes: [usize; 3]) -> Page {
    let tag = letters.tag().replace(';', "");
    let mut groups = tag.split(',').map(|g| key(g.to_uppercase(), form, g));
    Page::new(form, sizes.map(|n| groups.by_ref().take(n).collect()).into())
}

// a tone's in the first column, the 11 groups named 1 to 11, ？ ！ ～ last; its ， is the function key's
fn zhuyin_nine() -> Page {
    let form = "zy9";
    let last = [None, Some(("？", "question")), Some(("！", "exclam")), Some(("～", "tilde"))];
    let rows = GROUP_SYMBOLS.chunks(3).zip("ˉˊˇˋ".chars()).zip(last).enumerate().map(|(r, ((groups, tone), last))| {
        let groups = groups.iter().enumerate().map(|(g, symbols)| key(*symbols, form, r * 3 + g + 1));
        let comma = (r == 3).then(|| key("，", FUNCTION, "comma"));
        let last = last.map(|(label, name)| key(label, form, name));
        [key(tone, form, format_args!("tone-{}", r + 1))].into_iter().chain(groups).chain(comma).chain(last).collect()
    });
    // the first row's backspace left off
    Page { left_aligned: true, ..Page::new(form, rows.collect()) }
}

/// The app's, the function keys' last; a function key's two names, up then down, under its one label.
pub static APP: LazyLock<[Page; 8]> = LazyLock::new(|| {
    let ways = |k: &str| [UP, DOWN].map(|way| Key { label: k.into(), name: format!("{FUNCTION}/{k}{way}") }).into();
    let nine = [("123", "123"), ("456", "456"), ("789", "789"), ("0", "0")];
    [
        keys("full", &[("qwertyuiop", "QWERTYUIOP"), ("asdfghjkl", "ASDFGHJKL"), ("zxcvbnm", "ZXCVBNM")]),
        keys("t9", &nine[..3]),
        grouped("g14", NineKeyLetters::g14(), [5, 5, 4]),
        grouped("g18", NineKeyLetters::g18(), [7, 6, 5]),
        zhuyin_nine(),
        keys("zyfull", &ZHUYIN_ROWS),
        keys("num", &nine),
        Page::new(FUNCTION, FUNCTION_KEYS.iter().map(|k| ways(k)).collect()),
    ]
});

/// The function keys' last.
pub fn all(layouts: &[Page]) -> Vec<Page> {
    let [keyboards @ .., function] = &*APP;
    [keyboards, layouts, std::slice::from_ref(function)].concat()
}

/// A user layout's tab: its character-named keys (included `fragments` and `<variant>`s too) once each, for every `when=`. An
/// app name is labelled as its tab has it (a group key of other letters by its own: 18 键's H drawn HJK is HJK); any other by
/// its letters, its written label or its id.
pub fn of(id: &str, name: &str, layout: &Layout, fragments: &OMap<String, Fragment>) -> Page {
    let mut seen = HashSet::new();
    let mut rows = Vec::new();
    for (row, defaults) in default_marks::rows(layout, fragments) {
        let defaults = row.defaults.over(&defaults);
        let mut keys = Vec::new();
        for cell in &row.cells {
            let Cell::Key(k) = cell else { continue };
            let attrs = k.attrs.over(&defaults);
            let variants = k.variants.iter().map(|v| v.attrs.over(&attrs));
            for a in std::iter::once(attrs.clone()).chain(variants) {
                let Some(name) = a.shortcut.as_ref().filter(|s| !KeyId::of(s).is_function()) else { continue };
                if seen.insert(name.clone()) {
                    keys.push(Key { label: shown(name, &a, k.letters.is_some(), id == STROKE), name: name.clone() });
                }
            }
        }
        if !keys.is_empty() {
            rows.push(keys);
        }
    }
    let letters = layout.family == "letters";
    Page { title: Some(name.into()), letters, ..Page::new(&format!("{LAYOUT}{id}"), rows) }
}

fn shown(name: &str, a: &KeyAttrs, group: bool, chinese: bool) -> String {
    let own = label_of(name, a, chinese);
    // each name of the app's tabs, as its tab labels it
    let app = APP[..7].iter().rev().flat_map(|p| p.rows.iter().flatten()).find(|k| k.name == name);
    let utf16 = |s: &str| s.encode_utf16().collect::<Vec<_>>();
    match app {
        Some(app) if !group || equals_ignore_case(&utf16(&app.label), &utf16(&own)) => app.label.clone(),
        _ => own,
    }
}

// a group's letters, its label (a binding's argument, `chinese`: punctuation as Chinese shows it; a label's first line, a
// pack's 乱序17 HP over its finals), else its name
fn label_of(name: &str, a: &KeyAttrs, chinese: bool) -> String {
    let shown = match &a.label {
        Some(Text::Literal(text)) => text.split('\n').next().map(String::from),
        Some(Text::Binding { name, arg }) => arg.as_ref().map(|arg| match (name.as_str(), arg.as_str()) {
            // `{group:xy}`, `{case:a}`
            ("group" | "case" | text::SP_KEYS, _) => arg.replace(';', "").to_uppercase(),
            // `{punct:,}` on 笔画's tab alone: its ， and 。 are keys of its own, a user layout's keep the label they had
            (text::PUNCT, ",") if chinese => "，".into(),
            (text::PUNCT, ".") if chinese => "。".into(),
            (text::PUNCT, "?") if chinese => "？".into(),
            (text::PUNCT, "!") if chinese => "！".into(),
            _ => arg.clone(),
        }),
        None => None,
    };
    shown.filter(|s| !trim(s).is_empty()).unwrap_or_else(|| name.split_once('/').map_or(name, |n| n.1).into())
}

/// The tab it is shared with (the function keys' none).
pub fn shared_with<'a>(page: &Page, name: &str, pages: &'a [Page]) -> Option<&'a Page> {
    pages.iter().find(|p| p.form != page.form && p.form != FUNCTION && p.names().any(|n| n == name))
}

/// Whether the page has the long press of the key `name` to edit, so its popup has the pencil: a function key's own list (，
/// and 。, not Return's), a key of the app's tabs, or any of a board with a tab of its own, `tabbed` (乱序17's, 笔画's, a
/// layout of the user's an input method is typed on).
pub fn edits_list(name: &str, tabbed: bool) -> bool {
    let id = KeyId::of(name);
    if id.is_function() {
        return key_defaults::function(id.key()).is_some();
    }
    tabbed || APP.iter().any(|p| p.names().any(|n| n == id.name()))
}

/// The tab and place the key `name` is edited at, as opened from the keyboard: the tab of the `layout` it was held on first,
/// else the first that has it.
pub fn place_of(pages: &[Page], name: &str, layout: Option<&str>) -> Option<(usize, usize, usize)> {
    let id = KeyId::of(name);
    let at = |p: &Page| {
        let is = |k: &Key| {
            if p.form == FUNCTION {
                id.is_function() && k.label == id.key()
            } else {
                !p.elsewhere(k) && k.name == id.name()
            }
        };
        p.rows.iter().enumerate().find_map(|(r, row)| Some((r, row.iter().position(is)?)))
    };
    let found = |own: bool| {
        let mut all = pages.iter().enumerate().filter(|(_, p)| !own || layout.is_some() && p.layout() == layout);
        all.find_map(|(i, p)| at(p).map(|(r, k)| (i, r, k)))
    };
    found(true).or_else(|| found(false))
}

/// Keys its tab outlines: a slot set or a user long press; a key counts once however many of its ways are set.
pub fn edited(page: &Page, slots: &SwipeSlots, lists: &KeyLists) -> usize {
    let set = |key: &str| Way::ALL.into_iter().any(|w| slots.is_set_way(key, w));
    if page.form != FUNCTION {
        return page.names().filter(|n| set(n) || lists.get(&KeyId::of(n)).is_some()).count();
    }
    let edited = |name: &str| {
        let id = KeyId::function(name);
        set(id.name()) || (key_defaults::function(name).is_some() && lists.get(&id).is_some())
    };
    page.rows.iter().filter(|row| edited(&row[0].label)).count()
}

// parts of a board's width: two keys this close are side by side
const SLACK: f32 = 1e-4;

/// Where each row of a [Page] stands on its board, so the page's cards and tab pictures stand in the keyboard's columns.
/// `rows`: each row's keys, left and right, as parts of the board's width (0 the page's leftmost key, 1 its rightmost);
/// `span`, that width in the board's units.
#[derive(Clone, Debug, PartialEq)]
pub struct Placed {
    pub rows: Vec<Option<Vec<(f32, f32)>>>,
    pub span: f64,
}

/// A placed row's piece left to right: the row's key (its index), or a gap where it is None, `weight` parts of the board wide.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Piece {
    pub key: Option<usize>,
    pub weight: f32,
}

/// Each row placed by `places` (a key's name to its left and right in the board's units); a row None where a key of it is not
/// on the board (a key the layout hides) or it is not left to right, every row where none is.
pub fn place(page: &Page, places: &OMap<String, (f64, f64)>) -> Placed {
    let at = |k: &Key| oget(places, KeyId::of(&k.name).name()).copied();
    let known = || page.rows.iter().flatten().filter_map(at);
    let from = known().map(|p| p.0).reduce(f64::min).unwrap_or(0.0);
    let span = known().map(|p| p.1).reduce(f64::max).unwrap_or(0.0) - from;
    if span <= 0.0 {
        return Placed { rows: vec![None; page.rows.len()], span: 0.0 };
    }
    let part = |v: f64| ((v - from) / span) as f32;
    let row = |r: &Vec<Key>| {
        let parts = r.iter().map(|k| at(k).map(|p| (part(p.0), part(p.1)))).collect::<Option<Vec<_>>>()?;
        parts.windows(2).all(|w| w[1].0 >= w[0].1 - SLACK).then_some(parts)
    };
    Placed { rows: page.rows.iter().map(row).collect(), span }
}

/// A row placed at `at` as its pieces, adding up to the board's width: a column the row lacks is a gap.
pub fn pieces(at: &[(f32, f32)]) -> Vec<Piece> {
    let mut out = Vec::new();
    let mut end = 0.0;
    for (i, &(left, right)) in at.iter().enumerate() {
        if left > end + SLACK {
            out.push(Piece { key: None, weight: left - end });
        }
        end = right;
        out.push(Piece { key: Some(i), weight: right - left });
    }
    if end < 1.0 - SLACK {
        out.push(Piece { key: None, weight: 1.0 - end });
    }
    out
}
