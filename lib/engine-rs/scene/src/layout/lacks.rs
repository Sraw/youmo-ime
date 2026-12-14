//! Kotlin `LayoutLacks`: what a layout lacks of what the app's board and its family have, and a number board's letters.
use super::check::{self, Finding};
use super::model::*;
use super::reader;
use crate::kt::{OMap, oget};
use std::collections::HashSet;

/// What [layout] lacks of its [base] and its family, each thing told once: a function key, a slot, the digits, the
/// letters. A number board's digits are held by what they type, each pad's by its scenes (`pad_needs`).
pub fn lacks(
    layout: &Layout,
    fragments: &OMap<String, Fragment>,
    base: &Layout,
    base_fragments: &OMap<String, Fragment>,
    pad_needs: &OMap<String, Vec<String>>,
) -> Vec<Finding> {
    if !check::FAMILIES.contains(&layout.family.as_str()) {
        return Vec::new();
    }
    let mut all = everywhere(layout, fragments, &check::cells(base, base_fragments));
    for l in on_pads(pad_needs, &all) {
        add(&mut all, l);
    }
    findings(&all)
}

/// A thing lacked: a role, a slot's kind, a key the family wants; `item` one digit or letter of `what`.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Lack {
    what: String,
    item: Option<String>,
}

fn lack(what: &str) -> Lack {
    Lack { what: what.into(), item: None }
}

fn add(v: &mut Vec<Lack>, l: Lack) {
    if !v.contains(&l) {
        v.push(l);
    }
}

fn minus(theirs: Vec<String>, mine: &[String]) -> impl Iterator<Item = String> {
    theirs.into_iter().filter(move |t| !mine.contains(t))
}

fn everywhere(layout: &Layout, fragments: &OMap<String, Fragment>, theirs: &[&Cell]) -> Vec<Lack> {
    let mine = check::cells(layout, fragments);
    let own = roles(&mine);
    let mut out = Vec::new();
    for s in minus(check::slot_kinds(theirs), &check::slot_kinds(&mine)) {
        add(&mut out, lack(&s));
    }
    for r in minus(roles(theirs).into_iter().filter(|r| check::ROLES.contains(&r.as_str())).collect(), &own) {
        add(&mut out, lack(&r));
    }
    // 大千's number row is 注音 symbols and tones, told as those
    if layout.family != "number" && layout.family != "zhuyin" {
        for d in minus(check::digit_ids(theirs), &check::digit_ids(&mine)) {
            add(&mut out, Lack { what: DIGITS.into(), item: Some(d) });
        }
    }
    for l in family_lacks(layout, fragments, &mine, &own, theirs) {
        add(&mut out, l);
    }
    out
}

fn family_lacks(
    layout: &Layout,
    fragments: &OMap<String, Fragment>,
    mine: &[&Cell],
    own: &[String],
    theirs: &[&Cell],
) -> Vec<Lack> {
    let missing = |l: &[&str]| l.iter().filter(|r| !own.iter().any(|o| o == *r)).map(|r| lack(r)).collect::<Vec<_>>();
    match layout.family.as_str() {
        "letters" => {
            let mut out = missing(&[SPACE, "shift"]);
            out.extend(letters(&check::letters_lacking(layout, fragments)));
            out
        }
        "grouped" => {
            let mut out = missing(&[SPACE]);
            out.extend(letters(&groups::missing(&check::groups_of(layout, fragments))));
            out
        }
        check::LUAN17 => {
            let ids: Vec<&str> = mine.iter().filter_map(|c| c.id()).collect();
            let mut out = missing(&[SPACE]);
            out.extend(
                check::LUAN17_LETTERS
                    .chars()
                    .filter(|c| !ids.contains(&c.to_string().as_str()))
                    .map(|c| Lack { what: LUAN17.into(), item: Some(c.to_string()) }),
            );
            out
        }
        f if check::ZHUYIN_FAMILIES.contains(&f) => minus(zhuyin_typed(theirs), &zhuyin_typed(mine))
            .map(|t| Lack { what: ZHUYIN.into(), item: Some(t) })
            .collect(),
        "symbols" => {
            if check::keys_in(mine).any(|k| oget(&k.attrs.actions, "send").is_some_and(|s| s == PANEL_BACK)) {
                Vec::new()
            } else {
                vec![lack(PANEL_BACK)]
            }
        }
        _ => Vec::new(),
    }
}

// what a 注音 board's keys and their lists type: a symbol as its key shows it (注音九键's group as one), a tone's mark
fn zhuyin_typed(cells: &[&Cell]) -> Vec<String> {
    let typed = |send: Option<&str>, shown: Option<&str>| match send {
        Some("action:zhuyin") => shown.map(str::to_string),
        Some(s) if s.starts_with("action:tone-") => check::typed(Some(s)),
        _ => None,
    };
    let mut out: Vec<String> = Vec::new();
    for k in check::keys_in(cells) {
        let states = check::states(k, &k.attrs);
        let on_key = states.iter().filter_map(|s| {
            let shown = match &s.label {
                Some(Text::Literal(t)) => Some(t.as_str()),
                _ => None,
            };
            typed(oget(&s.actions, "send").map(String::as_str), shown)
        });
        let listed =
            k.popup.iter().flat_map(|p| &p.items).filter_map(|(text, send)| typed(send.as_deref(), Some(text)));
        for t in on_key.chain(listed).collect::<Vec<_>>() {
            if !out.contains(&t) {
                out.push(t);
            }
        }
    }
    out
}

fn letters(missing: &str) -> Vec<Lack> {
    missing.chars().map(|c| Lack { what: LETTERS.into(), item: Some(c.to_string()) }).collect()
}

// each pad's needs not lacked everywhere
fn on_pads(pad_needs: &OMap<String, Vec<String>>, everywhere: &[Lack]) -> Vec<Lack> {
    let mut out = Vec::new();
    for n in pad_needs.iter().flat_map(|(_, v)| v) {
        let l = if check::is_digit(n) { Lack { what: PAD_DIGITS.into(), item: Some(n.clone()) } } else { lack(n) };
        if !everywhere.contains(&l) {
            add(&mut out, l);
        }
    }
    out
}

fn findings(lacks: &[Lack]) -> Vec<Finding> {
    // 地球键's way round (长按空格) needs the space bar: lacking both, one finding says both
    let no_space = lacks.contains(&lack(LANG)) && lacks.contains(&lack(SPACE));
    let mut grouped: OMap<String, Vec<&Lack>> = Vec::new();
    for l in lacks.iter().filter(|l| !no_space || **l != lack(SPACE)) {
        match grouped.iter_mut().find(|(w, _)| *w == l.what) {
            Some((_, v)) => v.push(l),
            None => grouped.push((l.what.clone(), vec![l])),
        }
    }
    grouped.sort_by_key(|(what, _)| order(what));
    grouped.iter().flat_map(|(what, each)| told(what, each, no_space)).collect()
}

// the digits and letters in one finding
fn told(what: &str, each: &[&Lack], no_space: bool) -> Vec<Finding> {
    match what {
        DIGITS | PAD_DIGITS | LETTERS | LUAN17 | ZHUYIN => {
            let mut items: Vec<&str> = each.iter().filter_map(|l| l.item.as_deref()).collect();
            items.sort_by(|a, b| crate::scene_text::cmp16(a, b));
            vec![finding(what, &items.join(" "))]
        }
        LANG => vec![finding(if no_space { LANG_NO_SPACE } else { what }, "")],
        _ => each.iter().map(|_| finding(what, "")).collect(),
    }
}

fn finding(what: &str, items: &str) -> Finding {
    let mut args = vec![what.to_string(), items.to_string()];
    while args.last().is_some_and(String::is_empty) {
        args.pop();
    }
    Finding::new(0, "lacks", args)
}

fn order(what: &str) -> usize {
    lacks_order().iter().position(|w| *w == what).unwrap_or(lacks_order().len())
}

fn roles(c: &[&Cell]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for r in check::keys_in(c).filter_map(|k| k.attrs.role.clone()) {
        if !out.contains(&r) {
            out.push(r);
        }
    }
    out
}

pub const DIGITS: &str = "digits";
pub const PAD_DIGITS: &str = "pad-digits";
pub const LETTERS: &str = "letters";
pub const ZHUYIN: &str = "zhuyin";
pub const LUAN17: &str = check::LUAN17;
const LANG: &str = "lang";
const LANG_NO_SPACE: &str = "lang-no-space";
const SPACE: &str = "space";
const PANEL_BACK: &str = "panel-back";

/// What 0.6.0 refused any theme pack's board for lacking, drawing the app's (its `judge`): a slot, ⌫, 回车, 地球键, a digit.
pub const REFUSED_060: [&str; 11] = [
    "backspace",
    "enter",
    "lang",
    reader::NEEDED_SLOTS[0],
    reader::NEEDED_SLOTS[1],
    reader::NEEDED_SLOTS[2],
    reader::NEEDED_SLOTS[3],
    reader::NEEDED_SLOTS[4],
    LANG_NO_SPACE,
    DIGITS,
    PAD_DIGITS,
];

// REFUSED_060 names every needed slot one by one: a slot added there must be added here
const _: () = assert!(reader::NEEDED_SLOTS.len() == 5);

fn lacks_order() -> Vec<&'static str> {
    let mut v = vec![
        "backspace",
        "enter",
        "back",
        PANEL_BACK,
        LANG,
        SPACE,
        "shift",
        DIGITS,
        PAD_DIGITS,
        LETTERS,
        LUAN17,
        ZHUYIN,
    ];
    v.extend(reader::NEEDED_SLOTS);
    v
}

/// A number board's keys typing a letter (a tap's text, or `letters=`): told, a number field wants none.
pub fn pad_letters(layout: &Layout, fragments: &OMap<String, Fragment>) -> Vec<Finding> {
    if layout.family != "number" {
        return Vec::new();
    }
    let letter = |send: Option<&String>| {
        check::typed(send.map(String::as_str)).is_some_and(|t| t.chars().any(|c| c.is_ascii_alphabetic()))
    };
    let mut seen: HashSet<Finding> = HashSet::new();
    let mut out = Vec::new();
    for (k, a) in check::keys_of(layout, fragments) {
        if k.letters.is_some() || check::states(&k, &a).iter().any(|s| letter(oget(&s.actions, "send"))) {
            let f = Finding::new(k.line, "pad-letters", vec![k.id.clone()]);
            if seen.insert(f.clone()) {
                out.push(f);
            }
        }
    }
    out
}
