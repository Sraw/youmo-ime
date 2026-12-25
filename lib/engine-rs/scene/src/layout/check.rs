//! Kotlin `LayoutCheck` (with its file's `Sight`, `heldData`, `hiddenNames`, `appKeys`): whether a `.layout` may be
//! imported or saved, one check shared by the app and the layout maker; not strict (a pack's converted layout), only what
//! the old app refused is an error.
use super::key_data::{self, Mode};
use super::lacks;
use super::model::*;
use super::pack_layouts;
use super::reader;
use super::scaled_rows;
use crate::categories::{self, Cat};
use crate::engine::env::{Env, Input, Texts};
use crate::engine::expand::{self, ExpandedKey, Item};
use crate::engine::measure::{FixedMeasurer, Material};
use crate::engine::scene_builder::{SceneBuilder, scroll_category};
use crate::keys::key_defaults::{self, NodeFacts};
use crate::keys::scroll_defaults::{self, ScrollItem};
use crate::keys::{Commit, KeyId, default_marks};
use crate::kt::{OMap, len16, oget, oput};
use crate::rules::screen_shape;
use crate::theme::blank_keys;
use crate::theme::model::Theme;
use crate::theme::reader::newer;
use crate::xml::{self, XmlElement};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::fmt;
use std::rc::Rc;
use std::sync::OnceLock;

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
    pub pads: Vec<String>,
    pub commits: Vec<String>,
    pub min_app: String,
}

impl Report {
    pub fn ok(&self) -> bool {
        self.errors.is_empty()
    }
}

/// The app's boards and fragments as text, read lazily once.
pub struct Sources {
    pub layouts: OMap<String, String>,
    pub fragments: OMap<String, String>,
    read: OnceLock<OMap<String, Option<Layout>>>,
    read_fragments: OnceLock<OMap<String, Option<Fragment>>>,
    names: OnceLock<HashSet<String>>,
    taps: OnceLock<HashMap<KeyId, Vec<HashSet<String>>>>,
}

impl Sources {
    pub fn new(layouts: OMap<String, String>, fragments: OMap<String, String>) -> Sources {
        Sources {
            layouts,
            fragments,
            read: OnceLock::new(),
            read_fragments: OnceLock::new(),
            names: OnceLock::new(),
            taps: OnceLock::new(),
        }
    }

    pub fn layout(&self, id: &str) -> Option<&Layout> {
        let read = self
            .read
            .get_or_init(|| self.layouts.iter().map(|(k, t)| (k.clone(), reader::layout(t).or_null())).collect());
        oget(read, id).and_then(Option::as_ref)
    }

    pub fn fragment(&self, id: &str) -> Option<&Fragment> {
        let read = self
            .read_fragments
            .get_or_init(|| self.fragments.iter().map(|(k, t)| (k.clone(), reader::fragment(t).or_null())).collect());
        oget(read, id).and_then(Option::as_ref)
    }

    fn names(&self) -> &HashSet<String> {
        self.names.get_or_init(|| app_names(self))
    }

    fn taps(&self) -> &HashMap<KeyId, Vec<HashSet<String>>> {
        self.taps.get_or_init(|| taps_by_name(self))
    }

    fn has_layout(&self, id: &str) -> bool {
        oget(&self.layouts, id).is_some()
    }
}

pub const FAMILIES: [&str; 8] = ["letters", "grouped", "nine", "luan17", "zhuyin", "zhuyin-nine", "number", "symbols"];

/// The app's boards a user's layout may start from: the boards a .theme's layouts convert from (`key_data::LISTED`), and
/// 乱序17's and the two 注音 ones, which a .theme's own still stand in for.
pub const BASES: [&str; 9] = ["qwerty", "k14", "k18", "nine", "luan17", "zhuyin", "zhuyin-nine", "number", "symbols"];

pub const FAMILY_BASE: [(&str, &str); 8] = [
    ("letters", "qwerty"),
    ("grouped", "k18"),
    ("nine", "nine"),
    ("luan17", "luan17"),
    ("zhuyin", "zhuyin"),
    ("zhuyin-nine", "zhuyin-nine"),
    ("number", "number"),
    ("symbols", "symbols"),
];

/// 乱序17's keys, each a letter the engine reads as the full keyboard's 双拼: 双拼's alone, under 乱序17.
pub const LUAN17: &str = "luan17";

/// The letters 乱序17's keys send, by key id.
pub const LUAN17_LETTERS: &str = "hszbxmldywjncqgft";

/// The families typed in 注音: pinyin's alone.
pub const ZHUYIN_FAMILIES: [&str; 2] = ["zhuyin", "zhuyin-nine"];

/// Prefixes of the app's key names (SlotDefaults, KeyCaps, KeyListsMigration rely on them): no own id or name may use one.
pub const NAME_PREFIXES: [&str; 10] = ["full", "luan17", "g14", "g18", "t9", "zy9", "zyfull", "num", "stroke", "fn"];

pub const LAYOUT_TARGETS: [&str; 3] = ["Text", "Number", "Symbol"];

pub const BASE_VERSION: &str = "0.6.0";

/// Features newer than [BASE_VERSION] and the first app reading each: the maker writes the newest used as `min-app`.
pub const FEATURES: [(&str, &str); 17] = [
    ("meta", "0.6.1"),
    ("based-on", "0.6.1"),
    ("pads", "0.6.1"),
    ("rows-middle", "0.6.1"),
    ("row-when", "0.6.1"),
    // not read but checked: a board lacking keys ([check] gives it only where `lacks` or `blank` is told)
    ("lacks", "0.6.3"),
    ("table-lookup", "0.6.3"),
    ("commands-063", "0.6.3"),
    ("scroll", "0.6.3"),
    // an older app draws a 锁 that does nothing
    ("number-lock", "0.6.3"),
    ("backspace-top", "0.7.0"),
    // an older app refuses the family
    ("zhuyin", "0.7.3"),
    ("luan17", "0.7.3"),
    // the bar's flags and actions: an older app reads neither the board nor them
    ("expanded-bottom", "0.7.3"),
    ("commands-080", "0.8.0"),
    // an older app does not read the layout
    (text::SP_KEYS, "0.8.1"),
    ("commands-081", "0.8.1"),
];

/// Every [Finding] key: the app's strings and the page's table must word each (LayoutCheckTest enforces it).
pub const KEYS: [&str; 41] = [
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
    "held",
    "held-letters",
    "held-popups",
    "gap-look",
    "pad-lacks",
    "bottom-left",
    "split-scaled",
    "scroll-tight",
    "backspace-top",
    "expanded-bottom",
    "table-extras",
];

pub const MAX_ID: usize = 32;
pub const MAX_NAME: usize = 24;
pub const MAX_KEYS: usize = 150;
pub const MAX_COMMIT: usize = 64;
pub const MAX_COMMITS: usize = 100;
pub const MAX_LABEL: usize = 16;

fn family_base(family: &str) -> Option<&'static str> {
    FAMILY_BASE.iter().find(|(f, _)| *f == family).map(|(_, b)| *b)
}

fn feature(name: &str) -> Option<&'static str> {
    FEATURES.iter().find(|(f, _)| *f == name).map(|(_, v)| *v)
}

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
            pads: Vec::new(),
            commits: Vec::new(),
            min_app: BASE_VERSION.into(),
        };
    };
    let layout = &layout;
    let min_app = min_app(layout);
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
    let commits = new_commits(layout, base, base_frags.as_ref().unwrap_or(&empty), sources.names());
    warnings.extend(told(layout, &fragments, &commits, theme));
    if let (Some(b), Some(bf)) = (base, &base_frags) {
        warnings.extend(unnamed(layout, b, bf));
    }
    // names are looked up by the layout's own based-on, as its styles are
    let held_base = layout.based_on.clone().or_else(|| base_id(layout, sources));
    warnings.extend(held_data(layout, &fragments, sources, held_base.as_deref()));
    warnings.extend(shown.pad_lacks);
    warnings.extend(shown.tight);
    warnings.extend(scaled_rows::find(layout, &fragments, &all));
    if layout.family != EXPANDED_SIDE && uses_flag(layout, BACKSPACE_TOP) {
        warnings.push(found(0, "backspace-top", &[]));
    }
    if layout.family != EXPANDED_BOTTOM && uses_bar(layout) {
        warnings.push(found(0, "expanded-bottom", &[]));
    }
    if layout.family == "letters" && !table_extras(layout, &fragments) {
        warnings.push(found(0, "table-extras", &[]));
    }
    if strict {
        warnings.extend(gap_looks(source));
        warnings.extend(shown.bottom_left);
    }
    let min_app = min_app_with_warnings(min_app, &warnings);
    Report { errors, warnings, family: Some(layout.family.clone()), ims, pads, commits, min_app }
}

// a board lacking keys, or one blank somewhere, an older app refuses: the file says so
fn min_app_with_warnings(min_app: String, warnings: &[Finding]) -> String {
    let v = feature("lacks").unwrap_or(BASE_VERSION);
    if warnings.iter().any(|w| w.key == "lacks" || w.key == "blank") && newer(v, &min_app) { v.into() } else { min_app }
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

pub fn min_app(layout: &Layout) -> String {
    features(layout)
        .iter()
        .filter_map(|f| feature(f))
        .fold(BASE_VERSION.to_string(), |v, f| if newer(f, &v) { f.into() } else { v })
}

pub fn features(layout: &Layout) -> Vec<&'static str> {
    let mut out: Vec<&'static str> = Vec::new();
    if layout.meta.is_some() {
        out.push("meta");
    }
    if layout.based_on.is_some() {
        out.push("based-on");
    }
    if layout.pads.is_some() {
        out.push("pads");
    }
    let middle = own_rows(layout).any(|row| {
        let last = row.cells.len().saturating_sub(1);
        row.cells.iter().enumerate().any(|(i, c)| i != 0 && i != last && rows_of(c, row, layout) > 1)
    });
    if middle {
        out.push("rows-middle");
    }
    // a key id twice where one copy is conditional only by its row's when= (the old app took it for the same key twice)
    let mut ids: OMap<&str, Vec<&Cell>> = Vec::new();
    for c in own_rows(layout).flat_map(|r| &r.cells) {
        if let Some(id) = c.id() {
            match ids.iter_mut().find(|(i, _)| *i == id) {
                Some((_, v)) => v.push(c),
                None => ids.push((id, vec![c])),
            }
        }
    }
    if ids.iter().any(|(_, cells)| cells.len() > 1 && cells.iter().any(|c| c.condition().is_none())) {
        out.push("row-when");
    }
    // an older app fails the whole board on a flag it does not know, whichever board it is
    for flag in ["table-lookup", BACKSPACE_TOP] {
        if uses_flag(layout, flag) {
            out.push(flag);
        }
    }
    let acts = actions(layout);
    // an older app reads the name as nothing: a dead key, no refusal
    if acts.iter().any(|(_, a)| COMMANDS_063.contains(&a.as_str())) {
        out.push("commands-063");
    }
    if acts.iter().any(|(_, a)| COMMANDS_080.contains(&a.as_str())) {
        out.push("commands-080");
    }
    let sp_keys = |a: &KeyAttrs| matches!(&a.label, Some(Text::Binding { name, .. }) if name == text::SP_KEYS);
    if own_keys(layout).iter().any(|k| states(k, &k.attrs).iter().any(sp_keys)) {
        out.push(text::SP_KEYS);
    }
    if acts.iter().any(|(_, a)| COMMANDS_081.contains(&a.as_str()) || a.starts_with(PRESS)) {
        out.push("commands-081");
    }
    if own_cells(layout).any(|c| matches!(c, Cell::Slot(s) if s.kind == reader::SCROLL)) {
        out.push("scroll");
    }
    if layout.family == "number" && acts.iter().any(|(_, a)| a == "panel-lock") {
        out.push("number-lock");
    }
    // a user's (a .theme's own stand in for the app's, which any app reads)
    if ZHUYIN_FAMILIES.contains(&layout.family.as_str()) && layout.based_on.is_some() {
        out.push("zhuyin");
    }
    if layout.family == LUAN17 {
        out.push(LUAN17);
    }
    if layout.family == EXPANDED_BOTTOM || uses_bar(layout) {
        out.push(EXPANDED_BOTTOM);
    }
    out
}

/// The bar's flags and actions, which do nothing on another board.
pub const BAR_FLAGS: [&str; 4] = ["filter-tones", "filter-kinds", "filter-singles", "filter-strokes"];
pub const BAR_ACTIONS: [&str; 3] = ["action:filter-singles", "action:filter-kind", "action:filter-clear"];

fn uses_bar(layout: &Layout) -> bool {
    BAR_FLAGS.iter().any(|f| uses_flag(layout, f))
        || actions(layout).iter().any(|(_, a)| BAR_ACTIONS.contains(&a.as_str()))
}

const COMMANDS_063: [&str; 4] = [
    "shortcut:switch_input_method",
    "shortcut:choose_input_method",
    "shortcut:select_to_start",
    "shortcut:select_to_end",
];

const COMMANDS_080: [&str; 16] = [
    "shortcut:symbols",
    "shortcut:number_pad",
    "shortcut:chaizi",
    "shortcut:full_width",
    "shortcut:punctuation",
    "shortcut:candidate_reading",
    "shortcut:handwriting",
    "shortcut:floating",
    "shortcut:filter_kind",
    "shortcut:singles",
    "shortcut:tone_1",
    "shortcut:tone_2",
    "shortcut:tone_3",
    "shortcut:tone_4",
    "shortcut:toolbar",
    "shortcut:panel",
];

const COMMANDS_081: [&str; 24] = [
    "shortcut:repeat_commit",
    "shortcut:cursor_left",
    "shortcut:cursor_right",
    "shortcut:cursor_up",
    "shortcut:cursor_down",
    "shortcut:candidate_2",
    "shortcut:candidate_3",
    "shortcut:new_line",
    "shortcut:delete_word",
    "shortcut:kaomoji",
    "shortcut:clipboard_favorites",
    "shortcut:switch_language",
    "shortcut:im_pinyin",
    "shortcut:im_shuangpin",
    "shortcut:im_wubi",
    "shortcut:im_cangjie",
    "shortcut:im_ziranma",
    "shortcut:im_erbi",
    "shortcut:im_wubi_pinyin",
    "shortcut:im_stroke",
    "shortcut:im_english",
    "shortcut:one_handed",
    "shortcut:key_sound",
    "shortcut:vibration",
];

/// 按键: another key's tap.
const PRESS: &str = "shortcut:press_";

fn uses_flag(layout: &Layout, flag: &str) -> bool {
    conditions(layout).iter().any(|c| c.any_of.iter().any(|g| g.iter().any(|t| t.name == flag)))
}

const EXPANDED_SIDE: &str = "expanded-side";
const EXPANDED_BOTTOM: &str = "expanded-bottom";
const BACKSPACE_TOP: &str = "backspace-top";

fn conditions(layout: &Layout) -> Vec<&Condition> {
    let mut out = Vec::new();
    for p in &layout.parts {
        match p {
            Part::Include(i) => out.extend(i.condition.as_ref()),
            Part::Row(r) => {
                out.extend(r.condition.as_ref());
                for c in &r.cells {
                    out.extend(c.condition());
                    if let Cell::Key(k) = c {
                        out.extend(k.variants.iter().map(|v| &v.condition));
                    }
                }
            }
        }
    }
    out
}

fn rows_of(c: &Cell, row: &Row, layout: &Layout) -> i32 {
    match c {
        Cell::Key(k) => k.attrs.over(&row.defaults.over(&layout.defaults)).rows.unwrap_or(1),
        Cell::Slot(s) => s.rows,
        Cell::Gap(_) => 1,
    }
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

/// Whether [c] may not appear in a layout's name or `<meta>`: controls, format characters, line or paragraph separators.
/// Kotlin asks it of UTF-16 units: past the basic plane those are surrogates, never hidden.
pub fn hidden(c: char) -> bool {
    matches!(categories::of(c), Some(Cat::Control | Cat::Format))
}

pub fn plain(text: &str) -> String {
    text.chars().filter(|&c| !hidden(c)).collect()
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
    for (line, alt) in alts(layout) {
        if first_typed(&alt).map_or(0, |t| len16(&t)) > MAX_COMMIT {
            out.push(found(line, "commit-long", &[&max]));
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
    let mut out: Vec<(i32, String)> =
        own_keys(layout).into_iter().flat_map(|k| key_actions(k).into_iter().map(move |a| (k.line, a))).collect();
    out.extend(defaults_actions(layout).into_iter().map(|(a, line)| (line, a)));
    out
}

// a list item without its own send= types its text (SceneBehavior's Listed): checked as a commit:
fn key_actions(k: &Key) -> Vec<String> {
    let mut out: Vec<String> = all_attrs(k).flat_map(written).cloned().collect();
    out.extend(listed(k));
    out
}

fn listed(k: &Key) -> Vec<String> {
    let mut out = Vec::new();
    for (text, send) in k.popup.iter().flat_map(|p| &p.items) {
        out.push(format!("commit:{text}"));
        out.extend(send.clone());
    }
    out.extend(k.menu.iter().map(|m| m.action.clone()));
    out
}

fn defaults_actions(layout: &Layout) -> Vec<(String, i32)> {
    let mut out: Vec<(String, i32)> = written(&layout.defaults).map(|a| (a.clone(), 0)).collect();
    for r in own_rows(layout) {
        out.extend(written(&r.defaults).map(|a| (a.clone(), r.line)));
    }
    out
}

// a key of a base key's id typing that key's text is the base's; a literal alt= with no swipe-up= types as a first, so counts
fn new_commits(
    layout: &Layout,
    base: Option<&Layout>,
    base_fragments: &OMap<String, Fragment>,
    app: &HashSet<String>,
) -> Vec<String> {
    fn texts(actions: Vec<String>) -> Vec<String> {
        actions.into_iter().filter_map(|a| a.strip_prefix("commit:").map(str::to_string)).collect()
    }
    let typed = |k: &Key, under: &KeyAttrs| -> Vec<String> {
        let a = k.attrs.over(under);
        let in_app = |s: Option<&String>| s.is_some_and(|s| app.contains(s));
        let mut each: Vec<String> = Vec::new();
        for v in all_attrs(k) {
            if in_app(v.shortcut.as_ref().or(a.shortcut.as_ref())) {
                each.extend(oget(&v.actions, "send").cloned());
            } else {
                each.extend(written(v).cloned());
            }
        }
        if in_app(a.shortcut.as_ref()) {
            return each;
        }
        each.extend(listed(k));
        if let Some(Text::Literal(alt)) = &a.alt
            && oget(&a.actions, "swipe-up").is_none()
            && let Some(t) = first_typed(alt)
        {
            each.push(format!("commit:{t}"));
        }
        each
    };
    let mut theirs: HashSet<(String, String)> = HashSet::new();
    if let Some(b) = base {
        for k in keys_in(&cells(b, base_fragments)) {
            for t in texts(key_actions(k)).into_iter().chain(alts_of(k).iter().filter_map(|a| first_typed(a))) {
                theirs.insert((k.id.clone(), t));
            }
        }
        if b.family == "number" {
            for (id, send) in LEGACY_NUMBER_SENDS {
                if let Some(t) = send.strip_prefix("commit:") {
                    theirs.insert((id.to_string(), t.to_string()));
                }
            }
        }
    }
    let mut out = Vec::new();
    for r in own_rows(layout) {
        let under = r.defaults.over(&layout.defaults);
        for k in r.cells.iter().filter_map(as_key) {
            out.extend(texts(typed(k, &under)).into_iter().filter(|t| !theirs.contains(&(k.id.clone(), t.clone()))));
        }
    }
    out.extend(texts(defaults_actions(layout).into_iter().map(|(a, _)| a).collect()));
    out
}

fn first_typed(alt: &str) -> Option<String> {
    let item = key_defaults::item_of(alt);
    (!matches!(item.commit, Commit::Action(_)) && !item.text.is_empty()).then_some(item.text)
}

fn alts_of(k: &Key) -> Vec<String> {
    all_attrs(k)
        .filter_map(|a| match &a.alt {
            Some(Text::Literal(t)) => Some(t.clone()),
            _ => None,
        })
        .collect()
}

fn alts(layout: &Layout) -> Vec<(i32, String)> {
    let mut out: Vec<(i32, String)> =
        own_keys(layout).into_iter().flat_map(|k| alts_of(k).into_iter().map(move |a| (k.line, a))).collect();
    out.extend(defaults_alts(layout).into_iter().map(|(a, line)| (line, a)));
    out
}

fn defaults_alts(layout: &Layout) -> Vec<(String, i32)> {
    std::iter::once((&layout.defaults, 0))
        .chain(own_rows(layout).map(|r| (&r.defaults, r.line)))
        .filter_map(|(d, line)| match &d.alt {
            Some(Text::Literal(t)) => Some((t.clone(), line)),
            _ => None,
        })
        .collect()
}

fn written(a: &KeyAttrs) -> impl Iterator<Item = &String> {
    a.actions.iter().filter(|(k, _)| ACTION_ATTRS.contains(&k.as_str())).map(|(_, v)| v)
}

// the rest of KeyAttrs.actions are a key's ways (swipe-axis, repeat, preview), not actions
pub(crate) const ACTION_ATTRS: [&str; 5] = ["send", "swipe-up", "swipe-down", "long-press", "double-tap"];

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
    // KeyDefaults.itemOf decodes a `code:U+202E`, so judge what it types as a commit:
    let typed = |alt: &str| first_typed(alt).map(|t| format!("commit:{t}"));
    let mut out = Vec::new();
    for k in own_keys(layout) {
        let mut each: Vec<String> = Vec::new();
        for a in key_actions(k).into_iter().chain(alts_of(k).iter().filter_map(|a| typed(a))) {
            if hides(&a) && !each.contains(&a) {
                each.push(a);
            }
        }
        out.extend(each.iter().map(|_| found(k.line, "hidden-chars", &[&plain(&k.id)])));
    }
    let defaults = defaults_actions(layout)
        .into_iter()
        .chain(defaults_alts(layout).into_iter().filter_map(|(alt, line)| typed(&alt).map(|t| (t, line))));
    out.extend(defaults.filter(|(a, _)| hides(a)).map(|(_, line)| found(line, "hidden-chars", &["defaults"])));
    out
}

// Kotlin's common Char has no category past the BMP
fn hidden_code(cp: u32) -> bool {
    if cp < SUPPLEMENTARY {
        char::from_u32(cp).is_some_and(hidden)
    } else {
        HIDDEN_ASTRAL.iter().any(|&(a, b)| (a..=b).contains(&cp))
    }
}

const HIDDEN_ASTRAL: [(u32, u32); 7] = [
    (0x110BD, 0x110BD),
    (0x110CD, 0x110CD),
    (0x13430, 0x1343F),
    (0x1BCA0, 0x1BCA3),
    (0x1D173, 0x1D17A),
    (0xE0001, 0xE0001),
    (0xE0020, 0xE007F),
];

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
        theirs.entry(&k.id).or_default().extend(key_actions(k));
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
            for c in key_actions(&k) {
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

fn taps_by_name(sources: &Sources) -> HashMap<KeyId, Vec<HashSet<String>>> {
    let mut out: HashMap<KeyId, Vec<HashSet<String>>> = HashMap::new();
    for (id, _) in &sources.layouts {
        let Some(b) = sources.layout(id) else { continue };
        for (k, a) in keys_of(b, &base_fragments(b, sources)) {
            let states = states(&k, &a);
            let taps: HashSet<String> = states.iter().filter_map(|s| oget(&s.actions, "send").cloned()).collect();
            let mut names: Vec<KeyId> = Vec::new();
            for s in states.iter().filter_map(|s| s.shortcut.as_deref()) {
                push_new(&mut names, KeyId::of(s));
            }
            for n in names.into_iter().filter(KeyId::is_function) {
                out.entry(n).or_default().push(taps.clone());
            }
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

fn app_names(sources: &Sources) -> HashSet<String> {
    let mut out = HashSet::new();
    for (id, _) in &sources.layouts {
        let Some(l) = sources.layout(id) else { continue };
        out.extend(default_marks::nodes(l, &base_fragments(l, sources)).into_iter().map(|(n, _)| n));
    }
    out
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

/// Whether a table's codes beside the letters, `;` and `*`, can be tapped on it: by a key shown for them (table-extra=)
/// or one always there that types it. Its file's swipes and long presses are no way to them.
pub fn table_extras(layout: &Layout, fragments: &OMap<String, Fragment>) -> bool {
    let rows = layout.parts.iter().flat_map(|part| match part {
        Part::Row(row) => std::slice::from_ref(row),
        Part::Include(inc) => oget(fragments, inc.src.as_str()).map_or(&[][..], |f| &f.rows),
    });
    let keys: Vec<(&Row, &Key)> = rows.flat_map(|r| r.cells.iter().filter_map(as_key).map(move |k| (r, k))).collect();
    let types = |(row, k): &(&Row, &Key), extra: &str, sends: &[&str]| {
        let own = [&row.condition, &k.condition].into_iter().flatten();
        own.clone().chain(k.variants.iter().map(|v| &v.condition)).flat_map(|c| &c.any_of).flatten().any(|t| {
            t.name == "table-extra" && !t.negated && t.values.as_ref().is_none_or(|v| v.iter().any(|v| v == extra))
        }) || own.count() == 0 && oget(&k.attrs.actions, "send").is_some_and(|s| sends.contains(&s.as_str()))
    };
    [("semicolon", [";", "shortcut:press_u003b"]), ("star", ["*", "shortcut:press_u002a"])]
        .iter()
        .all(|(extra, sends)| keys.iter().any(|k| types(k, extra, sends)))
}

// 双拼 on a grouped board of every letter, as the engine's types_all takes it
fn ims(layout: &Layout, fragments: &OMap<String, Fragment>, sources: &Sources) -> Vec<String> {
    let list = |l: &[&str]| l.iter().map(|s| s.to_string()).collect();
    match layout.family.as_str() {
        "letters" if table_extras(layout, fragments) => list(&["pinyin", "shuangpin", "english", "table"]),
        "letters" => list(&["pinyin", "shuangpin", "english"]),
        "nine" => list(&["pinyin", "shuangpin", "english"]),
        "grouped" => {
            let groups = groups_of(layout, &base_fragments(layout, sources));
            let whole = ('a'..='z').all(|c| groups.iter().any(|g| g.contains(c)));
            if whole { list(&["pinyin", "shuangpin"]) } else { list(&["pinyin"]) }
        }
        f if ZHUYIN_FAMILIES.contains(&f) => list(&["pinyin"]),
        LUAN17 => list(&["shuangpin"]),
        _ => Vec::new(),
    }
}

struct Shown {
    errors: Vec<Finding>,
    pad_needs: OMap<String, Vec<String>>,
    pad_lacks: Vec<Finding>,
    blank: Vec<Finding>,
    bottom_left: Option<Finding>,
    tight: Vec<Finding>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Screen {
    pub width_dp: i32,
    pub turned: bool,
    pub tall_dp: i32,
}

impl Screen {
    pub fn large(&self) -> bool {
        crate::rules::screen_shape::large_short_side(self.width_dp, self.tall_dp)
    }
}

pub const SCREENS: [Screen; 5] = [
    Screen { width_dp: 360, turned: false, tall_dp: 780 },
    Screen { width_dp: 412, turned: false, tall_dp: 915 },
    Screen { width_dp: 800, turned: true, tall_dp: 360 },
    Screen { width_dp: 600, turned: false, tall_dp: 841 },
    Screen { width_dp: 344, turned: false, tall_dp: 882 },
];

/// The numbers are the board's (`keyboard_sizes`), which this crate cannot read: board's keyboard_sizes_parity test keeps
/// them in step, LayoutCheckHeightsTest the Kotlin ones.
pub fn keys_dp(s: &Screen, compact: bool) -> i32 {
    if !screen_shape::landscape(s.turned, s.width_dp) {
        s.tall_dp * (if compact { COMPACT_PERCENT } else { NORMAL_PERCENT }) / PERCENT
    } else {
        ROWS * if s.large() {
            if compact { LARGE_COMPACT_ROW_DP } else { LARGE_ROW_DP }
        } else if compact {
            COMPACT_ROW_DP
        } else {
            ROW_DP
        }
    }
}

/// The lowest the keys may get turned (KeyboardHeightCap): checked here too, so marks are seen at a small phone's height.
pub const LOWEST_DP: i32 = 4 * 36;

const NORMAL_PERCENT: i32 = 30;
const COMPACT_PERCENT: i32 = 20;
const PERCENT: i32 = 100;
const ROWS: i32 = 4;
const ROW_DP: i32 = 48;
const COMPACT_ROW_DP: i32 = 34;
const LARGE_ROW_DP: i32 = 56;
const LARGE_COMPACT_ROW_DP: i32 = 48;

const DENSITY: f64 = 2.625;

pub struct Scene {
    pub name: String,
    pub env: Env,
}

/// Every [SCREENS] × normal and compact (× split), every field, 地球键 on and off, each of [ims] with and without
/// composing; a number board per pad.
pub fn scenes(layout: &Layout, ims: &[String], pads: &[String]) -> Vec<Scene> {
    let mut out = Vec::new();
    let splits: &[bool] = if layout.on_split == OnSplit::Split { &[false, true] } else { &[false] };
    let pad_inputs: Vec<(String, Input)> =
        pads.iter().map(|p| (p.clone(), Input { pad: Some(p.clone()), ..Input::default() })).collect();
    let first = pad_inputs.first().map(|(_, i)| i.clone()).unwrap_or_default();
    // only the side column is ever drawn with it on, and in every form the app draws the column in
    let backspace_top = layout.family == EXPANDED_SIDE && features(layout).contains(&BACKSPACE_TOP);
    // the bar while typing as the app draws it for each kind of input method: pinyin's tones or strokes with the key
    // between, either list; a table's strokes; 笔画's none
    let bar = layout.family == EXPANDED_BOTTOM;
    let mut form = |name: String, at: &dyn Fn(Input) -> Env| {
        out.push(Scene { name: name.clone(), env: at(first.clone()) });
        if backspace_top {
            out.push(Scene {
                name: format!("{name} backspace-top"),
                env: at(Input { under_backspace_on_top: true, ..first.clone() }),
            });
        }
        if bar {
            let forms = [
                ("tones", true, true, true, false),
                ("strokes", true, true, false, true),
                ("table", false, true, false, false),
                ("stroke", false, false, false, true),
            ];
            for (n, kinds, strokes, tones, singles) in forms {
                out.push(Scene {
                    name: format!("{name} {n}"),
                    env: at(Input {
                        composing: true,
                        filter_kinds: kinds,
                        filter_strokes: strokes,
                        filter_tones: tones,
                        filter_singles: singles,
                        ..first.clone()
                    }),
                });
            }
        }
    };
    for s in &SCREENS {
        for compact in [false, true] {
            for &split in splits {
                let name = format!(
                    "{}dp{}{}{}",
                    s.width_dp,
                    if s.turned { " turned" } else { "" },
                    if compact { " compact" } else { "" },
                    if split { " split" } else { "" }
                );
                form(name, &|i| env(s, compact, split, i, keys_dp(s, compact)));
            }
        }
    }
    for s in SCREENS.iter().filter(|s| s.turned) {
        form(format!("{}dp turned {LOWEST_DP}dp", s.width_dp), &|i| env(s, false, false, i, LOWEST_DP));
    }
    let s = &SCREENS[0];
    let inputs: Vec<(String, Input)> = if !pads.is_empty() {
        pad_inputs.into_iter().skip(1).map(|(pad, input)| (format!("pad={pad}"), input)).collect()
    } else {
        let mut v = Vec::new();
        for (name, input) in im_inputs(ims) {
            for field in FIELDS {
                for lang in [true, false] {
                    for composing in [false, true] {
                        let n = format!(
                            "{name} field={field}{}{}",
                            if lang { "" } else { " no-lang-key" },
                            if composing { " composing" } else { "" }
                        );
                        v.push((n, Input { field: Some(field.into()), lang_key: lang, composing, ..input.clone() }));
                    }
                }
            }
        }
        v
    };
    for (name, input) in inputs {
        out.push(Scene {
            name: format!("{}dp {name}", s.width_dp),
            env: env(s, false, false, input, keys_dp(s, false)),
        });
    }
    out
}

const FIELDS: [&str; 3] = ["text", "url", "email"];

fn im_inputs(ims: &[String]) -> Vec<(String, Input)> {
    let ime = |name: &str| Input { ime: Some(name.into()), ..Input::default() };
    let mut out = Vec::new();
    for im in ims {
        match im.as_str() {
            "shuangpin" => {
                let sp = |scheme: &str, types: &[&str]| Input {
                    scheme: Some(scheme.into()),
                    scheme_types: types.iter().map(|t| t.to_string()).collect(),
                    ..ime("shuangpin")
                };
                out.push(("shuangpin".to_string(), sp("Ziranma", &[])));
                out.push(("shuangpin(Xiaohe)".to_string(), sp("Xiaohe", &[])));
                out.push(("shuangpin(MS)".to_string(), sp("MS", &["semicolon"])));
            }
            "table" => {
                out.push(("table".to_string(), Input { table: Some("wbx".into()), roots: true, ..ime("table") }));
                out.push((
                    "table(star)".to_string(),
                    Input {
                        table: Some("cangjie".into()),
                        table_extra: Some("star".into()),
                        table_look_up: true,
                        ..ime("table")
                    },
                ));
            }
            _ => out.push((im.clone(), ime(im))),
        }
    }
    if out.is_empty() {
        out.push((String::new(), Input::default()));
    }
    out
}

fn env(s: &Screen, compact: bool, split: bool, input: Input, height_dp: i32) -> Env {
    let mut e = Env::new(f64::from(s.width_dp) * DENSITY, f64::from(height_dp) * DENSITY, DENSITY);
    e.landscape = screen_shape::landscape(s.turned, s.width_dp);
    e.compact = compact;
    e.split = split;
    e.input = input;
    e.texts = Texts { ime_name: "拼音".into(), return_label: "换行".into(), ..Texts::default() };
    e
}

pub(crate) fn plain_theme() -> Rc<Theme> {
    Rc::new(Theme {
        name: "check".into(),
        dark: false,
        version: "1".into(),
        colors: Vec::new(),
        styles: Rc::new(Vec::new()),
        fonts: Vec::new(),
        icons: Vec::new(),
        picture: None,
        variants: (true, false),
        base_colors: Vec::new(),
        dark_colors: None,
        meta: None,
        system_colors: Default::default(),
        sound_files: Vec::new(),
        key_sounds: Default::default(),
        dark_picture: None,
        tinted_icons: Vec::new(),
        pet: None,
    })
}

fn shown(layout: &Layout, fragments: &OMap<String, Fragment>, scenes: &[Scene]) -> Shown {
    let mut errors: OMap<(i32, String), Finding> = Vec::new();
    let mut blank: OMap<i32, Finding> = Vec::new();
    let mut pad_needs: OMap<String, Vec<String>> = Vec::new();
    let mut pad_lacks = Vec::new();
    let mut bottom_left: Option<Finding> = None;
    let mut tight: OMap<i32, Finding> = Vec::new();
    let theme = plain_theme();
    for scene in scenes {
        let built =
            SceneBuilder::new(theme.clone(), &scene.env, &FixedMeasurer, &Material, None).build(layout, fragments);
        for p in built.problems() {
            let k = (p.line, p.message.clone());
            if oget(&errors, &k).is_none() {
                errors.push((k, found(p.line, "scene", &[&scene.name, &p.message])));
            }
        }
        let Some(rows) = expand::rows(layout, fragments, &scene.env, None).or_null() else { continue };
        let items = || rows.iter().flat_map(|r| &r.items);
        let keys: Vec<&ExpandedKey> = items()
            .filter_map(|i| match i {
                Item::Key(k) => Some(k.as_ref()),
                _ => None,
            })
            .collect();
        let scrolls: Vec<&Slot> = items()
            .filter_map(|i| match i {
                Item::Slot(s) if s.kind == reader::SCROLL => Some(s),
                _ => None,
            })
            .collect();
        if let Some(scene_built) = built.value() {
            for (node, slot) in scene_built.slots.iter().filter(|n| n.kind == reader::SCROLL).zip(&scrolls) {
                let along =
                    if node.direction == Direction::Vertical { node.bounds.height() } else { node.bounds.width() };
                if along / f64::from(node.show) / scene.env.density < SCROLL_ITEM_DP
                    && oget(&tight, &slot.line).is_none()
                {
                    tight.push((slot.line, found(slot.line, "scroll-tight", &[])));
                }
            }
        }
        // the space bar is its face (the symbols' is blank)
        for k in &keys {
            let empty = k.label.as_deref().is_none_or(|l| l.chars().all(crate::kt::is_whitespace));
            if empty
                && k.icon.is_none()
                && k.key.letters.is_none()
                && k.attrs.kind.as_deref() != Some("space")
                && oget(&blank, &k.key.line).is_none()
            {
                blank.push((k.key.line, found(k.key.line, "blank", &[&k.key.id, &scene.name])));
            }
        }
        if let Some(pad) = &scene.env.input.pad
            && oget(&pad_needs, pad.as_str()).is_none()
        {
            pad_needs.push((pad.clone(), pad_needs_of(&keys)));
            let column: Vec<String> = scrolls
                .iter()
                .filter_map(|slot| scroll_category(&scene.env, &slot.kind, slot.list.as_deref()))
                .filter_map(|c| scroll_defaults::of(&c))
                .flatten()
                .filter_map(|i| match i {
                    ScrollItem::Text { text, .. } => Some(text),
                    ScrollItem::Command(_) => None,
                })
                .collect();
            pad_lacks.extend(pad_lacks_of(pad, &keys, &column));
        }
        if bottom_left.is_none() && (layout.family == "number" || layout.family == "symbols") {
            let last: &[Item] = rows.last().map_or(&[], |r| &r.items);
            bottom_left = bottom_left_of(&layout.family, last);
        }
    }
    Shown {
        errors: errors.into_iter().map(|(_, f)| f).collect(),
        pad_needs,
        pad_lacks,
        blank: blank.into_iter().map(|(_, f)| f).collect(),
        bottom_left,
        tight: tight.into_iter().map(|(_, f)| f).collect(),
    }
}

fn send_of(k: &ExpandedKey) -> Option<&str> {
    oget(&k.attrs.actions, "send").map(String::as_str)
}

// what every number field needs of its pad: the digits by what they type, ⌫, Return, 返回
fn pad_needs_of(keys: &[&ExpandedKey]) -> Vec<String> {
    let types: HashSet<String> = keys.iter().filter_map(|k| typed(send_of(k))).collect();
    let roles: HashSet<&str> = keys.iter().filter_map(|k| k.attrs.role.as_deref()).collect();
    (0..=9)
        .map(|d| d.to_string())
        .filter(|d| !types.contains(d))
        .chain(["backspace", "enter", "back"].into_iter().filter(|r| !roles.contains(r)).map(str::to_string))
        .collect()
}

// the lowest compact landscape keyboard gives the built-in columns about 25 dp an item
const SCROLL_ITEM_DP: f64 = 20.0;

// the full pad's `-` and `.`, as every number field has it; [column]: what the scroll columns show there by default,
// which the user may change
fn pad_lacks_of(pad: &str, keys: &[&ExpandedKey], column: &[String]) -> Option<Finding> {
    let mut types: HashSet<String> = keys.iter().filter_map(|k| typed(send_of(k))).collect();
    types.extend(column.iter().cloned());
    let wanted: &[&str] = if pad == "full" { &["-", "."] } else { &[] };
    let told: Vec<&str> = wanted.iter().copied().filter(|t| !types.contains(*t)).collect();
    (!told.is_empty()).then(|| found(0, "pad-lacks", &[pad, &told.join(" ")]))
}

/// What a key's tap types, where that is text.
pub(crate) fn typed(send: Option<&str>) -> Option<String> {
    let send = send?;
    if let Some(k) = send.strip_prefix("sym:KP_") {
        return keypad(k).map(str::to_string);
    }
    if send == "sym:space" {
        return Some(" ".into());
    }
    if let Some(s) = send.strip_prefix("sym:") {
        return (len16(s) == 1).then(|| s.to_string());
    }
    if let Some(s) = send.strip_prefix("keypad:") {
        return Some(s.into());
    }
    if let Some(t) = send.strip_prefix("action:tone-") {
        return TONES.iter().find(|(n, _)| *n == t).map(|(_, m)| m.to_string());
    }
    if let Some(s) = send.strip_prefix("commit:") {
        return Some(s.into());
    }
    if send.starts_with("code:") {
        return reader::code_point(send).filter(|&cp| cp < SUPPLEMENTARY).and_then(char::from_u32).map(String::from);
    }
    if send.contains(':') && len16(send) > 1 {
        return None;
    }
    (send.chars().count() == 1).then(|| send.to_string())
}

const TONES: [(&str, &str); 5] = [("1", "ˉ"), ("2", "ˊ"), ("3", "ˇ"), ("4", "ˋ"), ("5", "˙")];

const SUPPLEMENTARY: u32 = 0x10000;

fn keypad(name: &str) -> Option<&'static str> {
    const DIGITS: [&str; 10] = ["0", "1", "2", "3", "4", "5", "6", "7", "8", "9"];
    const NAMED: [(&str, &str); 7] = [
        ("Decimal", "."),
        ("Subtract", "-"),
        ("Add", "+"),
        ("Multiply", "*"),
        ("Divide", "/"),
        ("Separator", ","),
        ("Equal", "="),
    ];
    DIGITS.iter().find(|d| **d == name).copied().or_else(|| NAMED.iter().find(|(n, _)| *n == name).map(|(_, t)| *t))
}

fn bottom_left_of(family: &str, items: &[Item]) -> Option<Finding> {
    let want: [&str; 2] = if family == "number" { ["symbols", "back"] } else { ["back", "numbers"] };
    let first: HashSet<Option<&str>> = items
        .iter()
        .take(2)
        .map(|i| match i {
            Item::Key(k) => k.attrs.role.as_deref(),
            _ => None,
        })
        .collect();
    let wanted: HashSet<Option<&str>> = want.iter().map(|w| Some(*w)).collect();
    (first != wanted).then(|| found(0, "bottom-left", &[&want.join(" ")]))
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

pub fn base_fragments(base: &Layout, sources: &Sources) -> OMap<String, Fragment> {
    let mut out: OMap<String, Fragment> = Vec::new();
    for p in &base.parts {
        if let Part::Include(inc) = p
            && let Some(f) = sources.fragment(&inc.src)
        {
            oput(&mut out, inc.src.clone(), f.clone());
        }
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

/// Kotlin `Sight`: what the eye takes a key's text for.
mod sight {
    use crate::categories::{self, Cat};
    use crate::kt::{is_whitespace, trim};

    // one letter or digit, or 1 to 4 letters, as [seen] reads them: e, ｅ, е, é, qw; not 123, .com, Emoji, nor DEL
    pub fn reads_as_letters(text: &str) -> bool {
        let signs = seen(text);
        if signs.len() == 1 {
            return signs[0] == 'L' || signs[0] == 'D';
        }
        (2..=4).contains(&signs.len())
            && signs.iter().all(|&s| s == 'L' || s == ';')
            && signs.contains(&'L')
            && !KEY_WORDS.contains(&trim(text).to_uppercase().as_str())
    }

    const KEY_WORDS: [&str; 13] =
        ["DEL", "ESC", "TAB", "FN", "ALT", "CTRL", "OK", "GO", "DONE", "NEXT", "SEND", "BACK", "EN"];

    fn seen(text: &str) -> Vec<char> {
        text.chars()
            .filter(|&c| {
                let cp = u32::from(c);
                !(BLANKS.contains(&cp)
                    || holds(&IGNORABLE, cp)
                    || (holds(&ASTRAL_MARKS, cp) && !holds(&ASTRAL_LETTERS, cp))
                    || (cp < 0x10000
                        && (is_whitespace(c) || matches!(categories::of(c), Some(Cat::Format | Cat::Mark)))))
            })
            .map(sign)
            .collect()
    }

    // fullwidth forms count as ASCII (common code has no NFKC); the tone marks ˉ ˊ ˇ ˋ are letters on purpose
    fn sign(c: char) -> char {
        let cp = u32::from(c);
        if cp >= 0x10000 {
            return if (0x1D7CE..=0x1D7FF).contains(&cp) || (0x1FBF0..=0x1FBF9).contains(&cp) {
                'D'
            } else if (0x1D400..=0x1D7CD).contains(&cp) || holds(&ASTRAL_LETTERS, cp) {
                'L'
            } else {
                '?'
            };
        }
        let f = if (0xFF01..=0xFF5E).contains(&cp) { cp - 0xFEE0 } else { cp };
        let fc = char::from_u32(f).unwrap_or(c);
        if fc == ';' {
            ';'
        } else if holds(&NO_LETTERS, f) {
            '?'
        } else if categories::of(fc) == Some(Cat::Letter) || (0x249C..=0x24E9).contains(&f) {
            'L'
        } else if categories::of(fc) == Some(Cat::Number) {
            'D'
        } else {
            '?'
        }
    }

    // pairs of (first, last)
    fn holds(pairs: &[u32], cp: u32) -> bool {
        pairs.chunks(2).any(|p| cp >= p[0] && cp <= p[1])
    }

    const IGNORABLE: [u32; 34] = [
        0x00AD, 0x00AD, 0x034F, 0x034F, 0x061C, 0x061C, 0x115F, 0x1160, 0x17B4, 0x17B5, 0x180B, 0x180F, 0x200B, 0x200F,
        0x202A, 0x202E, 0x2060, 0x206F, 0x3164, 0x3164, 0xFE00, 0xFE0F, 0xFEFF, 0xFEFF, 0xFFA0, 0xFFA0, 0xFFF0, 0xFFF8,
        0x1BCA0, 0x1BCA3, 0x1D173, 0x1D17A, 0xE0000, 0xE0FFF,
    ];

    const BLANKS: [u32; 2] = [0x2800, 0x1D159];

    // generated from Python's unicodedata (Unicode 17), stretches under 256 apart merged: only makes the check stricter
    const ASTRAL_MARKS: [u32; 38] = [
        0x101FD, 0x1037A, 0x10A01, 0x10AE6, 0x10D24, 0x10D6D, 0x10EAB, 0x1172B, 0x1182C, 0x11D97, 0x11EF3, 0x11F5A,
        0x13440, 0x13455, 0x1611E, 0x1612F, 0x16AF0, 0x16B36, 0x16F4F, 0x16FF1, 0x1BC9D, 0x1BC9E, 0x1CF00, 0x1CF46,
        0x1D165, 0x1D244, 0x1DA00, 0x1DAAF, 0x1E000, 0x1E136, 0x1E2AE, 0x1E2EF, 0x1E4EC, 0x1E6F5, 0x1E8D0, 0x1E94A,
        0xE0100, 0xE01EF,
    ];

    const ASTRAL_LETTERS: [u32; 12] =
        [0x1D18F, 0x1D194, 0x1F110, 0x1F12E, 0x1F130, 0x1F149, 0x1F150, 0x1F169, 0x1F170, 0x1F18A, 0x1F1E6, 0x1F1FF];

    const NO_LETTERS: [u32; 18] = [
        0x1100, 0x11FF, 0x2E80, 0x2FDF, 0x3000, 0x31FF, 0x3400, 0x4DBF, 0x4E00, 0x9FFF, 0xA960, 0xA97F, 0xAC00, 0xD7FF,
        0xF900, 0xFAFF, 0xFF65, 0xFFDC,
    ];
}

/// A key of an app name writing a long press, corner, swipe or letters other than the app key's: ignored, so the file is told.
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
    for i in ignored.iter().filter(|i| i.line > 0) {
        push_new(&mut told, (i.line, "held", i.key.clone()));
    }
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
