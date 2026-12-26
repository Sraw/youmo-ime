//! Kotlin `KeyDefaults` and `NodeFacts`: every key's long press as built in.
use super::{Commit, DefaultList, Form, Item, KeyId, KeyboardVariant, preset_lists};
use crate::layout::model::Popup;
use crate::layout::reader;

/// Kotlin `NodeFacts`: what a layout's key tells its default long press.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct NodeFacts {
    pub text: Option<String>,
    pub label: Option<String>,
    pub typing: bool,
    pub popup: Option<Popup>,
    pub letters: Option<String>,
    pub layout_first: Option<String>,
    pub place: i32,
    pub function: bool,
    pub mark_off: bool,
}

pub fn nine_symbols(d: char) -> &'static [&'static str] {
    match d {
        '1' => &[":", ";", "~", "^", "\\", "\"", "@", "-", "."],
        '2' => &["@", "!", "\""],
        '3' => &["+", "-"],
        '4' => &["=", "/"],
        '5' => &["#", "(", ")"],
        '6' => &["\\", "~"],
        '7' => &["*"],
        '8' => &["?"],
        '9' => &[":", "'"],
        _ => &[],
    }
}

pub const CORNERS14: [&str; 14] = ["1", "2", "3", "4", "5", "6", "7", "8", "9", "0", "~", "!", "@", "?"];
pub const CORNERS18: [&str; 18] =
    ["1", "2", "3", "4", "5", "6", "7", "8", "9", "0", "(", ")", "-", "~", "!", "@", "?", ":"];
pub const COMMA: [&str; 10] = [".", "?", "!", ":", ";", "\"", "'", "(", ")", "~"];
pub const PERIOD: [&str; 10] = [",", "?", "!", ":", ";", "_", "%", "$", "^", "&"];
pub const FUNCTION_ACTIONS: [(&str, &str); 5] = [
    ("symbols", "quickphrase"),
    ("numbers", "unicode"),
    ("lang", "ime-picker"),
    ("shift", "caps:lock"),
    ("space", "space-long-press"),
];
const TYPING_ROLES: [&str; 8] = ["comma", "period", "slash", "at", "dot", "domain", "semicolon", "star"];
const ZHUYIN: &str = "ㄅㄆㄇㄈㄉㄊㄋㄌㄍㄎㄏㄐㄑㄒㄓㄔㄕㄖㄗㄘㄙㄚㄛㄜㄝㄞㄟㄠㄡㄢㄣㄤㄥㄦㄧㄨㄩ";

pub fn typing(role: Option<&str>, kind: Option<&str>, label: Option<&str>, preview: Option<&str>) -> bool {
    match preview {
        Some("on") => true,
        Some("off") => false,
        _ => {
            role.is_some_and(|r| TYPING_ROLES.contains(&r))
                || (kind == Some("letter") && label.is_some_and(|l| !l.is_empty()))
        }
    }
}

pub fn of(id: Option<&KeyId>, variant: &KeyboardVariant, node: &NodeFacts, caps: bool) -> Option<DefaultList> {
    if let Some(id) = id.filter(|i| i.is_function()) {
        return function(id.key());
    }
    // a first written on a key of no list: that first alone; a `<popup from="none"/>` written is none whatever else is
    let Some(made) = made(id, variant, node, caps) else {
        let f = node.layout_first.as_ref().filter(|_| node.popup.as_ref().is_none_or(|p| p.from != "none"))?;
        return Some(with_first(&DefaultList::new(Vec::new(), Vec::new(), None), f)).filter(|l| l.first.is_some());
    };
    Some(match &node.layout_first {
        Some(f) => with_first(&made, f),
        None => made,
    })
}

fn made(id: Option<&KeyId>, variant: &KeyboardVariant, node: &NodeFacts, caps: bool) -> Option<DefaultList> {
    let p = node.popup.as_ref();
    let letters = node
        .letters
        .as_ref()
        .map(|l| if variant.form == Form::Grouped18 && !variant.semicolon { l.replace(';', "") } else { l.clone() });
    if let Some(l) = letters
        && p.is_none_or(|p| p.from == "group")
    {
        let first = node
            .layout_first
            .clone()
            .filter(|f| !item_of(f).text.is_empty())
            .or_else(|| corner(variant.form, node.place).map(str::to_string));
        return Some(grouped(&l, first.as_deref()));
    }
    match p.map(|p| p.from.as_str()) {
        None => typed(node, caps, variant),
        Some("nine") => {
            let k = id?.key();
            let mut c = k.chars();
            let d = c.next().filter(|_| c.next().is_none())?;
            Some(nine(d, variant))
        }
        Some("group") => zhuyin_group(node.label.as_deref().or(node.text.as_deref()).unwrap_or("")),
        Some("list") => listed(p?),
        Some("preset") => p?.preset.clone().or_else(|| node.text.clone()).and_then(|t| preset(&t, caps)),
        _ => None,
    }
}

/// 按键's send of `;`.
pub const PRESS_SEMICOLON: &str = "shortcut:press_u003b";

fn typed(node: &NodeFacts, caps: bool, variant: &KeyboardVariant) -> Option<DefaultList> {
    let text = node.text.as_ref().filter(|_| node.typing)?;
    let mut list = preset(text, caps)?;
    if variant.split_semicolon && text.chars().all(|c| c.is_ascii_alphabetic()) {
        for i in list.row.iter_mut().chain(&mut list.symbols).filter(|i| i.text == ";") {
            i.commit = Commit::Action(PRESS_SEMICOLON.into());
        }
    }
    Some(if node.function { DefaultList::new(list.row, list.symbols, None) } else { list })
}

pub fn function(name: &str) -> Option<DefaultList> {
    match name {
        "comma" => Some(plain(&COMMA.map(String::from))),
        "period" => Some(plain(&PERIOD.map(String::from))),
        _ => None,
    }
}

pub fn preset(text: &str, caps: bool) -> Option<DefaultList> {
    let mut c = text.chars();
    let one = c.next().filter(|_| c.next().is_none() && crate::kt::len16(text) == 1);
    let key = if caps && one.is_some_and(char::is_lowercase) { text.to_uppercase() } else { text.to_string() };
    preset_lists::of(&key).filter(|l| !l.is_empty()).map(|l| plain(&l))
}

pub fn nine(digit: char, variant: &KeyboardVariant) -> DefaultList {
    let keypad = Item { text: digit.to_string(), commit: Commit::Keypad(digit) };
    if digit == '1' {
        return DefaultList::new(
            vec![keypad.clone()],
            nine_symbols('1').iter().map(|s| Item::new(*s)).collect(),
            Some(keypad),
        );
    }
    let letters = variant.nine_letters.iter().find(|(c, _)| *c == digit).map(|(_, l)| l.as_str()).unwrap_or("");
    let mut row: Vec<Item> = letters.chars().map(|c| Item::new(c.to_uppercase().to_string())).collect();
    row.push(keypad.clone());
    row.extend(letters.to_lowercase().chars().map(|c| Item::new(c.to_string())));
    DefaultList::new(row, nine_symbols(digit).iter().map(|s| Item::new(*s)).collect(), Some(keypad))
}

// not Char.isLetterOrDigit, whose Unicode tables would grow the theme maker's engine
fn is_letter_or_digit(c: char) -> bool {
    c.is_ascii_digit() || c.to_lowercase().to_string() != c.to_uppercase().to_string()
}

/// Never the user's full keyboard's symbols.
pub fn grouped(group: &str, corner: Option<&str>) -> DefaultList {
    // ;'s capital is :, as Shift gives it: no second ; beside the lower one
    let upper: Vec<String> =
        group.chars().map(|c| if c == ';' { ":".to_string() } else { c.to_uppercase().to_string() }).collect();
    let lower: Vec<String> = group.chars().map(|c| c.to_string()).collect();
    let first = corner.filter(|c| !c.is_empty()).map(|c| {
        let mut it = c.chars();
        match (it.next(), it.next()) {
            (Some(d), None) if d.is_ascii_digit() => Item { text: c.to_string(), commit: Commit::Keypad(d) },
            _ => item_of(c),
        }
    });
    let mut symbols: Vec<String> = Vec::new();
    for ch in group.chars() {
        for s in preset_lists::of(&ch.to_string()).unwrap_or_default() {
            let keep = Some(&s) != first.as_ref().map(|f| &f.text)
                && !upper.contains(&s)
                && !lower.contains(&s)
                && !s.chars().any(is_letter_or_digit);
            if keep && !symbols.contains(&s) {
                symbols.push(s);
            }
        }
    }
    let mut row: Vec<Item> = upper.iter().map(|s| Item::new(s.clone())).collect();
    row.extend(first.clone());
    row.extend(lower.iter().map(|s| Item::new(s.clone())));
    DefaultList { row, symbols: symbols.into_iter().map(Item::new).collect(), first, focus: upper.len() as i32 }
}

pub fn zhuyin_group(label: &str) -> Option<DefaultList> {
    let items: Vec<Item> = label.chars().filter(|c| ZHUYIN.contains(*c)).map(|c| Item::new(c.to_string())).collect();
    (!items.is_empty()).then(|| DefaultList::new(items, Vec::new(), None))
}

pub fn listed(p: &Popup) -> Option<DefaultList> {
    let as_is = p.options.iter().any(|(k, v)| k == "as-is" && v == "true");
    let items: Vec<Item> = p
        .items
        .iter()
        .map(|(text, send)| Item {
            text: text.clone(),
            commit: match send {
                Some(s) => Commit::Action(s.clone()),
                None if as_is => Commit::AsIs,
                None => Commit::AsKey,
            },
        })
        .collect();
    let first = items.first().cloned()?;
    Some(DefaultList::new(Vec::new(), items, Some(first)))
}

pub fn corner(form: Form, place: i32) -> Option<&'static str> {
    let i = usize::try_from(place).ok()?;
    match form {
        Form::Grouped14 => CORNERS14.get(i).copied(),
        Form::Grouped18 => CORNERS18.get(i).copied(),
        _ => None,
    }
}

/// `[a-z-]+:.+`.
fn action_form(s: &str) -> bool {
    s.split_once(':').is_some_and(|(h, r)| {
        !h.is_empty() && h.bytes().all(|b| b.is_ascii_lowercase() || b == b'-') && crate::pat::dots(r)
    })
}

pub fn item_of(written: &str) -> Item {
    if let Some(d) = written.strip_prefix("keypad:") {
        let mut c = d.chars();
        if let (Some(x), None) = (c.next(), c.next())
            && crate::kt::len16(d) == 1
        {
            return Item { text: x.to_string(), commit: Commit::Keypad(x) };
        }
    }
    if let Some(t) = written.strip_prefix("commit:") {
        return Item { text: t.into(), commit: Commit::AsIs };
    }
    if let Some(t) = written.strip_prefix("key:") {
        return Item::new(t);
    }
    if written.starts_with("code:") {
        return match reader::code_point(written).and_then(char::from_u32) {
            Some(c) => Item::new(c.to_string()),
            None => Item { text: String::new(), commit: Commit::Action(written.into()) },
        };
    }
    // a bare word is an action as the reader reads it, never its letters typed
    if action_form(written) || written == "caps" || reader::WORDS.contains(&written) {
        return Item { text: String::new(), commit: Commit::Action(written.into()) };
    }
    Item::new(written)
}

fn textual(i: &Item) -> bool {
    matches!(i.commit, Commit::AsKey | Commit::AsIs)
}

fn with_first(l: &DefaultList, written: &str) -> DefaultList {
    let want = item_of(written);
    let items = l.items();
    let found = items.iter().find(|it| {
        **it == want
            || (matches!(want.commit, Commit::Action(_)) && it.commit == want.commit)
            || (textual(&want) && it.text == want.text)
    });
    match found {
        Some(f) => DefaultList {
            first: Some(f.clone()),
            focus: items.iter().position(|i| i == f).unwrap_or(0) as i32,
            ..l.clone()
        },
        None if want.text.is_empty() => l.clone(),
        None => {
            let mut symbols = vec![want.clone()];
            symbols.extend(l.symbols.iter().cloned());
            DefaultList { row: l.row.clone(), symbols, first: Some(want), focus: l.row.len() as i32 }
        }
    }
}

fn plain(texts: &[String]) -> DefaultList {
    let items: Vec<Item> = texts.iter().map(|t| Item::new(t.clone())).collect();
    let first = items.first().cloned();
    DefaultList::new(Vec::new(), items, first)
}
