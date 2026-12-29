// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Every key's user long press as stored (ime-core's `KeyLists`): `@2` then `name<TAB>off|set<TAB>first<TAB>items…` lines,
//! escaped as the swipes' are; with any [ItemMark], `@3` and each item `marks|item`, so 0.6.0 still reads unmarked lists.
//! An unreadable line is skipped.

use std::collections::{HashMap, HashSet};

use youmo_scene::keys::{DefaultList, KeyId};
use youmo_scene::kt::{OBuild, OMap, is_whitespace, oget, oput};
use youmo_scene::skin::text::lines;

use crate::shortcut::{escape, presses, unescape};
use crate::swipe_slots::{COPIED, same_entries, sorted};

/// The default's, none, or the item of `Literal`'s text.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum First {
    #[default]
    Default,
    None,
    Literal(String),
}

impl First {
    /// The one rule, for the resolver and the editor alike: none for `None`; `Literal`'s item where present; else the
    /// first.
    pub fn of<'a>(&self, items: &'a [String]) -> Option<&'a str> {
        let set = match self {
            First::None => return None,
            First::Literal(text) => items.iter().find(|i| *i == text),
            First::Default => None,
        };
        set.or(items.first()).map(String::as_str)
    }

    /// As stored for `first` of `items` (`KeyEdit.firstToStore`).
    pub fn to_store(first: Option<&str>, items: &[String]) -> Self {
        match first {
            None => First::None,
            first if first == First::Default.of(items) => First::Default,
            Some(first) => First::Literal(first.into()),
        }
    }
}

/// Stored as a letter; at most one an item (one of variables is typed as it is already).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItemMark {
    /// 使用变量 (`v`): `$year` and the like filled in when shown and typed.
    Variables,
    /// 不转中文标点 (`r`).
    AsIs,
    /// 按键 (`k`), of a character [presses] alone: 0.8.0 and before read it as unmarked.
    Press,
}

impl ItemMark {
    pub const ALL: [Self; 3] = [Self::Variables, Self::AsIs, Self::Press];

    pub fn letter(self) -> char {
        match self {
            Self::Variables => 'v',
            Self::AsIs => 'r',
            Self::Press => 'k',
        }
    }

    // one mark an item: of variables, typed as it is already, over as-is; an unknown letter (a later version's) as none
    fn of(letters: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|m| letters.contains(m.letter()))
    }
}

/// `off`: no long press at all; else the whole list in the user's order, `marks` by item text.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct UserList {
    pub off: bool,
    pub items: Vec<String>,
    pub first: First,
    pub marks: OMap<String, ItemMark>,
}

impl UserList {
    pub fn off() -> Self {
        Self { off: true, ..Default::default() }
    }

    pub fn set(items: Vec<String>, first: First) -> Self {
        Self { items, first, ..Default::default() }
    }

    /// Each item clipped, none blank, none a keyboard's own code ([rejects]), each once, [MAX_ITEMS] at most.
    fn cleaned(&self) -> Self {
        let stored: HashMap<&str, ItemMark> = self.marks.iter().map(|(t, m)| (t.as_str(), *m)).collect();
        let mut marks: HashMap<&str, ItemMark> = HashMap::new();
        let mut seen = HashSet::new();
        let mut items = Vec::new();
        for text in &self.items {
            if items.len() == MAX_ITEMS {
                break;
            }
            let mark = stored.get(text.as_str()).copied().filter(|m| *m != ItemMark::Press || can_press(text));
            let item = clip(text, mark);
            if let Some(mark) = mark {
                marks.entry(item).or_insert(mark);
            }
            if !is_blank(item) && !rejects(item) && seen.insert(item) {
                items.push(item.to_string());
            }
        }
        let first = match &self.first {
            // cut as its item was; 0.8.0 stored it whole beside an item it had cut
            First::Literal(text) => {
                let (whole, cut) = (clip(text, Some(ItemMark::Variables)), clip(text, None));
                let has = |t: &str| items.iter().any(|i| i == t);
                First::Literal(if !has(whole) && has(cut) { cut } else { whole }.into())
            }
            first => first.clone(),
        };
        let marks = items.iter().filter_map(|t| Some((t.clone(), *marks.get(t.as_str())?))).collect();
        Self { off: self.off, items, first, marks }
    }

    // the first compared as resolved, not as stored; a marked item is never the default's
    fn is_default(&self, default: Option<&DefaultList>) -> bool {
        let Some(default) = default else { return self.off };
        !self.off
            && self.marks.is_empty()
            && default.items().iter().map(|i| &i.text).eq(&self.items)
            && self.first.of(&self.items) == default.first.as_ref().map(|f| f.text.as_str())
    }
}

/// Whether an item may be 按键 (`ItemMark::Press`).
pub fn can_press(item: &str) -> bool {
    let mut chars = item.chars();
    chars.next().is_some_and(presses) && chars.next().is_none()
}

pub(crate) fn is_blank(s: &str) -> bool {
    s.chars().all(is_whitespace)
}

/// A popup sends a single code point as a key, so a lone private use character would act as one (`PopupOverrides`).
pub fn rejects(item: &str) -> bool {
    let mut chars = item.chars();
    let private = |c| matches!(c, '\u{e000}'..='\u{f8ff}' | '\u{f0000}'..='\u{ffffd}' | '\u{100000}'..='\u{10fffd}');
    chars.next().is_some_and(private) && chars.next().is_none()
}

/// By code points.
pub fn clip(item: &str, mark: Option<ItemMark>) -> &str {
    let most = if mark == Some(ItemMark::Variables) { MAX_TEMPLATE } else { MAX_ITEM };
    item.char_indices().nth(most).map_or(item, |(end, _)| &item[..end])
}

/// What 0.6.0 reads; the default and what migrations write.
pub const HEADER: &str = "@2";
/// 0.6.0 reads it as a later version's: its default lists then.
pub const HEADER_3: &str = "@3";
/// Its `set` held only the symbols above the row; migrated again where stored.
pub const HEADER_1: &str = "@1";

/// Every built-in default fits and a popup stays within 4 rows; also an item's code points.
pub const MAX_ITEMS: usize = 16;
pub const MAX_ITEM: usize = 16;
/// And a first's, which may be one.
pub const MAX_TEMPLATE: usize = 64;

const MARKS_END: char = '|';
const OFF: &str = "off";
const SET: &str = "set";

#[derive(Clone, Debug, Default)]
pub struct KeyLists {
    lists: OMap<KeyId, UserList>,
    // one-time copies done ([COPIED] lines, which older builds skip); kept by every change
    copied: HashSet<String>,
}

// the marks are no setting: a list reset is the default with them or without
impl PartialEq for KeyLists {
    fn eq(&self, other: &Self) -> bool {
        same_entries(&self.lists, &other.lists)
    }
}

impl KeyLists {
    /// Each cleaned as `parse` cleans a line; no copy marks (what is migrated before any copy).
    pub fn new(lists: impl IntoIterator<Item = (KeyId, UserList)>) -> Self {
        Self { lists: lists.into_iter().map(|(id, l)| (id, l.cleaned())).collect(), ..Default::default() }
    }

    pub fn lists(&self) -> &[(KeyId, UserList)] {
        &self.lists
    }

    pub fn get(&self, id: &KeyId) -> Option<&UserList> {
        oget(&self.lists, id)
    }

    pub fn is_copied(&self, mark: &str) -> bool {
        self.copied.contains(mark)
    }

    /// The same as `default` (as resolved) is no setting and not kept; no items is off.
    pub fn set(&mut self, id: KeyId, list: Option<&UserList>, default: Option<&DefaultList>) {
        let list = list.map(|l| if l.off { UserList::off() } else { l.cleaned() });
        match list.map(|l| if l.items.is_empty() { UserList::off() } else { l }) {
            Some(list) if !list.is_default(default) => oput(&mut self.lists, id, list),
            _ => self.lists.retain(|(i, _)| *i != id),
        }
    }

    /// 恢复此键默认.
    pub fn reset(&mut self, ids: &[KeyId]) {
        self.lists.retain(|(id, _)| !ids.contains(id));
    }

    /// `list` as it is, cleaned as `parse` cleans a line: `set` compares with a default and drops an off where there is
    /// none.
    pub fn put(&mut self, id: KeyId, list: &UserList) {
        oput(&mut self.lists, id, list.cleaned());
    }

    /// [KeyLists::put] of many whose keys have none, which the caller looked up: no scan for each.
    pub fn add_new(&mut self, lists: Vec<(KeyId, UserList)>) {
        self.lists.extend(lists.into_iter().map(|(id, l)| (id, l.cleaned())));
    }

    pub fn mark_copied(&mut self, mark: &str) {
        self.copied.insert(mark.into());
    }

    /// 全部恢复默认: no list, the copies still done.
    pub fn clear(&mut self) {
        self.lists.clear();
    }

    pub fn serialize(&self) -> String {
        let marked = self.lists.iter().any(|(_, l)| !l.marks.is_empty());
        let mut out = String::from(if marked { HEADER_3 } else { HEADER });
        for mark in sorted(&self.copied) {
            out += &format!("\n{COPIED}\t{mark}");
        }
        let mut lists: Vec<_> = self.lists.iter().collect();
        lists.sort_by(|(a, _), (b, _)| a.name().encode_utf16().cmp(b.name().encode_utf16()));
        for (id, list) in lists {
            out += &format!("\n{}\t", escape(id.name()));
            if list.off {
                out += OFF;
                continue;
            }
            out += SET;
            match &list.first {
                First::Default => out += "\t*",
                First::None => out += "\t!",
                First::Literal(text) => out += &format!("\t:{}", escape(text)),
            }
            for item in &list.items {
                out.push('\t');
                if marked {
                    out.extend(oget(&list.marks, item).map(|m| m.letter()));
                    out.push(MARKS_END);
                }
                out += &escape(item);
            }
        }
        out
    }

    /// No header (0.5's or a beta's, or nothing stored) or `@1`; a later version's is left alone (read as none); `@` alone
    /// migrates.
    pub fn needs_migration(text: &str) -> bool {
        let header = header(text);
        version_of(header).is_none() || header == HEADER_1
    }

    /// The one version `key_lists_migration::upgrade` changes.
    pub fn is_version_1(text: &str) -> bool {
        header(text) == HEADER_1
    }

    /// A later version's: read as none, never written over.
    pub fn newer(text: &str) -> bool {
        Self::parse(text, true).is_none() && !Self::needs_migration(text)
    }

    /// None where not this format. A `set` of no items is off (`empty_is_off`; `@1`'s upgrade reads it as is).
    pub fn parse(text: &str, empty_is_off: bool) -> Option<Self> {
        let mut lines = lines(trimmed(text));
        let marked = match trim_end(lines.next()?) {
            HEADER => false,
            HEADER_3 => true,
            _ => return None,
        };
        let mut lists = OBuild::new();
        let mut copied = HashSet::new();
        for line in lines {
            let parts: Vec<&str> = line.split('\t').collect();
            let list = match parts[..] {
                [COPIED, mark] if !mark.is_empty() => {
                    copied.insert(mark.to_string());
                    continue;
                }
                [_, OFF] => Some(UserList::off()),
                [_, SET, first, ref items @ ..] => parse_set(first, items, marked),
                _ => None,
            };
            // a later line of the same key wins
            if let (Some(id), Some(list)) = (id_of(parts[0]), list) {
                lists.put(id, if empty_is_off && list.items.is_empty() { UserList::off() } else { list });
            }
        }
        Some(Self { lists: lists.done(), copied })
    }
}

/// An editor or a backup transfer may add blanks or a byte order mark.
pub(crate) fn trimmed(text: &str) -> &str {
    text.trim_start_matches(|c| is_whitespace(c) || c == '\u{FEFF}')
}

pub(crate) fn trim_end(line: &str) -> &str {
    line.trim_end_matches(is_whitespace)
}

/// `@1`'s 1; past a number is still a later version's, never one to write over.
pub(crate) fn version_of(header: &str) -> Option<i32> {
    let digits = header.strip_prefix('@')?;
    let version = !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit());
    version.then(|| digits.parse().unwrap_or(i32::MAX))
}

fn header(text: &str) -> &str {
    trim_end(lines(trimmed(text)).next().unwrap_or(""))
}

/// `<form>/<key>`, the form lower case letters, digits and `-`.
pub fn id_of(stored: &str) -> Option<KeyId> {
    let name = unescape(stored);
    let (form, key) = name.split_once('/')?;
    let plain = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-';
    (!form.is_empty() && !key.is_empty() && form.bytes().all(plain)).then_some(KeyId(name))
}

fn parse_set(first: &str, stored: &[&str], marked: bool) -> Option<UserList> {
    let first = match first {
        "*" => First::Default,
        "!" => First::None,
        _ => First::Literal(unescape(first.strip_prefix(':').filter(|t| !t.is_empty())?)),
    };
    let mut list = UserList { first, ..Default::default() };
    let mut marks = OBuild::new();
    for s in stored {
        if !marked {
            list.items.push(unescape(s));
            continue;
        }
        // marks up to the first `|`
        let Some((letters, item)) = s.split_once(MARKS_END) else { continue };
        if !letters.bytes().all(|b| b.is_ascii_lowercase()) {
            continue;
        }
        let item = unescape(item);
        if let Some(mark) = ItemMark::of(letters) {
            marks.put_new(item.clone(), mark);
        }
        list.items.push(item);
    }
    list.marks = marks.done();
    Some(list.cleaned())
}
