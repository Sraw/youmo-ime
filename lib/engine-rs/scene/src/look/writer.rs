//! Kotlin `ThemeLookWriter`: a look as theme file 3.0's json, compact, every field in the format's order.
use super::*;
use crate::kt::encoded;

/// Kotlin `ThemeLookWriter.write`.
pub fn write(file: &ThemeLookFile) -> String {
    encoded(&units(file))
}

/// The file Android saves (`CustomThemeSerializer`): [write]'s, but written through kotlinx, which has short escapes
/// (`\n` where [write] has `\u000a`).
pub fn saved(file: &ThemeLookFile) -> String {
    encoded(&written(file, true))
}

pub(super) fn units(file: &ThemeLookFile) -> Units {
    written(file, false)
}

fn written(file: &ThemeLookFile, short: bool) -> Units {
    let mut o = Out { units: Vec::new(), first: true, short };
    let look = &file.look;
    o.obj(|o| {
        o.str("version", &super::reader::VERSION.encode_utf16().collect::<Units>());
        o.str("name", &file.name);
        o.raw("isDark", file.dark);
        o.member("palette", |o| {
            for ((name, _), argb) in COLORS.iter().zip(look.palette.0) {
                o.raw(name, argb);
            }
        });
        o.nullable("picture", look.picture.as_ref(), |o, p| {
            o.str("src", &p.src);
            o.member("portrait", |o| crop(o, &p.portrait));
            o.nullable("landscape", p.landscape.as_ref(), crop);
            o.raw("brightness", p.brightness);
            o.raw("blurDp", p.blur_dp);
        });
        o.member("base", |o| {
            o.word("type", if look.base == BoardBase::Color { "color" } else { "picture" });
        });
        o.member("bar", |o| match look.bar {
            BarBase::Transparent => o.word("type", "transparent"),
            BarBase::Color => o.word("type", "color"),
            BarBase::Picture { blur_dp, brightness } => picture(o, blur_dp, brightness),
        });
        o.member("keys", |o| keys(o, &look.keys));
        o.member("text", |o| {
            let t = &look.text;
            o.nullable_str("keyFont", t.key_font.as_ref());
            o.nullable_str("candidateFont", t.candidate_font.as_ref());
            o.raw("keyWeight", t.key_weight);
            o.raw("candidateWeight", t.candidate_weight);
            o.raw("keyScale", t.key_scale);
        });
    });
    o.units
}

fn picture(o: &mut Out, blur_dp: i32, brightness: i32) {
    o.word("type", "picture");
    o.raw("blurDp", blur_dp);
    o.raw("brightness", brightness);
}

fn crop(o: &mut Out, c: &Crop) {
    o.str("file", &c.file);
    o.nullable("cropRect", c.crop_rect.as_ref(), |o, b| {
        o.raw("bottom", b.bottom);
        o.raw("left", b.left);
        o.raw("right", b.right);
        o.raw("top", b.top);
    });
    o.raw("rotation", c.rotation);
}

fn keys(o: &mut Out, k: &Keys) {
    o.raw("blocks", k.blocks);
    o.raw("radiusDp", k.radius_dp);
    o.raw("borderDp", k.border_dp);
    o.raw("shadowDp", k.shadow_dp);
    o.member("gap", |o| {
        o.raw("h", k.gap.h);
        o.raw("v", k.gap.v);
        o.raw("hLand", k.gap.h_land);
        o.raw("vLand", k.gap.v_land);
    });
    o.word("press", if k.press == PressEffect::Tint { "tint" } else { "ripple" });
    for (name, kind) in [("letter", &k.letter), ("function", &k.function), ("space", &k.space), ("enter", &k.enter)] {
        o.member(name, |o| {
            o.member("fill", |o| fill(o, &kind.fill));
            o.member("pressed", |o| pressed(o, &kind.pressed));
        });
    }
    o.member("overrides", |o| {
        for (name, own) in &k.overrides {
            o.name(name);
            o.obj(|o| {
                o.nullable("fill", own.fill.as_ref(), fill);
                o.nullable("pressed", own.pressed.as_ref(), pressed);
                o.word("label", if own.label == KeyLabel::Show { "show" } else { "hide" });
            });
        }
    });
}

fn fill(o: &mut Out, f: &KeyFill) {
    match f {
        KeyFill::Color => o.word("type", "color"),
        KeyFill::Image(s) => slice(o, s),
        KeyFill::Picture { blur_dp, brightness } => picture(o, *blur_dp, *brightness),
    }
}

fn pressed(o: &mut Out, p: &KeyPressed) {
    match p {
        KeyPressed::Darken => o.word("type", "darken"),
        KeyPressed::Color(argb) => {
            o.word("type", "color");
            o.raw("argb", argb);
        }
        KeyPressed::Image(s) => slice(o, s),
    }
}

fn slice(o: &mut Out, s: &NineSlice) {
    o.word("type", "image");
    o.str("file", &s.file);
    let [l, t, r, b] = s.insets;
    o.raw("insets", format!("[{l},{t},{r},{b}]"));
    o.raw("pxPerDp", s.px_per_dp);
}

/// An object's members as they are written: a comma before each but the [first].
struct Out {
    units: Units,
    first: bool,
    short: bool,
}

impl Out {
    fn text(&mut self, s: &str) {
        self.units.extend(s.encode_utf16());
    }

    fn quoted(&mut self, s: &[u16]) {
        quote(&mut self.units, s, self.short);
    }

    fn name(&mut self, name: &[u16]) {
        if !self.first {
            self.text(",");
        }
        self.first = false;
        self.quoted(name);
        self.text(":");
    }

    fn key(&mut self, name: &str) {
        self.name(&name.encode_utf16().collect::<Units>());
    }

    fn obj(&mut self, members: impl FnOnce(&mut Out)) {
        self.text("{");
        self.first = true;
        members(self);
        self.text("}");
        self.first = false;
    }

    fn member(&mut self, name: &str, members: impl FnOnce(&mut Out)) {
        self.key(name);
        self.obj(members);
    }

    fn nullable<T>(&mut self, name: &str, value: Option<&T>, members: impl FnOnce(&mut Out, &T)) {
        match value {
            Some(v) => self.member(name, |o| members(o, v)),
            None => self.raw(name, "null"),
        }
    }

    fn raw(&mut self, name: &str, value: impl std::fmt::Display) {
        self.key(name);
        self.text(&value.to_string());
    }

    fn word(&mut self, name: &str, value: &str) {
        self.raw(name, format_args!("\"{value}\""));
    }

    fn str(&mut self, name: &str, value: &[u16]) {
        self.key(name);
        self.quoted(value);
    }

    fn nullable_str(&mut self, name: &str, value: Option<&Units>) {
        match value {
            Some(v) => self.str(name, v),
            None => self.raw(name, "null"),
        }
    }
}

pub(super) fn quote(out: &mut Units, s: &[u16], short: bool) {
    let quote = u16::from(b'"');
    out.push(quote);
    for &c in s {
        let escape = match c {
            0x22 => "\\\"",
            0x5C => "\\\\",
            0x08 if short => "\\b",
            0x09 if short => "\\t",
            0x0A if short => "\\n",
            0x0C if short => "\\f",
            0x0D if short => "\\r",
            _ if c < 0x20 => {
                out.extend(format!("\\u{c:04x}").encode_utf16());
                continue;
            }
            _ => {
                out.push(c);
                continue;
            }
        };
        out.extend(escape.encode_utf16());
    }
    out.push(quote);
}
