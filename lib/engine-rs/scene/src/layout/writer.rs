//! Kotlin `LayoutWriter`: a layout back into layout XML that reads back to the same layout.
use super::model::{
    Cell, DEFAULT_SHOW, Direction, Face, Fragment, Gap, Key, KeyAttrs, Layout, OnSplit, Part, Row, RowSplit, Slot,
    Text, Width,
};
use super::reader::{NAMESPACE, SCROLL, SCROLL_FACE, SCROLL_LOOK};
use crate::kt::oget;

type Attrs = Vec<(&'static str, Option<String>)>;

const DEFAULT_COLUMNS: f64 = 10.0;
const ACTIONS: [&str; 5] = ["send", "long-press", "swipe-up", "swipe-down", "double-tap"];

pub fn write(layout: &Layout) -> String {
    let mut o = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    let root: Attrs = vec![
        ("xmlns", Some(NAMESPACE.into())),
        ("id", Some(layout.id.clone())),
        ("name", Some(layout.name.clone())),
        ("family", Some(layout.family.clone())),
        ("based-on", layout.based_on.clone()),
        ("columns", (layout.columns != DEFAULT_COLUMNS).then(|| number(layout.columns))),
        (
            "on-split",
            match layout.on_split {
                OnSplit::Split => Some("split".into()),
                OnSplit::None => Some("none".into()),
                OnSplit::Side => None,
            },
        ),
        ("preview", (!layout.preview).then(|| "off".into())),
        ("popups", (!layout.popups).then(|| "off".into())),
        ("pads", layout.pads.as_ref().map(|p| p.join(" "))),
    ];
    open(&mut o, "", "keyboard", &root);
    if let Some(m) = &layout.meta {
        element(
            &mut o,
            "  ",
            "meta",
            &vec![
                ("author", m.author.clone()),
                ("version", m.version.clone()),
                ("license", m.license.clone()),
                ("min-app", m.min_app.clone()),
                ("description", m.description.clone()),
            ],
        );
    }
    defaults(&mut o, "  ", &layout.defaults);
    for part in &layout.parts {
        match part {
            Part::Include(i) => element(
                &mut o,
                "  ",
                "include",
                &vec![("src", Some(i.src.clone())), ("when", i.condition.as_ref().map(|c| c.to_string()))],
            ),
            Part::Row(r) => row(&mut o, r),
        }
    }
    o + "</keyboard>\n"
}

/// A fragment as its file: what `reader::fragment` reads back as the same.
pub fn write_fragment(fragment: &Fragment) -> String {
    let mut o = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    open(&mut o, "", "fragment", &vec![("xmlns", Some(NAMESPACE.into())), ("id", Some(fragment.id.clone()))]);
    defaults(&mut o, "  ", &fragment.defaults);
    for r in &fragment.rows {
        row(&mut o, r);
    }
    o + "</fragment>\n"
}

fn row(o: &mut String, row: &Row) {
    let attrs: Attrs = vec![
        ("id", row.id.clone()),
        ("indent", (row.indent != 0.0).then(|| number(row.indent))),
        ("end-indent", (row.end_indent != 0.0).then(|| number(row.end_indent))),
        ("height", (row.height != 1.0).then(|| number(row.height))),
        ("when", row.condition.as_ref().map(|c| c.to_string())),
        ("split", (row.split == RowSplit::Halves).then(|| "halves".into())),
    ];
    open(o, "  ", "row", &attrs);
    defaults(o, "    ", &row.defaults);
    for cell in &row.cells {
        match cell {
            Cell::Key(k) => key(o, k),
            Cell::Gap(g) => gap(o, g),
            Cell::Slot(s) => slot(o, s),
        }
    }
    *o += "  </row>\n";
}

fn one(w: &Width) -> bool {
    matches!(w, Width::Units(u) if crate::kt::same(*u, 1.0))
}

fn gap(o: &mut String, g: &Gap) {
    element(
        o,
        "    ",
        "gap",
        &vec![
            ("id", g.id.clone()),
            ("width", (!one(&g.width)).then(|| width(&g.width))),
            ("when", g.condition.as_ref().map(|c| c.to_string())),
        ],
    );
}

fn defaults(o: &mut String, indent: &str, d: &KeyAttrs) {
    let mut attrs = look(d);
    attrs.push(("width", d.width.as_ref().map(width)));
    if attrs.iter().any(|a| a.1.is_some()) {
        element(o, indent, "defaults", &attrs);
    }
}

fn slot(o: &mut String, cell: &Slot) {
    let scroll = cell.kind == SCROLL;
    let face = if scroll { SCROLL_FACE } else { Face::Default };
    element(
        o,
        "    ",
        "slot",
        &vec![
            ("id", cell.id.clone()),
            ("kind", Some(cell.kind.clone())),
            ("list", cell.list.clone()),
            ("direction", (cell.direction != Direction::Vertical && scroll).then(|| cell.direction.xml().into())),
            ("show", (cell.show != DEFAULT_SHOW && scroll).then(|| cell.show.to_string())),
            ("width", (!one(&cell.width)).then(|| width(&cell.width))),
            ("rows", (cell.rows != 1).then(|| cell.rows.to_string())),
            ("face", (cell.face != face).then(|| cell.face.xml().into())),
            ("look", cell.look.clone().filter(|l| !scroll || l != SCROLL_LOOK)),
            ("class", (!cell.classes.is_empty()).then(|| cell.classes.join(" "))),
            ("when", cell.condition.as_ref().map(|c| c.to_string())),
        ],
    );
}

fn key(o: &mut String, k: &Key) {
    let mut attrs: Attrs = vec![("id", Some(k.id.clone())), ("when", k.condition.as_ref().map(|c| c.to_string()))];
    attrs.extend(look(&k.attrs));
    attrs.extend([
        ("width", k.attrs.width.as_ref().map(width)),
        ("rows", k.attrs.rows.map(|r| r.to_string())),
        ("letters", k.letters.as_ref().map(|l| l.to_string())),
        ("lean", k.lean.map(|l| if l { "on".into() } else { "off".into() })),
    ]);
    if k.popup.is_none() && k.menu.is_empty() && k.variants.is_empty() {
        element(o, "    ", "key", &attrs);
        return;
    }
    open(o, "    ", "key", &attrs);
    for v in &k.variants {
        let mut a: Attrs = vec![("when", Some(v.condition.to_string()))];
        a.extend(look(&v.attrs));
        element(o, "      ", "variant", &a);
    }
    if let Some(p) = &k.popup {
        let mut pa: Vec<(String, Option<String>)> =
            vec![("from".into(), (p.from != "preset").then(|| p.from.clone())), ("preset".into(), p.preset.clone())];
        pa.extend(p.options.iter().map(|(k, v)| (k.clone(), Some(v.clone()))));
        let line = format!("      <popup{}", attributes(pa.iter().map(|(k, v)| (k.as_str(), v.as_deref()))));
        if p.items.is_empty() {
            *o += &format!("{line}/>\n");
        } else {
            *o += &format!("{line}>\n");
            for (text, send) in &p.items {
                element(o, "        ", "item", &vec![("text", Some(text.clone())), ("send", send.clone())]);
            }
            *o += "      </popup>\n";
        }
    }
    if !k.menu.is_empty() {
        *o += "      <menu>\n";
        for m in &k.menu {
            element(
                o,
                "        ",
                "item",
                &vec![("label", Some(m.label.clone())), ("icon", m.icon.clone()), ("do", Some(m.action.clone()))],
            );
        }
        *o += "      </menu>\n";
    }
    *o += "    </key>\n";
}

fn look(a: &KeyAttrs) -> Attrs {
    let mut out: Attrs = vec![
        ("label", a.label.as_ref().map(text)),
        ("alt", a.alt.as_ref().map(text)),
        ("icon", a.icon.as_ref().map(text)),
        ("kind", a.kind.clone()),
        ("role", a.role.clone()),
        ("class", a.classes.as_ref().map(|c| c.join(" "))),
        ("text-size", a.text_size.map(number)),
        ("compact-text-scale", a.compact_text_scale.map(number)),
        ("text-style", a.bold.map(|b| if b { "bold".into() } else { "normal".into() })),
        ("face", a.face.map(|f| f.xml().into())),
        ("margin", a.margin.map(|m| m.to_string())),
        ("a11y", a.a11y.as_ref().map(text)),
        ("sound", a.sound.clone()),
        ("badge", a.badge.as_ref().map(text)),
    ];
    for name in ACTIONS.into_iter().chain(["swipe-axis", "repeat", "preview"]) {
        out.push((name, oget(&a.actions, name).cloned()));
    }
    out.push((
        "shortcut",
        a.shortcut.as_ref().map(|s| {
            let id = crate::keys::KeyId(s.clone());
            if id.is_function() && !id.key().contains('/') { id.key().to_string() } else { s.clone() }
        }),
    ));
    out.push(("mark", a.mark.map(|m| m.to_string())));
    out.push(("split", (a.split_after == Some(true)).then(|| "after".into())));
    out
}

fn text(t: &Text) -> String {
    match t {
        Text::Literal(s) => s.clone(),
        b => b.to_string(),
    }
}

fn width(w: &Width) -> String {
    match w {
        Width::Fill => "fill".into(),
        Width::Units(u) => number(*u),
    }
}

/// Kotlin `LayoutWriter.number`: whole numbers as a Long, the rest as plain decimals.
pub fn number(v: f64) -> String {
    if v == v.floor() {
        return (v as i64).to_string();
    }
    format!("{v}")
}

fn attributes<'a>(attrs: impl Iterator<Item = (&'a str, Option<&'a str>)>) -> String {
    attrs.filter_map(|(k, v)| v.map(|v| format!(" {k}=\"{}\"", escape(v)))).collect()
}

fn open(o: &mut String, indent: &str, name: &str, attrs: &Attrs) {
    *o += &format!("{indent}<{name}{}>\n", attributes(attrs.iter().map(|(k, v)| (*k, v.as_deref()))));
}

fn element(o: &mut String, indent: &str, name: &str, attrs: &Attrs) {
    *o += &format!("{indent}<{name}{}/>\n", attributes(attrs.iter().map(|(k, v)| (*k, v.as_deref()))));
}

fn escape(s: &str) -> String {
    let mut o = String::new();
    for c in s.chars() {
        match c {
            '&' => o += "&amp;",
            '"' => o += "&quot;",
            '<' => o += "&lt;",
            '>' => o += "&gt;",
            '\t' => o += "&#9;",
            '\n' => o += "&#10;",
            '\r' => o += "&#13;",
            _ if crate::xml::allows(c) => o.push(c),
            _ => {}
        }
    }
    o
}
