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

/// A Kotlin string's text: half a surrogate pair kept, as JSON writes one.
pub fn units(s: &[u16]) -> String {
    let parts = char::decode_utf16(s.iter().copied()).map(|c| match c {
        Ok(c) => {
            let quoted = text(c.encode_utf8(&mut [0; 4]));
            quoted[1..quoted.len() - 1].to_string()
        }
        Err(half) => format!("\\u{:04x}", half.unpaired_surrogate()),
    });
    format!("\"{}\"", parts.collect::<String>())
}

pub fn opt(s: Option<&str>) -> String {
    s.map_or_else(null, text)
}

pub fn null() -> String {
    "null".into()
}

// NaN and the infinities have no JSON: null, so JSON.parse never throws on a door's answer
pub fn num(v: Option<f64>) -> String {
    v.filter(|v| v.is_finite()).map_or_else(null, |v| v.to_string())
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_escapes_what_json_cannot_hold_and_a_number_is_always_json() {
        assert_eq!(text("a\"b\\c\n\u{1}é"), r#""a\"b\\c\u000a\u0001é""#);
        assert_eq!(units(&[0x22, 0xd83d, 0xde00, 0xd800, 0x41]), "\"\\\"\u{1f600}\\ud800A\"");
        assert_eq!(num(Some(1.5)), "1.5");
        assert_eq!([num(Some(f64::NAN)), num(Some(f64::INFINITY)), num(None)], ["null", "null", "null"]);
    }
}
