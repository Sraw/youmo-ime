//! Kotlin `PackSeparator`: a pre-0.6.1 theme pack's qwerty.xml given the app's 分词 in its Shift's place while pinyin or
//! 双拼 is typed. Two places of its text changed, every other byte as it was (the writer would not keep its comments), so
//! 0.6.0 reads it as before.
use super::model::*;
use super::pack_layouts::{self, MAX_ALTERNATIVES, MAX_BYTES};
use super::reader;
use crate::engine::env::{Env, Input};
use crate::engine::expand::{self, ExpandedRow, Item};
use crate::keys::KeyId;
use crate::kt::{OMap, oget, oput};
use crate::parsed::Parsed;
use crate::xml::{self, XmlElement};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Rewrite {
    Done(String),
    Kept(String),
}

fn kept(why: impl Into<String>) -> Rewrite {
    Rewrite::Kept(why.into())
}

/// The app's 分词's id, which the keyboard tells it by (TextKeyboard.SEPARATOR_KEY).
pub const ID: &str = "apostrophe";

fn name() -> String {
    KeyId::of("separator").0
}

// where Shift is and how it looks, so the two in turn fill one place alike
const COPIED: [&str; 7] = ["kind", "width", "rows", "split", "margin", "face", "class"];

type Groups = Vec<Vec<Term>>;

/// Checked before it is given: it reads, is judged as the original, and each Shift's place shows exactly one of Shift and
/// 分词, as wide.
pub fn add_separator(
    text: &str,
    own: &dyn Fn(&str) -> Option<String>,
    app_text: &dyn Fn(&str) -> Option<String>,
    app: &Layout,
    app_fragments: &OMap<String, Fragment>,
) -> Rewrite {
    let root = match read(xml::parse(text, true)) {
        Ok(r) => r,
        Err(why) => return kept(why),
    };
    let layout = match read(reader::layout_of(&root)) {
        Ok(l) => l,
        Err(why) => return kept(why),
    };
    let Some(fragments) = fragments(&layout, own, app_text) else {
        return kept("a fragment it includes does not read");
    };
    if let Some(why) = pack_layouts::judge("qwerty", &layout, &fragments, Some(app), app_fragments, true) {
        return kept(format!("not drawn: {why}"));
    }
    let own_fragments: Vec<&Fragment> = fragments.iter().filter(|(id, _)| own(id).is_some()).map(|(_, f)| f).collect();
    let rows: Vec<&Row> = own_rows(&layout).chain(own_fragments.iter().flat_map(|f| &f.rows)).collect();
    if let Some(why) = has_separator(&rows) {
        return kept(why);
    }
    // a Shift in a fragment of its own: not in this file to be given 分词, and one 分词 here would show beside it
    if own_fragments
        .iter()
        .any(|f| f.rows.iter().any(|r| r.cells.iter().any(|c| matches!(c, Cell::Key(k) if is_shift(k)))))
    {
        return kept("a Shift in a fragment of its own");
    }
    let found = match shifts(&root, &layout) {
        Ok(f) => f,
        Err(why) => return kept(why),
    };
    let separators = &found.separators;
    for i in 0..separators.len() {
        for j in i + 1..separators.len() {
            if !exclusive(&separators[i].1, &separators[j].1) {
                return kept("two Shifts show together while pinyin is typed");
            }
        }
    }
    let rewritten = rewrite(text, &separators.iter().map(|(p, _)| p).collect::<Vec<_>>());
    if rewritten.len() > MAX_BYTES {
        return kept(format!("over {MAX_BYTES} bytes rewritten"));
    }
    checked(&rewritten, &layout, &fragments, own, app_text, app, app_fragments, &found.shifts)
}

fn read<T>(p: Parsed<T>) -> Result<T, String> {
    let why = format!("does not read: {}", p.problems().first().map_or_else(|| "null".to_string(), |p| p.to_string()));
    p.or_null().ok_or(why)
}

struct Placed<'a> {
    element: &'a XmlElement,
    shift: Groups,
    separator: Groups,
}

struct Found<'a> {
    shifts: Vec<Key>,
    separators: Vec<(Placed<'a>, Groups)>,
}

fn shifts<'a>(root: &'a XmlElement, layout: &Layout) -> Result<Found<'a>, String> {
    let row_elements: Vec<&XmlElement> = root.all("row").collect();
    let layout_rows: Vec<&Row> = own_rows(layout).collect();
    if row_elements.len() != layout_rows.len() {
        return Err("its rows not as read".into());
    }
    let mut shifts = Vec::new();
    let mut separators = Vec::new();
    for (row_element, row) in row_elements.into_iter().zip(layout_rows) {
        let key_elements: Vec<&XmlElement> = row_element.all("key").collect();
        let keys: Vec<&Key> =
            row.cells.iter().filter_map(|c| if let Cell::Key(k) = c { Some(k) } else { None }).collect();
        if key_elements.len() != keys.len() {
            return Err("its keys not as read".into());
        }
        for (element, key) in key_elements.into_iter().zip(keys).filter(|(_, k)| is_shift(k)) {
            shifts.push(key.clone());
            let key_groups = groups(key.condition.as_ref());
            let separator = separator_groups(&key_groups);
            let shift = shift_groups(&key_groups);
            // a when= of nothing is none, and 分词 alone in its place is no Shift's
            if !separator.is_empty() && shift.is_empty() {
                return Err("Shift shows only while pinyin is typed".into());
            }
            // bounded so a file cannot make millions
            let row_groups = groups(row.condition.as_ref());
            if row_groups.len() * separator.len() > MAX_ALTERNATIVES {
                return Err(format!("over {MAX_ALTERNATIVES} when= alternatives a Shift's and its row's make"));
            }
            if !separator.is_empty() {
                let both = product(&row_groups, &separator);
                separators.push((Placed { element, shift, separator }, both));
            }
        }
    }
    if shifts.is_empty() {
        Err("no Shift".into())
    } else if separators.is_empty() {
        Err("Shift never shows while pinyin is typed".into())
    } else {
        Ok(Found { shifts, separators })
    }
}

fn fragments(
    layout: &Layout,
    own: &dyn Fn(&str) -> Option<String>,
    app_text: &dyn Fn(&str) -> Option<String>,
) -> Option<OMap<String, Fragment>> {
    let mut out: OMap<String, Fragment> = Vec::new();
    for p in &layout.parts {
        let Part::Include(inc) = p else { continue };
        if oget(&out, inc.src.as_str()).is_some() {
            continue;
        }
        let t = own(&inc.src).or_else(|| app_text(&inc.src))?;
        oput(&mut out, inc.src.clone(), reader::fragment(&t).or_null()?);
    }
    Some(out)
}

fn is_shift(key: &Key) -> bool {
    key.attrs.role.as_deref() == Some("shift")
        || key.attrs.role.is_none() && oget(&key.attrs.actions, "send").is_some_and(|s| s == "caps" || s == "caps:lock")
}

fn has_separator(rows: &[&Row]) -> Option<String> {
    let name = name();
    for row in rows {
        for cell in &row.cells {
            if cell.id() == Some(ID) {
                return Some(format!("a key {ID} already"));
            }
            let Cell::Key(key) = cell else { continue };
            if key.attrs.shortcut.as_ref() == Some(&name)
                || key.variants.iter().any(|v| v.attrs.shortcut.as_ref() == Some(&name))
            {
                return Some("a 分词 already".into());
            }
            let typing = groups(key.condition.as_ref())
                .iter()
                .chain(&groups(row.condition.as_ref()))
                .any(|g| g.iter().any(|t| t.name == COMPOSING && !t.negated));
            if oget(&key.attrs.actions, "send").is_some_and(|s| s == "'") && typing {
                return Some("a ' key while typing already".into());
            }
        }
    }
    None
}

const COMPOSING: &str = "composing";
const TABLE: &str = "table";

fn groups(c: Option<&Condition>) -> Groups {
    c.map_or_else(|| vec![Vec::new()], |c| c.any_of.clone())
}

fn term(name: &str, negated: bool) -> Term {
    Term { name: name.into(), values: None, negated }
}

fn table(g: &[Term]) -> bool {
    g.iter().any(|t| t.name == TABLE && !t.negated)
}

// `!table` alone, not `!table=wbx`
fn no_table(g: &[Term]) -> bool {
    g.iter().any(|t| t.name == TABLE && t.negated && t.values.is_none())
}

fn has(g: &[Term], name: &str, negated: bool) -> bool {
    g.iter().any(|t| t.name == name && t.values.is_none() && t.negated == negated)
}

fn and(g: &[Term], t: Term) -> Vec<Term> {
    let mut out = g.to_vec();
    if !out.contains(&t) {
        out.push(t);
    }
    out
}

pub fn shift_groups(groups: &[Vec<Term>]) -> Groups {
    let mut out = Vec::new();
    for g in groups {
        let not_composing = (!has(g, COMPOSING, false)).then(|| and(g, term(COMPOSING, true)));
        if table(g) || has(g, COMPOSING, true) {
            out.push(g.clone());
        } else if no_table(g) {
            // `G !composing` would never hold
            out.extend(not_composing);
        } else {
            out.extend(not_composing);
            out.push(and(g, term(TABLE, false)));
        }
    }
    out
}

pub fn separator_groups(groups: &[Vec<Term>]) -> Groups {
    groups
        .iter()
        .filter(|g| !(table(g) || has(g, COMPOSING, true)))
        .map(|g| {
            // `composing !table` last, as the app's own qwerty writes it
            let kept: Vec<Term> = g.iter().filter(|t| **t != term(TABLE, true)).cloned().collect();
            let mut out = and(&kept, term(COMPOSING, false));
            out.push(term(TABLE, true));
            out
        })
        .collect()
}

fn product(a: &[Vec<Term>], b: &[Vec<Term>]) -> Groups {
    a.iter()
        .flat_map(|x| b.iter().map(move |y| x.iter().chain(y.iter().filter(|t| !x.contains(t))).cloned().collect()))
        .collect()
}

pub fn exclusive(a: &[Vec<Term>], b: &[Vec<Term>]) -> bool {
    a.iter().all(|x| {
        b.iter().all(|y| {
            x.iter().any(|t| y.iter().any(|u| t.name == u.name && t.values == u.values && t.negated != u.negated))
        })
    })
}

fn write(groups: &[Vec<Term>]) -> String {
    Condition { any_of: groups.to_vec() }.to_string()
}

// from the last back so the offsets before hold
fn rewrite(text: &str, placed: &[&Placed<'_>]) -> String {
    let mut out = text.to_string();
    let mut sorted: Vec<&&Placed<'_>> = placed.iter().collect();
    sorted.sort_by_key(|p| std::cmp::Reverse(p.element.offsets.as_ref().map_or(0, |o| o.from)));
    for p in sorted {
        let Some(at) = p.element.offsets.as_ref() else { continue };
        out.insert_str(at.to, &(before(text, at.from) + &separator(text, p)));
        match oget(&at.values, "when") {
            Some(v) => out.replace_range(v.clone(), &write(&p.shift)),
            None => out.insert_str(at.close, &format!(" when=\"{}\"", write(&p.shift))),
        }
    }
    out
}

fn before(text: &str, from: usize) -> String {
    let b = text.as_bytes();
    let mut start = from;
    while start > 0 && b[start - 1] != b'\n' && b[start - 1] != b'\r' {
        start -= 1;
    }
    let indent = &text[start..from];
    if start == 0 || indent.bytes().any(|c| c != b' ' && c != b'\t') {
        return " ".into();
    }
    let newline = if b[start - 1] == b'\r' {
        "\r"
    } else if start >= 2 && b[start - 2] == b'\r' {
        "\r\n"
    } else {
        "\n"
    };
    format!("{newline}{indent}")
}

fn separator(text: &str, p: &Placed<'_>) -> String {
    let values = &p.element.offsets.as_ref().expect("read with offsets").values;
    let mut attrs = vec![format!("id=\"{ID}\""), format!("role=\"{ID}\"")];
    attrs.extend(COPIED.iter().filter_map(|n| oget(values, *n).map(|r| format!("{n}=\"{}\"", &text[r.clone()]))));
    attrs.extend([
        "label=\"分词\"".to_string(),
        "text-size=\"16\"".into(),
        "a11y=\"a11y_key_separator\"".into(),
        "send=\"'\"".into(),
        "shortcut=\"separator\"".into(),
        format!("when=\"{}\"", write(&p.separator)),
    ]);
    format!("<key {}/>", attrs.join(" "))
}

pub fn checked(
    rewritten: &str,
    original: &Layout,
    original_fragments: &OMap<String, Fragment>,
    own: &dyn Fn(&str) -> Option<String>,
    app_text: &dyn Fn(&str) -> Option<String>,
    app: &Layout,
    app_fragments: &OMap<String, Fragment>,
    shifts: &[Key],
) -> Rewrite {
    let Some(layout) = reader::layout(rewritten).or_null() else { return kept("rewritten, does not read") };
    let Some(fragments) = fragments(&layout, own, app_text) else { return kept("rewritten, a fragment does not read") };
    if let Some(why) = pack_layouts::judge("qwerty", &layout, &fragments, Some(app), app_fragments, true) {
        return kept(format!("rewritten, not drawn: {why}"));
    }
    let shift_ids: Vec<&str> = shifts.iter().map(|k| k.id.as_str()).collect();
    for composing in [false, true] {
        for table in [false, true] {
            let mut env = Env::new(WIDTH, HEIGHT, DENSITY);
            env.input = Input {
                ime: Some(if table { TABLE } else { "pinyin" }.into()),
                table: table.then(|| "wbx".into()),
                composing,
                ..Input::default()
            };
            let Some(before) = expand::rows(original, original_fragments, &env, None).or_null() else {
                return kept("not drawn as it is");
            };
            let Some(after) = expand::rows(&layout, &fragments, &env, None).or_null() else {
                return kept("rewritten, not drawn");
            };
            let swapped: &[&str] = if composing && !table { &shift_ids } else { &[] };
            if !swapped_alone(&before, &after, swapped) {
                return kept("rewritten, a key changes where it is");
            }
        }
    }
    // a start after a kill, or a pack of a later one's
    if has_separator(&own_rows(&layout).collect::<Vec<_>>()).is_none() {
        return kept("rewritten, would be rewritten again");
    }
    Rewrite::Done(rewritten.to_string())
}

fn swapped_alone(before: &[ExpandedRow], after: &[ExpandedRow], swapped: &[&str]) -> bool {
    let id = |i: &Item| if let Item::Key(k) = i { Some(k.key.id.clone()) } else { None };
    before.len() == after.len()
        && before.iter().zip(after).all(|(b, a)| {
            b.items.len() == a.items.len()
                && b.items.iter().zip(&a.items).all(|(x, y)| {
                    let (x_id, y_id) = (id(x), id(y));
                    let same = if x_id.as_deref().is_some_and(|i| swapped.contains(&i)) {
                        y_id.as_deref() == Some(ID)
                    } else {
                        y_id == x_id
                    };
                    same && x.width() == y.width()
                })
        })
}

fn own_rows(layout: &Layout) -> impl Iterator<Item = &Row> {
    layout.parts.iter().filter_map(|p| if let Part::Row(r) = p { Some(r) } else { None })
}

// the check asks only what shows, not where
const WIDTH: f64 = 1080.0;
const HEIGHT: f64 = 720.0;
const DENSITY: f64 = 2.625;
