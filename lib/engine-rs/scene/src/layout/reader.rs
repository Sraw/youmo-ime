//! Kotlin `LayoutReader`: a layout file read and checked; what depends on the environment is the engine's to check.
use super::model::*;
use crate::keys::{KeyId, scroll_defaults};
use crate::kt::{OMap, len16, oput, trim};
use crate::parsed::{Parsed, Problems};
use crate::pat;
use crate::rules::key_names;
use crate::scene_text::n;
use crate::theme::reader::newer;
use crate::xml::{self, Attributes, XmlElement, attributes};

pub const NAMESPACE: &str = "https://youmo-ime/layout/1";
const MAX_UNITS: f64 = 100.0;
const MAX_RATIO: f64 = 4.0;
const MAX_TEXT_DP: f64 = 64.0;
const DEFAULT_COLUMNS: f64 = 10.0;
pub const PADS: [&str; 1] = ["full"];
const MERGED_PADS: [&str; 6] = ["digits", "signed", "decimal", "signed-decimal", "phone", "datetime"];
const MAX_META: usize = 64;
const MAX_DESCRIPTION: usize = 200;
const LETTERS_MAX: usize = 5;
const ON_OFF: [&str; 2] = ["on", "off"];
const POPUP_FROM: [&str; 5] = ["preset", "list", "none", "nine", "group"];
pub const FAMILIES: [&str; 15] = [
    "letters",
    "luan17",
    "zhuyin",
    "nine",
    "zhuyin-nine",
    "stroke",
    "grouped",
    "number",
    "symbols",
    "handwriting",
    "emoji-search",
    "expanded-side",
    "number-row",
    "expanded-bottom",
    "wide",
];
pub const KINDS: [&str; 4] = ["letter", "function", "space", "enter"];
pub const SCROLL: &str = "scroll";
pub const SLOT_KINDS: [&str; 6] =
    ["handwriting-pad", "nine-side", "handwriting-candidates", "symbol-categories", "symbol-grid", SCROLL];
pub const NEEDED_SLOTS: [&str; 5] =
    ["handwriting-pad", "nine-side", "handwriting-candidates", "symbol-categories", "symbol-grid"];
pub const SCROLL_FAMILIES: [&str; 5] = ["letters", "grouped", "nine", "number", "wide"];
pub const MAX_SCROLLS: usize = 10;
pub const MAX_SHOW: i32 = 20;
pub const SCROLL_LOOK: &str = "function";
pub const SCROLL_FACE: Face = Face::Keep;
const ACTIONS: [&str; 5] = ["send", "long-press", "swipe-up", "swipe-down", "double-tap"];
pub const WORDS: [&str; 12] = [
    "lang",
    "ime-picker",
    "quickphrase",
    "unicode",
    "panel-back",
    "panel-lock",
    "space-long-press",
    "begin-selection-swipe",
    "delete-selection",
    "move-selection",
    "lookup",
    "newline",
];

fn ident(s: &str) -> bool {
    pat::kebab(s)
}

/// JVM `\s`.
fn space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\u{0B}' | '\u{0C}' | '\r')
}

fn non_spaces(s: &str, lo: usize, hi: usize) -> bool {
    let n = s.chars().count();
    n >= lo && n <= hi && !s.chars().any(space)
}

/// KEY_ID: `(?!view:)\S{1,32}`.
fn key_id(s: &str) -> bool {
    !s.starts_with("view:") && non_spaces(s, 1, 32)
}

/// CLASSES / LETTERS: words of [first][rest]* apart by one space.
fn words(s: &str, first: impl Fn(char) -> bool, rest: impl Fn(char) -> bool) -> bool {
    !s.is_empty()
        && s.split(' ').all(|w| {
            let mut c = w.chars();
            c.next().is_some_and(&first) && c.all(&rest)
        })
}

fn classes_ok(s: &str) -> bool {
    words(s, |c| c.is_ascii_lowercase(), |c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

fn letters_ok(s: &str) -> bool {
    let l = |c: char| c.is_ascii_lowercase() || c == ';';
    words(s, l, l)
}

fn pad_list(s: &str) -> bool {
    let l = |c: char| c.is_ascii_lowercase() || c == '-';
    words(s, l, l)
}

/// SHORTCUT: `([a-z0-9-]+/)?\S{1,32}`.
fn shortcut_ok(s: &str) -> bool {
    if non_spaces(s, 1, 32) {
        return true;
    }
    match s.split_once('/') {
        Some((p, r)) => {
            !p.is_empty()
                && p.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
                && non_spaces(r, 1, 32)
        }
        None => false,
    }
}

fn app_version(s: &str) -> bool {
    let p: Vec<&str> = s.split('.').collect();
    p.len() == 3 && p.iter().all(|x| pat::digits(x, 1, 4))
}

/// Kotlin `LayoutReader.layout(source)`.
pub fn layout(source: &str) -> Parsed<Layout> {
    match xml::parse(source, false) {
        Parsed::Failed(p) => Parsed::Failed(p),
        Parsed::Ok { value, .. } => layout_of(&value),
    }
}

/// The `<meta min-app>` of a layout, read or not, where it is newer than [app].
pub fn later_build(source: &str, app: &str) -> Option<String> {
    let Parsed::Ok { value: root, .. } = xml::parse(source, false) else { return None };
    if root.name != "keyboard" {
        return None;
    }
    root.all("meta").find_map(|m| m.get("min-app").filter(|v| newer(v, app)).map(String::from))
}

pub fn fragment(source: &str) -> Parsed<Fragment> {
    match xml::parse(source, false) {
        Parsed::Failed(p) => Parsed::Failed(p),
        Parsed::Ok { value, .. } => fragment_of(&value),
    }
}

fn namespace(a: &mut Attributes<'_>) {
    if a.string("xmlns").as_deref() != Some(NAMESPACE) {
        a.problem(format!("xmlns= must be {NAMESPACE}"));
    }
}

/// Kotlin `LayoutReader.layout(root)`: whatever goes wrong reading it is a problem of the file.
pub fn layout_of(root: &XmlElement) -> Parsed<Layout> {
    crate::parsed::safely("the layout could not be read", root.line, || read_layout(root))
}

fn read_layout(root: &XmlElement) -> Parsed<Layout> {
    let mut p = Problems::new();
    if root.name != "keyboard" {
        return Parsed::failed(root.line, format!("the root is <{}>, not <keyboard>", root.name));
    }
    let (id, name, family, columns, on_split, preview, popups, based_on, pads) = {
        let mut a = Attributes::new(root, &mut p);
        namespace(&mut a);
        let id = a.required("id");
        if let Some(i) = id.as_ref().filter(|i| !ident(i)) {
            a.problem(format!("id=\"{i}\" is not a board name"));
        }
        let name = a.required("name");
        let family = a.required("family");
        if let Some(f) = family.as_ref().filter(|f| !FAMILIES.contains(&f.as_str())) {
            a.problem(format!("family=\"{f}\" is not one of {}", FAMILIES.join("|")));
        }
        let columns = a.decimal("columns", 0.0, MAX_UNITS, false).unwrap_or(DEFAULT_COLUMNS);
        a.one_of("arrange", &["rows"]);
        let on_split = match a.one_of("on-split", &["split", "side", "none"]).as_deref() {
            Some("split") => OnSplit::Split,
            Some("none") => OnSplit::None,
            _ => OnSplit::Side,
        };
        let preview = a.one_of("preview", &ON_OFF).as_deref() != Some("off");
        let popups = a.one_of("popups", &ON_OFF).as_deref() != Some("off");
        let based_on = a.matching("based-on", ident, "a board's id");
        let pads = pads(&mut a, family.as_deref());
        a.done();
        (id, name, family, columns, on_split, preview, popups, based_on, pads)
    };
    let meta = meta(root, &mut p);
    let defaults = defaults(root, &mut p);
    let mut parts = Vec::new();
    for child in root.children.iter().filter(|c| c.name != "defaults" && c.name != "meta") {
        match child.name.as_str() {
            "row" => parts.push(Part::Row(row(child, &mut p))),
            "include" => parts.push(Part::Include(include(child, &mut p))),
            _ => p.add(child.line, format!("<{}> is not allowed in <keyboard>", child.name)),
        }
    }
    if parts.is_empty() {
        p.add(root.line, "<keyboard> has no rows");
    }
    let rows: Vec<&Row> = parts.iter().filter_map(|x| if let Part::Row(r) = x { Some(r) } else { None }).collect();
    check_keys(&rows, &mut p);
    scrolls(family.as_deref(), &rows, &mut p);
    if on_split == OnSplit::Split {
        split_sides(&rows, &mut p);
    }
    let named = composed_named(family.as_deref(), parts, &mut p);
    p.result(|| Layout {
        id: id.unwrap_or_default(),
        name: name.unwrap_or_default(),
        family: family.unwrap_or_default(),
        columns,
        on_split,
        defaults,
        parts: named,
        preview,
        popups,
        based_on,
        meta,
        pads,
    })
}

fn pads(a: &mut Attributes<'_>, family: Option<&str>) -> Option<Vec<String>> {
    let pads: Vec<String> = a
        .matching("pads", pad_list, &format!("number pads apart by a space ({})", PADS.join(" ")))?
        .split(' ')
        .map(str::to_string)
        .collect();
    for it in pads.iter().filter(|x| !PADS.contains(&x.as_str()) && !MERGED_PADS.contains(&x.as_str())) {
        a.problem(format!("pads=: \"{it}\" is not one of {}", PADS.join("|")));
    }
    let mut d = pads.clone();
    d.sort();
    d.dedup();
    if d.len() != pads.len() {
        a.problem("pads= names a pad twice");
    }
    if family.is_some_and(|f| f != "number") {
        a.problem("pads= is a number board's");
    }
    for it in pads.iter().filter(|x| MERGED_PADS.contains(&x.as_str())) {
        a.warn(format!("pads=: \"{it}\" is the full pad now: such a field has it"));
    }
    let mut out: Vec<String> = Vec::new();
    for x in pads {
        let x = if MERGED_PADS.contains(&x.as_str()) { "full".to_string() } else { x };
        if !out.contains(&x) {
            out.push(x);
        }
    }
    Some(out)
}

/// A nine key's or 注音九键 group's long press is made by its name alone.
fn composed_named(family: Option<&str>, parts: Vec<Part>, p: &mut Problems) -> Vec<Part> {
    if family != Some("nine") && family != Some("zhuyin-nine") {
        return parts;
    }
    let written: Vec<String> = parts
        .iter()
        .filter_map(|x| if let Part::Row(r) = x { Some(r) } else { None })
        .flat_map(|r| r.cells.iter().filter_map(|c| if let Cell::Key(k) = c { k.attrs.shortcut.clone() } else { None }))
        .collect();
    let mut group = 0;
    let mut name = |k: &Key| -> Option<String> {
        match k.popup.as_ref().map(|x| x.from.as_str()) {
            Some("nine") => {
                let c: Vec<char> = k.id.chars().collect();
                (family == Some("nine") && len16(&k.id) == 1 && ('1'..='9').contains(&c[0]))
                    .then(|| format!("t9/{}", k.id))
            }
            Some("group") => {
                if family == Some("zhuyin-nine") && k.letters.is_none() {
                    group += 1;
                    Some(format!("zy9/{group}"))
                } else {
                    None
                }
            }
            _ => None,
        }
    };
    parts
        .into_iter()
        .map(|part| {
            let Part::Row(r) = part else { return part };
            let cells = r
                .cells
                .iter()
                .map(|c| {
                    let Cell::Key(k) = c else { return c.clone() };
                    let nm = name(k);
                    match nm {
                        None => c.clone(),
                        Some(_) if k.attrs.shortcut.is_some() => c.clone(),
                        Some(nm) if written.contains(&nm) => {
                            p.warn(k.line, format!("key {}: {nm} is another key's shortcut=, left unnamed", k.id));
                            c.clone()
                        }
                        Some(nm) => Cell::Key(k.named(&nm)),
                    }
                })
                .collect();
            Part::Row(r.with_cells(cells))
        })
        .collect()
}

pub fn fragment_of(root: &XmlElement) -> Parsed<Fragment> {
    crate::parsed::safely("the fragment could not be read", root.line, || read_fragment(root))
}

fn read_fragment(root: &XmlElement) -> Parsed<Fragment> {
    let mut p = Problems::new();
    if root.name != "fragment" {
        return Parsed::failed(root.line, format!("the root is <{}>, not <fragment>", root.name));
    }
    let id = {
        let mut a = Attributes::new(root, &mut p);
        namespace(&mut a);
        let id = a.matching("id", ident, "a name").or_else(|| a.required("id"));
        a.done();
        id
    };
    let defaults = defaults(root, &mut p);
    let mut rows = Vec::new();
    for child in root.children.iter().filter(|c| c.name != "defaults") {
        if child.name == "row" {
            rows.push(row(child, &mut p));
        } else {
            p.add(child.line, format!("<{}> is not allowed in <fragment>", child.name));
        }
    }
    if rows.is_empty() {
        p.add(root.line, "<fragment> has no rows");
    }
    // its board's family and count of them are not known here
    for c in rows.iter().flat_map(|r| r.cells.iter()) {
        if let Cell::Slot(s) = c
            && s.kind == SCROLL
        {
            p.add(s.line, "a scroll slot goes in a board's own rows, not a fragment");
        }
    }
    let refs: Vec<&Row> = rows.iter().collect();
    check_keys(&refs, &mut p);
    p.result(|| Fragment { id: id.unwrap_or_default(), defaults, rows })
}

// the app draws a column on these boards only; a split row's halves want keys, and a column is none
fn scrolls(family: Option<&str>, rows: &[&Row], p: &mut Problems) {
    let scrolls: Vec<(&Row, &Slot)> = rows
        .iter()
        .flat_map(|r| {
            r.cells
                .iter()
                .filter_map(move |c| if let Cell::Slot(s) = c { (s.kind == SCROLL).then_some((*r, s)) } else { None })
        })
        .collect();
    if scrolls.len() > MAX_SCROLLS {
        p.add(scrolls[MAX_SCROLLS].1.line, format!("more than {MAX_SCROLLS} scroll slots"));
    }
    if let Some(f) = family
        && !SCROLL_FAMILIES.contains(&f)
        && !scrolls.is_empty()
    {
        p.add(scrolls[0].1.line, format!("a scroll slot is for {} boards, not {f}", SCROLL_FAMILIES.join("|")));
    }
    for (r, s) in &scrolls {
        if r.split == RowSplit::Halves {
            p.add(s.line, "a scroll slot cannot be in a row split in halves");
        }
    }
}

// the engine checks those shown are unique (Expand)
fn check_keys(rows: &[&Row], p: &mut Problems) {
    let mut groups: OMap<String, Vec<(i32, bool)>> = Vec::new();
    for r in rows {
        for c in &r.cells {
            let Some(id) = c.id() else { continue };
            let conditional = c.condition().is_some() || r.condition.is_some();
            match groups.iter_mut().find(|(k, _)| k == id) {
                Some(g) => g.1.push((c.line(), conditional)),
                None => groups.push((id.to_string(), vec![(c.line(), conditional)])),
            }
        }
    }
    for (id, cells) in groups {
        if cells.len() > 1 && cells.iter().any(|c| !c.1) {
            p.add(cells[1].0, format!("the id \"{id}\" is used twice"));
        }
    }
}

fn meta(parent: &XmlElement, p: &mut Problems) -> Option<LayoutMeta> {
    let all: Vec<&XmlElement> = parent.all("meta").collect();
    if all.len() > 1 {
        p.add(all[1].line, "<meta> given twice");
    }
    let el = *all.first()?;
    if !std::ptr::eq(&parent.children[0], el) {
        p.add(el.line, "<meta> must come first");
    }
    let meta = {
        let mut a = Attributes::new(el, p);
        let text = |a: &mut Attributes<'_>, name: &str, max: usize| {
            a.value(name, &format!("1–{max} characters"), |v| {
                (!trim(v).is_empty() && len16(v) <= max).then(|| v.to_string())
            })
        };
        let m = LayoutMeta {
            author: text(&mut a, "author", MAX_META),
            version: text(&mut a, "version", MAX_META),
            license: text(&mut a, "license", MAX_META),
            min_app: a.matching("min-app", app_version, "a version like 0.6.1"),
            description: text(&mut a, "description", MAX_DESCRIPTION),
        };
        a.done();
        m
    };
    no_children(el, p);
    Some(meta)
}

// one split in halves is on both sides, which no row can be yet
fn split_sides(rows: &[&Row], p: &mut Problems) {
    let asks =
        |c: Option<&Condition>| c.is_some_and(|c| c.any_of.iter().any(|g| g.iter().any(|t| t.name == "split-side")));
    let mut lines: Vec<i32> = rows.iter().filter(|r| asks(r.condition.as_ref())).map(|r| r.line).collect();
    for r in rows {
        for c in &r.cells {
            let variant = matches!(c, Cell::Key(k) if k.variants.iter().any(|v| asks(Some(&v.condition))));
            if asks(c.condition()) || variant {
                lines.push(c.line());
            }
        }
    }
    for l in lines {
        p.add(l, "split-side on a board split in halves (on-split=\"split\") is not supported yet");
    }
}

fn defaults(parent: &XmlElement, p: &mut Problems) -> KeyAttrs {
    let all: Vec<&XmlElement> = parent.all("defaults").collect();
    if all.len() > 1 {
        p.add(all[1].line, "<defaults> given twice");
    }
    if !all.is_empty() && !parent.children.iter().find(|c| c.name != "meta").is_some_and(|c| std::ptr::eq(c, all[0])) {
        p.add(all[0].line, "<defaults> must come first");
    }
    let Some(d) = all.first() else { return KeyAttrs::default() };
    let mut a = Attributes::new(d, p);
    let mut attrs = look(&mut a);
    attrs.width = width(&mut a);
    a.done();
    attrs
}

fn row(el: &XmlElement, p: &mut Problems) -> Row {
    let (id, indent, end_indent, height, condition, split) = {
        let mut a = Attributes::new(el, p);
        let id = a.matching("id", ident, "a name");
        let indent = a.decimal("indent", 0.0, MAX_UNITS, true).unwrap_or(0.0);
        let end_indent = a.decimal("end-indent", 0.0, MAX_UNITS, true).unwrap_or(0.0);
        let height = a.decimal("height", 0.0, MAX_RATIO, false).unwrap_or(1.0);
        let condition = condition(&mut a);
        let split = if a.one_of("split", &["halves", "scale"]).as_deref() == Some("halves") {
            RowSplit::Halves
        } else {
            RowSplit::Scale
        };
        a.done();
        (id, indent, end_indent, height, condition, split)
    };
    let defaults = defaults(el, p);
    let mut cells = Vec::new();
    for child in el.children.iter().filter(|c| c.name != "defaults") {
        match child.name.as_str() {
            "key" => cells.push(Cell::Key(key(child, p))),
            "gap" => cells.push(Cell::Gap(gap(child, p))),
            "slot" => cells.push(Cell::Slot(slot(child, p))),
            _ => p.add(child.line, format!("<{}> is not allowed in <row>", child.name)),
        }
    }
    if cells.is_empty() {
        p.add(el.line, "<row> has no keys");
    }
    Row { id, indent, end_indent, height, condition, split, defaults, cells, line: el.line }
}

fn include(el: &XmlElement, p: &mut Problems) -> Include {
    let mut a = Attributes::new(el, p);
    let src = a.matching("src", ident, "a fragment's id").or_else(|| a.required("src"));
    let condition = condition(&mut a);
    a.done();
    Include { src: src.unwrap_or_default(), condition, line: el.line }
}

fn gap(el: &XmlElement, p: &mut Problems) -> Gap {
    let g = {
        let mut a = Attributes::new(el, p);
        let id = a.matching("id", ident, "a name");
        let w = width(&mut a).unwrap_or(Width::Units(1.0));
        let c = condition(&mut a);
        // a 0.6.0 file's look still reads, a pack's layout kept as it was
        a.one_of("look", &KINDS);
        classes(&mut a);
        a.done();
        Gap { id, width: w, condition: c, line: el.line }
    };
    no_children(el, p);
    g
}

fn slot(el: &XmlElement, p: &mut Problems) -> Slot {
    let s = {
        let mut a = Attributes::new(el, p);
        let kind = a.one_of("kind", &SLOT_KINDS).or_else(|| a.required("kind"));
        let scroll = kind.as_deref() == Some(SCROLL);
        let merged = a.string("list").filter(|l| scroll_defaults::MERGED.contains(&l.as_str()));
        let list = if let Some(m) = merged {
            a.warn(format!("list=: \"{m}\" is the number pad's list now: such a field has that pad"));
            Some(scroll_defaults::NUMBER.to_string())
        } else {
            a.one_of("list", &scroll_defaults::IDS)
        };
        let direction = a.value("direction", "vertical|horizontal", |raw| match raw {
            "vertical" => Some(Direction::Vertical),
            "horizontal" => Some(Direction::Horizontal),
            _ => None,
        });
        let show = a.value("show", &format!("1–{MAX_SHOW}"), |raw| {
            raw.parse::<i32>().ok().filter(|v| (1..=MAX_SHOW).contains(v) && raw == v.to_string())
        });
        if scroll && list.is_none() && a.string("list").is_none() {
            a.problem("list= is required on a scroll slot");
        }
        if !scroll {
            for it in ["list", "direction", "show"] {
                if a.string(it).is_some() {
                    a.problem(format!("{it}= is a scroll slot's"));
                }
            }
        }
        let id = a.matching("id", ident, "a name");
        let w = width(&mut a).unwrap_or(Width::Units(1.0));
        let rows = a.positive_int("rows").unwrap_or(1);
        let face = face(&mut a).unwrap_or(if scroll { SCROLL_FACE } else { Face::Default });
        let look = a.one_of("look", &KINDS).or_else(|| scroll.then(|| SCROLL_LOOK.to_string()));
        let classes = classes(&mut a).unwrap_or_default();
        let condition = condition(&mut a);
        let s = Slot {
            id,
            kind: kind.unwrap_or_default(),
            width: w,
            rows,
            face,
            look,
            classes,
            condition,
            line: el.line,
            list: list.filter(|_| scroll),
            direction: direction.unwrap_or(Direction::Vertical),
            show: show.unwrap_or(DEFAULT_SHOW),
        };
        a.done();
        s
    };
    no_children(el, p);
    s
}

fn no_children(el: &XmlElement, p: &mut Problems) {
    for c in &el.children {
        p.add(c.line, format!("<{}> is not allowed in <{}>", c.name, el.name));
    }
}

fn classes(a: &mut Attributes<'_>) -> Option<Vec<String>> {
    a.matching("class", classes_ok, "class names").map(|s| s.split(' ').map(str::to_string).collect())
}

fn key(el: &XmlElement, p: &mut Problems) -> Key {
    let (id, condition, attrs, letters, lean) = {
        let mut a = Attributes::new(el, p);
        let id = a
            .matching("id", key_id, "a key id (1–32 characters, no spaces, not starting view:)")
            .or_else(|| a.required("id"));
        let condition = condition(&mut a);
        let mut attrs = look(&mut a);
        attrs.width = width(&mut a);
        attrs.rows = a.positive_int("rows");
        let letters = a
            .matching("letters", letters_ok, "a group's letters (a–z and ;, rows apart by a space)")
            .map(|s| Letters::of(&s));
        let lean = a.one_of("lean", &ON_OFF).map(|s| s == "on");
        a.done();
        if let Some(l) = &letters {
            let g = l.group();
            if len16(&g) > LETTERS_MAX {
                a.problem(format!("letters=\"{l}\" has more than {LETTERS_MAX} letters"));
            }
            let mut s: Vec<char> = g.chars().collect();
            s.sort_unstable();
            s.dedup();
            if s.len() != g.chars().count() {
                a.problem(format!("letters=\"{l}\" has a letter twice"));
            }
        }
        if lean.is_some() && letters.is_none() {
            a.problem("lean= is a group key's (letters=)");
        }
        if attrs.icon.is_some() && attrs.label.is_none() && attrs.a11y.is_none() {
            a.problem("an icon key needs a11y= (what a screen reader says)");
        }
        (id, condition, attrs, letters, lean)
    };
    let mut popup_ = None;
    let mut menu_ = Vec::new();
    let mut variants = Vec::new();
    for child in &el.children {
        match child.name.as_str() {
            "popup" => popup_ = Some(popup(child, p)),
            "menu" => menu_ = menu(child, p),
            "variant" => {
                if let Some(v) = variant(child, p) {
                    variants.push(v);
                }
            }
            _ => p.add(child.line, format!("<{}> is not allowed in <key>", child.name)),
        }
    }
    Key {
        id: id.unwrap_or_default(),
        condition,
        attrs,
        popup: popup_,
        menu: menu_,
        line: el.line,
        variants,
        letters,
        lean,
        place: None,
    }
}

fn variant(el: &XmlElement, p: &mut Problems) -> Option<Variant> {
    let v = {
        let mut a = Attributes::new(el, p);
        let c = condition(&mut a);
        if c.is_none() {
            a.required("when");
        }
        let attrs = look(&mut a);
        a.done();
        c.map(|condition| Variant { condition, attrs, line: el.line })
    };
    no_children(el, p);
    v
}

fn popup(el: &XmlElement, p: &mut Problems) -> Popup {
    let (from, preset, options) = {
        let mut a = Attributes::new(el, p);
        let from = a.one_of("from", &POPUP_FROM).unwrap_or_else(|| "preset".into());
        let preset = a.matching("preset", key_id, "a key's preset (a key id)");
        let mut options: OMap<String, String> = Vec::new();
        let boolean = |s: &str| matches!(s, "true" | "false" | "1" | "0");
        let count = |s: &str| pat::digits(s, 1, 3);
        let short = |s: &str| (1..=16).contains(&s.chars().count()) && s.chars().all(pat::dot);
        #[allow(clippy::type_complexity)]
        let opts: [(&str, &dyn Fn(&str) -> bool); 6] = [
            ("transform-punctuation", &boolean),
            ("symbols-from", &count),
            ("as-is", &boolean),
            ("in-row", &count),
            ("preview", &short),
            ("preview-alt", &short),
        ];
        for (name, f) in opts {
            if let Some(v) = a.matching(name, f, &format!("a value of {name}")) {
                oput(&mut options, name.to_string(), v);
            }
        }
        a.done();
        if preset.is_some() && from != "preset" {
            a.problem("preset= is only for from=\"preset\"");
        }
        (from, preset, options)
    };
    let mut items = Vec::new();
    for item in &el.children {
        if item.name != "item" {
            p.add(item.line, format!("<{}> is not allowed in <popup>", item.name));
            continue;
        }
        let mut ia = Attributes::new(item, p);
        let text = ia.required("text");
        let send = if retired(&mut ia, "send") { None } else { ia.value("send", "an action", action) };
        ia.done();
        if let Some(t) = text {
            items.push((t, send));
        }
    }
    if from == "list" && items.is_empty() {
        p.add(el.line, "<popup>: from=\"list\" with no items");
    }
    if from != "list" && !items.is_empty() {
        p.add(el.line, "<popup>: items are only for from=\"list\"");
    }
    Popup { from, preset, items, options }
}

fn menu(el: &XmlElement, p: &mut Problems) -> Vec<MenuItem> {
    Attributes::new(el, p).done();
    let mut gone = false;
    let mut items = Vec::new();
    for item in &el.children {
        if item.name != "item" {
            p.add(item.line, format!("<{}> is not allowed in <menu>", item.name));
            continue;
        }
        let mut a = Attributes::new(item, p);
        let label = a.required("label");
        let icon = a.matching("icon", ident, "an icon name");
        let act = if retired(&mut a, "do") {
            gone = true;
            None
        } else {
            a.value("do", "an action", action).or_else(|| a.required("do"))
        };
        a.done();
        if let (Some(label), Some(action)) = (label, act) {
            items.push(MenuItem { label, icon, action });
        }
    }
    // a menu of 0.6.0's 注 items alone is none, each item warned of: still read
    if items.is_empty() && !gone {
        p.add(el.line, "<menu> has no items");
    }
    items
}

fn condition(a: &mut Attributes<'_>) -> Option<Condition> {
    let raw = a.string("when")?;
    match Condition::parse(&raw) {
        Parsed::Ok { value: cond, .. } => {
            let mut seen: Vec<&str> = Vec::new();
            for t in cond.any_of.iter().flatten().filter(|t| t.name == "pad") {
                for v in t.values.iter().flatten() {
                    if MERGED_PADS.contains(&v.as_str()) && !seen.contains(&v.as_str()) {
                        seen.push(v);
                    }
                }
            }
            for it in seen {
                a.warn(format!(
                    "when=: pad={it} is no pad now: its fields have the full one, so pad={it} holds nowhere"
                ));
            }
            Some(cond)
        }
        Parsed::Failed(problems) => {
            for pr in problems {
                a.problem(pr.message);
            }
            None
        }
    }
}

fn width(a: &mut Attributes<'_>) -> Option<Width> {
    a.value("width", &format!("a width (0–{} or fill)", n(MAX_UNITS)), |raw| {
        if raw == "fill" {
            Some(Width::Fill)
        } else {
            attributes::decimal(raw).filter(|v| (0.0..=MAX_UNITS).contains(v)).map(Width::Units)
        }
    })
}

fn face(a: &mut Attributes<'_>) -> Option<Face> {
    a.value("face", "default|keep|none|special", |raw| Face::ALL.into_iter().find(|f| f.xml() == raw))
}

fn look(a: &mut Attributes<'_>) -> KeyAttrs {
    let label = a.value("label", "text or one binding", text);
    let alt = a.value("alt", "text or one binding ({punct:} of one character)", one_mark);
    let icon_ = a.value("icon", "an icon name or binding", icon);
    let kind = a.one_of("kind", &KINDS);
    let role = if retired(a, "role") { None } else { a.one_of("role", &key_names::ROLES) };
    let classes = classes(a);
    let text_size = a.decimal("text-size", 0.0, MAX_TEXT_DP, false);
    let compact_text_scale = a.decimal("compact-text-scale", 0.0, MAX_RATIO, false);
    let bold = a.one_of("text-style", &["normal", "bold"]).map(|s| s == "bold");
    let face = face(a);
    let margin = a.boolean("margin");
    let a11y = a.value("a11y", "text or one binding ({punct:} of one character)", one_mark);
    let sound = a.one_of("sound", &["standard", "space", "delete", "return"]);
    let badge = a.value("badge", "an icon name or binding", icon);
    let mut actions: OMap<String, String> = Vec::new();
    for name in ACTIONS {
        if retired(a, name) {
            continue;
        }
        if let Some(v) = a.value(name, "an action", action) {
            oput(&mut actions, name.to_string(), v);
        }
    }
    if let Some(v) = a.one_of("swipe-axis", &["vertical", "both"]) {
        oput(&mut actions, "swipe-axis".into(), v);
    }
    if let Some(v) = a.boolean("repeat") {
        oput(&mut actions, "repeat".into(), v.to_string());
    }
    if let Some(v) = a.one_of("preview", &ON_OFF) {
        oput(&mut actions, "preview".into(), v);
    }
    // a function key's `comma` is `fn/comma`, as the settings store it
    let shortcut = a.matching("shortcut", shortcut_ok, "a shortcut name").map(|s| KeyId::of(&s).0);
    let mark = a.boolean("mark");
    let split_after = a.one_of("split", &["after"]).map(|_| true);
    KeyAttrs {
        width: None,
        rows: None,
        label,
        alt,
        icon: icon_,
        kind,
        role,
        classes,
        text_size,
        compact_text_scale,
        bold,
        face,
        margin,
        a11y,
        sound,
        badge,
        actions,
        shortcut,
        mark,
        split_after,
    }
}

/// Kotlin `LayoutReader.text`.
pub fn text(raw: &str) -> Option<Text> {
    if !raw.contains(['{', '}']) {
        return Some(Text::Literal(raw.to_string()));
    }
    binding(raw).filter(|b| matches!(b, Text::Binding { name, .. } if !text::ICONS.contains(&name.as_str())))
}

// a run of {punct:} is the face's alone: older readers took one; {sp-keys:} is two lines
fn one_mark(raw: &str) -> Option<Text> {
    text(raw).filter(
        |t| !matches!(t, Text::Binding { name, arg } if name == text::SP_KEYS || name == text::PUNCT && arg.as_deref().map_or(0, len16) > 1),
    )
}

fn binding(raw: &str) -> Option<Text> {
    let body = raw.strip_prefix('{')?.strip_suffix('}')?;
    let (name, arg) = match body.split_once(':') {
        Some((n, a)) => (n, Some(a)),
        None => (body, None),
    };
    if name.is_empty() || !name.bytes().all(|b| b.is_ascii_lowercase() || b == b'-') {
        return None;
    }
    if arg.is_some_and(|a| a.contains(['{', '}'])) {
        return None;
    }
    let arg = arg.filter(|a| !a.is_empty());
    let ok = match arg {
        None => text::PLAIN.contains(&name) || text::ICONS.contains(&name),
        // basic plane alone: 1 to 4 counted alike on the JVM (code points) and JS (UTF-16 units)
        Some(a) if name == text::PUNCT => {
            let n = a.chars().count();
            (1..=4).contains(&n) && !a.chars().any(|c| space(c) || c == '{' || c == '}' || (c as u32) > 0xFFFF)
        }
        Some(a) if name == text::GROUP => {
            (1..=2).contains(&a.len()) && a.bytes().all(|b| b.is_ascii_lowercase() || b == b';')
        }
        Some(a) if name == text::SP_KEYS => {
            (1..=8).contains(&a.len()) && a.bytes().all(|b| b.is_ascii_lowercase() || b == b';')
        }
        Some(a) if text::WITH_LETTER.contains(&name) => {
            let mut c = a.chars();
            c.next().is_some_and(|c| c.is_ascii_lowercase() || ";,./'?!~-".contains(c)) && c.next().is_none()
        }
        Some(a) if text::WITH_NUMBER.contains(&name) => pat::digits(a, 1, 2),
        _ => false,
    };
    ok.then(|| Text::Binding { name: name.to_string(), arg: arg.map(str::to_string) })
}

fn icon(raw: &str) -> Option<Text> {
    if ident(raw) {
        return Some(Text::Literal(raw.to_string()));
    }
    binding(raw).filter(|b| matches!(b, Text::Binding { name, .. } if text::ICONS.contains(&name.as_str())))
}

/// A layout written for 0.6.0's handwriting keyboard's 注 still reads, with a warning, that attribute nothing.
fn retired(a: &mut Attributes<'_>, name: &str) -> bool {
    let Some(raw) = a.string(name) else { return false };
    if raw != "reading" && (name == "role" || !raw.starts_with("reading:")) {
        return false;
    }
    a.warn(format!("{name}=\"{raw}\" does nothing: 0.6.0's handwriting keyboard's 注 is gone with it"));
    true
}

const ACTION_WORDS: [&str; 21] = [
    "zhuyin-slot",
    "zhuyin",
    "tone-1",
    "tone-2",
    "tone-3",
    "tone-4",
    "tone-5",
    "page-up",
    "page-down",
    "stroke-any",
    "stroke-split",
    "stroke-clear",
    "stroke-zero",
    "stroke-h",
    "stroke-s",
    "stroke-p",
    "stroke-n",
    "stroke-z",
    "filter-singles",
    "filter-kind",
    "filter-clear",
];

/// Kotlin `LayoutReader.action`.
pub fn action(raw: &str) -> Option<String> {
    let name_chars = |s: &str| s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'.' || b == b'-');
    let mut chars = raw.chars();
    let one = chars.next().is_some_and(|c| !space(c)) && chars.next().is_none();
    let ok = one
        || ["sym:", "picker:", "shortcut:"].iter().any(|p| raw.strip_prefix(p).is_some_and(name_chars))
        || raw.strip_prefix("layout:").is_some_and(|s| !s.is_empty() && name_chars(s))
        || raw == "emoji-search:on"
        || raw == "emoji-search:off"
        || raw.strip_prefix("action:").is_some_and(|s| ACTION_WORDS.contains(&s))
        || raw.strip_prefix("commit:").is_some_and(pat::dots)
        || raw.strip_prefix("code:U+").is_some_and(|s| {
            (4..=6).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_digit() || (b'A'..=b'F').contains(&b))
        })
        || raw.strip_prefix("keypad:").is_some_and(|s| s.len() == 1 && s.as_bytes()[0].is_ascii_digit())
        || raw == "caps"
        || raw == "caps:lock"
        || WORDS.contains(&raw);
    (ok && (!raw.starts_with("code:") || code_point(raw).is_some())).then(|| raw.to_string())
}

/// A half of a surrogate pair is no character to send.
pub fn code_point(raw: &str) -> Option<u32> {
    let s = raw.strip_prefix("code:").unwrap_or(raw);
    let d = s.strip_prefix("U+").filter(|_| (6..=8).contains(&len16(s)))?;
    if !d.bytes().all(|b| b.is_ascii_digit() || (b'A'..=b'F').contains(&b)) {
        return None;
    }
    let v = u32::from_str_radix(d, 16).ok()?;
    (v <= 0x10FFFF && !(0xD800..=0xDFFF).contains(&v)).then_some(v)
}
