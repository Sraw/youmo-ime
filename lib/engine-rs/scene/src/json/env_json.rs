//! An Env from JSON, every member checked, for the tools and tests that hand an engine its world.
use super::{JsonValue, parse};
use crate::engine::env::{Env, Input, KeyStyleOver, LetterCase, Level, MarkSettings, Shift, Texts};
use crate::engine::mark_content::MarkContent;
use crate::icons::SHORT_TEXT;
use crate::keys::KeyId;
use crate::keys::scroll_defaults::ScrollItem;
use crate::kt::{OMap, oput};
use crate::parsed::Parsed;
use crate::rules::key_marks::At;
use crate::rules::split_keyboard::Dock;
use crate::scene::{KeyState, States};

type R<T> = Result<T, (i32, String)>;

pub const AT: [(&str, At); 9] = [
    ("top-right", At::TopRight),
    ("bottom-right", At::BottomRight),
    ("top-left", At::TopLeft),
    ("bottom-left", At::BottomLeft),
    ("top", At::Top),
    ("bottom", At::Bottom),
    ("left", At::Left),
    ("right", At::Right),
    ("none", At::None),
];
const SHIFTS: [(&str, Shift); 3] = [("none", Shift::None), ("once", Shift::Once), ("lock", Shift::Lock)];
const CASES: [(&str, LetterCase); 3] =
    [("lower", LetterCase::Lower), ("shift", LetterCase::Shift), ("upper", LetterCase::Upper)];
const DOCKS: [(&str, Dock); 3] = [("left", Dock::Left), ("right", Dock::Right), ("full", Dock::Full)];

pub fn read(source: &str) -> Parsed<Env> {
    match parse(source) {
        Parsed::Failed(p) => Parsed::Failed(p),
        Parsed::Ok { value, .. } => read_value(&value),
    }
}

/// A bug of ours a file finds is the file's problem too, never a panic (`parsed::safely`).
pub fn read_value(root: &JsonValue) -> Parsed<Env> {
    crate::parsed::safely("the environment could not be read", 0, || match Members::new(root).and_then(env) {
        Ok(e) => Parsed::ok(e),
        Err((line, message)) => Parsed::failed(line, message),
    })
}

fn fail<T>(line: i32, message: impl Into<String>) -> R<T> {
    Err((line, message.into()))
}

fn env(mut m: Members) -> R<Env> {
    let d = Env::new(m.number("width")?, m.number("height")?, m.number("density")?);
    let mut e = d.clone();
    e.landscape = m.bool("landscape", d.landscape)?;
    e.compact = m.bool("compact", d.compact)?;
    e.floating = m.nullable_number("floating", d.floating)?;
    e.split = m.bool("split", d.split)?;
    e.one_handed = m.choice("oneHanded", &DOCKS, d.one_handed)?;
    e.dock = m.choice("dock", &DOCKS, d.dock)?;
    e.dark = m.bool("dark", d.dark)?;
    e.flat = m.bool("flat", d.flat)?;
    e.pictures = m.bool("pictures", d.pictures)?;
    e.input = match m.obj("input")? {
        Some(x) => input(x)?,
        None => d.input.clone(),
    };
    e.shift = m.choice("shift", &SHIFTS, d.shift)?;
    e.texts = match m.obj("texts")? {
        Some(x) => texts(x)?,
        None => d.texts.clone(),
    };
    e.marks = match m.obj("marks")? {
        Some(x) => marks(x)?,
        None => d.marks.clone(),
    };
    e.states = match m.obj("states")? {
        Some(x) => states(x)?,
        None => d.states.clone(),
    };
    e.board = m.nullable_string("board", d.board.clone())?;
    e.base = m.nullable_string("base", d.base.clone())?;
    e.typed = m.nullable_strings("typed", d.typed.clone())?.map(|t| {
        let mut set: Vec<String> = Vec::new();
        for x in t {
            if !set.contains(&x) {
                set.push(x);
            }
        }
        set
    });
    e.scroll_items = match m.obj("scrollItems")? {
        Some(x) => Some(scroll_items(x)?),
        None => d.scroll_items.clone(),
    };
    e.key_style = match m.obj("keyStyle")? {
        Some(x) => Some(key_style(x)?),
        None => d.key_style.clone(),
    };
    m.done()?;
    if !(e.width > 0.0 && e.height > 0.0 && e.density > 0.0) {
        return fail(m.line, "width, height and density are to be above 0");
    }
    Ok(e)
}

fn input(mut m: Members) -> R<Input> {
    let d = Input::default();
    let i = Input {
        ime: m.nullable_string("ime", d.ime.clone())?,
        scheme: m.nullable_string("scheme", d.scheme.clone())?,
        scheme_types: m
            .nullable_strings("schemeTypes", Some(d.scheme_types.clone()))?
            .unwrap_or_else(|| d.scheme_types.clone()),
        table: m.nullable_string("table", d.table.clone())?,
        table_extra: m.nullable_string("tableExtra", d.table_extra.clone())?,
        roots: m.bool("roots", d.roots)?,
        field: m.nullable_string("field", d.field.clone())?,
        action: m.nullable_string("action", d.action.clone())?,
        voice: m.bool("voice", d.voice)?,
        hold_voice: m.bool("holdVoice", d.hold_voice)?,
        lang_key: m.bool("langKey", d.lang_key)?,
        composing: m.bool("composing", d.composing)?,
        looking_up: m.bool("lookingUp", d.looking_up)?,
        table_look_up: m.bool("tableLookUp", d.table_look_up)?,
        pad: m.nullable_string("pad", d.pad.clone())?,
        under_backspace_on_top: m.bool("underBackspaceOnTop", d.under_backspace_on_top)?,
        filter_tones: m.bool("filterTones", d.filter_tones)?,
        filter_kinds: m.bool("filterKinds", d.filter_kinds)?,
        filter_singles: m.bool("filterSingles", d.filter_singles)?,
        filter_strokes: m.bool("filterStrokes", d.filter_strokes)?,
    };
    m.done()?;
    Ok(i)
}

fn texts(mut m: Members) -> R<Texts> {
    let d = Texts::default();
    let t = Texts {
        ime_name: m.string("imeName", &d.ime_name)?,
        comma: m.string("comma", &d.comma)?,
        period: m.string("period", &d.period)?,
        return_label: m.string("returnLabel", &d.return_label)?,
        return_icon: m.string("returnIcon", &d.return_icon)?,
        confirm: m.string("confirm", &d.confirm)?,
        back: m.string("back", &d.back)?,
        keep_uppercase: m.bool("keepUppercase", d.keep_uppercase)?,
        letter_case: m.choice("letterCase", &CASES, d.letter_case)?,
        alts: if m.has("alts") {
            match m.obj("alts")? {
                Some(x) => Some(strings(x)?),
                None => None,
            }
        } else {
            d.alts.clone()
        },
        punctuation: opt_strings(m.obj("punctuation")?, &d.punctuation)?,
        nine_letters: opt_strings(m.obj("nineLetters")?, &d.nine_letters)?,
        other: opt_strings(m.obj("other")?, &d.other)?,
        a11y_grouped: m.string("a11yGrouped", &d.a11y_grouped)?,
        a11y_space: m.string("a11ySpace", &d.a11y_space)?,
    };
    m.done()?;
    Ok(t)
}

fn opt_strings(m: Option<Members>, d: &OMap<String, String>) -> R<OMap<String, String>> {
    match m {
        Some(x) => strings(x),
        None => Ok(d.clone()),
    }
}

fn marks(mut m: Members) -> R<MarkSettings> {
    let d = MarkSettings::default();
    let up_at = m.choice("upAt", &AT, d.up_at)?;
    let down_at = m.choice("downAt", &AT, d.down_at)?;
    let symbols = m.bool("symbols", d.symbols)?;
    let char_shortcuts = m.bool("charShortcuts", d.char_shortcuts)?;
    let up_on = m.bool("upOn", d.up_on)?;
    let down_on = m.bool("downOn", d.down_on)?;
    let first_up = m.bool("firstUp", d.first_up)?;
    let left_at = m.choice("leftAt", &AT, d.left_at)?;
    let right_at = m.choice("rightAt", &AT, d.right_at)?;
    let left_on = m.bool("leftOn", d.left_on)?;
    let right_on = m.bool("rightOn", d.right_on)?;
    let shortcuts = match m.obj("shortcuts")? {
        Some(mut s) => {
            let mut out = Vec::new();
            for (name, v) in s.all() {
                let c = mark(Members::new(v)?)?;
                oput(&mut out, mark_name(name), c);
            }
            out
        }
        None => d.shortcuts.clone(),
    };
    let mut user: Vec<String> = Vec::new();
    for x in m.nullable_strings("user", None)?.unwrap_or_else(|| d.user.clone()) {
        if !user.contains(&x) {
            user.push(x);
        }
    }
    let nine_one = m.nullable_strings("nineOne", None)?.unwrap_or_default();
    let r = MarkSettings {
        nine_one,
        up_at,
        down_at,
        symbols,
        char_shortcuts,
        up_on,
        down_on,
        first_up,
        shortcuts,
        user,
        left_at,
        right_at,
        left_on,
        right_on,
    };
    m.done()?;
    Ok(r)
}

fn mark_name(name: &str) -> String {
    match name.rfind(':') {
        Some(way) if way > 0 => format!("{}{}", KeyId::of(&name[..way]).0, &name[way..]),
        _ => name.to_string(),
    }
}

fn mark(mut m: Members) -> R<MarkContent> {
    let icon = m.nullable_string("icon", None)?;
    let text = m.nullable_string("text", None)?;
    let symbol = m.nullable_string("symbol", None)?;
    let sign = m.nullable_string("sign", None)?;
    let shorter = m.nullable_string("shorter", None)?;
    let shortest = m.nullable_string("shortest", None)?;
    let sign_icon = sign.clone().unwrap_or_else(|| SHORT_TEXT.to_string());
    let named_given = m.has("named");
    let named = m.bool("named", sign_icon != SHORT_TEXT)?;
    m.done()?;
    let given = [&icon, &text, &symbol].iter().filter(|x| x.is_some()).count();
    let of_text = sign.is_some() || shorter.is_some() || shortest.is_some() || named_given;
    if given > 1 || (of_text && text.is_none()) {
        return fail(
            m.line,
            "a mark is {\"icon\": name}, {\"text\": text, \"shorter\": text, \"shortest\": text, \"sign\": icon name, \"named\": true}, {\"symbol\": text} or {}",
        );
    }
    Ok(if let Some(i) = icon {
        MarkContent::Icon(i)
    } else if let Some(t) = text {
        MarkContent::Text { text: t, shorter, shortest, sign: sign_icon, named }
    } else if let Some(s) = symbol {
        MarkContent::Symbol(s)
    } else {
        MarkContent::Empty
    })
}

fn states(mut m: Members) -> R<OMap<String, States>> {
    let mut out = Vec::new();
    for (id, v) in m.all() {
        let mut set = States::new();
        for s in string_list(v)? {
            match KeyState::of(&s) {
                Some(k) => {
                    set.insert(k);
                }
                None => return fail(v.line(), format!("no key state \"{s}\"")),
            }
        }
        oput(&mut out, id.clone(), set);
    }
    Ok(out)
}

fn scroll_items(mut m: Members) -> R<OMap<String, Vec<ScrollItem>>> {
    let mut out = Vec::new();
    for (id, v) in m.all() {
        let JsonValue::Array(items, _) = v else { return fail(v.line(), "a list is to be here") };
        let mut list = Vec::new();
        for item in items {
            let mut i = Members::new(item)?;
            let command = i.nullable_string("command", None)?;
            let o = match command {
                Some(c) => ScrollItem::Command(c),
                None => match (i.nullable_string("text", None)?, i.nullable_string("variables", None)?) {
                    (Some(text), None) => ScrollItem::Text { text, as_is: i.bool("asIs", false)? },
                    (None, Some(template)) => ScrollItem::Variables(template),
                    _ => return fail(item.line(), "an item is {\"text\"}, {\"variables\"} or {\"command\"}"),
                },
            };
            i.done()?;
            list.push(o);
        }
        oput(&mut out, id.clone(), list);
    }
    Ok(out)
}

fn key_style(mut m: Members) -> R<KeyStyleOver> {
    let k = KeyStyleOver {
        across: level(m.obj("across")?)?,
        up_down: level(m.obj("upDown")?)?,
        radius_dp: m.nullable_number("radiusDp", None)?,
        flat: m.bool("flat", false)?,
    };
    m.done()?;
    Ok(k)
}

fn level(m: Option<Members>) -> R<Option<Level>> {
    let Some(mut m) = m else { return Ok(None) };
    let l = Level { portrait: m.number("portrait")? as i32, landscape: m.number("landscape")? as i32 };
    m.done()?;
    Ok(Some(l))
}

fn strings(mut m: Members) -> R<OMap<String, String>> {
    let mut out = Vec::new();
    for (name, v) in m.all() {
        oput(&mut out, name.clone(), string(v)?);
    }
    Ok(out)
}

fn number(v: &JsonValue) -> R<f64> {
    match v {
        JsonValue::Number(t, _) => {
            t.parse::<f64>().ok().filter(|n| n.is_finite()).map_or_else(|| fail(v.line(), "a number is to be here"), Ok)
        }
        _ => fail(v.line(), "a number is to be here"),
    }
}

fn string(v: &JsonValue) -> R<String> {
    match v {
        JsonValue::Str(s, _) => Ok(s.clone()),
        _ => fail(v.line(), "a string is to be here"),
    }
}

fn string_list(v: &JsonValue) -> R<Vec<String>> {
    match v {
        JsonValue::Array(items, _) => items.iter().map(string).collect(),
        _ => fail(v.line(), "a list is to be here"),
    }
}

/// An object's members, each taken once; one left over is refused.
struct Members<'a> {
    line: i32,
    left: Vec<&'a (String, JsonValue)>,
}

impl<'a> Members<'a> {
    fn new(v: &'a JsonValue) -> R<Members<'a>> {
        match v {
            JsonValue::Object(members, line) => Ok(Members { line: *line, left: members.iter().collect() }),
            _ => fail(v.line(), "an object is to be here"),
        }
    }

    fn has(&self, name: &str) -> bool {
        self.left.iter().any(|(k, _)| k == name)
    }

    fn take(&mut self, name: &str) -> Option<&'a JsonValue> {
        let at = self.left.iter().position(|(k, _)| k == name)?;
        Some(&self.left.remove(at).1)
    }

    fn number(&mut self, name: &str) -> R<f64> {
        match self.take(name) {
            Some(v) => number(v),
            None => fail(self.line, format!("\"{name}\" is to be given")),
        }
    }

    fn nullable_number(&mut self, name: &str, default: Option<f64>) -> R<Option<f64>> {
        match self.take(name) {
            None => Ok(default),
            Some(JsonValue::Null(_)) => Ok(None),
            Some(v) => number(v).map(Some),
        }
    }

    fn bool(&mut self, name: &str, default: bool) -> R<bool> {
        match self.take(name) {
            None => Ok(default),
            Some(JsonValue::Bool(b, _)) => Ok(*b),
            Some(v) => fail(v.line(), format!("\"{name}\" is to be true or false")),
        }
    }

    fn string(&mut self, name: &str, default: &str) -> R<String> {
        match self.take(name) {
            Some(v) => string(v),
            None => Ok(default.to_string()),
        }
    }

    fn nullable_string(&mut self, name: &str, default: Option<String>) -> R<Option<String>> {
        match self.take(name) {
            None => Ok(default),
            Some(JsonValue::Null(_)) => Ok(None),
            Some(v) => string(v).map(Some),
        }
    }

    fn nullable_strings(&mut self, name: &str, default: Option<Vec<String>>) -> R<Option<Vec<String>>> {
        match self.take(name) {
            None => Ok(default),
            Some(JsonValue::Null(_)) => Ok(None),
            Some(v) => string_list(v).map(Some),
        }
    }

    fn choice<T: Copy>(&mut self, name: &str, of: &[(&str, T)], default: T) -> R<T> {
        match self.take(name) {
            None => Ok(default),
            Some(v) => {
                let s = string(v)?;
                match of.iter().find(|(k, _)| *k == s) {
                    Some((_, t)) => Ok(*t),
                    None => fail(
                        v.line(),
                        format!(
                            "\"{name}\" is one of {}, not \"{s}\"",
                            of.iter().map(|(k, _)| *k).collect::<Vec<_>>().join("|")
                        ),
                    ),
                }
            }
        }
    }

    fn obj(&mut self, name: &str) -> R<Option<Members<'a>>> {
        match self.take(name) {
            None | Some(JsonValue::Null(_)) => Ok(None),
            Some(v) => Members::new(v).map(Some),
        }
    }

    fn all(&mut self) -> Vec<&'a (String, JsonValue)> {
        std::mem::take(&mut self.left)
    }

    fn done(&self) -> R<()> {
        match self.left.first() {
            Some((name, v)) => fail(v.line(), format!("no member \"{name}\" here")),
            None => Ok(()),
        }
    }
}
