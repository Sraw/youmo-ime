//! The app's own boards and fragments, which a user's layout is checked against, and the families and bases there are.
use super::super::model::*;
use super::super::reader;
use super::{keys_of, push_new, states};
use crate::keys::{KeyId, default_marks};
use crate::kt::{OMap, oget, oput};
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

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

    pub(super) fn names(&self) -> &HashSet<String> {
        self.names.get_or_init(|| app_names(self))
    }

    pub(super) fn taps(&self) -> &HashMap<KeyId, Vec<HashSet<String>>> {
        self.taps.get_or_init(|| taps_by_name(self))
    }

    pub(super) fn has_layout(&self, id: &str) -> bool {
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

pub(super) fn family_base(family: &str) -> Option<&'static str> {
    FAMILY_BASE.iter().find(|(f, _)| *f == family).map(|(_, b)| *b)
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

fn app_names(sources: &Sources) -> HashSet<String> {
    let mut out = HashSet::new();
    for (id, _) in &sources.layouts {
        let Some(l) = sources.layout(id) else { continue };
        out.extend(default_marks::nodes(l, &base_fragments(l, sources)).into_iter().map(|(n, _)| n));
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
