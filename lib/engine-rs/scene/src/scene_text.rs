//! Kotlin `SceneText`: a [Scene] as text, for snapshots, written the same on every platform.
use crate::kt::round_long;
use crate::scene::{KeyEffect, KeyNode, Op, Scene};
use crate::shape::{PathOp, Rect, Shape};
use crate::theme::Transition;
use std::fmt::Write;

pub fn of(scene: &Scene) -> String {
    let mut o = String::new();
    let whole = Rect::new(0.0, 0.0, scene.width, scene.height);
    let _ = write!(o, "scene {}x{}", n(scene.width), n(scene.height));
    if scene.board != whole {
        let _ = write!(o, " board {}", bx(&scene.board));
    }
    if !scene.preview {
        o.push_str(" no-preview");
    }
    if !scene.popups {
        o.push_str(" no-popups");
    }
    o.push('\n');
    for w in &scene.warnings {
        let _ = writeln!(o, "warning line {}: {}", w.line, w.message);
    }
    if !scene.base.is_empty() {
        o.push_str("base\n");
    }
    for b in &scene.base {
        let _ = writeln!(o, "  {}", op(b));
    }
    for s in &scene.slots {
        let id = s.id.as_ref().map(|i| format!(" {i}")).unwrap_or_default();
        let _ = writeln!(o, "slot {}{} {}", s.kind, id, bx(&s.bounds));
        if let Some(i) = &s.ink {
            let _ = writeln!(o, "  ink {} {}", i.color, n(i.width));
        }
        for x in &s.ops {
            let _ = writeln!(o, "  {}", op(x));
        }
    }
    for k in &scene.keys {
        key(&mut o, k);
    }
    o
}

fn key(o: &mut String, k: &KeyNode) {
    let copy = if k.copy == 0 { String::new() } else { format!("#{}", k.copy) };
    let states = if k.states.is_empty() {
        String::new()
    } else {
        format!(" states={}", k.states.iter().map(|s| s.xml()).collect::<Vec<_>>().join(","))
    };
    let role = k.role.as_ref().map(|r| format!(" role={r}")).unwrap_or_default();
    let _ = writeln!(o, "key {}{} kind={}{}{} a11y={}", k.id, copy, k.kind, role, states, q(&k.a11y));
    let _ = writeln!(o, "  bounds {}", bx(&k.bounds));
    if k.head != k.bounds {
        let _ = writeln!(o, "  head {}", bx(&k.head));
    }
    let _ = writeln!(o, "  shape {}", shape(&k.shape));
    let _ = writeln!(o, "  hit {}", shape(&k.hit));
    let _ = writeln!(o, "  anchor {},{} up {},{}", n(k.anchor.x), n(k.anchor.y), n(k.up.x), n(k.up.y));
    if !k.actions.is_empty() {
        let mut a: Vec<&(String, String)> = k.actions.iter().collect();
        a.sort_by(|x, y| cmp16(&x.0, &y.0));
        let _ =
            writeln!(o, "  actions {}", a.iter().map(|(k, v)| format!("{k}={}", q(v))).collect::<Vec<_>>().join(" "));
    }
    interaction(o, k);
    if let Some(m) = &k.motion {
        fn t(t: &Option<Transition>) -> String {
            t.as_ref().map(|t| format!("{}ms,{}", t.ms, t.easing)).unwrap_or_else(|| "-".into())
        }
        let _ = writeln!(
            o,
            "  motion transition={} press={} scale={} sink={}",
            t(&m.transition),
            t(&m.press),
            n(m.press_scale),
            n(m.press_sink)
        );
        match &m.effect {
            None => {}
            Some(KeyEffect::Ripple { file, radius, ms }) => {
                let _ = writeln!(o, "  effect ripple {} radius={} {}ms", q(file), n(*radius), ms);
            }
            Some(KeyEffect::Particles { file, count, spread, ms }) => {
                let _ = writeln!(o, "  effect particles {} {} spread={} {}ms", q(file), count, n(*spread), ms);
            }
        }
    }
    let normal = k.ops(false);
    o.push_str("  normal\n");
    for x in normal {
        let _ = writeln!(o, "    {}", op(x));
    }
    let pressed = k.ops(true);
    if pressed == normal {
        o.push_str("  pressed the same\n");
    } else {
        o.push_str("  pressed\n");
        let a: Vec<String> = normal.iter().map(op).collect();
        let b: Vec<String> = pressed.iter().map(op).collect();
        for d in diff(&a, &b) {
            let _ = writeln!(o, "    {d}");
        }
    }
}

/// Kotlin's `String.compareTo`: by UTF-16 units.
pub fn cmp16(a: &str, b: &str) -> std::cmp::Ordering {
    a.encode_utf16().cmp(b.encode_utf16())
}

fn interaction(o: &mut String, k: &KeyNode) {
    let mut texts = Vec::new();
    if let Some(l) = &k.label {
        texts.push(format!("label={}", q(l)));
    }
    if let Some(a) = &k.alt {
        texts.push(format!("alt={}", q(a)));
    }
    if let Some(r) = k.alt_raw.as_ref().filter(|r| Some(*r) != k.alt.as_ref()) {
        texts.push(format!("alt-raw={}", q(r)));
    }
    if !texts.is_empty() {
        let _ = writeln!(o, "  text {}", texts.join(" "));
    }
    let mut how = Vec::new();
    if k.sound != "standard" {
        how.push(format!("sound={}", k.sound));
    }
    if let Some(f) = &k.own_sound {
        how.push(format!("own-sound={}", q(f)));
    }
    if let Some(s) = &k.shortcut {
        how.push(format!("shortcut={}", q(s)));
    }
    if let Some(l) = &k.letters {
        how.push(format!("letters={}", q(&l.to_string())));
    }
    if k.letters.as_ref().map_or(0, |l| crate::kt::len16(&l.group())) >= 2 && !k.lean {
        how.push("lean=off".into());
    }
    if !how.is_empty() {
        let _ = writeln!(o, "  {}", how.join(" "));
    }
    if let Some(p) = &k.popup {
        let mut opts: Vec<&(String, String)> = p.options.iter().collect();
        opts.sort_by(|x, y| cmp16(&x.0, &y.0));
        let options: String = opts.iter().map(|(k, v)| format!(" {k}={}", q(v))).collect();
        let preset = p.preset.as_ref().map(|s| format!(" preset={}", q(s))).unwrap_or_default();
        let _ = writeln!(o, "  popup from={}{}{}", p.from, preset, options);
        for (text, send) in &p.items {
            let send = send.as_ref().map(|s| format!(" send={}", q(s))).unwrap_or_default();
            let _ = writeln!(o, "    item {}{}", q(text), send);
        }
    }
    for m in &k.menu {
        let icon = m.icon.as_ref().map(|i| format!(" icon={i}")).unwrap_or_default();
        let _ = writeln!(o, "  menu {}{} do={}", q(&m.label), icon, q(&m.action));
    }
}

/// [b] as [a] changed: `-i` lines of [a] taken out, `+i` lines of [b] put in (by a longest common run).
pub fn diff(a: &[String], b: &[String]) -> Vec<String> {
    let mut lcs = vec![vec![0i32; b.len() + 1]; a.len() + 1];
    for i in (0..a.len()).rev() {
        for j in (0..b.len()).rev() {
            lcs[i][j] = if a[i] == b[j] { lcs[i + 1][j + 1] + 1 } else { lcs[i + 1][j].max(lcs[i][j + 1]) };
        }
    }
    let mut out = Vec::new();
    let (mut i, mut j) = (0, 0);
    while i < a.len() || j < b.len() {
        if i < a.len() && j < b.len() && a[i] == b[j] {
            i += 1;
            j += 1;
        } else if j < b.len() && (i == a.len() || lcs[i][j + 1] >= lcs[i + 1][j]) {
            out.push(format!("+{j} {}", b[j]));
            j += 1;
        } else {
            out.push(format!("-{i} {}", a[i]));
            i += 1;
        }
    }
    out
}

pub fn op(o: &Op) -> String {
    match o {
        Op::Fill { shape: s, color, less } => {
            format!(
                "fill {} {}{}",
                shape(s),
                color,
                less.as_ref().map(|l| format!(" less={}", shape(l))).unwrap_or_default()
            )
        }
        Op::Gradient { shape: s, angle, stops } => format!(
            "gradient {} {} {}",
            shape(s),
            n(*angle),
            stops.iter().map(|(c, p)| format!("{c}@{}", n(*p))).collect::<Vec<_>>().join(" ")
        ),
        Op::NineSlice { shape: s, file, insets, px_per_dp, fallback } => format!(
            "nine-slice {} {} {} {}{}",
            shape(s),
            q(file),
            insets.iter().map(i32::to_string).collect::<Vec<_>>().join(","),
            px_per_dp,
            fallback.map(|f| format!(" else={f}")).unwrap_or_default()
        ),
        Op::Picture { shape: s, blur_dp, brightness, over } => format!(
            "picture {} blur={} brightness={}{}",
            shape(s),
            blur_dp.map(n).unwrap_or_else(|| "-".into()),
            brightness.map(n).unwrap_or_else(|| "-".into()),
            over.map(|c| format!(" over={c}")).unwrap_or_default()
        ),
        Op::Shadow { shape: s, blur, color } => format!("shadow {} blur={} {}", shape(s), n(*blur), color),
        Op::InnerShadow { shape: s, hole, ring, blur, color } => {
            format!("inner-shadow {} hole={} ring={} blur={} {}", shape(s), shape(hole), bx(ring), n(*blur), color)
        }
        Op::Stroke { shape: s, width, color } => format!("stroke {} {} {}", shape(s), n(*width), color),
        Op::Ripple { shape: s, color } => format!("ripple {} {}", shape(s), color),
        Op::Text(t) => {
            let mut s = format!(
                "text {} {},{} {} {} {} {}",
                q(&t.text),
                n(t.x),
                n(t.baseline),
                t.font,
                t.weight,
                n(t.size),
                t.color
            );
            if t.scale_x != 1.0 {
                let _ = write!(s, " scale-x={}", n(t.scale_x));
            }
            if t.rotation != 0.0 {
                let _ = write!(s, " rotate={}", n(t.rotation));
            }
            if t.letter_spacing != 0.0 {
                let _ = write!(s, " spacing={}", n(t.letter_spacing));
            }
            if let Some(k) = &t.stroke {
                let _ = write!(s, " stroke={},{}", n(k.width), k.color);
            }
            if let Some(h) = &t.shadow {
                let _ = write!(s, " shadow={},{},{},{}", n(h.dx), n(h.dy), n(h.blur), h.color);
            }
            s
        }
        Op::Icon { name, bx: b, tint, rotation, raster, tint_mask } => {
            let mut s = format!("icon {} {} {}", name, bx(b), tint);
            if *rotation != 0.0 {
                let _ = write!(s, " rotate={}", n(*rotation));
            }
            if *raster {
                s.push_str(" raster");
            }
            if *tint_mask {
                s.push_str(" mask");
            }
            s
        }
        Op::Sticker { file, bx: b, alpha, stand_in } => {
            let mut s = format!("sticker {} {}", q(file), bx(b));
            if *alpha != 1.0 {
                let _ = write!(s, " alpha={}", n(*alpha));
            }
            for x in stand_in {
                let _ = write!(s, " stand-in={}", op(x));
            }
            s
        }
    }
}

pub fn shape(s: &Shape) -> String {
    match s {
        Shape::Rect(b, r) => {
            let radii = if r.iter().all(|&v| v == 0.0) {
                String::new()
            } else {
                format!(" r={}", r.iter().map(|&v| n(v)).collect::<Vec<_>>().join(","))
            };
            format!("rect({}{})", bx(b), radii)
        }
        Shape::Path(ops) => {
            let p: Vec<String> = ops
                .iter()
                .map(|o| match *o {
                    PathOp::MoveTo(x, y) => format!("M{},{}", n(x), n(y)),
                    PathOp::LineTo(x, y) => format!("L{},{}", n(x), n(y)),
                    PathOp::Close => "Z".into(),
                })
                .collect();
            format!("path({})", p.join(" "))
        }
    }
}

pub fn bx(b: &Rect) -> String {
    format!("{},{},{},{}", n(b.left), n(b.top), n(b.right), n(b.bottom))
}

/// [v] to a hundredth, no trailing zeros: 12, 12.5, -0.25.
pub fn n(v: f64) -> String {
    let h = round_long(v * 100.0);
    let sign = if h < 0 { "-" } else { "" };
    let a = h.unsigned_abs();
    let whole = a / 100;
    let frac = a % 100;
    if frac == 0 {
        format!("{sign}{whole}")
    } else if frac % 10 == 0 {
        format!("{sign}{whole}.{}", frac / 10)
    } else {
        format!("{sign}{whole}.{}{frac}", if frac < 10 { "0" } else { "" })
    }
}

pub fn q(s: &str) -> String {
    format!(
        "\"{}\"",
        s.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n").replace('\r', "\\r").replace('\t', "\\t")
    )
}
