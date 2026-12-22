//! `RimeCompose.kt`: the part of Rime's config compiler that puts a theme's YAML files together, over [yaml]'s trees:
//! `__include: file:/path` (a trailing `?` optional), then the node's own keys over it, `__merge`, `__append`, `__patch`
//! and last `<file>.custom.yaml`'s `patch:`; a key's `/+` appends or merges, `/=` replaces; `@N`, `@last`, `@next`,
//! `@before N`, `@after N` index a list. Written from Rime's documentation of its config format, none of its code.
//!
//! A tree read is never changed (an alias's value is shared): what is edited is copied. Trime's own files and files not
//! in the pack are skipped. A skin is hostile: references at most [MAX_CHAIN] deep and [MAX_REFERENCES] distinct, at most
//! [MAX_NODES] nodes built, [MAX_LEVELS] deep; past one, or a node including itself, a BROKEN error. One instance
//! shares those limits and what it has composed over every file it is asked for.

use super::look::{Reason, SkinError};
use super::yaml::{self, Node, Y};
use crate::kt::{OBuild, OMap, oget, oput, trim};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// References nested in references (a theme on a theme on a base): real ones go three or four deep.
pub const MAX_CHAIN: i32 = 16;
/// Distinct nodes referred to; a theme refers to one many times (a key style on every key).
pub const MAX_REFERENCES: i32 = 256;
pub const MAX_NODES: i64 = 200_000;
/// Levels of what is put together: references nested as deep as they may be, each as deep as YAML reads, which an
/// Android thread's stack holds. [MAX_CHAIN] alone does not bound it: one composed before may stand at the bottom of
/// the next, and that at the bottom of another.
pub const MAX_LEVELS: usize = MAX_CHAIN as usize * yaml::MAX_DEPTH;

pub const DIRECTIVES: [&str; 4] = ["__include", "__patch", "__append", "__merge"];
const BUILT_IN: [&str; 2] = ["trime", "default"];
const CUSTOM: &str = ".custom";
const ADD: &str = "/+";
const SET: &str = "/=";

type R<T> = Result<T, SkinError>;
type Key = (String, Vec<String>);

/// [root] put together, and the references skipped, as written.
pub struct Composed {
    pub root: Y,
    pub skipped: Vec<String>,
}

// a node composed; what it cost and skipped counted again where it is used again
#[derive(Clone)]
struct Done {
    value: Y,
    cost: i64,
    // under it
    levels: usize,
    skipped: Vec<String>,
}

fn broken<T>(why: String) -> R<T> {
    Err(SkinError::with(Reason::Broken, why))
}

fn bare(k: &str) -> &str {
    let k = k.strip_suffix(ADD).unwrap_or(k);
    k.strip_suffix(SET).unwrap_or(k)
}

fn map(m: OMap<String, Y>) -> Y {
    Some(Rc::new(Node::Map(m)))
}

fn list(l: Vec<Y>) -> Y {
    Some(Rc::new(Node::List(l)))
}

fn add_all(to: &mut Vec<String>, from: &[String]) {
    for s in from {
        if !to.contains(s) {
            to.push(s.clone());
        }
    }
}

/// [files]: a file's tree by its id (`base` for `base.yaml`), none where the pack has none.
pub struct RimeCompose<'f> {
    files: &'f mut dyn FnMut(&str) -> R<Y>,
    trees: HashMap<String, Y>,
    done: HashMap<Key, Done>,
    busy: HashSet<Key>,
    skipped: Vec<String>,
    nodes: i64,
    chain: i32,
    references: i32,
    // where the node being composed goes in the whole, and the deepest a part of it does
    level: usize,
    deepest: usize,
}

impl<'f> RimeCompose<'f> {
    pub fn new(files: &'f mut dyn FnMut(&str) -> R<Y>) -> RimeCompose<'f> {
        RimeCompose {
            files,
            trees: HashMap::new(),
            done: HashMap::new(),
            busy: HashSet::new(),
            skipped: Vec::new(),
            nodes: 0,
            chain: 0,
            references: 0,
            level: 0,
            deepest: 0,
        }
    }

    /// The file [root] (its id [id], which its own references and its `.custom.yaml` go by) put together.
    pub fn compose(&mut self, root: Y, id: &str) -> R<Composed> {
        self.skipped = Vec::new();
        self.trees.insert(id.to_string(), root.clone());
        let key: Key = (id.to_string(), Vec::new());
        let v = match self.done.get(&key).cloned() {
            Some(d) => self.reuse(&d)?,
            None => self.fresh(root, key)?,
        };
        Ok(Composed { root: v, skipped: self.skipped.clone() })
    }

    fn tree(&mut self, id: &str) -> R<Y> {
        if !self.trees.contains_key(id) {
            let t = (self.files)(id)?;
            self.trees.insert(id.to_string(), t);
        }
        Ok(self.trees[id].clone())
    }

    fn reuse(&mut self, d: &Done) -> R<Y> {
        self.tick(d.cost)?;
        self.reach(self.level + d.levels)?;
        add_all(&mut self.skipped, &d.skipped);
        Ok(d.value.clone())
    }

    fn fresh(&mut self, raw: Y, key: Key) -> R<Y> {
        self.refer()?;
        self.busy.insert(key.clone());
        let from = self.nodes;
        let seen = std::mem::take(&mut self.skipped);
        let (v, levels) = self.levels(|c| c.node(&raw, None, false, &key.0, key.1.is_empty()))?;
        let inner = std::mem::replace(&mut self.skipped, seen);
        add_all(&mut self.skipped, &inner);
        self.done.insert(key.clone(), Done { value: v.clone(), cost: self.nodes - from, levels, skipped: inner });
        self.busy.remove(&key);
        Ok(v)
    }

    fn refer(&mut self) -> R<()> {
        self.references += 1;
        if self.references > MAX_REFERENCES {
            return broken(format!("past {MAX_REFERENCES} references"));
        }
        Ok(())
    }

    fn tick(&mut self, n: i64) -> R<()> {
        self.nodes += n;
        if self.nodes > MAX_NODES {
            return broken(format!("past {MAX_NODES} nodes"));
        }
        Ok(())
    }

    fn reach(&mut self, level: usize) -> R<()> {
        self.deepest = self.deepest.max(level);
        if level > MAX_LEVELS { broken(format!("past {MAX_LEVELS} levels")) } else { Ok(()) }
    }

    // what [make] composes here, and the levels under it
    fn levels(&mut self, make: impl FnOnce(&mut Self) -> R<Y>) -> R<(Y, usize)> {
        let above = std::mem::replace(&mut self.deepest, self.level);
        let v = make(self);
        let levels = self.deepest - self.level;
        self.deepest = self.deepest.max(above);
        Ok((v?, levels))
    }

    // what [make] composes [n] levels under this node
    fn under(&mut self, n: usize, make: impl FnOnce(&mut Self) -> R<Y>) -> R<Y> {
        self.level += n;
        let v = self.reach(self.level).and_then(|()| make(self));
        self.level -= n;
        v
    }

    // [raw] composed in [file]; over [inherited], the value its parent's include gave it, where [merging]
    fn node(&mut self, raw: &Y, inherited: Option<Y>, merging: bool, file: &str, root: bool) -> R<Y> {
        self.tick(1)?;
        if let Some(l) = yaml::list(raw) {
            let mut out = Vec::with_capacity(l.len());
            for x in l {
                out.push(self.under(1, |c| c.node(x, None, false, file, false))?);
            }
            return Ok(list(out));
        }
        let Some(rawm) = yaml::map(raw) else { return Ok(raw.clone()) };
        let base = match oget(rawm, "__include") {
            Some(inc) => self.reference(inc, file)?,
            None => None,
        };
        let base = base.or(inherited.flatten());
        let own: OMap<String, Y> = rawm.iter().filter(|(k, _)| !DIRECTIVES.contains(&k.as_str())).cloned().collect();
        let mut out = if base.is_some() || merging {
            let target = if base.is_some() { base } else { map(Vec::new()) };
            self.merge(target, &own, file)?
        } else {
            self.tick(own.len() as i64)?;
            let mut m = OBuild::new();
            for (k, v) in &own {
                let v = self.under(1, |c| c.node(v, None, false, file, false))?;
                m.put(k.clone(), v);
            }
            map(m.done())
        };
        if let Some(m) = oget(rawm, "__merge").filter(|m| yaml::map(m).is_some()) {
            let target = if yaml::map(&out).is_some() { out } else { map(Vec::new()) };
            out = self.merge(target, yaml::map(m).expect("a map"), file)?;
        }
        if let Some(a) = oget(rawm, "__append").filter(|a| a.is_some()) {
            let existing = if yaml::map(&out).is_some_and(|m| m.is_empty()) { None } else { out };
            let v = self.node(a, None, false, file, false)?;
            out = self.add(existing, v)?;
        }
        if let Some(p) = oget(rawm, "__patch").filter(|p| p.is_some()) {
            if let Some(ps) = yaml::list(p) {
                for one in ps {
                    out = self.patch(out, one, file)?;
                }
            } else {
                out = self.patch(out, p, file)?;
            }
        }
        if root && !file.ends_with(CUSTOM) {
            out = self.patch(out, &Some(Rc::new(Node::Str(format!("{file}{CUSTOM}:/patch?")))), file)?;
        }
        Ok(out)
    }

    // [own]'s keys over [target]: a map's deeper, a list's by index
    fn merge(&mut self, target: Y, own: &OMap<String, Y>, file: &str) -> R<Y> {
        if own.is_empty() {
            return Ok(target);
        }
        if let Some(t) = yaml::map(&target) {
            self.tick(t.len() as i64)?;
            let mut m = OBuild::from(t.clone());
            for (k, v) in own {
                let existing = m.get(bare(k)).cloned().flatten();
                let l = self.under(1, |c| c.leaf(k, v, existing, file))?;
                m.put(bare(k).to_string(), l);
            }
            return Ok(map(m.done()));
        }
        if let Some(t) = yaml::list(&target) {
            self.tick(t.len() as i64)?;
            let mut l: Vec<Y> = t.clone();
            for (k, v) in own {
                let Some(at) = index(bare(k), l.len(), Some(&mut l)) else { continue };
                if at == l.len() {
                    let x = self.under(1, |c| c.leaf(k, v, None, file))?;
                    l.push(x);
                } else {
                    let old = l[at].clone();
                    let x = self.under(1, |c| c.leaf(k, v, old, file))?;
                    l[at] = x;
                }
            }
            return Ok(list(l));
        }
        Ok(target)
    }

    // the value a key of a node's own ([k]: [raw]) leaves where [existing] was
    fn leaf(&mut self, k: &str, raw: &Y, existing: Y, file: &str) -> R<Y> {
        if k.ends_with(ADD) && yaml::map(raw).is_some_and(|m| oget(m, "__include").is_none()) {
            self.node(raw, Some(existing.or_else(|| map(Vec::new()))), true, file, false)
        } else if k.ends_with(ADD) {
            let v = self.node(raw, None, false, file, false)?;
            self.add(existing, v)
        } else if k.ends_with(SET) {
            self.node(raw, None, false, file, false)
        } else {
            self.node(raw, Some(existing), true, file, false)
        }
    }

    // [value] appended to a list or merged into a map: Rime's `/+`
    fn add(&mut self, existing: Y, value: Y) -> R<Y> {
        if existing.is_none() {
            return Ok(value);
        }
        if let (Some(e), Some(v)) = (yaml::list(&existing), yaml::list(&value)) {
            // the copy is new every time: appending one shared list over and over is no small theme
            self.tick((e.len() + v.len()) as i64)?;
            return Ok(list(e.iter().chain(v).cloned().collect()));
        }
        if let (Some(e), Some(v)) = (yaml::map(&existing), yaml::map(&value)) {
            return self.over(e, v);
        }
        Ok(existing)
    }

    // a composed map [value] merged into [target], deeper where both are maps
    fn over(&mut self, target: &OMap<String, Y>, value: &OMap<String, Y>) -> R<Y> {
        self.tick((target.len() + value.len()) as i64)?;
        let mut m = OBuild::from(target.clone());
        for (k, v) in value {
            let key = bare(k);
            let old = m.get(key).cloned().flatten();
            let n = if k.ends_with(SET) {
                v.clone()
            } else if k.ends_with(ADD) {
                self.add(old, v.clone())?
            } else if let (Some(o), Some(x)) = (yaml::map(&old), yaml::map(v)) {
                self.over(o, x)?
            } else {
                v.clone()
            };
            m.put(key.to_string(), n);
        }
        Ok(map(m.done()))
    }

    // one `__patch`: a reference to a map of edits, or the map itself
    fn patch(&mut self, target: Y, p: &Y, file: &str) -> R<Y> {
        // a key's path: its value goes as far under this node
        let parts = |k: &str| bare(k).trim_start_matches('/').split('/').count().min(yaml::MAX_DEPTH);
        let edits: OMap<String, Y> = if let Some(s) = yaml::string(p) {
            let (r, levels) = self.levels(|c| c.reference(&Some(Rc::new(Node::Str(s.to_string()))), file))?;
            let Some(m) = yaml::map(&r) else { return Ok(target) };
            for (k, _) in m {
                self.reach(self.level + parts(k) + levels.saturating_sub(1))?;
            }
            m.clone()
        } else if let Some(m) = yaml::map(p) {
            let mut out = Vec::with_capacity(m.len());
            for (k, v) in m {
                out.push((k.clone(), self.under(parts(k), |c| c.node(v, None, false, file, false))?));
            }
            out
        } else {
            return Ok(target);
        };
        let mut t = target;
        for (k, v) in &edits {
            let path: Vec<&str> = bare(k).trim_start_matches('/').split('/').collect();
            // each part is a level edited by recursion: none deeper than a YAML read is
            if path.len() > yaml::MAX_DEPTH {
                return broken(format!("a patch's path past {} parts", yaml::MAX_DEPTH));
            }
            let append = k.ends_with(ADD);
            t = self.edit(t, &path, 0, &mut |c: &mut RimeCompose<'f>, old: Y| {
                if append { c.add(old, v.clone()) } else { Ok(v.clone()) }
            })?;
        }
        Ok(t)
    }

    // [node] with what is at [path] (from [i]) set to [leaf] of it, copied on the way; unchanged where the path does not fit
    fn edit(
        &mut self,
        node: Y,
        path: &[&str],
        i: usize,
        leaf: &mut dyn FnMut(&mut RimeCompose<'f>, Y) -> R<Y>,
    ) -> R<Y> {
        if i == path.len() {
            return leaf(self, node);
        }
        self.tick(1)?;
        let seg = path[i];
        if seg.is_empty() {
            return self.edit(node, path, i + 1, leaf);
        }
        if seg.starts_with('@') {
            let mut l: Vec<Y> = match &node {
                None => Vec::new(),
                Some(n) => match n.as_ref() {
                    Node::List(l) => {
                        self.tick(l.len() as i64)?;
                        l.clone()
                    }
                    _ => return Ok(node),
                },
            };
            let size = l.len();
            let Some(at) = index(seg, size, Some(&mut l)) else { return Ok(node) };
            let v = self.edit(l.get(at).cloned().flatten(), path, i + 1, leaf)?;
            if at == l.len() {
                l.push(v);
            } else {
                l[at] = v;
            }
            return Ok(list(l));
        }
        let mut m: OMap<String, Y> = match &node {
            None => Vec::new(),
            Some(n) => match n.as_ref() {
                Node::Map(m) => {
                    self.tick(m.len() as i64)?;
                    m.clone()
                }
                _ => return Ok(node),
            },
        };
        let old = oget(&m, seg).cloned().flatten();
        let v = self.edit(old, path, i + 1, leaf)?;
        oput(&mut m, seg.to_string(), v);
        Ok(map(m))
    }

    /// The node [r] names, composed in its file; none (and told) where it is not in the pack.
    fn reference(&mut self, r: &Y, file: &str) -> R<Y> {
        let Some(text) = yaml::string(r).map(trim) else { return Ok(None) };
        let text = text.to_string();
        let optional = text.ends_with('?');
        let r = text.strip_suffix('?').unwrap_or(&text);
        let colon = r.find(':');
        let id = match colon {
            Some(c) if c > 0 => r[..c].to_string(),
            _ => file.to_string(),
        };
        let path: Vec<String> =
            colon.map_or(r, |c| &r[c + 1..]).split('/').filter(|p| !p.is_empty()).map(str::to_string).collect();
        // a theme that is itself `trime.yaml` refers to its own keys
        if (id != file && BUILT_IN.contains(&id.as_str())) || self.tree(&id)?.is_none() {
            if !optional {
                add_all(&mut self.skipped, std::slice::from_ref(&text));
            }
            return Ok(None);
        }
        self.chain += 1;
        if self.chain > MAX_CHAIN {
            return broken(format!("references past {MAX_CHAIN} deep"));
        }
        let v = self.at(&id, &path);
        self.chain -= 1;
        let v = v?;
        if v.is_none() && !optional {
            add_all(&mut self.skipped, std::slice::from_ref(&text));
        }
        Ok(v)
    }

    // the node at [path] of [file], composed: through the first node there that has a directive (composed whole)
    fn at(&mut self, file: &str, path: &[String]) -> R<Y> {
        let key: Key = (file.to_string(), path.to_vec());
        if let Some(d) = self.done.get(&key).cloned() {
            return self.reuse(&d);
        }
        if self.busy.contains(&key) {
            return broken(format!("a reference to itself: {file}:/{}", path.join("/")));
        }
        let mut node = self.tree(file)?;
        for i in 0..path.len() {
            let upper: Key = (file.to_string(), path[..i].to_vec());
            let d = self.done.get(&upper).cloned();
            // a part of one composed is taken from it; one being composed: its own keys are what there is of it yet
            let whole = if let Some(d) = &d {
                add_all(&mut self.skipped, &d.skipped);
                d.value.clone()
            } else if !self.busy.contains(&upper) && self.directed(&node, file, i == 0)? {
                self.at(file, &upper.1)?
            } else {
                None
            };
            if d.is_some() || whole.is_some() {
                let v = path[i..].iter().fold(whole, |v, seg| select(&v, seg));
                let levels = self.done.get(&upper).map_or(0, |d| d.levels.saturating_sub(path.len() - i));
                self.reach(self.level + levels)?;
                // shared, not built: one node, but a reference of its own
                self.refer()?;
                self.tick(1)?;
                let skipped = self.done.get(&upper).map(|d| d.skipped.clone()).unwrap_or_default();
                self.done.insert(key, Done { value: v.clone(), cost: 1, levels, skipped });
                return Ok(v);
            }
            node = select(&node, &path[i]);
            if node.is_none() {
                return Ok(None);
            }
        }
        self.fresh(node, key)
    }

    fn directed(&mut self, node: &Y, file: &str, root: bool) -> R<bool> {
        if yaml::map(node).is_some_and(|m| DIRECTIVES.iter().any(|d| oget(m, *d).is_some())) {
            return Ok(true);
        }
        Ok(root && !file.ends_with(CUSTOM) && self.tree(&format!("{file}{CUSTOM}"))?.is_some())
    }
}

fn select(node: &Y, seg: &str) -> Y {
    if let Some(m) = yaml::map(node) {
        return oget(m, seg).cloned().flatten();
    }
    if let Some(l) = yaml::list(node) {
        return index(seg, l.len(), None).and_then(|i| l.get(i).cloned()).flatten();
    }
    None
}

/// A list's index as Rime reads `@N`, `@last`, `@next`, `@before N`, `@after N` in a list of [size]: none where [seg] is
/// none or past the end. A `before`/`after` one makes room at it in [room].
fn index(seg: &str, size: usize, room: Option<&mut Vec<Y>>) -> Option<usize> {
    let mut s = seg.strip_prefix('@')?;
    let mut after = 0i64;
    let mut making = false;
    if s.starts_with("next") {
        return Some(size);
    } else if let Some(r) = s.strip_prefix("before") {
        s = r;
        making = true;
    } else if let Some(r) = s.strip_prefix("after") {
        s = r;
        after = 1;
        making = true;
    }
    let s = trim(s);
    let n = if s == "last" { size as i64 - 1 } else { super::text::to_int(s).filter(|n| *n >= 0)? as i64 };
    let at = (after + n).max(0);
    if at > size as i64 {
        return None;
    }
    let at = at as usize;
    if making {
        if let Some(room) = room {
            room.insert(at, None);
        }
    }
    Some(at)
}
