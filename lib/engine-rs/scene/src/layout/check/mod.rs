//! Kotlin `LayoutCheck` (with its file's `Sight`, `heldData`, `hiddenNames`, `appKeys`): whether a `.layout` may be
//! imported or saved, one check shared by the app and the layout maker; not strict (a pack's converted layout), only what
//! the old app refused is an error.
use super::key_data::{self, Mode};
use super::lacks;
use super::model::*;
use super::pack_layouts;
use super::reader;
use super::scaled_rows;
use super::table_keys;
use crate::keys::key_defaults::NodeFacts;
use crate::keys::{KeyId, default_marks};
use crate::kt::{OMap, len16, oget, oput};
use crate::theme::blank_keys;
use crate::theme::model::Theme;
use crate::theme::reader::newer;
use crate::xml::{self, XmlElement};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::fmt;
use std::rc::Rc;

mod features;
mod scenes;
mod sight;
mod sources;

pub use features::*;
pub use scenes::*;
use sight::{SUPPLEMENTARY, hidden_code};
pub use sight::{hidden, plain};
pub use sources::*;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Finding {
    pub line: i32,
    pub key: String,
    pub args: Vec<String>,
}

impl Finding {
    pub fn new(line: i32, key: &str, args: Vec<String>) -> Finding {
        Finding { line, key: key.to_string(), args }
    }
}

impl fmt::Display for Finding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.line > 0 {
            write!(f, "line {}: ", self.line)?;
        }
        f.write_str(&self.key)?;
        self.args.iter().try_for_each(|a| write!(f, " [{a}]"))
    }
}

fn found(line: i32, key: &str, args: &[&str]) -> Finding {
    Finding::new(line, key, args.iter().map(|a| a.to_string()).collect())
}

/// What [check] found; `commits` lists only `commit:` texts the base's same-id keys do not type (the import shows what is new).
#[derive(Clone, Debug)]
pub struct Report {
    pub errors: Vec<Finding>,
    pub warnings: Vec<Finding>,
    pub family: Option<String>,
    pub ims: Vec<String>,
    /// [table_keys::of].
    pub tables: Vec<(&'static str, String)>,
    pub pads: Vec<String>,
    pub commits: Vec<String>,
    pub min_app: String,
}

impl Report {
    pub fn ok(&self) -> bool {
        self.errors.is_empty()
    }
}

/// Every [Finding] key: the app's strings and the page's table must word each (LayoutCheckTest enforces it).
pub const KEYS: [&str; 43] = [
    // errors
    "read",
    "newer",
    "id-length",
    "id-built-in",
    "id-prefix",
    "name-length",
    "family",
    "based-on",
    "too-big",
    "too-many-keys",
    "commit-long",
    "too-many-commits",
    "label-long",
    "include",
    "layout-target",
    "base",
    "scene",
    "name-no-slash",
    "name-prefix",
    "groups",
    "hidden-chars",
    "command",
    // warnings
    "lacks",
    "blank",
    "pad-letters",
    "no-way",
    "narrow",
    "commits",
    "theme-blank",
    "unnamed",
    "gestures",
    "held-letters",
    "held-popups",
    "gap-look",
    "pad-lacks",
    "bottom-left",
    "split-scaled",
    "scroll-tight",
    "backspace-top",
    "expanded-bottom",
    "table-none",
    "table-some",
    ROW_WIDE,
];

pub const MAX_ID: usize = 32;
pub const MAX_NAME: usize = 24;
pub const MAX_KEYS: usize = 300;
pub const MAX_COMMIT: usize = 64;
pub const MAX_COMMITS: usize = 300;
pub const MAX_LABEL: usize = 16;

/// Builds every scene the layout is shown in (tens of ms on a phone): call it off the main thread.
pub fn check(text: &str, sources: &Sources, app_version: &str, theme: Option<&Rc<Theme>>, strict: bool) -> Report {
    let mut errors: Vec<Finding> = Vec::new();
    let mut warnings: Vec<Finding> = Vec::new();
    let source = text.strip_prefix(BOM).unwrap_or(text);
    let Some(layout) = read(text, app_version, &mut errors) else {
        return Report {
            errors,
            warnings,
            family: None,
            ims: Vec::new(),
            tables: Vec::new(),
            pads: Vec::new(),
            commits: Vec::new(),
            min_app: BASE_VERSION.into(),
        };
    };
    let layout = &layout;
    let mut min_app = min_app(layout);
    // read off the file, not its layout
    if text.len() > OLD_BYTES
        && let Some(v) = feature("limits-081").filter(|v| newer(v, &min_app))
    {
        min_app = v.into();
    }
    let pads: Vec<String> =
        if layout.family == "number" { layout.pads.clone().unwrap_or_else(|| vec!["full".into()]) } else { Vec::new() };
    if let Some(m) = layout.meta.as_ref().and_then(|m| m.min_app.as_ref())
        && newer(m, app_version)
    {
        errors.push(found(0, "newer", &[m]));
    }
    let new_rule = |f: Finding, errors: &mut Vec<Finding>, warnings: &mut Vec<Finding>| {
        if strict { errors.push(f) } else { warnings.push(f) }
    };
    for f in identity(layout, sources).into_iter().chain(limits(layout)) {
        new_rule(f, &mut errors, &mut warnings);
    }
    let fragments = includes(layout, sources, &mut errors);
    if errors.iter().any(|e| STOPS.contains(&e.key.as_str())) {
        return Report {
            errors,
            warnings,
            family: Some(layout.family.clone()),
            ims: Vec::new(),
            tables: Vec::new(),
            pads,
            commits: Vec::new(),
            min_app,
        };
    }
    for f in targets(layout) {
        new_rule(f, &mut errors, &mut warnings);
    }
    let base = held(layout, sources, strict, &mut errors);
    let base_frags = base.map(|b| base_fragments(b, sources));
    let mut ruled = names(layout, sources);
    ruled.extend(hidden_names(layout));
    ruled.extend(group_shape(layout, &fragments));
    ruled.extend(typed_hidden(layout));
    if let (Some(b), Some(bf)) = (base, &base_frags) {
        ruled.extend(commands(layout, b, bf, sources));
    }
    for f in ruled {
        new_rule(f, &mut errors, &mut warnings);
    }
    let ims = ims(layout, &fragments, sources);
    let all = scenes(layout, &ims, &pads);
    let shown = shown(layout, &fragments, &all);
    for f in shown.errors {
        new_rule(f, &mut errors, &mut warnings);
    }
    if let (Some(b), Some(bf)) = (base, &base_frags) {
        warnings.extend(lacks::lacks(layout, &fragments, b, bf, &shown.pad_needs));
    }
    warnings.extend(shown.blank);
    warnings.extend(lacks::pad_letters(layout, &fragments));
    let empty = Vec::new();
    let commits = new_commits(layout, base, base_frags.as_ref().unwrap_or(&empty));
    warnings.extend(told(layout, &fragments, &commits, theme));
    if let (Some(b), Some(bf)) = (base, &base_frags) {
        warnings.extend(unnamed(layout, b, bf));
    }
    // names are looked up by the layout's own based-on, as its styles are
    let held_base = layout.based_on.clone().or_else(|| base_id(layout, sources));
    warnings.extend(held_data(layout, &fragments, sources, held_base.as_deref()));
    warnings.extend(shown.pad_lacks);
    warnings.extend(shown.tight);
    warnings.extend(shown.wide);
    warnings.extend(scaled_rows::find(layout, &fragments, &all));
    if layout.family != EXPANDED_SIDE && uses_flag(layout, BACKSPACE_TOP) {
        warnings.push(found(0, "backspace-top", &[]));
    }
    if layout.family != EXPANDED_BOTTOM && uses_bar(layout) {
        warnings.push(found(0, "expanded-bottom", &[]));
    }
    if table_keys::FAMILIES.contains(&layout.family.as_str()) {
        warnings.extend(tables_lacking(&table_keys::typed(layout, &fragments)));
    }
    if strict {
        warnings.extend(gap_looks(source));
        warnings.extend(shown.bottom_left);
    }
    let min_app = min_app_with_warnings(min_app, &warnings, layout.based_on.is_some());
    let tables = table_keys::of(layout, &fragments);
    Report { errors, warnings, family: Some(layout.family.clone()), ims, tables, pads, commits, min_app }
}

// a board lacking keys, one blank somewhere or with a row too wide, an older app refuses: the file says so. A theme's own
// board with such a row (no `based-on`) it takes, drawing the app's in its place
fn min_app_with_warnings(min_app: String, warnings: &[Finding], users: bool) -> String {
    warnings
        .iter()
        .filter_map(|w| match w.key.as_str() {
            "lacks" | "blank" => feature("lacks"),
            ROW_WIDE if users => feature(ROW_WIDE),
            _ => None,
        })
        .fold(min_app, |v, f| if newer(f, &v) { f.into() } else { v })
}

// one line where not even the first table can be typed, else one for each that cannot
fn tables_lacking(typed: &str) -> Vec<Finding> {
    let missing = |im: &str| Some(table_keys::missing(im, typed)).filter(|m| !m.is_empty());
    if let Some(m) = missing(table_keys::TABLES[0].0) {
        return vec![found(0, "table-none", &[&m])];
    }
    let lacking = table_keys::TABLES.iter().filter_map(|(im, _)| Some((im, missing(im)?)));
    lacking.map(|(im, m)| found(0, "table-some", &[im, &m])).collect()
}

fn includes(layout: &Layout, sources: &Sources, errors: &mut Vec<Finding>) -> OMap<String, Fragment> {
    let mut fragments: OMap<String, Fragment> = Vec::new();
    for p in &layout.parts {
        let Part::Include(inc) = p else { continue };
        match sources.fragment(&inc.src) {
            None => errors.push(found(inc.line, "include", &[&inc.src])),
            Some(f) => oput(&mut fragments, inc.src.clone(), f.clone()),
        }
    }
    fragments
}

fn targets(layout: &Layout) -> Vec<Finding> {
    actions(layout)
        .into_iter()
        .filter(|(_, a)| a.strip_prefix("layout:").is_some_and(|t| !LAYOUT_TARGETS.contains(&t)))
        .map(|(line, a)| found(line, "layout-target", &[&a]))
        .collect()
}

/// The app board [layout] is held to and drawn as where it cannot be; its keys' data and styles follow its own `based-on`.
pub fn base_id(layout: &Layout, sources: &Sources) -> Option<String> {
    let by_based_on = layout.based_on.as_ref().and_then(|b| {
        if sources.layout(b).is_some_and(|l| l.family == layout.family) {
            Some(b.clone())
        } else {
            family_base(&layout.family).map(str::to_string)
        }
    });
    by_based_on
        .or_else(|| sources.has_layout(&layout.id).then(|| layout.id.clone()))
        .or_else(|| family_base(&layout.family).map(str::to_string))
}

fn told(
    layout: &Layout,
    fragments: &OMap<String, Fragment>,
    commits: &[String],
    theme: Option<&Rc<Theme>>,
) -> Vec<Finding> {
    let mut out = Vec::new();
    // its includes' keys too (the grouped boards' 123 and 符 are grouped-bottom's)
    let ways: Vec<&String> =
        keys_in(&cells(layout, fragments)).flat_map(all_attrs).filter_map(|a| oget(&a.actions, "send")).collect();
    let own = match layout.family.as_str() {
        "number" => Some("Number"),
        "symbols" => Some("Symbol"),
        _ => None,
    };
    let none: Vec<String> = ["Number", "Symbol"]
        .into_iter()
        .filter(|t| Some(*t) != own && !ways.iter().any(|w| **w == format!("layout:{t}")))
        .map(str::to_string)
        .collect();
    if !none.is_empty() {
        out.push(Finding::new(0, "no-way", none));
    }
    out.extend(narrow(layout));
    if !commits.is_empty() {
        out.push(found(0, "commits", &[&commits.len().to_string()]));
    }
    if let Some(t) = theme {
        let board = blank_keys::Board {
            layout: layout.clone(),
            fragments: fragments.clone(),
            id: layout.id.clone(),
            base: layout.based_on.clone(),
        };
        for b in blank_keys::find(t, &[board], BLANK_LIMIT) {
            out.push(found(0, "theme-blank", &[&b.to_string()]));
        }
    }
    out
}

/// Why a theme pack's [layout] drops something of [base] that must stay typeable; `digits_by_id` false: digits held by what they type.
pub fn kept(
    layout: &Layout,
    fragments: &OMap<String, Fragment>,
    base: &Layout,
    base_fragments: &OMap<String, Fragment>,
    digits_by_id: bool,
) -> Option<String> {
    let mine = cells(layout, fragments);
    let theirs = cells(base, base_fragments);
    fn lacked(theirs: Vec<String>, mine: Vec<String>) -> Option<String> {
        let mut out: Vec<String> = Vec::new();
        for t in theirs {
            if !mine.contains(&t) && !out.contains(&t) {
                out.push(t);
            }
        }
        (!out.is_empty()).then(|| format!("[{}]", out.join(", ")))
    }
    if let Some(s) = lacked(slot_kinds(&theirs), slot_kinds(&mine)) {
        return Some(format!("it has no slot {s}"));
    }
    let roles = |c: &[&Cell]| -> Vec<String> {
        keys_in(c).filter_map(|k| k.attrs.role.clone()).filter(|r| ROLES.contains(&r.as_str())).collect()
    };
    if let Some(r) = lacked(roles(&theirs), roles(&mine)) {
        return Some(format!("it has no key {r}"));
    }
    if digits_by_id && let Some(d) = lacked(digit_ids(&theirs), digit_ids(&mine)) {
        return Some(format!("it has no key {d}"));
    }
    None
}

pub(crate) fn slot_kinds(c: &[&Cell]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for cell in c {
        if let Cell::Slot(s) = cell
            && reader::NEEDED_SLOTS.contains(&s.kind.as_str())
            && !out.contains(&s.kind)
        {
            out.push(s.kind.clone());
        }
    }
    out
}

pub(crate) fn digit_ids(c: &[&Cell]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for k in keys_in(c) {
        if is_digit(&k.id) && !out.contains(&k.id) {
            out.push(k.id.clone());
        }
    }
    out
}

/// Kotlin's `DIGIT.matches`: one of 0 to 9.
pub(crate) fn is_digit(s: &str) -> bool {
    s.len() == 1 && s.as_bytes()[0].is_ascii_digit()
}

const BOM: char = '\u{FEFF}';
pub(crate) const ROLES: [&str; 3] = ["backspace", "enter", "lang"];

/// Whether 0.6.0 refused a theme pack's [family] board for [finding], drawing the app's: a `lacks` of a slot, ⌫, 回车 or
/// 地球键 ([ROLES]), a digit (its `judge`), or a letters board's letter (its reader's error). Shift, the space bar, 返回
/// and a grouped board's letter it did not ask for.
pub fn refused_by_060(family: &str, finding: &Finding) -> bool {
    let what = finding.args.first().map(String::as_str);
    finding.key == "lacks"
        && (what.is_some_and(|w| lacks::REFUSED_060.contains(&w))
            || (what == Some(lacks::LETTERS) && family == "letters"))
}

const BLANK_LIMIT: usize = 5;

fn identity(layout: &Layout, sources: &Sources) -> Vec<Finding> {
    let mut out = Vec::new();
    let id = &layout.id;
    if len16(id) > MAX_ID {
        out.push(found(0, "id-length", &[id, &MAX_ID.to_string()]));
    }
    if sources.has_layout(id) || oget(&sources.fragments, id.as_str()).is_some() {
        out.push(found(0, "id-built-in", &[id]));
    }
    if NAME_PREFIXES.contains(&id.as_str()) {
        out.push(found(0, "id-prefix", &[id]));
    }
    if layout.name.chars().all(crate::kt::is_whitespace) || len16(&layout.name) > MAX_NAME {
        out.push(found(0, "name-length", &[&layout.name, &MAX_NAME.to_string()]));
    }
    if !FAMILIES.contains(&layout.family.as_str()) {
        out.push(found(0, "family", &[&layout.family]));
    }
    if !layout.based_on.as_deref().is_some_and(|b| BASES.contains(&b)) {
        out.push(found(0, "based-on", &[layout.based_on.as_deref().unwrap_or("")]));
    }
    // shown in the list and dialogs: no direction mark turning it around, nothing unseen
    let m = layout.meta.as_ref();
    let shown = [
        ("name", Some(&layout.name)),
        ("author", m.and_then(|m| m.author.as_ref())),
        ("version", m.and_then(|m| m.version.as_ref())),
        ("license", m.and_then(|m| m.license.as_ref())),
        ("description", m.and_then(|m| m.description.as_ref())),
    ];
    for (field, v) in shown {
        if v.is_some_and(|v| v.chars().any(hidden)) {
            out.push(found(0, "hidden-chars", &[field]));
        }
    }
    out
}

fn limits(layout: &Layout) -> Vec<Finding> {
    let mut out = Vec::new();
    let keys = own_keys(layout);
    if keys.len() > MAX_KEYS {
        out.push(found(0, "too-many-keys", &[&keys.len().to_string(), &MAX_KEYS.to_string()]));
    }
    let max = MAX_COMMIT.to_string();
    let commits: Vec<(i32, String)> = actions(layout).into_iter().filter(|(_, a)| a.starts_with("commit:")).collect();
    for (line, a) in &commits {
        if len16(a) - "commit:".len() > MAX_COMMIT {
            out.push(found(*line, "commit-long", &[&max]));
        }
    }
    if commits.len() > MAX_COMMITS {
        out.push(found(0, "too-many-commits", &[&commits.len().to_string(), &MAX_COMMITS.to_string()]));
    }
    for k in &keys {
        for a in all_attrs(k) {
            let Some(Text::Literal(label)) = &a.label else { continue };
            if len16(label) > MAX_LABEL {
                out.push(found(k.line, "label-long", &[&k.id, &MAX_LABEL.to_string()]));
            }
        }
    }
    out
}

fn all_attrs(k: &Key) -> impl Iterator<Item = &KeyAttrs> {
    std::iter::once(&k.attrs).chain(k.variants.iter().map(|v| &v.attrs))
}

// <defaults>' and rows' actions counted once however many keys take them
fn actions(layout: &Layout) -> Vec<(i32, String)> {
    // what a file writes for a long press or a swipe does nothing, so it is held to nothing
    let mut out: Vec<(i32, String)> =
        own_keys(layout).into_iter().flat_map(|k| taps(k).into_iter().map(move |a| (k.line, a))).collect();
    out.extend(defaults_actions(layout).into_iter().map(|(a, line)| (line, a)));
    out
}

fn taps(k: &Key) -> Vec<String> {
    all_attrs(k).filter_map(tap).cloned().collect()
}

fn tap(a: &KeyAttrs) -> Option<&String> {
    oget(&a.actions, "send")
}

fn defaults_actions(layout: &Layout) -> Vec<(String, i32)> {
    let mut out: Vec<(String, i32)> = tap(&layout.defaults).into_iter().map(|a| (a.clone(), 0)).collect();
    for r in own_rows(layout) {
        out.extend(tap(&r.defaults).into_iter().map(|a| (a.clone(), r.line)));
    }
    out
}

// a key of a base key's id typing that key's text is the base's
fn new_commits(layout: &Layout, base: Option<&Layout>, base_fragments: &OMap<String, Fragment>) -> Vec<String> {
    let text = |a: String| a.strip_prefix("commit:").map(str::to_string);
    let mut theirs: HashSet<(String, String)> = HashSet::new();
    if let Some(b) = base {
        for k in keys_in(&cells(b, base_fragments)) {
            theirs.extend(taps(k).into_iter().filter_map(text).map(|t| (k.id.clone(), t)));
        }
        if b.family == "number" {
            for (id, send) in LEGACY_NUMBER_SENDS {
                theirs.extend(text(send.to_string()).map(|t| (id.to_string(), t)));
            }
        }
    }
    let mut out = Vec::new();
    for k in own_keys(layout) {
        out.extend(taps(k).into_iter().filter_map(text).filter(|t| !theirs.contains(&(k.id.clone(), t.clone()))));
    }
    out.extend(defaults_actions(layout).into_iter().filter_map(|(a, _)| text(a)));
    out
}

// (line, name) of every name a <defaults>, a row's or a key's state gives
fn given_names(layout: &Layout, with_ids: bool) -> Vec<(i32, String)> {
    let mut out: Vec<(i32, String)> = Vec::new();
    out.extend(layout.defaults.shortcut.iter().map(|s| (0, s.clone())));
    for r in own_rows(layout) {
        out.extend(r.defaults.shortcut.iter().map(|s| (r.line, s.clone())));
    }
    for k in own_rows(layout).flat_map(|r| &r.cells).filter_map(as_key) {
        let mut each: Vec<String> = Vec::new();
        if with_ids {
            each.push(k.id.clone());
        }
        for s in all_attrs(k).filter_map(|a| a.shortcut.as_ref()) {
            if with_ids || !each.contains(s) {
                each.push(s.clone());
            }
        }
        out.extend(each.into_iter().map(|n| (k.line, n)));
    }
    out
}

// covers names a <defaults> gives every key under it too (a pack's row named so slipped by once)
fn names(layout: &Layout, sources: &Sources) -> Vec<Finding> {
    given_names(layout, false)
        .into_iter()
        .filter_map(|(line, name)| match name_problem(&name, sources) {
            Some("name-no-slash") => Some(found(line, "name-no-slash", &[KeyId(name.clone()).key()])),
            Some("name-prefix") => Some(found(line, "name-prefix", &[&name])),
            _ => None,
        })
        .collect()
}

pub(crate) fn name_problem(name: &str, sources: &Sources) -> Option<&'static str> {
    if sources.names().contains(name) {
        return None;
    }
    let id = KeyId(name.to_string());
    if id.is_function() {
        Some("name-no-slash")
    } else if NAME_PREFIXES.contains(&id.form()) {
        Some("name-prefix")
    } else {
        None
    }
}

// as the app reads a file: byte limit, then the BOM dropped (PackLayouts.read)
fn read(text: &str, app_version: &str, errors: &mut Vec<Finding>) -> Option<Layout> {
    let bytes = text.len();
    if bytes > pack_layouts::MAX_BYTES {
        errors.push(found(0, "too-big", &[&bytes.to_string(), &pack_layouts::MAX_BYTES.to_string()]));
        return None;
    }
    let source = text.strip_prefix(BOM).unwrap_or(text);
    let parsed = reader::layout(source);
    // a later app's binding reads as a mistake: which app it wants says more
    if parsed.value().is_none()
        && let Some(m) = reader::later_build(source, app_version)
    {
        errors.push(found(0, "newer", &[&m]));
        return None;
    }
    if parsed.value().is_none() {
        errors.extend(parsed.problems().iter().map(|p| found(p.line, "read", &[&p.message])));
    }
    parsed.or_null()
}

/// What stops a stored user layout from being drawn: the file is not trusted, so the scene-free errors are asked again.
pub fn loaded(layout: &Layout, sources: &Sources, app_version: &str) -> Vec<Finding> {
    let mut errors = Vec::new();
    if let Some(m) = layout.meta.as_ref().and_then(|m| m.min_app.as_ref())
        && newer(m, app_version)
    {
        errors.push(found(0, "newer", &[m]));
    }
    errors.extend(identity(layout, sources).into_iter().filter(|f| f.key != "hidden-chars" && f.key != "name-length"));
    errors.extend(limits(layout));
    let fragments = includes(layout, sources, &mut errors);
    if errors.iter().any(|e| STOPS.contains(&e.key.as_str())) {
        return errors;
    }
    errors.extend(targets(layout));
    let base = held(layout, sources, true, &mut errors);
    errors.extend(names(layout, sources));
    errors.extend(group_shape(layout, &fragments));
    errors.extend(typed_hidden(layout));
    if let Some(b) = base {
        errors.extend(commands(layout, b, &base_fragments(b, sources), sources));
    }
    errors
}

// a direction mark reverses text in another app; line breaks and tabs too, since Return types those
fn typed_hidden(layout: &Layout) -> Vec<Finding> {
    fn hides(a: &str) -> bool {
        let text = if let Some(t) = a.strip_prefix("commit:") {
            t
        } else if a.starts_with("code:") {
            return reader::code_point(a).is_some_and(hidden_code);
        } else if a.chars().count() == 1 {
            a
        } else {
            return false;
        };
        text.chars().any(|c| hidden(c) || (u32::from(c) >= SUPPLEMENTARY && hidden_code(u32::from(c))))
    }
    let mut out = Vec::new();
    for k in own_keys(layout) {
        let mut each: Vec<String> = Vec::new();
        for a in taps(k) {
            if hides(&a) && !each.contains(&a) {
                each.push(a);
            }
        }
        out.extend(each.iter().map(|_| found(k.line, "hidden-chars", &[&plain(&k.id)])));
    }
    out.extend(
        defaults_actions(layout)
            .into_iter()
            .filter(|(a, _)| hides(a))
            .map(|(_, line)| found(line, "hidden-chars", &["defaults"])),
    );
    out
}

fn push_new<T: PartialEq>(v: &mut Vec<T>, t: T) {
    if !v.contains(&t) {
        v.push(t);
    }
}

/// An allow-list (a deny-list let the next shape through): a typing key may not gain commands or app function names its
/// base's key of the same id lacks.
fn commands(
    layout: &Layout,
    base: &Layout,
    base_fragments: &OMap<String, Fragment>,
    sources: &Sources,
) -> Vec<Finding> {
    let app_names = sources.names();
    let base_keys = keys_of(base, base_fragments);
    let mut theirs: HashMap<&str, HashSet<String>> = HashMap::new();
    let mut their_names: HashMap<&str, HashSet<KeyId>> = HashMap::new();
    for (k, a) in &base_keys {
        theirs.entry(&k.id).or_default().extend(taps(k));
        their_names
            .entry(&k.id)
            .or_default()
            .extend(states(k, a).iter().filter_map(|s| s.shortcut.as_deref().map(KeyId::of)));
    }
    let named = sources.taps();
    let letters: HashSet<&str> = base_keys.iter().filter(|(k, a)| typing(k, a)).map(|(k, _)| k.id.as_str()).collect();
    let copies = |k: &Key, a: &KeyAttrs, name: &KeyId| -> bool {
        if letters.contains(k.id.as_str()) {
            return false;
        }
        let states = states(k, a);
        if states.iter().any(|s| shows_letter(s.label.as_ref()))
            && states.iter().any(|s| oget(&s.actions, "send").is_some_and(|t| is_command(t)))
        {
            return false;
        }
        let taps: Vec<String> = states.iter().map(|s| oget(&s.actions, "send").cloned().unwrap_or_default()).collect();
        !taps.iter().any(String::is_empty)
            && named.get(name).is_some_and(|l| l.iter().any(|set| taps.iter().all(|t| set.contains(t))))
    };
    let mut out = Vec::new();
    for (k, a) in keys_of(layout, &Vec::new()) {
        let states = states(&k, &a);
        let held = letters.contains(k.id.as_str()) || typing(&k, &a);
        let mut taken: Vec<&String> = Vec::new();
        for s in states.iter().filter_map(|s| s.shortcut.as_ref()) {
            push_new(&mut taken, s);
        }
        taken.retain(|s| app_names.contains(*s) && KeyId::of(s).is_function());
        let copied: Vec<&String> = taken.iter().copied().filter(|s| copies(&k, &a, &KeyId::of(s))).collect();
        let taps: HashSet<&String> = if copied.is_empty() {
            HashSet::new()
        } else {
            states.iter().filter_map(|s| oget(&s.actions, "send")).collect()
        };
        // a base function key's id made a letter keeps none of its commands (the base's 回车 shown as e)
        let empty = HashSet::new();
        let kept = if letters.contains(k.id.as_str()) { theirs.get(k.id.as_str()).unwrap_or(&empty) } else { &empty };
        let mut cmds: Vec<String> = Vec::new();
        if held {
            for c in all_attrs(&k).filter_map(tap).cloned() {
                if is_command(&c) && !kept.contains(&c) && !taps.contains(&c) {
                    push_new(&mut cmds, c);
                }
            }
        }
        let no_names = HashSet::new();
        let theirs_named = their_names.get(k.id.as_str()).unwrap_or(&no_names);
        let names = taken.iter().filter(|s| {
            !(theirs_named.contains(&KeyId::of(s)) && (letters.contains(k.id.as_str()) || !held)) && !copied.contains(s)
        });
        out.extend(cmds.iter().map(|c| found(k.line, "command", &[&k.id, c])));
        out.extend(names.map(|s| found(k.line, "command", &[&k.id, &format!("shortcut={s}")])));
    }
    out.extend(
        defaults_actions(layout)
            .into_iter()
            .filter(|(a, _)| is_command(a))
            .map(|(a, line)| found(line, "command", &["defaults", &a])),
    );
    out
}

/// Every key with what it is under: its row's, its fragment's and the layout's defaults.
pub(crate) fn keys_of(layout: &Layout, fragments: &OMap<String, Fragment>) -> Vec<(Key, KeyAttrs)> {
    let mut out = Vec::new();
    for part in &layout.parts {
        let rows: Vec<(&Row, KeyAttrs)> = match part {
            Part::Row(r) => vec![(r, layout.defaults.clone())],
            Part::Include(inc) => oget(fragments, inc.src.as_str())
                .map(|f| f.rows.iter().map(|r| (r, f.defaults.over(&layout.defaults))).collect())
                .unwrap_or_default(),
        };
        for (row, defaults) in rows {
            let under = row.defaults.over(&defaults);
            out.extend(row.cells.iter().filter_map(as_key).map(|k| (k.clone(), k.attrs.over(&under))));
        }
    }
    out
}

pub(crate) fn states(k: &Key, a: &KeyAttrs) -> Vec<KeyAttrs> {
    std::iter::once(a.clone()).chain(k.variants.iter().map(|v| v.attrs.over(a))).collect()
}

fn typing(k: &Key, a: &KeyAttrs) -> bool {
    k.letters.is_some()
        || states(k, a)
            .iter()
            .any(|s| types(oget(&s.actions, "send").map(String::as_str)) || shows_letter(s.label.as_ref()))
}

// a letter binding, or text the eye takes for letters ([sight::reads_as_letters])
fn shows_letter(label: Option<&Text>) -> bool {
    match label {
        Some(Text::Literal(t)) => sight::reads_as_letters(t),
        Some(Text::Binding { name, arg }) => {
            text::WITH_LETTER.contains(&name.as_str())
                || text::WITH_NUMBER.contains(&name.as_str())
                || name == text::GROUP
                || name == text::SP_KEYS
                || (name == text::PUNCT && sight::reads_as_letters(arg.as_deref().unwrap_or("")))
        }
        None => false,
    }
}

fn types(send: Option<&str>) -> bool {
    typed(send).is_some_and(|t| !t.is_empty())
        || send.is_some_and(|s| {
            s.starts_with("code:") || s.starts_with("action:zhuyin") || s.starts_with("action:stroke-")
        })
}

// 按键 types one character, as text would
fn is_command(a: &str) -> bool {
    a.starts_with("shortcut:") && !a.starts_with(PRESS)
        || reader::WORDS.contains(&a)
        || (a.starts_with("sym:") && !types(Some(a)))
}

// the rest is told once the app can read, build or look through it
const STOPS: [&str; 3] = ["newer", "include", "too-many-keys"];

// a board missing keys is drawn as it is (lacks warns); only one with no app board to fall back to is not
fn held<'a>(layout: &Layout, sources: &'a Sources, strict: bool, errors: &mut Vec<Finding>) -> Option<&'a Layout> {
    let id = base_id(layout, sources);
    let base = id.as_deref().and_then(|b| sources.layout(b));
    if base.is_none() && !(strict && !FAMILIES.contains(&layout.family.as_str())) {
        errors.push(found(0, "base", &[id.as_deref().unwrap_or(&layout.family)]));
    }
    base
}

fn group_shape(layout: &Layout, fragments: &OMap<String, Fragment>) -> Vec<Finding> {
    if layout.family != "grouped" {
        return Vec::new();
    }
    groups::shape(&groups_of(layout, fragments)).map(|s| found(0, "groups", &[&s])).into_iter().collect()
}

/// The letters a to z no key of a `letters` board has by id, as `groups::missing` (a theme pack's such board is not drawn).
pub fn letters_lacking(layout: &Layout, fragments: &OMap<String, Fragment>) -> String {
    let cells = cells(layout, fragments);
    let ids: HashSet<&str> = cells.iter().filter_map(|c| c.id()).collect();
    ('a'..='z').filter(|c| !ids.contains(c.to_string().as_str())).collect()
}

pub(crate) fn groups_of(layout: &Layout, fragments: &OMap<String, Fragment>) -> Vec<String> {
    keys_in(&cells(layout, fragments)).filter_map(|k| k.letters.as_ref().map(|l| l.rows.join(" "))).collect()
}

// 双拼 on a grouped board of every letter, as the engine's types_all takes it
fn ims(layout: &Layout, fragments: &OMap<String, Fragment>, sources: &Sources) -> Vec<String> {
    let list = |l: &[&str]| l.iter().map(|s| s.to_string()).collect();
    let mut ims: Vec<String> = match layout.family.as_str() {
        "letters" | "nine" => list(&["pinyin", "shuangpin", "english"]),
        "grouped" => {
            let groups = groups_of(layout, &base_fragments(layout, sources));
            let whole = ('a'..='z').all(|c| groups.iter().any(|g| g.contains(c)));
            if whole { list(&["pinyin", "shuangpin"]) } else { list(&["pinyin"]) }
        }
        f if ZHUYIN_FAMILIES.contains(&f) => list(&["pinyin"]),
        LUAN17 => list(&["shuangpin"]),
        _ => Vec::new(),
    };
    if table_keys::FAMILIES.contains(&layout.family.as_str())
        && table_keys::missing(table_keys::TABLES[0].0, &table_keys::typed(layout, fragments)).is_empty()
    {
        ims.push("table".into());
    }
    ims
}

// half a letter's: a tenth of a 10-column board's width
fn narrow(layout: &Layout) -> Vec<Finding> {
    let mut out = Vec::new();
    for row in own_rows(layout) {
        let under = row.defaults.over(&layout.defaults);
        for k in row.cells.iter().filter_map(as_key) {
            if let Some(Width::Units(u)) = k.attrs.over(&under).width
                && u < layout.columns / NARROW
            {
                out.push(found(k.line, "narrow", &[&k.id]));
            }
        }
    }
    out
}

const NARROW: f64 = 20.0;

// allowed where its base's key of the same id has no name either (the number pad's + - * /)
fn unnamed(layout: &Layout, base: &Layout, base_fragments: &OMap<String, Fragment>) -> Vec<Finding> {
    fn named(k: &Key, defaults: &KeyAttrs) -> bool {
        k.attrs.over(defaults).shortcut.is_some() || k.variants.iter().any(|v| v.attrs.shortcut.is_some())
    }
    let mut base_named: HashMap<String, bool> = HashMap::new();
    for part in &base.parts {
        let rows: Vec<(&Row, KeyAttrs)> = match part {
            Part::Row(r) => vec![(r, base.defaults.clone())],
            Part::Include(inc) => oget(base_fragments, inc.src.as_str())
                .map(|f| f.rows.iter().map(|r| (r, f.defaults.over(&base.defaults))).collect())
                .unwrap_or_default(),
        };
        for (row, defaults) in rows {
            let under = row.defaults.over(&defaults);
            for k in row.cells.iter().filter_map(as_key) {
                let was = base_named.get(&k.id).copied().unwrap_or(false);
                base_named.insert(k.id.clone(), was || named(k, &under));
            }
        }
    }
    if base.family == "number" {
        for (id, _) in LEGACY_NUMBER_SENDS {
            base_named.entry(id.to_string()).or_insert(false);
        }
    }
    let mut out = Vec::new();
    for row in own_rows(layout) {
        let under = row.defaults.over(&layout.defaults);
        for k in row.cells.iter().filter_map(as_key) {
            if !named(k, &under) && base_named.get(&k.id) != Some(&false) {
                out.push(found(k.line, "unnamed", &[&k.id]));
            }
        }
    }
    out
}

// read but no longer drawn
fn gap_looks(text: &str) -> Vec<Finding> {
    fn walk(e: &XmlElement, out: &mut Vec<Finding>) {
        if e.name == "gap" && e.attributes.iter().any(|(n, _)| n == "look" || n == "class") {
            out.push(found(e.line, "gap-look", &[]));
        }
        e.children.iter().for_each(|c| walk(c, out));
    }
    let mut out = Vec::new();
    if let Some(root) = xml::parse(text, false).or_null() {
        walk(&root, &mut out);
    }
    out
}

/// Its rows' cells and its includes' rows' cells, in order.
pub(crate) fn cells<'a>(layout: &'a Layout, fragments: &'a OMap<String, Fragment>) -> Vec<&'a Cell> {
    let mut out = Vec::new();
    for part in &layout.parts {
        match part {
            Part::Row(r) => out.extend(&r.cells),
            Part::Include(inc) => {
                out.extend(oget(fragments, inc.src.as_str()).into_iter().flat_map(|f| &f.rows).flat_map(|r| &r.cells))
            }
        }
    }
    out
}

pub(crate) fn keys_in<'a>(cells: &[&'a Cell]) -> impl Iterator<Item = &'a Key> {
    cells.iter().filter_map(|c| as_key(c)).collect::<Vec<_>>().into_iter()
}

pub(crate) fn as_key(c: &Cell) -> Option<&Key> {
    match c {
        Cell::Key(k) => Some(k),
        _ => None,
    }
}

pub(crate) fn own_rows(layout: &Layout) -> impl Iterator<Item = &Row> {
    layout.parts.iter().filter_map(|p| match p {
        Part::Row(r) => Some(r),
        Part::Include(_) => None,
    })
}

fn own_cells(layout: &Layout) -> impl Iterator<Item = &Cell> {
    own_rows(layout).flat_map(|r| &r.cells)
}

fn own_keys(layout: &Layout) -> Vec<&Key> {
    own_cells(layout).filter_map(as_key).collect()
}

/// What the file writes that does nothing: long presses, swipes and corners (told once, for all its keys), another
/// letters than the app's key of the name has.
fn held_data(
    layout: &Layout,
    fragments: &OMap<String, Fragment>,
    sources: &Sources,
    base: Option<&str>,
) -> Vec<Finding> {
    let shape = base_id(layout, sources).or_else(|| base.map(str::to_string)).unwrap_or_else(|| layout.id.clone());
    let ignored: Vec<key_data::Ignored> = key_data::of(&layout.id, layout, fragments, Mode::Own, base, Some(&shape))
        .ignored
        .into_iter()
        .filter(|i| i.file == layout.id)
        .collect();
    let mut told: Vec<(i32, &str, String)> = Vec::new();
    let app = AppKeys::new(sources, base);
    // letters of its own on an app-named key are told apart (giving it its own name is the way)
    for row in own_rows(layout) {
        let under = row.defaults.over(&layout.defaults);
        for k in row.cells.iter().filter_map(as_key) {
            let Some(name) = k.attrs.over(&under).shortcut else { continue };
            let letters = app.get(&name).and_then(|n| n.letters);
            if let (Some(mine), Some(theirs)) = (&k.letters, letters)
                && mine.group() != theirs
            {
                push_new(&mut told, (k.line, "held-letters", name.clone()));
            }
        }
    }
    told.sort_by(|a, b| (a.0, a.1).cmp(&(b.0, b.1)));
    let mut out: Vec<Finding> = told
        .into_iter()
        .map(|(line, what, key)| {
            let board = default_marks::app_board(&key, base).or_else(|| base.map(str::to_string)).unwrap_or_default();
            Finding::new(line, what, vec![key, board])
        })
        .collect();
    let mut keys: Vec<(i32, &str)> = Vec::new();
    for i in ignored.iter().filter(|i| i.line > 0) {
        push_new(&mut keys, (i.line, &i.key));
    }
    if !keys.is_empty() {
        out.insert(0, found(0, "gestures", &[&keys.len().to_string()]));
    }
    if let Some(b) = base
        && ignored.iter().any(|i| i.what == "popups")
    {
        out.push(found(0, "held-popups", &[b]));
    }
    out
}

/// The import's findings print ids and the key page shows names, so the layout name's rule applies; not asked by `loaded`.
fn hidden_names(layout: &Layout) -> Vec<Finding> {
    let mut each: Vec<(i32, String)> = Vec::new();
    for n in given_names(layout, true) {
        if n.1.chars().any(hidden) {
            push_new(&mut each, n);
        }
    }
    each.into_iter().map(|(line, name)| found(line, "hidden-chars", &[&plain(&name)])).collect()
}

/// The app's key of a name as KeyData finds it for a board of `base`; shared by LayoutCheck's held and PackLayouts' renaming.
pub(crate) struct AppKeys<'a> {
    sources: &'a Sources,
    base: Option<&'a str>,
    boards: RefCell<HashMap<String, HashMap<String, NodeFacts>>>,
}

impl<'a> AppKeys<'a> {
    pub(crate) fn new(sources: &'a Sources, base: Option<&'a str>) -> AppKeys<'a> {
        AppKeys { sources, base, boards: RefCell::new(HashMap::new()) }
    }

    pub(crate) fn get(&self, name: &str) -> Option<NodeFacts> {
        let board = default_marks::app_board(name, self.base)?;
        let mut boards = self.boards.borrow_mut();
        let nodes = boards.entry(board.clone()).or_insert_with(|| {
            self.sources
                .layout(&board)
                .map(|b| default_marks::nodes(b, &base_fragments(b, self.sources)).into_iter().collect())
                .unwrap_or_default()
        });
        nodes.get(name).cloned()
    }
}
