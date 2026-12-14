//! Kotlin `DefaultMarks`: the marks a layout's keys draw with no setting of the user's.
use super::key_defaults::{self, NodeFacts};
use super::{Commit, Form, Item, KeyId, KeyboardVariant, slot_defaults};
use crate::engine::mark_content::MarkContent;
use crate::kt::{OMap, oget, oput};
use crate::layout::key_data;
use crate::layout::model::{Cell, Fragment, KeyAttrs, Layout, Part, Row, Text};
use std::collections::HashMap;

/// The rows of a layout and its includes, each with the defaults under it.
pub fn rows<'a>(layout: &'a Layout, fragments: &'a OMap<String, Fragment>) -> Vec<(&'a Row, KeyAttrs)> {
    let mut out = Vec::new();
    for part in &layout.parts {
        match part {
            Part::Row(r) => out.push((r, layout.defaults.clone())),
            Part::Include(i) => {
                if let Some(f) = oget(fragments, i.src.as_str()) {
                    for r in &f.rows {
                        out.push((r, f.defaults.over(&layout.defaults)));
                    }
                }
            }
        }
    }
    out
}

/// What one way of a key's swipe draws: its long press's first, or a mark.
pub enum Way {
    First,
    Mark(MarkContent),
}

pub fn shortcuts(
    variant: &KeyboardVariant,
    punctuation: &OMap<String, String>,
    first_up: bool,
    nodes: &[(String, NodeFacts)],
) -> OMap<String, MarkContent> {
    shortcuts_by(variant, punctuation, nodes, &|id, up| match slot_defaults::of(id, up, first_up) {
        slot_defaults::Slot::First => Way::First,
        slot_defaults::Slot::Command(k) => Way::Mark(MarkContent::Icon(slot_defaults::icon(&k))),
        slot_defaults::Slot::None => Way::Mark(MarkContent::Empty),
    })
}

/// [shortcuts], each way as `way` has it.
pub fn shortcuts_by(
    variant: &KeyboardVariant,
    punctuation: &OMap<String, String>,
    nodes: &[(String, NodeFacts)],
    way: &dyn Fn(&KeyId, bool) -> Way,
) -> OMap<String, MarkContent> {
    let mut marks = Vec::new();
    for (name, facts) in nodes {
        let id = KeyId::of(name);
        // a key of `mark="false"` (a character's, not a function's) draws no first of its defaults'
        let list =
            key_defaults::of(Some(&id), variant, facts, false).filter(|_| !(facts.mark_off && !id.is_function()));
        for up in [true, false] {
            let m = match way(&id, up) {
                Way::First => list
                    .as_ref()
                    .and_then(|l| l.first.as_ref())
                    .filter(|f| !f.text.is_empty())
                    .map_or(MarkContent::Empty, |f| MarkContent::Symbol(shown(f, punctuation))),
                Way::Mark(mark) => mark,
            };
            oput(&mut marks, format!("{name}:{}", if up { "up" } else { "down" }), m);
        }
    }
    marks
}

pub fn quote(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        if c == '"' || c == '\\' {
            o.push('\\');
            o.push(c);
        } else if c < ' ' {
            o.push_str(&format!("\\u{:04x}", c as u32));
        } else {
            o.push(c);
        }
    }
    o.push('"');
    o
}

/// [shortcuts] as EnvJson's `marks` member reads them.
pub fn json(shortcuts: &OMap<String, MarkContent>) -> String {
    let lines: Vec<String> = shortcuts
        .iter()
        .map(|(name, mark)| {
            let value = match mark {
                MarkContent::Icon(n) => format!("{{\"icon\": {}}}", quote(n)),
                MarkContent::Symbol(t) => format!("{{\"symbol\": {}}}", quote(t)),
                MarkContent::Text { text, shorter, shortest, sign, named } => {
                    let default_sign = sign == crate::icons::SHORT_TEXT;
                    format!(
                        "{{\"text\": {}{}{}{}{}}}",
                        quote(text),
                        shorter.as_ref().map(|s| format!(", \"shorter\": {}", quote(s))).unwrap_or_default(),
                        shortest.as_ref().map(|s| format!(", \"shortest\": {}", quote(s))).unwrap_or_default(),
                        if default_sign { String::new() } else { format!(", \"sign\": {}", quote(sign)) },
                        if *named == !default_sign { String::new() } else { format!(", \"named\": {named}") }
                    )
                }
                MarkContent::Empty => "{}".into(),
            };
            format!("  {}: {value}", quote(name))
        })
        .collect();
    format!("{{\"shortcuts\": {{\n{}\n}}}}\n", lines.join(",\n"))
}

/// An item as a key shows it: one typed as a key as the punctuation maps it.
pub fn shown(item: &Item, punctuation: &OMap<String, String>) -> String {
    if item.commit == Commit::AsKey {
        oget(punctuation, item.text.as_str()).cloned().unwrap_or_else(|| item.text.clone())
    } else {
        item.text.clone()
    }
}

/// The variant a layout's family stands for.
pub fn variant_of(layout: &Layout, based_on: Option<&str>) -> KeyboardVariant {
    let based_on = based_on.or(layout.based_on.as_deref()).unwrap_or(&layout.id);
    KeyboardVariant::new(match layout.family.as_str() {
        // 乱序17's keys are the full keyboard's letters
        "letters" | "luan17" => Form::Full,
        "nine" => Form::Nine,
        "grouped" => {
            if based_on == "k18" {
                Form::Grouped18
            } else {
                Form::Grouped14
            }
        }
        "zhuyin" => Form::ZhuyinFull,
        "zhuyin-nine" => Form::ZhuyinNine,
        "number" => Form::Number,
        _ => Form::Panel,
    })
}

fn literal(t: &Option<Text>) -> Option<String> {
    match t {
        Some(Text::Literal(s)) => Some(s.clone()),
        _ => None,
    }
}

/// Each named key of [layout] with what its node tells its long press.
pub fn nodes(layout: &Layout, fragments: &OMap<String, Fragment>) -> Vec<(String, NodeFacts)> {
    let mut place = 0;
    let mut out: Vec<(String, NodeFacts)> = Vec::new();
    for (row, defaults) in rows(layout, fragments) {
        for cell in &row.cells {
            let Cell::Key(key) = cell else { continue };
            let a = key.attrs.over(&row.defaults.over(&defaults));
            let label = literal(&a.label);
            let typing_label = label.clone().or_else(|| a.label.as_ref().map(|_| "_".to_string()));
            let facts = NodeFacts {
                text: text_of(oget(&a.actions, "send").map(String::as_str)),
                label: label.clone(),
                typing: key_defaults::typing(
                    a.role.as_deref(),
                    a.kind.as_deref(),
                    typing_label.as_deref(),
                    oget(&a.actions, "preview").map(String::as_str),
                ),
                popup: key.popup.clone(),
                letters: key.letters.as_ref().map(|l| l.group()),
                layout_first: oget(&a.actions, "swipe-up").cloned().or_else(|| literal(&a.alt)),
                // KeyData's where it set one, else counted
                place: if key.letters.is_some() {
                    let p = place;
                    place += 1;
                    key.place.unwrap_or(p)
                } else {
                    -1
                },
                function: a.kind.as_deref() == Some("function"),
                mark_off: a.mark == Some(false),
            };
            let mut names: Vec<String> = a.shortcut.iter().cloned().collect();
            names.extend(key.variants.iter().filter_map(|v| v.attrs.shortcut.clone()));
            let mut seen: Vec<String> = Vec::new();
            for n in names {
                if !seen.contains(&n) {
                    seen.push(n.clone());
                    out.push((n, facts.clone()));
                }
            }
        }
    }
    let mut d: Vec<(String, NodeFacts)> = Vec::new();
    for (n, f) in out {
        if !d.iter().any(|(k, _)| *k == n) {
            d.push((n, f));
        }
    }
    d
}

/// [layout]'s [nodes] as a user's layout's keys have them.
#[allow(clippy::type_complexity)]
pub fn own_nodes(
    layout: &Layout,
    fragments: &OMap<String, Fragment>,
    based_on: Option<&str>,
    board: &dyn Fn(&str) -> Option<(Layout, OMap<String, Fragment>)>,
) -> Vec<(String, NodeFacts)> {
    let mut read: HashMap<String, Vec<(String, NodeFacts)>> = HashMap::new();
    nodes(layout, fragments)
        .into_iter()
        .map(|(name, facts)| {
            let Some(id) = app_board(&name, based_on) else { return (name, facts) };
            let of =
                read.entry(id.clone()).or_insert_with(|| board(&id).map(|(l, f)| nodes(&l, &f)).unwrap_or_default());
            let f = of.iter().find(|(n, _)| *n == name).map(|(_, f)| f.clone()).unwrap_or(facts);
            (name, f)
        })
        .collect()
}

/// The app's board key [name] is of: [based_on]'s, then KeyData.ORDER's, then any other's by id.
pub fn app_board(name: &str, based_on: Option<&str>) -> Option<String> {
    let boards = key_data::built_in_boards();
    let has = |b: &str| boards.iter().any(|(id, board)| id == b && oget(&board.named, name).is_some());
    if let Some(b) = based_on.filter(|b| has(b)) {
        return Some(b.to_string());
    }
    key_data::looked_in().into_iter().find(|b| has(b))
}

// a send= that is a character rather than an action
fn text_of(send: Option<&str>) -> Option<String> {
    let send = send?;
    let head = send.split_once(':').map_or("", |(h, _)| h);
    let action =
        crate::kt::len16(send) > 1 && !head.is_empty() && head.chars().all(|c| c.is_ascii_lowercase() || c == '-');
    if !action {
        Some(send.to_string())
    } else if head == "key" {
        send.split_once(':').map(|(_, r)| r.to_string())
    } else {
        None
    }
}
