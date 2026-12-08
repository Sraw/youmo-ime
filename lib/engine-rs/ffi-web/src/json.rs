//! The answers' JSON, written: the page reads it with JSON.parse.
use youmo_scene::parsed::Problem;
use youmo_scene::theme::Argb;

pub fn text(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 2);
    o.push('"');
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            c if c < ' ' => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

pub fn opt(s: Option<&str>) -> String {
    s.map_or_else(null, text)
}

pub fn null() -> String {
    "null".into()
}

pub fn num(v: Option<f64>) -> String {
    v.map_or_else(null, |v| v.to_string())
}

pub fn color(c: Option<Argb>) -> String {
    c.map_or_else(null, |c| text(&c.to_string()))
}

pub fn list(items: impl IntoIterator<Item = String>) -> String {
    format!("[{}]", items.into_iter().collect::<Vec<_>>().join(","))
}

pub fn texts<S: AsRef<str>>(items: impl IntoIterator<Item = S>) -> String {
    list(items.into_iter().map(|s| text(s.as_ref())))
}

pub fn obj<S: AsRef<str>>(members: impl IntoIterator<Item = (S, String)>) -> String {
    let m: Vec<String> = members.into_iter().map(|(k, v)| format!("{}:{v}", text(k.as_ref()))).collect();
    format!("{{{}}}", m.join(","))
}

pub fn map(m: &[(String, String)]) -> String {
    obj(m.iter().map(|(k, v)| (k, text(v))))
}

pub fn problems(list_: &[Problem]) -> String {
    list(list_.iter().map(|p| obj([("line", p.line.to_string()), ("message", text(&p.message))])))
}
