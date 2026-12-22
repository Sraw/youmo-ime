//! Kotlin `ThemeWriter`: a theme back into theme XML that reads back to the same theme.
use crate::parsed::Parsed;
use crate::scene_text::cmp16;
use crate::theme::Theme;
use crate::theme::colors::{Argb, ColorExpr};
use crate::theme::reader::{NAMESPACE, REQUIRED_COLORS};
use crate::theme::selector::{SCENES, Selector};
use crate::theme::shape_path::{Segment, ShapePath};
use crate::theme::sound_key::SINGLE;
use crate::theme::values::{self, Border, Effect, Fill, Inset, Radius, Shadow, Shown, Value};

const CUTS: [&str; 2] = ["portrait", "landscape"];
const NAME_ESCAPED: &str = ",.:[* \\";
const MAX_PX_PER_DP: i32 = 8;

/// Kotlin `ThemeWriter.write`; Err where Kotlin throws, for a value no theme XML can say.
pub fn write(theme: &Theme) -> Result<String, String> {
    match crate::parsed::safely("the theme could not be written", 0, || match written(theme) {
        Ok(s) => Parsed::ok(s),
        Err(e) => Parsed::failed(0, e),
    }) {
        Parsed::Ok { value, .. } => Ok(value),
        Parsed::Failed(p) => Err(p.into_iter().map(|p| p.message).collect::<Vec<_>>().join("; ")),
    }
}

fn written(theme: &Theme) -> Result<String, String> {
    let mut o = String::new();
    o += "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n";
    let variants = match theme.variants {
        (false, true) => "dark",
        (true, false) => "light",
        _ => "light dark",
    };
    o += &format!(
        "<theme xmlns=\"{NAMESPACE}\" name=\"{}\" variants=\"{variants}\" version=\"{}\">\n",
        escape(&theme.name),
        escape(&theme.version)
    );
    if let Some(m) = &theme.meta {
        element(
            &mut o,
            "  ",
            "meta",
            &[
                ("author", m.author.clone()),
                ("version", m.version.clone()),
                ("license", m.license.clone()),
                ("min-app", m.min_app.clone()),
                ("preview", m.preview.clone()),
            ],
        );
    }
    o += "  <colors>\n";
    colors(&mut o, &theme.base_colors);
    o += "  </colors>\n";
    if let Some(dark) = &theme.dark_colors {
        let own: Vec<(String, Argb)> =
            dark.iter().filter(|(n, c)| crate::kt::oget(&theme.base_colors, n.as_str()) != Some(c)).cloned().collect();
        if !own.is_empty() {
            o += "  <colors variant=\"dark\">\n";
            colors(&mut o, &own);
            o += "  </colors>\n";
        }
    }
    for (p, variant) in [(&theme.picture, ""), (&theme.dark_picture, " variant=\"dark\"")] {
        let Some(p) = p else { continue };
        let animated = if p.animated { " animated=\"true\"" } else { "" };
        o += &format!(
            "  <picture{variant} src=\"{}\" brightness=\"{}%\" blur=\"{}\"{animated}>\n",
            escape(&p.src),
            number(p.brightness),
            length(p.blur_dp)
        );
        let mut cuts: Vec<&(String, String)> = p.cuts.iter().collect();
        cuts.sort_by_key(|(o, _)| CUTS.iter().position(|c| c == o).unwrap_or(CUTS.len()));
        for (orientation, file) in cuts {
            o += &format!("    <cut orientation=\"{}\" file=\"{}\"/>\n", escape(orientation), escape(file));
        }
        o += "  </picture>\n";
    }
    let mut fonts: Vec<&(String, String)> = theme.fonts.iter().collect();
    fonts.sort_by(|a, b| cmp16(&a.0, &b.0));
    for (name, src) in fonts {
        element(&mut o, "  ", "font", &[("name", Some(name.clone())), ("src", Some(src.clone()))]);
    }
    let mut written: Vec<String> = values::properties();
    for p in values::HANDLE_SIZES.iter().chain(values::KEYBOARD_SIZES.iter()) {
        if !written.iter().any(|w| w == p) {
            written.push(p.to_string());
        }
    }
    for s in theme.styles.iter().filter(|s| !s.values.is_empty()) {
        let mut attrs = vec![("select", Some(s.selectors.iter().map(selector).collect::<Vec<_>>().join(", ")))];
        for p in &written {
            if let Some(v) = crate::kt::oget(&s.values, p.as_str()) {
                attrs.push((p.as_str(), Some(value(p, v)?)));
            }
        }
        element(&mut o, "  ", "style", &attrs);
    }
    let mut icons: Vec<&(String, String)> = theme.icons.iter().collect();
    icons.sort_by(|a, b| cmp16(&a.0, &b.0));
    for (name, src) in icons {
        let tint = theme.tinted_icons.contains(name).then(|| "true".to_string());
        let mut attrs = vec![("name", Some(name.clone())), ("src", Some(src.clone()))];
        if tint.is_some() {
            attrs.push(("tint", tint));
        }
        element(&mut o, "  ", "icon", &attrs);
    }
    if !theme.sound_files.is_empty() {
        o += "  <sounds>\n";
        for (key, src) in &theme.sound_files {
            let single = key == SINGLE && !theme.key_sounds.is_empty();
            if !single {
                element(&mut o, "    ", "sound", &[("key", Some(key.clone())), ("src", Some(src.clone()))]);
                continue;
            }
            o += &format!("    <sound key=\"{SINGLE}\" src=\"{}\">\n", escape(src));
            for k in theme.key_sounds.iter() {
                let select = k.selectors.iter().map(selector).collect::<Vec<_>>().join(", ");
                element(&mut o, "      ", "key", &[("select", Some(select)), ("src", Some(k.file.clone()))]);
            }
            o += "    </sound>\n";
        }
        o += "  </sounds>\n";
    }
    if let Some(pet) = &theme.pet {
        o += &crate::pet::writer::write(pet);
    }
    o += "</theme>\n";
    Ok(o)
}

fn colors(o: &mut String, colors: &[(String, Argb)]) {
    let mut names: Vec<&str> =
        REQUIRED_COLORS.iter().copied().filter(|n| crate::kt::oget(colors, *n).is_some()).collect();
    let mut own: Vec<&str> = colors.iter().map(|(n, _)| n.as_str()).filter(|n| !REQUIRED_COLORS.contains(n)).collect();
    own.sort_by(|a, b| cmp16(a, b));
    names.extend(own);
    for name in names {
        let c = crate::kt::oget(colors, name).copied().unwrap_or(Argb::TRANSPARENT);
        *o += &format!("    <color name=\"{name}\" value=\"{}\"/>\n", argb(c));
    }
}

fn element(o: &mut String, indent: &str, name: &str, attributes: &[(&str, Option<String>)]) {
    *o += indent;
    *o += "<";
    *o += name;
    for (k, v) in attributes {
        if let Some(v) = v {
            *o += &format!(" {k}=\"{}\"", escape(v));
        }
    }
    *o += "/>\n";
}

/// Kotlin `ThemeWriter.selector`.
pub fn selector(s: &Selector) -> String {
    let mut o = String::new();
    let mut scenes: Vec<&String> = s.scenes.iter().collect();
    scenes.sort_by(|a, b| {
        let at = |x: &str| SCENES.iter().position(|k| *k == x).unwrap_or(SCENES.len());
        at(a).cmp(&at(b)).then_with(|| cmp16(a, b))
    });
    for sc in scenes {
        o += &format!("@{sc} ");
    }
    o += &match (&s.star_role, &s.board, &s.key) {
        (Some(r), _, _) => format!("*/{r}"),
        (None, Some(b), Some(k)) => format!("{b}/{}", escape_name(k)),
        (None, Some(b), None) => format!("{b}/*"),
        _ => s.widget.clone(),
    };
    for c in sorted(&s.classes) {
        o += &format!(".{c}");
    }
    for r in sorted(&s.roles) {
        o += &format!("[role={r}]");
    }
    for st in sorted(&s.states) {
        o += &format!(":{st}");
    }
    if let Some(p) = &s.part {
        o += &format!(" {p}");
    }
    o
}

fn sorted(set: &crate::theme::selector::Set) -> Vec<&String> {
    let mut v: Vec<&String> = set.iter().collect();
    v.sort_by(|a, b| cmp16(a, b));
    v
}

fn escape_name(name: &str) -> String {
    let mut o = String::new();
    for c in name.chars() {
        if NAME_ESCAPED.contains(c) {
            o.push('\\');
        }
        o.push(c);
    }
    o
}

/// Kotlin `ThemeWriter.value`.
pub fn value(property: &str, v: &Value) -> Result<String, String> {
    Ok(match v {
        Value::OfFill(f) => fill(f)?,
        Value::OfColor(c) => color(c),
        Value::OfRadius(r) => radius(r),
        Value::OfInset(i) => inset(i),
        Value::OfShadow(s) => shadow(s),
        Value::OfBorder(b) => border(property, b),
        Value::Word(w) => w.clone(),
        Value::Flag(on) => on.to_string(),
        Value::Number(n) => number_of(property, *n),
        Value::Percent(p) => format!("{}%", number(*p)),
        Value::OfPath(p) => format!("path({})", path(p)),
        Value::OfShown(s) => shown(s),
        Value::OfTransition(t) => format!("{}ms {}", t.ms, t.easing),
        Value::OfAppear(a) => format!("{} {}ms", a.kind, a.ms),
        Value::OfEffect(e) => effect(e.as_ref()),
        Value::OfTwin(t) => {
            let mut both = vec![t.portrait];
            if !crate::kt::same(t.landscape, t.portrait) {
                both.push(t.landscape);
            }
            both.iter()
                .map(|x| if property == "height" { format!("{}%", number(*x)) } else { length(*x) })
                .collect::<Vec<_>>()
                .join(" ")
        }
    })
}

fn effect(e: Option<&Effect>) -> String {
    match e {
        None => "none".into(),
        Some(Effect::Ripple { file, radius, ms }) => format!("ripple-image({file}, {}%, {ms}ms)", number(*radius)),
        Some(Effect::Particles { file, count, spread, ms }) => {
            format!("particles({file}, {count}, {}, {ms}ms)", length(*spread))
        }
    }
}

fn shadow(s: &Shadow) -> String {
    match &s.color {
        Some(c) if *s != Shadow::NONE => format!("{} {} {} {}", length(s.dx), length(s.dy), length(s.blur), color(c)),
        _ => "none".into(),
    }
}

fn border(property: &str, b: &Border) -> String {
    if property == "stroke" {
        return format!(
            "{} {}",
            length(b.width),
            color(b.color.as_ref().unwrap_or(&ColorExpr::Literal(Argb::TRANSPARENT)))
        );
    }
    match &b.color {
        Some(c) if *b != Border::NONE => format!("{} {}", length(b.width), color(c)),
        _ => "none".into(),
    }
}

fn number_of(property: &str, n: f64) -> String {
    match property {
        "scale" | "press-scale" => format!("{}%", number(n)),
        "size" => format!("{}sp", number(n)),
        "letter-spacing" => format!("{}em", number(n)),
        "depth" | "offset" | "width" | "height" | "gap" | "blur" | "ink-width" | "press-sink" => length(n),
        _ => number(n),
    }
}

fn path(p: &ShapePath) -> String {
    let xy = |x: f64, y: f64| format!("{} {}", number(x), number(y));
    p.segments
        .iter()
        .map(|s| match *s {
            Segment::Move(x, y) => format!("M{}", xy(x, y)),
            Segment::Line(x, y) => format!("L{}", xy(x, y)),
            Segment::Quad(cx, cy, x, y) => format!("Q{} {}", xy(cx, cy), xy(x, y)),
            Segment::Cubic(a, b, c, d, x, y) => format!("C{} {} {}", xy(a, b), xy(c, d), xy(x, y)),
            Segment::Close => "Z".into(),
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn shown(s: &Shown) -> String {
    match s {
        Shown::ImeName => "ime-name".into(),
        Shown::None => "none".into(),
        Shown::Text(t) => format!("text({t})"),
        Shown::Icon(n) => format!("icon({n})"),
    }
}

fn fill(f: &Fill) -> Result<String, String> {
    Ok(match f {
        Fill::Solid(c) => color(c),
        Fill::Linear { angle, stops } => {
            format!(
                "linear({}deg, {})",
                number(*angle),
                stops.iter().map(|(c, at)| format!("{} {}%", color(c), number(*at))).collect::<Vec<_>>().join(", ")
            )
        }
        Fill::Image { file, insets, px_per_dp, fallback } => {
            if !(1..=MAX_PX_PER_DP).contains(px_per_dp) {
                return Err(format!("image(): {px_per_dp}x is not 1x–8x"));
            }
            let insets = insets.iter().map(i32::to_string).collect::<Vec<_>>().join(" ");
            format!("image({file}, {insets}, {px_per_dp}x")
                + &fallback.as_ref().map_or(")".into(), |c| format!(", {})", color(c)))
        }
        Fill::Picture { blur_dp, brightness, over } => match (blur_dp, brightness) {
            (None, None) if over.is_none() => "picture".into(),
            (Some(b), Some(br)) => {
                format!("picture({}dp, {}%", number(*b), number(*br))
                    + &over.as_ref().map_or(")".into(), |c| format!(", {})", color(c)))
            }
            _ => return Err("picture(): picture() names both its blur and brightness, or neither and no colour".into()),
        },
    })
}

fn radius(r: &Radius) -> String {
    if r.half {
        "50%".into()
    } else if r.corners.iter().all(|c| crate::kt::same(*c, r.corners[0])) {
        length(r.corners[0])
    } else {
        r.corners.iter().map(|c| length(*c)).collect::<Vec<_>>().join(" ")
    }
}

fn inset(i: &Inset) -> String {
    if i.top == i.bottom && i.left == i.right {
        format!("{} {}", length(i.top), length(i.right))
    } else {
        [i.top, i.right, i.bottom, i.left].iter().map(|x| length(*x)).collect::<Vec<_>>().join(" ")
    }
}

/// Kotlin `ThemeWriter.color`.
pub fn color(c: &ColorExpr) -> String {
    match c {
        ColorExpr::Literal(a) => argb(*a),
        ColorExpr::Ref(n) => format!("@{n}"),
        ColorExpr::Fn { name, args, percent } => {
            format!("{name}({},{}%)", args.iter().map(color).collect::<Vec<_>>().join(","), number(*percent))
        }
        ColorExpr::System { name, fallback } => format!("system({name},{})", color(fallback)),
    }
}

fn argb(c: Argb) -> String {
    let s = c.to_string();
    if c.alpha() == 0xff { format!("#{}", &s[3..]) } else { s }
}

fn length(dp: f64) -> String {
    if dp == 0.0 { "0".into() } else { format!("{}dp", number(dp)) }
}

/// Kotlin `ThemeWriter.number`: a double as Kotlin writes it, never in E notation and with no ".0".
pub fn number(d: f64) -> String {
    if d.is_infinite() {
        return if d > 0.0 { "Infinity".into() } else { "-Infinity".into() };
    }
    format!("{d}")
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
