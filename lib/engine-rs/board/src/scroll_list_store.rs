// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The scroll lists the user set, by category (ime-core's `ScrollListStore`): [HEADER] then `category<TAB>kind|text…`
//! lines, kind `t` a text, `r` one typed as it is (不转中文标点), `v` one of variables (使用变量), `c` a command's key,
//! escaped as the swipes' are. Apart from `key_lists`, whose items are plain texts cut to its 16 by any older version's save.

use std::collections::HashSet;

use youmo_scene::keys::scroll_defaults::{self, MERGED, ScrollItem};
use youmo_scene::kt::{OBuild, OMap, oget, oput};
use youmo_scene::skin::text::lines;

use youmo_engine::phrase::{Now, TextVariables};
use youmo_scene::keys::scroll_lists;

use crate::key_lists::{ItemMark, clip, is_blank, rejects, trim_end, trimmed, version_of};
use crate::shortcut::{Group, KeyCommand, escape, unescape};

pub const HEADER: &str = "@1";
/// Where an item is of variables, which 0.8.0 and before have no kind for: they show the defaults and keep the text.
const HEADER_VARIABLES: &str = "@2";

/// More than a long press's 16: the list scrolls, and the address one has 13 already.
pub const MAX_ITEMS: usize = 24;

const TEXT: &str = "t|";
const AS_IS: &str = "r|";
const VARIABLES: &str = "v|";
const COMMAND: &str = "c|";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ScrollListStore {
    lists: OMap<String, Vec<ScrollItem>>,
    // a later version's text: shown as the defaults and never written over
    newer: Option<String>,
}

impl ScrollListStore {
    pub fn newer(&self) -> bool {
        self.newer.is_some()
    }

    /// As stored, a command this version does not offer included; the default where nothing is stored.
    pub fn stored(&self, id: &str) -> Vec<ScrollItem> {
        oget(&self.lists, id).cloned().or_else(|| scroll_defaults::of(id)).unwrap_or_default()
    }

    /// What the keyboard shows and the editor edits: the default where none stored is offered.
    pub fn get(&self, id: &str) -> Vec<ScrollItem> {
        let mut items = self.stored(id);
        items.retain(offered);
        if items.is_empty() { scroll_defaults::of(id).unwrap_or_default() } else { items }
    }

    pub fn is_set(&self, id: &str) -> bool {
        oget(&self.lists, id).is_some()
    }

    /// `items` as `id`'s shown ones, the commands not offered kept after them; none, or the default's, is no setting
    /// unless those are kept.
    pub fn set(&mut self, id: &str, items: Vec<ScrollItem>) {
        let mut all = cleaned(items);
        all.extend(self.stored(id).into_iter().filter(|i| !offered(i)));
        self.restore(id, cleaned(all));
    }

    /// `all` as `id`'s stored items, hidden commands where they stand: an undo's; the default's is no setting.
    pub fn restore(&mut self, id: &str, all: Vec<ScrollItem>) {
        if self.newer() {
            return;
        }
        if all.is_empty() || scroll_defaults::of(id).as_ref() == Some(&all) {
            self.lists.retain(|(i, _)| i != id);
        } else {
            oput(&mut self.lists, id.to_string(), all);
        }
    }

    /// 恢复默认.
    pub fn reset(&mut self, ids: &[&str]) {
        self.lists.retain(|(id, _)| !ids.contains(&id.as_str()));
    }

    /// The long press menu's: `i` of the shown ones.
    pub fn remove(&mut self, id: &str, i: usize) {
        let mut items = self.get(id);
        if i < items.len() {
            items.remove(i);
        }
        self.set(id, items);
    }

    pub fn to_front(&mut self, id: &str, i: usize) {
        let mut items = self.get(id);
        if i < items.len() {
            items[..=i].rotate_right(1);
        }
        self.set(id, items);
    }

    pub fn serialize(&self) -> String {
        if let Some(text) = &self.newer {
            return text.clone();
        }
        let variables = self.lists.iter().flat_map(|(_, l)| l).any(|i| matches!(i, ScrollItem::Variables(_)));
        let mut out = String::from(if variables { HEADER_VARIABLES } else { HEADER });
        for (id, items) in &self.lists {
            out += &format!("\n{}", escape(id));
            for item in items {
                let (kind, text) = match item {
                    ScrollItem::Text { text, as_is } => (if *as_is { AS_IS } else { TEXT }, text),
                    ScrollItem::Variables(text) => (VARIABLES, text),
                    ScrollItem::Command(key) => (COMMAND, key),
                };
                out += &format!("\t{kind}{}", escape(text));
            }
        }
        out
    }

    /// Not this format, or nothing: none set.
    pub fn parse(text: &str) -> Self {
        let mut lines = lines(trimmed(text));
        let Some(version) = lines.next().and_then(|l| version_of(trim_end(l))) else {
            return Self::default();
        };
        if version > 2 {
            return Self { newer: Some(text.into()), ..Default::default() };
        }
        let mut lists = OBuild::new();
        for line in lines {
            let mut parts = line.split('\t');
            let id = unescape(parts.next().unwrap_or(""));
            let items = cleaned(parts.filter_map(item_of).collect());
            // a later line of the same category wins, as key_lists' does; a category merged away is dropped
            if !id.is_empty() && !items.is_empty() && !MERGED.contains(&id.as_str()) {
                lists.put(id, items);
            }
        }
        Self { lists: lists.done(), newer: None }
    }
}

/// Only the commands of a swipe's list a tap can run: no 划动选择, no strokes.
pub fn offered(item: &ScrollItem) -> bool {
    match item {
        ScrollItem::Text { .. } | ScrollItem::Variables(_) => true,
        ScrollItem::Command(key) => {
            KeyCommand::of_key(key).is_some_and(|c| c.group() != Group::Stroke && c != KeyCommand::SwipeSelect)
        }
    }
}

/// What 加命令… offers, in `KeyCommand`'s order.
pub fn commands() -> Vec<KeyCommand> {
    KeyCommand::ALL.into_iter().map(|c| c.0).filter(|c| offered(&ScrollItem::Command(c.key().into()))).collect()
}

/// Only a list converting marks has items that can be 不转中文标点.
pub fn keeps_as_is(id: &str) -> bool {
    scroll_lists::converts_marks(id)
}

// no typed item (popup_editor::tokens) nor stored text starts with it, so a text named as a command stays a text
const EDITOR_COMMAND: char = '\u{0}';

/// As `PopupEditor` holds it: a text as itself, a command marked off from any text.
pub fn editor_item(item: &ScrollItem) -> String {
    match item {
        ScrollItem::Text { text, .. } | ScrollItem::Variables(text) => text.clone(),
        ScrollItem::Command(key) => format!("{EDITOR_COMMAND}{key}"),
    }
}

/// None for a text.
pub fn command_in(editor_item: &str) -> Option<&str> {
    editor_item.strip_prefix(EDITOR_COMMAND)
}

/// `items`' editor strings and their marks, for `PopupEditor::new(…, MAX_ITEMS)`.
pub fn editing(items: &[ScrollItem]) -> (Vec<String>, Vec<(String, ItemMark)>) {
    let marks = items.iter().filter_map(|i| Some((editor_item(i), mark_of(i)?))).collect();
    (items.iter().map(editor_item).collect(), marks)
}

pub fn mark_of(item: &ScrollItem) -> Option<ItemMark> {
    match item {
        ScrollItem::Text { as_is: true, .. } => Some(ItemMark::AsIs),
        ScrollItem::Variables(_) => Some(ItemMark::Variables),
        _ => None,
    }
}

/// `items` as the column shows and types them at `now`; one with no value there (a cut text's) shows nothing.
pub fn filled(items: &[ScrollItem], now: &Now) -> Vec<ScrollItem> {
    let fill = |item: &ScrollItem| match item {
        ScrollItem::Variables(t) => ScrollItem::Text { text: TextVariables::expand(t, now), as_is: true },
        other => other.clone(),
    };
    items.iter().map(fill).collect()
}

/// Back from the editor: `ItemMark::AsIs` and `ItemMark::Variables` are the marks a scroll list keeps, the latter only
/// where it fills something in.
pub fn edited(items: &[String], marks: &[(String, ItemMark)]) -> Vec<ScrollItem> {
    items
        .iter()
        .map(|item| match command_in(item) {
            Some(key) => ScrollItem::Command(key.into()),
            None => {
                let mark = marks.iter().find(|(t, _)| t == item).map(|(_, m)| *m);
                if mark == Some(ItemMark::Variables) && TextVariables::fills_in(item) {
                    ScrollItem::Variables(item.clone())
                } else {
                    ScrollItem::Text { text: item.clone(), as_is: mark == Some(ItemMark::AsIs) }
                }
            }
        })
        .collect()
}

fn item_of(stored: &str) -> Option<ScrollItem> {
    let text = |t, as_is| ScrollItem::Text { text: unescape(t), as_is };
    if let Some(t) = stored.strip_prefix(TEXT) {
        Some(text(t, false))
    } else if let Some(t) = stored.strip_prefix(AS_IS) {
        Some(text(t, true))
    } else if let Some(t) = stored.strip_prefix(VARIABLES) {
        Some(ScrollItem::Variables(unescape(t)))
    } else {
        stored.strip_prefix(COMMAND).map(|key| ScrollItem::Command(unescape(key)))
    }
}

// a text clipped as a long press's item; a command's key never, a later version's kept whole to write back
fn cleaned(items: Vec<ScrollItem>) -> Vec<ScrollItem> {
    let mut seen = HashSet::new();
    let mut shown = 0;
    let clipped = items.into_iter().map(|item| match item {
        ScrollItem::Text { text, as_is } => ScrollItem::Text { text: clip(&text, None).into(), as_is },
        ScrollItem::Variables(text) => {
            let text = clip(&text, Some(ItemMark::Variables));
            // one cut short of its variable types itself, as any text
            if TextVariables::fills_in(text) {
                ScrollItem::Variables(text.into())
            } else {
                ScrollItem::Text { text: clip(text, None).into(), as_is: false }
            }
        }
        command => command,
    });
    clipped
        .filter(|item| {
            // a text `copy` and the command copy are two
            let (good, key) = match item {
                ScrollItem::Text { text, .. } | ScrollItem::Variables(text) => {
                    (!is_blank(text) && !rejects(text), (false, text.clone()))
                }
                ScrollItem::Command(key) => (!is_blank(key), (true, key.clone())),
            };
            if !good || !seen.insert(key) {
                return false;
            }
            // only what this version shows counts: a later version's commands are written back past the limit
            let counts = offered(item);
            shown += usize::from(counts);
            !counts || shown <= MAX_ITEMS
        })
        .collect()
}
