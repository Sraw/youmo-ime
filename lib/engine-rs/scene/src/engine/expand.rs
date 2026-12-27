//! Kotlin `Expand`, `ExpandedRow` and the expanded items: a layout's rows as they show in an environment.
use super::env::{Env, LetterCase, Shift, Texts, letter_case};
use crate::keys::nine_one;
use crate::kt::{OMap, oget};
use crate::layout::model::{
    Cell, Condition, Facts, Fragment, Gap, Key, KeyAttrs, Layout, Part, Row, RowSplit, Slot, Text, Width, text::SP_KEYS,
};
use crate::parsed::{Parsed, Problems};
use crate::scene::KeyState;
use std::rc::Rc;

#[derive(Clone, Debug)]
pub struct ExpandedRow {
    pub height: f64,
    pub indent: f64,
    pub end_indent: f64,
    pub split: RowSplit,
    pub items: Vec<Item>,
    pub line: i32,
}

#[derive(Clone, Debug)]
pub struct ExpandedKey {
    pub key: Key,
    pub attrs: KeyAttrs,
    pub label: Option<String>,
    pub alt: Option<String>,
    pub icon: Option<String>,
    pub badge: Option<String>,
    pub a11y: String,
    pub alt_raw: Option<String>,
}

impl ExpandedKey {
    pub fn kind(&self) -> &str {
        self.attrs.kind.as_deref().unwrap_or("letter")
    }
}

#[derive(Clone, Debug)]
pub enum Item {
    Key(Rc<ExpandedKey>),
    Gap(Gap),
    Slot(Slot),
    /// Kotlin `SplitRoom`: the room between a split row's halves.
    SplitRoom,
}

impl Item {
    pub fn width(&self) -> Width {
        match self {
            Item::Key(k) => k.attrs.width.unwrap_or(Width::Units(1.0)),
            Item::Gap(g) => g.width,
            Item::Slot(s) => s.width,
            Item::SplitRoom => Width::Fill,
        }
    }

    pub fn rows(&self) -> i32 {
        match self {
            Item::Key(k) => k.attrs.rows.unwrap_or(1),
            Item::Slot(s) => s.rows,
            _ => 1,
        }
    }
}

struct SideFacts<'a> {
    env: &'a Env,
    split_side: Option<&'a str>,
}

impl Facts for SideFacts<'_> {
    fn has(&self, name: &str, values: Option<&[String]>) -> bool {
        if name == "split-side" {
            self.split_side.is_some_and(|s| values.is_none_or(|v| v.iter().any(|x| x == s)))
        } else {
            self.env.has(name, values)
        }
    }
}

fn shows(c: Option<&Condition>, facts: &dyn Facts) -> bool {
    c.is_none_or(|c| c.holds(facts))
}

/// What [rows] reads of an [Env]'s input for one layout: of two envs otherwise alike, equal answers mean equal rows.
/// Not with `marks.nine_one` set, where they read `input.field` too: the check, which asks, never sets it.
/// Whatever a binding below comes to read of the input belongs in [Asks::of].
pub struct Asks<'a>(Vec<&'a Condition>);

impl<'a> Asks<'a> {
    pub fn new(layout: &'a Layout, fragments: &'a OMap<String, Fragment>) -> Asks<'a> {
        let mut out = Vec::new();
        for part in &layout.parts {
            let rows: &[Row] = match part {
                Part::Row(r) => std::slice::from_ref(r),
                Part::Include(i) => {
                    out.extend(i.condition.as_ref());
                    oget(fragments, i.src.as_str()).map_or(&[], |f| &f.rows)
                }
            };
            for r in rows {
                out.extend(r.condition.as_ref());
                for c in &r.cells {
                    out.extend(c.condition());
                    if let Cell::Key(k) = c {
                        out.extend(k.variants.iter().map(|v| &v.condition));
                    }
                }
            }
        }
        let mut asked: Vec<&Condition> = Vec::new();
        for c in out {
            if !asked.contains(&c) {
                asked.push(c);
            }
        }
        Asks(asked)
    }

    pub fn of(&self, env: &Env) -> Vec<bool> {
        let i = &env.input;
        let bindings = [i.roots, i.hold_voice, i.ime.as_deref() == Some("english")];
        self.0.iter().map(|c| c.holds(env)).chain(bindings).collect()
    }
}

pub fn rows(
    layout: &Layout,
    fragments: &OMap<String, Fragment>,
    env: &Env,
    split_side: Option<&str>,
) -> Parsed<Vec<ExpandedRow>> {
    let mut p = Problems::new();
    let facts = SideFacts { env, split_side };
    let mut out = Vec::new();
    for part in &layout.parts {
        match part {
            Part::Row(r) => {
                if shows(r.condition.as_ref(), &facts)
                    && let Some(x) = row(r, &layout.defaults, env, &facts, &mut p)
                {
                    out.push(x);
                }
            }
            Part::Include(i) => {
                if !shows(i.condition.as_ref(), &facts) {
                    continue;
                }
                match oget(fragments, i.src.as_str()) {
                    None => p.add(i.line, format!("<include src=\"{}\">: no such fragment", i.src)),
                    Some(f) => {
                        let defaults = f.defaults.over(&layout.defaults);
                        for r in f.rows.iter().filter(|r| shows(r.condition.as_ref(), &facts)) {
                            if let Some(x) = row(r, &defaults, env, &facts, &mut p) {
                                out.push(x);
                            }
                        }
                    }
                }
            }
        }
    }
    if !env.marks.nine_one.is_empty() {
        beside_the_column(&mut out, env);
    }
    if out.is_empty() && p.is_empty() {
        p.add(0, "no row shows here");
    }
    let mut seen: Vec<&str> = Vec::new();
    for it in out.iter().flat_map(|r| r.items.iter()) {
        if let Item::Key(k) = it {
            if seen.contains(&k.key.id.as_str()) {
                p.add(k.key.line, format!("two keys \"{}\" shown here", k.key.id));
            } else {
                seen.push(&k.key.id);
            }
        }
    }
    p.result(|| out)
}

fn row(row: &Row, file_defaults: &KeyAttrs, env: &Env, facts: &dyn Facts, p: &mut Problems) -> Option<ExpandedRow> {
    let defaults = row.defaults.over(file_defaults);
    let items: Vec<Item> = row
        .cells
        .iter()
        .filter(|c| shows(c.condition(), facts))
        .map(|cell| match cell {
            Cell::Key(k) => {
                let attrs = k.attrs.over(&defaults);
                let v = k.variants.iter().find(|v| v.condition.holds(facts)).map(|v| v.attrs.over(&attrs));
                Item::Key(Rc::new(key(k, v.unwrap_or(attrs), env)))
            }
            Cell::Gap(g) => Item::Gap(g.clone()),
            Cell::Slot(s) => Item::Slot(s.clone()),
        })
        .collect();
    if items.is_empty() {
        p.add(row.line, "a row with nothing shown here");
        return None;
    }
    Some(ExpandedRow {
        height: row.height,
        indent: row.indent,
        end_indent: row.end_indent,
        split: row.split,
        items,
        line: row.line,
    })
}

fn key(key: &Key, attrs: KeyAttrs, env: &Env) -> ExpandedKey {
    let label = attrs.label.as_ref().map(|t| text(t, env));
    let alt = reading(&attrs, env);
    let a11y = match &attrs.a11y {
        Some(t) => text(t, env),
        None => spoken(
            &attrs,
            key.letters.is_some(),
            heard(&attrs, label.as_deref(), env).as_deref(),
            alt.as_deref(),
            &env.texts,
        ),
    };
    ExpandedKey {
        key: key.clone(),
        label,
        alt,
        icon: attrs.icon.as_ref().and_then(|t| icon(t, env)),
        badge: attrs.badge.as_ref().and_then(|t| icon(t, env)),
        a11y,
        alt_raw: attrs.alt.as_ref().map(written),
        attrs,
    }
}

fn beside_the_column(rows: &mut [ExpandedRow], env: &Env) {
    let column = |i: &Item| matches!(i, Item::Slot(s) if nine_one::is_column(&s.kind, s.list.as_deref(), env.input.field.as_deref()));
    if !rows.iter().flat_map(|r| &r.items).any(column) {
        return;
    }
    for item in rows.iter_mut().flat_map(|r| &mut r.items) {
        if let Item::Key(k) = item
            && shows_nine_ones_marks(&k.attrs)
        {
            let k = Rc::make_mut(k);
            let label = env.marks.nine_one.concat();
            if k.attrs.a11y.is_none() {
                k.a11y = spoken(&k.attrs, k.key.letters.is_some(), Some(&label), k.alt.as_deref(), &env.texts);
            }
            k.label = Some(label);
        }
    }
}

/// The nine keys' 1 drawn with ，。？！, not 分词 nor a layout's own label.
pub fn shows_nine_ones_marks(attrs: &KeyAttrs) -> bool {
    attrs.shortcut.as_deref() == Some(nine_one::NAME)
        && matches!(&attrs.label, Some(Text::Binding { name, arg }) if name == "punct" && arg.as_deref() == Some(",.?!"))
}

fn reading(attrs: &KeyAttrs, env: &Env) -> Option<String> {
    if let (Some(alts), Some(name)) = (&env.texts.alts, &attrs.shortcut) {
        return oget(alts, name.as_str()).filter(|s| !s.is_empty()).cloned();
    }
    attrs.alt.as_ref().map(|t| text(t, env)).filter(|s| !s.is_empty())
}

fn heard(attrs: &KeyAttrs, label: Option<&str>, env: &Env) -> Option<String> {
    // the letters: what is under them is for the eye
    if let Some(Text::Binding { name, arg: Some(a) }) = &attrs.label
        && name == SP_KEYS
    {
        return Some(a.to_uppercase());
    }
    if env.texts.letter_case == LetterCase::Shift {
        return label.map(str::to_string);
    }
    let mut e = env.clone();
    e.texts.letter_case = LetterCase::Shift;
    attrs.label.as_ref().map(|t| text(t, &e))
}

const ARG1: &str = "%1$s";
const ARG2: &str = "%2$s";
const A11Y_SPACE: &str = "a11y_key_space";

pub fn spoken(attrs: &KeyAttrs, group: bool, label: Option<&str>, alt: Option<&str>, texts: &Texts) -> String {
    if attrs.role.as_deref() == Some("space") {
        return match label.filter(|l| !l.is_empty()) {
            None => A11Y_SPACE.into(),
            Some(l) => texts.a11y_space.replace(ARG1, l),
        };
    }
    // a group's letters by code point where Kotlin's toList() takes UTF-16 units: an astral one stays whole, not two
    // lone surrogates, on purpose
    let said = label.map_or(String::new(), |l| {
        if group { l.to_uppercase().chars().map(String::from).collect::<Vec<_>>().join(" ") } else { l.to_string() }
    });
    match alt {
        None => said,
        Some(a) if said.is_empty() => a.to_string(),
        Some(a) => {
            // one pass, as Regex.replace: what is put in is not looked at again
            let t = &texts.a11y_grouped;
            let mut out = String::new();
            let mut i = 0;
            while i < t.len() {
                if t[i..].starts_with(ARG1) {
                    out.push_str(&said);
                    i += ARG1.len();
                } else if t[i..].starts_with(ARG2) {
                    out.push_str(a);
                    i += ARG2.len();
                } else {
                    let c = t[i..].chars().next().expect("a char");
                    out.push(c);
                    i += c.len_utf8();
                }
            }
            out
        }
    }
}

fn written(t: &Text) -> String {
    match t {
        Text::Literal(s) => s.clone(),
        b => b.to_string(),
    }
}

pub fn text(t: &Text, env: &Env) -> String {
    match t {
        Text::Literal(s) => s.clone(),
        Text::Binding { name, arg } => binding(name, arg.as_deref().unwrap_or(""), env),
    }
}

fn binding(name: &str, arg: &str, env: &Env) -> String {
    let texts = &env.texts;
    match name {
        "case" => cased(arg, env),
        "root" => oget(&texts.other, format!("root:{arg}").as_str())
            .filter(|s| !s.is_empty())
            .cloned()
            .unwrap_or_else(|| cased(arg, env)),
        "group" => {
            named(arg, letter_case::shown(arg, letter_case::upper(texts.letter_case, env.shift, true, false)), env)
        }
        SP_KEYS => sp_keys(arg, env),
        "alt" => texts.alts.as_ref().and_then(|a| oget(a, format!("full/{arg}").as_str()).cloned()).unwrap_or_default(),
        "punct" => arg
            .chars()
            .map(|c| oget(&texts.punctuation, c.to_string().as_str()).cloned().unwrap_or_else(|| c.to_string()))
            .collect(),
        "comma" => texts.comma.clone(),
        "period" => texts.period.clone(),
        "ime-name" => texts.ime_name.clone(),
        "return" => texts.return_label.clone(),
        "confirm" => texts.confirm.clone(),
        "back" => texts.back.clone(),
        "nine-letters" => {
            let letters = oget(&texts.nine_letters, arg).map_or("", String::as_str);
            named(letters, nine_letters(letters, env), env)
        }
        _ => oget(&texts.other, if arg.is_empty() { name.to_string() } else { format!("{name}:{arg}") }.as_str())
            .cloned()
            .unwrap_or_default(),
    }
}

fn sp_letters(letters: &str, env: &Env) -> String {
    letter_case::shown(letters, letter_case::upper(env.texts.letter_case, env.shift, true, false))
}

// its letters, then a line of what they type: initials first, each once; with no 双拼 the letters alone
fn sp_keys(letters: &str, env: &Env) -> String {
    let mut on: Vec<&str> = Vec::new();
    for c in letters.chars() {
        let hint = oget(&env.texts.other, format!("sp-hint:{c}").as_str()).map_or("", String::as_str);
        for part in hint.split(' ').filter(|p| !p.is_empty()) {
            if !on.contains(&part) {
                on.push(part);
            }
        }
    }
    let shown = sp_letters(letters, env);
    if on.is_empty() {
        return shown;
    }
    let (finals, mut parts): (Vec<&str>, Vec<&str>) =
        on.into_iter().partition(|p| p.starts_with(['a', 'e', 'i', 'o', 'u', 'v', 'ü']));
    parts.extend(finals);
    format!("{shown}\n{}", parts.join(" "))
}

fn cased(letter: &str, env: &Env) -> String {
    letter_case::shown(letter, letter_case::upper(env.texts.letter_case, env.shift, false, env.texts.keep_uppercase))
}

// the letters' names in a table under them, where its keys show names
fn named(letters: &str, shown: String, env: &Env) -> String {
    let name = |c: char| oget(&env.texts.other, format!("root:{}", c.to_ascii_lowercase()).as_str()).cloned();
    let names: String = letters.chars().filter(|_| env.input.roots).filter_map(name).collect();
    if names.is_empty() { shown } else { format!("{shown}\n{names}") }
}

fn nine_letters(letters: &str, env: &Env) -> String {
    letter_case::shown(
        letters,
        letter_case::upper(env.texts.letter_case, env.shift, env.input.ime.as_deref() != Some("english"), false),
    )
}

pub fn icon(t: &Text, env: &Env) -> Option<String> {
    match t {
        Text::Literal(s) => Some(s.clone()),
        Text::Binding { name, .. } => match name.as_str() {
            "shift-icon" => Some(
                match env.shift {
                    Shift::None => "shift",
                    Shift::Once => "shift-once",
                    Shift::Lock => "shift-locked",
                }
                .into(),
            ),
            "return-icon" => Some(env.texts.return_icon.clone()),
            "hold-badge" => env.input.hold_voice.then(|| "voice".into()),
            "lock-icon" => {
                Some(if env.states_of("lock").contains(&KeyState::Locked) { "lock" } else { "lock-open" }.into())
            }
            _ => None,
        },
    }
}
