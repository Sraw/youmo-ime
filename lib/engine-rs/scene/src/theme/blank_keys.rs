//! Kotlin `BlankKeys`: a theme that hides everything on shift, backspace, space or enter, in some scene or state, and
//! lays no picture there instead, leaves a key no one can find; packs are refused for it (rule 5).
use crate::engine::env::Env;
use crate::engine::measure::{FixedMeasurer, Material};
use crate::engine::scene_builder::SceneBuilder;
use crate::kt::OMap;
use crate::layout::model::{Fragment, Layout};
use crate::rules::split_keyboard::Dock;
use crate::scene::{KeyState, States};
use crate::theme::Theme;
use crate::theme::cascade::Cascades;
use crate::theme::reader::distinct;
use crate::theme::selector::Set;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::rc::Rc;

pub const REQUIRED_ROLES: [&str; 4] = ["shift", "backspace", "space", "enter"];
/// Bumped when what is found changes: a pack checked under another rule is checked again (Android's stamp).
pub const RULE: i32 = 5;
const FORMS: [&str; 7] = ["compact", "landscape", "floating", "split", "one-handed", "dark", "flat"];
const MAX_SCENE_SETS: usize = 512;
// scene sets a board is asked in × state sets × the selectors each is asked of: refused past it too
const MAX_WORK: u64 = 1_000_000;
const DECIDING: usize = 3;
const KEYBOARD: &str = "keyboard=";

#[derive(Clone, Debug)]
pub struct Board {
    pub layout: Layout,
    pub fragments: OMap<String, Fragment>,
    pub id: String,
    pub base: Option<String>,
}

impl Board {
    pub fn new(layout: Layout) -> Board {
        Board { id: layout.id.clone(), layout, fragments: Vec::new(), base: None }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Blank {
    pub board: String,
    pub key: String,
    pub scenes: Set,
    pub states: States,
}

impl Blank {
    pub fn too_many() -> Blank {
        Blank { board: "*".into(), key: "*".into(), scenes: Set::new(), states: States::new() }
    }
}

impl std::fmt::Display for Blank {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.board == "*" {
            return write!(f, "too many scenes together to check");
        }
        write!(f, "{}/{}", self.board, self.key)?;
        for s in &self.scenes {
            write!(f, " @{s}")?;
        }
        for s in &self.states {
            write!(f, ":{}", s.xml())?;
        }
        Ok(())
    }
}

/// Kotlin `unions`: every union of up to three of [sets], in the order first met, or None past [MAX_SCENE_SETS].
fn unions<T: Ord + Clone>(sets: &[BTreeSet<T>], possible: &dyn Fn(&BTreeSet<T>) -> bool) -> Option<Vec<BTreeSet<T>>> {
    let each: Vec<&BTreeSet<T>> = sets.iter().filter(|s| !s.is_empty() && possible(s)).collect();
    let mut out: Vec<BTreeSet<T>> = vec![BTreeSet::new()];
    let mut last: Vec<BTreeSet<T>> = vec![BTreeSet::new()];
    for _ in 0..DECIDING {
        let mut next = Vec::new();
        for u in &last {
            for s in &each {
                let v: BTreeSet<T> = u.union(s).cloned().collect();
                if possible(&v) && !out.contains(&v) {
                    out.push(v.clone());
                    next.push(v);
                    if out.len() > MAX_SCENE_SETS {
                        return None;
                    }
                }
            }
        }
        last = next;
    }
    Some(out)
}

fn possible(scenes: &Set) -> bool {
    let typed: Vec<&String> = scenes.iter().filter(|s| s.contains('=')).collect();
    let names: HashSet<&str> = typed.iter().map(|s| s.split('=').next().unwrap_or("")).collect();
    if names.len() < typed.len() {
        return false;
    }
    scenes.iter().filter(|s| ["floating", "split", "one-handed"].contains(&s.as_str())).count() <= 1
}

fn env(scenes: &Set, board: &str, base: Option<&str>) -> Env {
    let mut e = Env::new(1080.0, 700.0, 2.75);
    e.landscape = scenes.contains("landscape");
    e.compact = scenes.contains("compact");
    e.floating = scenes.contains("floating").then_some(1.0);
    e.split = scenes.contains("split");
    e.one_handed = if scenes.contains("one-handed") { Dock::Left } else { Dock::Full };
    e.dark = scenes.contains("dark");
    e.flat = scenes.contains("flat");
    e.typed = Some(scenes.iter().filter(|s| !FORMS.contains(&s.as_str())).cloned().collect());
    e.board = Some(board.into());
    e.base = base.map(str::to_string);
    e
}

/// Kotlin `BlankKeys.find`: up to [limit] blank keys over [boards], trying every scene and state set the theme's
/// fill, hidden and sticker styles could combine into.
pub fn find(theme: &Rc<Theme>, boards: &[Board], limit: usize) -> Vec<Blank> {
    let deciding: Vec<&crate::theme::selector::Selector> = theme
        .styles
        .iter()
        .filter(|s| s.values.iter().any(|(k, _)| k == "fill" || k == "hidden" || k == "sticker"))
        .flat_map(|s| s.selectors.iter())
        .filter(|s| s.widget == "key")
        .collect();
    let scene_sets = distinct(deciding.iter().map(|s| s.scenes.clone()));
    let Some(scene_sets) = unions(&scene_sets, &possible) else { return vec![Blank::too_many()] };
    let state_sets: Vec<States> = distinct(
        deciding
            .iter()
            .map(|s| s.states.iter().filter_map(|x| KeyState::of(x)).filter(|x| *x != KeyState::Pressed).collect()),
    );
    let Some(state_sets) = unions(&state_sets, &|_| true) else { return vec![Blank::too_many()] };
    // each board with the scenes it is asked in: a board's own @keyboard= is always on, so a set of none and the set of
    // its own are asked once
    let mut seen: HashSet<(&str, Set)> = HashSet::new();
    let mut asked = Vec::new();
    for scenes in &scene_sets {
        let named = scenes.iter().find_map(|s| s.strip_prefix(KEYBOARD));
        let rest: Set = scenes.iter().filter(|s| !s.starts_with(KEYBOARD)).cloned().collect();
        for b in boards {
            let other = named.is_some_and(|n| n != b.layout.id && Some(n) != b.base.as_deref());
            if !other && seen.insert((&b.id, rest.clone())) {
                asked.push((b, scenes, rest.clone()));
            }
        }
    }
    let selectors = theme.styles.iter().flat_map(|s| &s.selectors).filter(|s| s.widget == "key").count();
    // 64 bits: the theme maker's wasm has usize of 32, where the product wraps
    if asked.len() as u64 * state_sets.len() as u64 * selectors as u64 > MAX_WORK * boards.len() as u64 {
        return vec![Blank::too_many()];
    }
    let cascades = Cascades::new(theme.clone());
    let mut out = Vec::new();
    let mut expanded: HashMap<String, HashMap<String, Vec<crate::engine::expand::ExpandedKey>>> = HashMap::new();
    for (b, scenes, rest) in asked {
        let e = env(&rest, &b.layout.id, b.base.as_deref());
        let builder = SceneBuilder::new(theme.clone(), &e, &FixedMeasurer, &Material, Some(&cascades));
        let cache = expanded.entry(b.id.clone()).or_default();
        for (key, states) in builder.blanks(&b.layout, &b.fragments, &REQUIRED_ROLES, &state_sets, cache) {
            out.push(Blank { board: b.id.clone(), key, scenes: scenes.clone(), states });
            if out.len() >= limit {
                return out;
            }
        }
    }
    out
}
