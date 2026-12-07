//! The app's boards made of the built-in layouts are BuiltInKeyData.kt's, written as its test writes it.
use std::path::PathBuf;
use youmo_scene::layout::key_data::{self, Held};
use youmo_scene::layout::model::Text;

fn q(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '"' | '\\' | '$' => {
                o.push('\\');
                o.push(c)
            }
            '\n' => o.push_str("\\n"),
            c if c < ' ' => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

fn oq(s: &Option<String>) -> String {
    s.as_deref().map_or("null".into(), q)
}

fn text(t: &Text) -> String {
    match t {
        Text::Literal(s) => format!("Text.Literal({})", q(s)),
        Text::Binding { name, arg } => format!("Text.Binding({}, {})", q(name), oq(arg)),
    }
}

fn sorted<V: Clone>(m: &[(String, V)]) -> Vec<(String, V)> {
    let mut v = m.to_vec();
    v.sort_by(|a, b| a.0.cmp(&b.0));
    v
}

fn held(h: &Held) -> String {
    if *h == Held::default() {
        return "NONE".into();
    }
    let mut args = Vec::new();
    if let Some(a) = &h.alt {
        args.push(format!("alt = {}", text(a)));
    }
    if !h.actions.is_empty() {
        let a: Vec<String> = sorted(&h.actions).iter().map(|(k, v)| format!("{} to {}", q(k), q(v))).collect();
        args.push(format!("actions = mapOf({})", a.join(", ")));
    }
    if let Some(p) = &h.popup {
        let items = if p.items.is_empty() {
            "emptyList()".into()
        } else {
            format!(
                "listOf({})",
                p.items.iter().map(|(t, s)| format!("{} to {}", q(t), oq(s))).collect::<Vec<_>>().join(", ")
            )
        };
        let options = if p.options.is_empty() {
            "emptyMap()".into()
        } else {
            format!(
                "mapOf({})",
                sorted(&p.options).iter().map(|(k, v)| format!("{} to {}", q(k), q(v))).collect::<Vec<_>>().join(", ")
            )
        };
        args.push(format!("popup = Popup({}, {}, {items}, {options})", q(&p.from), oq(&p.preset)));
    }
    if !h.menu.is_empty() {
        let m: Vec<String> =
            h.menu.iter().map(|i| format!("MenuItem({}, {}, {})", q(&i.label), oq(&i.icon), q(&i.action))).collect();
        args.push(format!("menu = listOf({})", m.join(", ")));
    }
    format!("Held({})", args.join(", "))
}

fn map(m: &[(String, Held)], indent: usize) -> String {
    if m.is_empty() {
        return "emptyMap()".into();
    }
    let pad = " ".repeat(indent + 4);
    let lines: Vec<String> = sorted(m).iter().map(|(k, v)| format!("{pad}{} to {}", q(k), held(v))).collect();
    format!("mapOf(\n{},\n{})", lines.join(",\n"), " ".repeat(indent))
}

fn fn_name(id: &str) -> String {
    id.split('-')
        .enumerate()
        .map(|(i, p)| if i == 0 { p.to_string() } else { p[..1].to_uppercase() + &p[1..] })
        .collect()
}

#[test]
fn built_in_boards_are_the_kotlin_table() {
    let boards = key_data::built_in_boards();
    let mut s = String::from(
        "internal object BuiltInKeyData {\n    private val NONE = Held()\n\n    val BOARDS: Map<String, Board> by lazy {\n        mapOf(\n",
    );
    for (id, _) in boards {
        s += &format!("            {} to {}(),\n", q(id), fn_name(id));
    }
    s += "        )\n    }\n";
    for (id, b) in boards {
        s += &format!(
            "\n    private fun {}() = Board(\n        popups = {},\n        named = {},\n",
            fn_name(id),
            b.popups,
            map(&b.named, 8)
        );
        if !b.unnamed.is_empty() {
            s += &format!("        unnamed = {},\n", map(&b.unnamed, 8));
        }
        if !b.places.is_empty() {
            let mut p = b.places.clone();
            p.sort_by_key(|x| x.1);
            s += &format!(
                "        places = mapOf({}),\n",
                p.iter().map(|(k, v)| format!("{} to {v}", q(k))).collect::<Vec<_>>().join(", ")
            );
        }
        s += "    )\n";
    }
    s += "}\n";
    let kt = std::fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../keyboard-scene/src/commonMain/kotlin/org/fcitx/fcitx5/android/scene/layout/BuiltInKeyData.kt"),
    )
    .unwrap();
    let body = &kt[kt.find("internal object BuiltInKeyData").unwrap()..];
    if body != s {
        let (a, b): (Vec<&str>, Vec<&str>) = (body.lines().collect(), s.lines().collect());
        let i = a.iter().zip(&b).position(|(x, y)| x != y).unwrap_or(a.len().min(b.len()));
        panic!("line {i}:\nkt:   {:?}\nrust: {:?}", a.get(i), b.get(i));
    }
}
