//! Kotlin `Selector.kt`: one selector of a `<style select>`, weighed as CSS weighs it.
use std::collections::BTreeSet;

pub type Set = BTreeSet<String>;

/// Kotlin `Selector`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Selector {
    pub scenes: Set,
    pub widget: String,
    pub board: Option<String>,
    pub key: Option<String>,
    pub star_role: Option<String>,
    pub classes: Set,
    pub roles: Set,
    pub states: Set,
    pub part: Option<String>,
}

/// Kotlin `Selector.Target`.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
pub struct Target {
    pub widget: String,
    pub board: Option<String>,
    pub key: Option<String>,
    pub role: Option<String>,
    pub classes: Set,
    pub states: Set,
    pub part: Option<String>,
    pub slot: bool,
    pub base: Option<String>,
}

impl Target {
    pub fn widget(w: &str) -> Target {
        Target { widget: w.into(), ..Default::default() }
    }
}

const WEIGHT: i32 = 100;
pub const TOOLBAR: &str = "toolbar";
pub const SCENES: [&str; 7] = ["compact", "landscape", "floating", "split", "one-handed", "dark", "flat"];
pub const BAR_WIDGETS: [&str; 6] = ["bar", "candidate", "candidates-divider", "candidates-panel", "preedit", "toolbar"];
pub const WINDOW_WIDGETS: [&str; 5] = ["frame", "handle", "side-button", "split-gap", "navbar"];
pub const PANEL_WIDGETS: [&str; 4] = ["clipboard", "picker", "editing", "voice"];
pub const PARTS: [&str; 7] = ["label", "mark", "shortcut", "root", "icon", "hint", "badge"];
pub const CANDIDATE_PARTS: [&str; 2] = ["label", "comment"];
pub const STATES: [&str; 7] = ["pressed", "locked", "shifted", "disabled", "selected", "on", "first"];
pub const FIELDS: [&str; 4] = ["password", "url", "number", "email"];
pub const IMS: [&str; 10] =
    ["pinyin", "shuangpin", "english", "table", "wubi", "cangjie", "ziranma", "erbi", "wubipinyin", "stroke"];

/// Kotlin `Selector.WIDGETS`, in its order.
pub fn widgets() -> Vec<&'static str> {
    let mut w = vec!["keyboard", "popup", "preview", "menu", "panel", "key"];
    w.extend(BAR_WIDGETS);
    w.extend(WINDOW_WIDGETS);
    w.extend(PANEL_WIDGETS);
    w
}

pub fn panel_parts(widget: &str) -> &'static [&'static str] {
    match widget {
        "picker" => &["categories"],
        "voice" => &["mic"],
        _ => &[],
    }
}

fn kebab(s: &str) -> bool {
    crate::pat::kebab(s)
}

fn class(s: &str) -> bool {
    let mut c = s.chars();
    c.next().is_some_and(|c| c.is_ascii_lowercase())
        && c.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

fn role(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_ascii_lowercase() || c == '-')
}

#[derive(Clone, Copy, Debug)]
struct Ch {
    c: char,
    escaped: bool,
}

impl Ch {
    fn plain(self, ch: char) -> bool {
        !self.escaped && self.c == ch
    }
}

fn plain(w: &[Ch]) -> Option<String> {
    if w.iter().any(|c| c.escaped) { None } else { Some(w.iter().map(|c| c.c).collect()) }
}

fn chars(text: &str) -> Option<Vec<Ch>> {
    let t: Vec<char> = text.chars().collect();
    let mut out = Vec::with_capacity(t.len());
    let mut i = 0;
    while i < t.len() {
        if t[i] == '\\' {
            if i + 1 == t.len() {
                return None;
            }
            out.push(Ch { c: t[i + 1], escaped: true });
            i += 2;
        } else {
            out.push(Ch { c: t[i], escaped: false });
            i += 1;
        }
    }
    Some(out)
}

fn split_at(v: &[Ch], at: char) -> Vec<Vec<Ch>> {
    let mut out = Vec::new();
    let mut from = 0;
    for i in 0..=v.len() {
        if i == v.len() || v[i].plain(at) {
            let mut s = &v[from..i];
            while s.first().is_some_and(|c| c.plain(' ')) {
                s = &s[1..];
            }
            while s.last().is_some_and(|c| c.plain(' ')) {
                s = &s[..s.len() - 1];
            }
            out.push(s.to_vec());
            from = i + 1;
        }
    }
    out
}

impl Selector {
    fn of(widget: &str) -> Selector {
        Selector {
            scenes: Set::new(),
            widget: widget.into(),
            board: None,
            key: None,
            star_role: None,
            classes: Set::new(),
            roles: Set::new(),
            states: Set::new(),
            part: None,
        }
    }

    pub fn specificity(&self) -> i32 {
        let a = i32::from(self.key.is_some());
        let b = (self.classes.len() + self.roles.len() + self.states.len() + self.scenes.len()) as i32
            + if self.star_role.is_some() { 2 } else { 0 }
            + i32::from(self.board.is_some() && self.key.is_none());
        let c = 1 + i32::from(self.part.is_some());
        (a * WEIGHT + b) * WEIGHT + c
    }

    /// Kotlin `reserved`: none reserved in this version.
    pub fn reserved(&self) -> Option<String> {
        None
    }

    /// The bar's button `toolbar/<icon name>` selects: spelled as a key, so apps before 0.8.1 take it for a board they lack.
    pub fn tool(&self) -> Option<&str> {
        if self.widget == "key" && self.board.as_deref() == Some(TOOLBAR) { self.key.as_deref() } else { None }
    }

    pub fn matches(&self, target: &Target, scene: &Set) -> bool {
        self.scenes.is_subset(scene) && self.selects(target)
    }

    pub fn selects(&self, t: &Target) -> bool {
        self.widget == t.widget
            && self.part == t.part
            && (self.board.is_none() || self.board == t.board || self.board == t.base)
            && (self.key.is_none() || self.key == t.key)
            && !(t.slot && self.board.is_some() && self.key.is_none())
            && (self.star_role.is_none() || self.star_role == t.role)
            && self.classes.is_subset(&t.classes)
            && self.roles.iter().all(|r| Some(r) == t.role.as_ref())
            && self.states.is_subset(&t.states)
    }

    pub fn parse_list(text: &str) -> Option<Vec<Selector>> {
        let chars = chars(text)?;
        let mut out = Vec::new();
        for c in split_at(&chars, ',') {
            out.push(Self::parse_chars(&c)?);
        }
        (!out.is_empty()).then_some(out)
    }

    pub fn parse(text: &str) -> Option<Selector> {
        Self::parse_chars(&chars(text)?)
    }

    fn parse_chars(chars: &[Ch]) -> Option<Selector> {
        let words: Vec<Vec<Ch>> = split_at(chars, ' ').into_iter().filter(|w| !w.is_empty()).collect();
        let mut scenes = Vec::new();
        for w in words.iter().take_while(|w| w[0].plain('@')) {
            let p = plain(w)?;
            scenes.push(p.chars().skip(1).collect::<String>());
        }
        if scenes.iter().any(|s| !SCENES.contains(&s.as_str()) && !typed(s)) {
            return None;
        }
        let rest = &words[scenes.len()..];
        if rest.is_empty() || rest.len() > 2 {
            return None;
        }
        let head = head(&rest[0])?;
        let parts: &[&str] = match head.widget.as_str() {
            "candidate" => &CANDIDATE_PARTS,
            "key" => &PARTS,
            w => panel_parts(w),
        };
        let word = match rest.get(1) {
            Some(w) => plain(w)?,
            None => String::new(),
        };
        let part = word.split(':').next().filter(|s| !s.is_empty()).map(str::to_string);
        if !word.is_empty() && !part.as_deref().is_some_and(|p| parts.contains(&p)) {
            return None;
        }
        // `picker categories:selected` is `picker:selected categories`: a state, never a class, after the part
        let states = &word[part.as_ref().map_or(0, String::len)..];
        let mut sel = if states.is_empty() {
            head
        } else {
            let q = qualifiers(head.clone(), states)?;
            if q.classes != head.classes || q.roles != head.roles {
                return None;
            }
            q
        };
        sel.scenes = scenes.into_iter().collect();
        sel.part = part;
        Some(sel)
    }
}

fn typed(scene: &str) -> bool {
    let value = scene.split_once('=').map_or("", |(_, v)| v);
    match scene.split('=').next().unwrap_or("") {
        "im" | "keyboard" => kebab(value),
        "field" => FIELDS.contains(&value),
        _ => false,
    }
}

fn head(word: &[Ch]) -> Option<Selector> {
    let Some(slash) = word.iter().position(|c| c.plain('/')) else {
        let p = plain(word)?;
        let i = p.find(['.', '[', ':']).unwrap_or(p.len());
        let w = &p[..i];
        if !widgets().contains(&w) {
            return None;
        }
        return qualifiers(Selector::of(w), &p[i..]);
    };
    let end = name_end(word, slash + 1);
    let board = plain(&word[..slash])?;
    let name = &word[slash + 1..end];
    if name.is_empty() {
        return None;
    }
    let key: String = name.iter().map(|c| c.c).collect();
    let mut sel = Selector::of("key");
    if board == "*" {
        sel.star_role = Some(plain(name).filter(|n| role(n))?);
    } else if !kebab(&board) {
        return None;
    } else if name.len() == 1 && name[0].plain('*') {
        sel.board = Some(board);
    } else {
        sel.board = Some(board);
        sel.key = Some(key);
    }
    qualifiers(sel, &plain(&word[end..])?)
}

// its first character is always its own (zhuyin/.)
fn name_end(word: &[Ch], start: usize) -> usize {
    let mut i = start + 1;
    while i < word.len() {
        let c = word[i];
        let qualifier = c.plain('.') && word.get(i + 1).is_some_and(|n| crate::categories::is_letter(n.c));
        if c.plain('[') || c.plain(':') || qualifier {
            return i;
        }
        i += 1;
    }
    i.min(word.len())
}

fn qualifiers(base: Selector, q: &str) -> Option<Selector> {
    let mut sel = base;
    let mut rest = q;
    while !rest.is_empty() {
        let first = rest.chars().next().map_or(0, char::len_utf8);
        let end = rest[first..].find(['.', '[', ':']).map_or(rest.len(), |e| e + first);
        let token = &rest[..end];
        rest = &rest[end..];
        if let Some(c) = token.strip_prefix('.').filter(|c| class(c)) {
            sel.classes.insert(c.into());
        } else if let Some(s) = token.strip_prefix(':').filter(|s| STATES.contains(s)) {
            sel.states.insert(s.into());
        } else {
            let r = token.strip_prefix("[role=").and_then(|t| t.strip_suffix(']')).filter(|r| role(r))?;
            sel.roles.insert(r.into());
        }
    }
    if sel.widget != "key" && (!sel.classes.is_empty() || !sel.roles.is_empty()) {
        return None;
    }
    if sel.states.contains("first") && sel.widget != "candidate" {
        return None;
    }
    Some(sel)
}
