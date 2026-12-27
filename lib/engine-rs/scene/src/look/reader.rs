//! Kotlin `ThemeLookReader`: a theme file 3.0's json as a look. Every field is there, none more, `null` written where one
//! may be none; the first thing wrong ends it, a problem with its line.
use super::*;
use crate::json::{self, JsonValue};
use crate::kt::encoded;
use crate::parsed::Parsed;

pub const VERSION: &str = "3.0";

type Json = JsonValue<Units>;
type R<T> = Result<T, (i32, String)>;

/// Kotlin `ThemeLookReader.read`; [max_overrides]: the single keys taken at most ([Keys::MAX_OVERRIDES] unless the
/// caller refuses more itself).
pub fn read(source: &str, max_overrides: usize) -> Parsed<ThemeLookFile> {
    read_units(source.encode_utf16().collect(), max_overrides)
}

pub(super) fn read_units(source: Units, max_overrides: usize) -> Parsed<ThemeLookFile> {
    match json::parse_units(source) {
        Parsed::Failed(p) => Parsed::Failed(p),
        Parsed::Ok { value, .. } => {
            crate::parsed::safely("the theme could not be read", 0, || match file(&value, max_overrides) {
                Ok(f) => Parsed::ok(f),
                Err((line, message)) => Parsed::failed(line, message),
            })
        }
    }
}

fn file(root: &Json, max_overrides: usize) -> R<ThemeLookFile> {
    fields(root, |f| {
        let version = f.str("version")?;
        if version != VERSION {
            return f.fail("version", format!("version \"{version}\": this reads {VERSION} only"));
        }
        let name = f.units("name")?;
        let dark = f.bool("isDark")?;
        let palette = f.obj("palette", |f| {
            let mut p = Palette([0; COLORS.len()]);
            for (at, (field, _)) in COLORS.iter().enumerate() {
                p.0[at] = f.int(field)?;
            }
            Ok(p)
        })?;
        let picture = f.nullable("picture", picture)?;
        let base = f.obj("base", |f| match f.str("type")?.as_str() {
            "color" => Ok(BoardBase::Color),
            "picture" => Ok(BoardBase::Picture),
            t => f.fail("type", format!("no base of type \"{t}\"")),
        })?;
        let bar = f.obj("bar", |f| match f.str("type")?.as_str() {
            "transparent" => Ok(BarBase::Transparent),
            "color" => Ok(BarBase::Color),
            "picture" => {
                let made = BarBase::picture(f.int("blurDp")?, f.int("brightness")?);
                f.make(made)
            }
            t => f.fail("type", format!("no bar of type \"{t}\"")),
        })?;
        let keys = f.obj("keys", |f| keys(f, max_overrides))?;
        let text = f.obj("text", |f| {
            let made = Text {
                key_font: f.nullable_units("keyFont")?,
                candidate_font: f.nullable_units("candidateFont")?,
                key_weight: f.int("keyWeight")?,
                candidate_weight: f.int("candidateWeight")?,
                key_scale: f.int("keyScale")?,
            };
            f.make(made.checked())
        })?;
        let look = f.make(ThemeLook::new(palette, picture, base, bar, keys, text))?;
        Ok(ThemeLookFile { name, dark, look })
    })
}

fn picture(f: &mut Fields) -> R<Picture> {
    let src = f.units("src")?;
    let portrait = f.obj("portrait", crop)?;
    let landscape = f.nullable("landscape", crop)?;
    let made = Picture::new(src, portrait, landscape, f.int("brightness")?, f.int("blurDp")?);
    f.make(made)
}

fn crop(f: &mut Fields) -> R<Crop> {
    let file = f.units("file")?;
    let rect = f.nullable("cropRect", |f| {
        Ok(Box4 { left: f.int("left")?, top: f.int("top")?, right: f.int("right")?, bottom: f.int("bottom")? })
    })?;
    let made = Crop::new(file, rect, f.int("rotation")?);
    f.make(made)
}

fn keys(f: &mut Fields, max_overrides: usize) -> R<Keys> {
    let blocks = f.bool("blocks")?;
    let radius_dp = f.int("radiusDp")?;
    let border_dp = f.int("borderDp")?;
    let shadow_dp = f.int("shadowDp")?;
    let gap = f.obj("gap", |f| {
        let made = Gap::new(f.int("h")?, f.int("v")?, f.int("hLand")?, f.int("vLand")?);
        f.make(made)
    })?;
    let press = match f.str("press")?.as_str() {
        "tint" => PressEffect::Tint,
        "ripple" => PressEffect::Ripple,
        p => return f.fail("press", format!("no press \"{p}\"")),
    };
    let mut kind = |name: &'static str| {
        f.obj(name, |f| Ok(KindStyle { fill: f.obj("fill", fill)?, pressed: f.obj("pressed", pressed)? }))
    };
    let (letter, function, space, enter) = (kind("letter")?, kind("function")?, kind("space")?, kind("enter")?);
    let JsonValue::Object(single, _) = f.get("overrides")? else {
        return f.fail("overrides", "\"overrides\" is to be an object".into());
    };
    if single.len() > max_overrides {
        return f.fail("overrides", format!("over {max_overrides} single keys"));
    }
    let mut overrides = Vec::with_capacity(single.len());
    for (name, v) in single {
        let own = fields(v, |f| {
            let fill = f.nullable("fill", fill)?;
            let pressed = f.nullable("pressed", pressed)?;
            let label = match f.str("label")?.as_str() {
                "show" => KeyLabel::Show,
                "hide" => KeyLabel::Hide,
                l => return f.fail("label", format!("no label \"{l}\"")),
            };
            Ok(KeyOverride { fill, pressed, label })
        })?;
        overrides.push((name.clone(), own));
    }
    let made = Keys { blocks, radius_dp, border_dp, shadow_dp, gap, press, letter, function, space, enter, overrides };
    f.make(made.checked())
}

fn fill(f: &mut Fields) -> R<KeyFill> {
    match f.str("type")?.as_str() {
        "color" => Ok(KeyFill::Color),
        "image" => Ok(KeyFill::Image(slice(f)?)),
        "picture" => {
            let made = KeyFill::picture(f.int("blurDp")?, f.int("brightness")?);
            f.make(made)
        }
        t => f.fail("type", format!("no fill of type \"{t}\"")),
    }
}

fn pressed(f: &mut Fields) -> R<KeyPressed> {
    match f.str("type")?.as_str() {
        "darken" => Ok(KeyPressed::Darken),
        "color" => Ok(KeyPressed::Color(f.int("argb")?)),
        "image" => Ok(KeyPressed::Image(slice(f)?)),
        t => f.fail("type", format!("no pressed face of type \"{t}\"")),
    }
}

fn slice(f: &mut Fields) -> R<NineSlice> {
    let file = f.units("file")?;
    let JsonValue::Array(items, _) = f.get("insets")? else {
        return f.fail("insets", "\"insets\" is to be a list".into());
    };
    let ints = items.iter().map(|v| int(v, "insets")).collect::<R<Vec<i32>>>()?;
    let Ok(insets) = <[i32; 4]>::try_from(ints) else {
        return f.fail("insets", "insets are four: left, top, right, bottom".into());
    };
    if insets.iter().any(|i| *i < 0) {
        return f.make(Err("negative insets".into()));
    }
    let px_per_dp = f.int("pxPerDp")?;
    if !(1..=MAX_PX_PER_DP).contains(&px_per_dp) {
        return f.make(Err(format!("pxPerDp {px_per_dp} out of 1..{MAX_PX_PER_DP}")));
    }
    Ok(NineSlice { file, insets, px_per_dp })
}

/// [v]'s members as [read] takes them: every one, none other.
fn fields<'a, T>(v: &'a Json, read: impl FnOnce(&mut Fields<'a>) -> R<T>) -> R<T> {
    let JsonValue::Object(members, line) = v else {
        return Err((v.line(), "an object was to be here".into()));
    };
    let mut f = Fields { members, line: *line, taken: Vec::new() };
    let result = read(&mut f)?;
    match members.iter().find(|(k, _)| !f.taken.iter().any(|t| same(k, t))) {
        Some((k, other)) => Err((other.line(), format!("\"{}\" is not of theme file {VERSION}", encoded(k)))),
        None => Ok(result),
    }
}

fn same(units: &[u16], name: &str) -> bool {
    units.iter().copied().eq(name.encode_utf16())
}

/// One object's members, each taken by name; a value of the wrong kind or out of range a problem at its line.
struct Fields<'a> {
    members: &'a [(Units, Json)],
    line: i32,
    taken: Vec<&'static str>,
}

impl<'a> Fields<'a> {
    fn find(&self, name: &str) -> Option<&'a Json> {
        self.members.iter().find(|(k, _)| same(k, name)).map(|(_, v)| v)
    }

    fn fail<T>(&self, name: &str, message: String) -> R<T> {
        Err((self.find(name).map_or(self.line, JsonValue::line), message))
    }

    fn get(&mut self, name: &'static str) -> R<&'a Json> {
        self.taken.push(name);
        self.find(name).ok_or_else(|| (self.line, format!("no \"{name}\"")))
    }

    fn units(&mut self, name: &'static str) -> R<Units> {
        match self.get(name)? {
            JsonValue::Str(s, _) => Ok(s.clone()),
            _ => self.fail(name, format!("\"{name}\" is to be a string")),
        }
    }

    fn str(&mut self, name: &'static str) -> R<String> {
        self.units(name).map(|s| encoded(&s))
    }

    fn nullable_units(&mut self, name: &'static str) -> R<Option<Units>> {
        if let JsonValue::Null(_) = self.get(name)? { Ok(None) } else { self.units(name).map(Some) }
    }

    fn bool(&mut self, name: &'static str) -> R<bool> {
        match self.get(name)? {
            JsonValue::Bool(b, _) => Ok(*b),
            _ => self.fail(name, format!("\"{name}\" is to be true or false")),
        }
    }

    fn int(&mut self, name: &'static str) -> R<i32> {
        int(self.get(name)?, name)
    }

    fn obj<T>(&mut self, name: &'static str, read: impl FnOnce(&mut Fields<'a>) -> R<T>) -> R<T> {
        fields(self.get(name)?, read)
    }

    fn nullable<T>(&mut self, name: &'static str, read: impl FnOnce(&mut Fields<'a>) -> R<T>) -> R<Option<T>> {
        match self.get(name)? {
            JsonValue::Null(_) => Ok(None),
            v => fields(v, read).map(Some),
        }
    }

    /// What the look refuses as it is made: a problem of this object.
    fn make<T>(&self, made: Result<T, String>) -> R<T> {
        made.map_err(|message| (self.line, message))
    }
}

/// As written: no fraction, no exponent, within i32's range.
fn int(v: &Json, name: &str) -> R<i32> {
    let JsonValue::Number(text, line) = v else {
        return Err((v.line(), format!("\"{name}\" is to be a number")));
    };
    text.parse().map_err(|_| (*line, format!("\"{name}\" is to be a whole number in Int's range")))
}
