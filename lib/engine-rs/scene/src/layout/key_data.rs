//! Kotlin `KeyData` and `BuiltInKeyData`: what a key does held or swiped is the app's key of its name's, never a theme
//! pack's layout's. Kotlin keeps the app's boards as generated source; here they are made of the built-in layouts once,
//! which BuiltInKeyDataTest holds that source to anyway.
use super::model::*;
use super::reader;
use crate::built_in;
use crate::keys::{Form, default_marks, key_defaults};
use crate::kt::{OMap, oget};
use crate::parsed::Parsed;
use std::sync::OnceLock;

pub const HELD: [&str; 4] = ["long-press", "swipe-up", "swipe-down", "double-tap"];
/// Where one is still read as a pack's board (the web page), it is read as a user's layout is.
pub const LISTED: [&str; 6] = ["qwerty", "k14", "k18", "nine", "number", "symbols"];
pub const ORDER: [&str; 17] = [
    "qwerty",
    "k18",
    "k14",
    "nine",
    "number",
    "symbols",
    "zhuyin",
    "zhuyin-nine",
    "stroke",
    "emoji",
    "emoticon",
    "emoji-search",
    "expanded-side",
    "number-row",
    "expanded-bottom",
    "wide-pad",
    "wide-columns",
];
const NUMBER: &str = "number";
const LOOK_UP: &str = "code:U+F0104";
const TABLE_LOOKUP: &str = "table-lookup";
// a function key's role, its tap, and the app's key of it; 返回's is the number pad's, which has no name
const FUNCTION_TAPS: [(&str, &str, &str); 8] = [
    ("shift", "caps", "fn/shift"),
    ("enter", "sym:Return", "fn/return"),
    ("confirm", "sym:Return", "fn/return"),
    ("lang", "lang", "fn/lang"),
    ("space", "sym:space", "fn/space"),
    ("symbols", "layout:Symbol", "fn/symbols"),
    ("numbers", "layout:Number", "fn/numbers"),
    ("back", "layout:Text", "back"),
];
const CORNER_PREFIXES: [&str; 4] = ["", "keypad:", "commit:", "key:"];

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Held {
    pub alt: Option<Text>,
    pub actions: OMap<String, String>,
    pub popup: Option<Popup>,
    pub menu: Vec<MenuItem>,
}

#[derive(Clone, Debug)]
pub struct Board {
    pub popups: bool,
    pub named: OMap<String, Held>,
    pub unnamed: OMap<String, Held>,
    pub places: OMap<String, i32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Pack,
    Own,
    /// As 0.8.0 took a user's layout, a key of a name of its own holding what the file writes: read once more to move
    /// that into the user's settings.
    Written,
}

/// key: the name it was written under, else the key's id.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Ignored {
    pub file: String,
    pub line: i32,
    pub what: String,
    pub key: String,
}

pub struct KeyDataResult {
    pub layout: Layout,
    pub fragments: OMap<String, Fragment>,
    pub ignored: Vec<Ignored>,
}

/// Kotlin `BuiltInKeyData.BOARDS`, by id, in id order.
pub fn built_in_boards() -> &'static Vec<(String, Board)> {
    static B: OnceLock<Vec<(String, Board)>> = OnceLock::new();
    B.get_or_init(|| {
        let frags: OMap<String, Fragment> = built_in::LAYOUTS
            .iter()
            .filter_map(|(id, t)| match reader::fragment(t) {
                Parsed::Ok { value, .. } => Some((id.to_string(), value)),
                Parsed::Failed(_) => None,
            })
            .collect();
        let mut out: Vec<(String, Board)> = built_in::LAYOUTS
            .iter()
            .filter(|(id, _)| oget(&frags, *id).is_none())
            .filter_map(|(id, t)| {
                let l = reader::layout(t).or_null()?;
                let f = includes(&l, &frags);
                Some((id.to_string(), board(&l, &f)))
            })
            .collect();
        out.sort_by(|a, b| crate::scene_text::cmp16(&a.0, &b.0));
        out
    })
}

/// The fragments a layout includes, by src, from those given.
pub fn includes(l: &Layout, frags: &OMap<String, Fragment>) -> OMap<String, Fragment> {
    let mut out: OMap<String, Fragment> = Vec::new();
    for p in &l.parts {
        if let Part::Include(i) = p
            && let Some(f) = oget(frags, i.src.as_str())
        {
            crate::kt::oput(&mut out, i.src.clone(), f.clone());
        }
    }
    out
}

/// DefaultMarks' LOOKED_IN: ORDER, then every other app board by id.
pub fn looked_in() -> Vec<String> {
    let mut v: Vec<String> = ORDER.iter().map(|s| s.to_string()).collect();
    for (id, _) in built_in_boards() {
        if !v.contains(id) {
            v.push(id.clone());
        }
    }
    v
}

// a 0.6.2 board's sign keys still do nothing held or swiped, as then, though the app's board has them no more
fn with_legacy(b: &Board) -> Board {
    let mut unnamed: OMap<String, Held> =
        LEGACY_NUMBER_SENDS.iter().map(|(k, _)| (k.to_string(), Held::default())).collect();
    for (k, v) in &b.unnamed {
        crate::kt::oput(&mut unnamed, k.clone(), v.clone());
    }
    Board { unnamed, ..b.clone() }
}

enum Taken {
    App(Held, Option<i32>),
    Written(Option<i32>),
}

/// Kotlin `KeyData.of`: `<defaults>` are laid on each key first. A group key's corner is judged by [shape].
pub fn of(
    id: &str,
    layout: &Layout,
    fragments: &OMap<String, Fragment>,
    mode: Mode,
    based_on: Option<&str>,
    shape: Option<&str>,
) -> KeyDataResult {
    of_in(id, layout, fragments, mode, based_on, shape, built_in_boards())
}

/// [of] against [app]'s boards, by id in id order, instead of the app's.
pub fn of_in(
    id: &str,
    layout: &Layout,
    fragments: &OMap<String, Fragment>,
    mode: Mode,
    based_on: Option<&str>,
    shape: Option<&str>,
    app: &[(String, Board)],
) -> KeyDataResult {
    let app_board = |n: &str| app.iter().find(|(k, _)| k == n).map(|(_, b)| b);
    let shape = shape.or(based_on).unwrap_or(id);
    let names: Vec<&str> = std::iter::once(id).chain(based_on).collect();
    let own: Vec<Board> = names
        .iter()
        .filter_map(|n| app_board(n).map(|b| if *n == NUMBER { with_legacy(b) } else { b.clone() }))
        .collect();
    let mut order: Vec<String> = names.iter().map(|s| s.to_string()).collect();
    order.extend(ORDER.iter().map(|s| s.to_string()));
    order.extend(app.iter().map(|(k, _)| k.clone()));
    let mut all_ids: Vec<String> = Vec::new();
    for o in order {
        if !all_ids.contains(&o) {
            all_ids.push(o);
        }
    }
    let all: Vec<Board> = all_ids.iter().filter_map(|n| app_board(n).cloned()).collect();
    let mut rows: Vec<(&Row, KeyAttrs)> = layout
        .parts
        .iter()
        .filter_map(|p| if let Part::Row(r) = p { Some((r, layout.defaults.clone())) } else { None })
        .collect();
    for (_, f) in fragments {
        for r in &f.rows {
            rows.push((r, f.defaults.over(&layout.defaults)));
        }
    }
    let looks_up = rows.iter().any(|(row, under)| {
        row.cells.iter().any(|c| matches!(c, Cell::Key(k) if looks_up_attrs(&k.attrs.over(&row.defaults.over(under)))))
    });
    let varies = rows
        .iter()
        .flat_map(|(row, _)| &row.cells)
        .any(|c| matches!(c, Cell::Key(k) if k.variants.iter().any(|v| looks_up_attrs(&v.attrs))));
    let mut r = Reading {
        own,
        all,
        mode: if mode == Mode::Pack && LISTED.contains(&id) { Mode::Own } else { mode },
        form: default_marks::variant_of(layout, Some(shape)).form,
        looks_up,
        parts_by_look_up: layout.family == "grouped" && !looks_up && !varies,
        ignored: Vec::new(),
    };
    let parts: Vec<Part> = layout
        .parts
        .iter()
        .map(|p| if let Part::Row(row) = p { Part::Row(r.row(id, row, &layout.defaults)) } else { p.clone() })
        .collect();
    let frags: OMap<String, Fragment> = fragments
        .iter()
        .map(|(src, f)| {
            let rows = f.rows.iter().map(|row| r.row(src, row, &f.defaults.over(&layout.defaults))).collect();
            (src.clone(), Fragment { id: f.id.clone(), defaults: holding(&f.defaults, &Held::default()), rows })
        })
        .collect();
    let popups = r.own.first().map_or(if r.mode == Mode::Pack { true } else { layout.popups }, |b| b.popups);
    if !layout.popups && popups {
        r.ignore(Ignored { file: id.into(), line: 0, what: "popups".into(), key: String::new() });
    }
    KeyDataResult {
        layout: layout.with(holding(&layout.defaults, &Held::default()), parts, popups),
        fragments: frags,
        ignored: r.ignored,
    }
}

struct Reading {
    own: Vec<Board>,
    all: Vec<Board>,
    mode: Mode,
    form: Form,
    looks_up: bool,
    // 拼 goes where 分词 is: a grouped layout with a key for it alone keeps both
    parts_by_look_up: bool,
    ignored: Vec<Ignored>,
}

impl Reading {
    fn ignore(&mut self, i: Ignored) {
        if !self.ignored.contains(&i) {
            self.ignored.push(i);
        }
    }

    // what the app's function key of its role does held, where its tap is that key's
    fn by_role(&self, a: &KeyAttrs) -> Held {
        let corner = a.alt.clone().filter(shows);
        let send = oget(&a.actions, "send").map(String::as_str);
        let taps = |(role, tap, _): &&(&str, &str, &str)| a.role.as_deref() == Some(*role) && send == Some(*tap);
        let Some((role, _, name)) = FUNCTION_TAPS.iter().find(taps) else {
            return Held { alt: corner, ..Held::default() };
        };
        let app = |b: &Board| oget(&b.named, *name).or_else(|| oget(&b.unnamed, *name)).cloned();
        let mut held = Held { alt: corner, ..self.all.iter().find_map(app).unwrap_or_default() };
        if let Some((_, does)) = key_defaults::FUNCTION_ACTIONS.iter().find(|(r, _)| r == role) {
            crate::kt::oput(&mut held.actions, "long-press".into(), (*does).into());
        }
        held
    }

    fn take(&self, a: &KeyAttrs, key_id: Option<&str>, group: bool) -> Taken {
        let name = a.shortcut.as_deref();
        if let Some(name) = name {
            for b in &self.all {
                if let Some(h) = oget(&b.named, name) {
                    return Taken::App(h.clone(), group.then(|| oget(&b.places, name).copied().unwrap_or(-1)));
                }
            }
        } else if let Some(k) = key_id {
            for b in &self.own {
                if let Some(h) = oget(&b.unnamed, k) {
                    return Taken::App(h.clone(), group.then_some(-1));
                }
            }
        }
        let place = group.then_some(-1);
        match self.mode {
            Mode::Pack => Taken::App(Held::default(), place),
            Mode::Own => Taken::App(self.by_role(a), place),
            Mode::Written => Taken::Written(place),
        }
    }

    fn note(&mut self, file: &str, line: i32, key: &str, written: &Held, taken: &Held) {
        let mut add =
            |what: &str| self.ignored_push(Ignored { file: file.into(), line, what: what.into(), key: key.into() });
        if written.alt.is_some() && written.alt != taken.alt {
            add("alt");
        }
        for (name, action) in &written.actions {
            if Some(action) != oget(&taken.actions, name.as_str()) {
                add(name);
            }
        }
        if written.popup.is_some() && written.popup != taken.popup {
            add("popup");
        }
        // Return's menu as 0.7.2 had it, before 换行, as layouts and themes made then write it
        let before_newline = || taken.menu.iter().filter(|m| m.action != "newline").eq(written.menu.iter());
        if !written.menu.is_empty() && written.menu != taken.menu && !before_newline() {
            add("menu");
        }
    }

    fn ignored_push(&mut self, i: Ignored) {
        self.ignore(i)
    }

    fn key(&mut self, file: &str, written: &Key, under: &KeyAttrs) -> Key {
        let a = written.attrs.over(under);
        let mut k = look_up_moved(written, &a, self.looks_up);
        if self.parts_by_look_up && separates(&a) {
            k.variants.splice(0..0, look_ups());
        }
        let key_name = a.shortcut.clone().unwrap_or_else(|| k.id.clone());
        match self.take(&a, Some(&k.id), k.letters.is_some()) {
            Taken::Written(place) => {
                let variants = k
                    .variants
                    .iter()
                    .map(|v| if v.attrs.shortcut.is_some() { self.variant(file, v, &a, &key_name) } else { v.clone() })
                    .collect();
                let h = Held { alt: a.alt.clone(), actions: held(&a.actions), ..Held::default() };
                with(&k, holding(&k.attrs, &h), k.popup.clone(), k.menu.clone(), variants, place)
            }
            Taken::App(taken, place) => {
                // a corner written as the app draws it at its name's place (0.6.0's k18 wrote each): no notice of it
                let corner =
                    place.filter(|p| *p >= 0 && taken.alt.is_none()).and_then(|p| key_defaults::corner(self.form, p));
                let w = Held {
                    alt: a.alt.clone(),
                    actions: held(&a.actions),
                    popup: k.popup.clone(),
                    menu: k.menu.clone(),
                };
                let w = corner.map_or(w.clone(), |c| besides(&w, c));
                self.note(file, k.line, &key_name, &w, &taken);
                let variants = k.variants.iter().map(|v| self.variant(file, v, &a, &key_name)).collect();
                with(&k, holding(&k.attrs, &taken), taken.popup.clone(), taken.menu.clone(), variants, place)
            }
        }
    }

    fn variant(&mut self, file: &str, v: &Variant, under: &KeyAttrs, key: &str) -> Variant {
        let t = match &v.attrs.shortcut {
            Some(_) => self.take(&v.attrs.over(under), None, false),
            None => Taken::App(Held { alt: v.attrs.alt.clone().filter(shows), ..Held::default() }, None),
        };
        let Taken::App(taken, _) = t else { return v.clone() };
        let w = Held { alt: v.attrs.alt.clone(), actions: held(&v.attrs.actions), ..Held::default() };
        self.note(file, v.line, v.attrs.shortcut.as_deref().unwrap_or(key), &w, &taken);
        Variant { condition: v.condition.clone(), attrs: holding(&v.attrs, &taken), line: v.line }
    }

    fn row(&mut self, file: &str, r: &Row, under: &KeyAttrs) -> Row {
        let row_under = r.defaults.over(under);
        let cells = r
            .cells
            .iter()
            .map(|c| if let Cell::Key(k) = c { Cell::Key(self.key(file, k, &row_under)) } else { c.clone() })
            .collect();
        let mut out = r.with_cells(cells);
        out.defaults = holding(&r.defaults, &Held::default());
        out
    }
}

/// Kotlin `KeyData.board`.
pub fn board(layout: &Layout, fragments: &OMap<String, Fragment>) -> Board {
    let mut named: OMap<String, Held> = Vec::new();
    let mut unnamed: OMap<String, Held> = Vec::new();
    let put = |m: &mut OMap<String, Held>, k: &str, h: Held| {
        if oget(m, k).is_none() {
            m.push((k.to_string(), h));
        }
    };
    for (row, under) in default_marks::rows(layout, fragments) {
        for cell in &row.cells {
            let Cell::Key(k) = cell else { continue };
            let a = k.attrs.over(&row.defaults.over(&under));
            let h =
                Held { alt: a.alt.clone(), actions: held(&a.actions), popup: k.popup.clone(), menu: k.menu.clone() };
            match &a.shortcut {
                Some(s) => put(&mut named, s, h.clone()),
                None => put(&mut unnamed, &k.id, h.clone()),
            }
            for v in &k.variants {
                if let Some(s) = &v.attrs.shortcut
                    && oget(&named, s.as_str()).is_none()
                {
                    let va = v.attrs.over(&a);
                    put(&mut named, s, Held { alt: va.alt.clone(), actions: held(&va.actions), ..h.clone() });
                }
            }
        }
    }
    let places = default_marks::nodes(layout, fragments)
        .into_iter()
        .filter(|(_, f)| f.place >= 0)
        .map(|(n, f)| (n, f.place))
        .collect();
    Board { popups: layout.popups, named, unnamed, places }
}

// a corner that types nothing: 双拼's finals
fn shows(corner: &Text) -> bool {
    matches!(corner, Text::Binding { name, .. } if name == "sp-hint")
}

fn held(actions: &OMap<String, String>) -> OMap<String, String> {
    actions.iter().filter(|(k, _)| HELD.contains(&k.as_str())).cloned().collect()
}

fn on_table(negated: bool, name: &str) -> Term {
    Term { name: name.into(), values: None, negated }
}

fn looks_up_attrs(a: &KeyAttrs) -> bool {
    matches!(a.role.as_deref(), Some("lookup" | "lookup-on"))
        || oget(&a.actions, "send").map(String::as_str) == Some(LOOK_UP)
}

fn shifts(a: &KeyAttrs) -> bool {
    a.role.as_deref() == Some("shift")
        || a.role.is_none() && matches!(oget(&a.actions, "send").map(String::as_str), Some("caps" | "caps:lock"))
}

fn separates(a: &KeyAttrs) -> bool {
    a.role.as_deref() == Some("apostrophe") && oget(&a.actions, "send").is_some_and(|s| s == "'")
}

/// 分词 under a table with 拼, on and off, as the app's k14 writes it; the first that holds is drawn.
fn look_ups() -> [Variant; 2] {
    let on = |on: bool| {
        let mut terms = vec![on_table(false, "table"), on_table(false, TABLE_LOOKUP)];
        terms.extend(on.then(|| on_table(false, "looking-up")));
        let label = || Some(Text::Literal("拼".into()));
        let attrs = KeyAttrs {
            label: label(),
            a11y: label(),
            role: Some(if on { "lookup-on" } else { "lookup" }.into()),
            kind: on.then(|| "enter".into()),
            face: on.then_some(Face::Keep),
            text_size: Some(18.0),
            bold: Some(true),
            actions: vec![("send".into(), LOOK_UP.into())],
            ..KeyAttrs::default()
        };
        Variant { condition: Condition { any_of: vec![terms] }, attrs, line: 0 }
    };
    [on(true), on(false)]
}

/// Which tables have 拼 is the engine's, not a layout's: one written before `table-lookup` shows 拼 where it would do
/// nothing, and its Shift, off every table, comes back where 拼 goes.
pub fn look_up_moved(k: &Key, a: &KeyAttrs, looks_up: bool) -> Key {
    let groups: Vec<Vec<Term>> = k.condition.as_ref().map_or(vec![Vec::new()], |c| c.any_of.clone());
    if groups.iter().any(|g| g.iter().any(|t| t.name == TABLE_LOOKUP)) {
        return k.clone();
    }
    let on = on_table(false, "table");
    let off = on_table(true, "table");
    let moved: Vec<Vec<Term>> = if looks_up_attrs(a) {
        // after `table`, as the app's own qwerty writes it
        groups
            .iter()
            .map(|g| {
                let at = g.iter().position(|t| *t == on).map_or(0, |i| i + 1);
                let mut v = g[..at].to_vec();
                v.push(on_table(false, TABLE_LOOKUP));
                v.extend_from_slice(&g[at..]);
                v
            })
            .collect()
    } else if looks_up && shifts(a) && k.condition.is_some() && groups.iter().all(|g| g.contains(&off)) {
        let mut out = groups.clone();
        let mut extra: Vec<Vec<Term>> = Vec::new();
        for g in &groups {
            let mut v: Vec<Term> = g.iter().filter(|t| t.name != "table" && t.name != "composing").cloned().collect();
            v.push(on.clone());
            v.push(on_table(true, TABLE_LOOKUP));
            if !extra.contains(&v) {
                extra.push(v);
            }
        }
        out.extend(extra);
        out
    } else {
        return k.clone();
    };
    Key { condition: Some(Condition { any_of: moved }), ..k.clone() }
}

fn besides(h: &Held, corner: &str) -> Held {
    let alt = h.alt.clone().filter(|a| {
        *a != Text::Literal(corner.into()) && *a != Text::Binding { name: "punct".into(), arg: Some(corner.into()) }
    });
    let actions = h
        .actions
        .iter()
        .filter(|(n, a)| !(n == "swipe-up" && CORNER_PREFIXES.iter().any(|p| format!("{p}{corner}") == **a)))
        .cloned()
        .collect();
    Held { alt, actions, ..h.clone() }
}

// none left to come from what they are laid on
fn holding(a: &KeyAttrs, h: &Held) -> KeyAttrs {
    let mut actions: OMap<String, String> =
        a.actions.iter().filter(|(k, _)| !HELD.contains(&k.as_str())).cloned().collect();
    for (k, v) in &h.actions {
        crate::kt::oput(&mut actions, k.clone(), v.clone());
    }
    KeyAttrs { alt: h.alt.clone(), actions, ..a.clone() }
}

fn with(
    k: &Key,
    attrs: KeyAttrs,
    popup: Option<Popup>,
    menu: Vec<MenuItem>,
    variants: Vec<Variant>,
    place: Option<i32>,
) -> Key {
    Key { attrs, popup, menu, variants, place, ..k.clone() }
}
