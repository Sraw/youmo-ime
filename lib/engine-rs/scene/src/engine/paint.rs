//! Kotlin `Paint`: a key's look and content as ops.
use super::drawn::{Drawn, Part};
use super::faces::FaceGeometry;
use crate::kt::oget;
use crate::scene::{Op, TextOp, TextShadow, TextStroke};
use crate::shape::{Rect, Shape, coerce_in};
use crate::theme::Theme;
use crate::theme::cascade::{KeyLook, TextLook};
use crate::theme::colors::{Argb, ColorExpr};
use crate::theme::raster_icon;
use crate::theme::values::Fill;

pub struct Paint<'a> {
    pub theme: &'a Theme,
    pub density: f64,
}

pub fn stops(stops: &[(ColorExpr, f64)]) -> Vec<(ColorExpr, f64)> {
    let mut last = 0.0;
    stops
        .iter()
        .map(|(c, at)| {
            last = coerce_in(at / 100.0, last, 1.0);
            (c.clone(), last)
        })
        .collect()
}

pub fn icon(theme: &Theme, name: &str, bx: Rect, tint: Argb, rotation: f64) -> Op {
    let raster = oget(&theme.icons, name).is_some_and(|f| raster_icon::named(f));
    Op::Icon {
        name: name.into(),
        bx,
        tint,
        rotation,
        raster,
        tint_mask: raster && theme.tinted_icons.iter().any(|t| t == name),
    }
}

impl Paint<'_> {
    fn opaque(&self, c: &ColorExpr) -> Option<Argb> {
        Some(self.theme.color(c)).filter(|c| !c.transparent())
    }

    pub fn fill(&self, shape: &Shape, fill: Option<&Fill>) -> Option<Op> {
        match fill? {
            Fill::Solid(c) => self.opaque(c).map(|color| Op::Fill { shape: shape.clone(), color, less: None }),
            Fill::Linear { angle, stops: s } => {
                let st: Vec<(Argb, f64)> = stops(s).iter().map(|(c, at)| (self.theme.color(c), *at)).collect();
                (!st.iter().all(|s| s.0.transparent())).then(|| Op::Gradient {
                    shape: shape.clone(),
                    angle: *angle,
                    stops: st,
                })
            }
            Fill::Image { file, insets, px_per_dp, fallback } => Some(Op::NineSlice {
                shape: shape.clone(),
                file: file.clone(),
                insets: insets.clone(),
                px_per_dp: *px_per_dp,
                fallback: fallback.as_ref().and_then(|c| self.opaque(c)),
            }),
            Fill::Picture { blur_dp, brightness, over } => Some(Op::Picture {
                shape: shape.clone(),
                blur_dp: *blur_dp,
                brightness: *brightness,
                over: over.as_ref().and_then(|c| self.opaque(c)),
            }),
        }
    }

    pub fn face(&self, g: &FaceGeometry, look: &KeyLook<'_>, pressed: bool) -> Vec<Op> {
        let mut out = Vec::new();
        let shadow = look.shadow();
        if let (Some(s), Some(c)) = (&g.shadow, &shadow.color)
            && let Some(c) = self.opaque(c)
        {
            out.push(Op::Shadow { shape: s.clone(), blur: shadow.blur * self.density, color: c });
        }
        if let Some(cap) = &g.depth {
            let c = look.depth_color();
            if !c.transparent() {
                out.push(Op::Fill { shape: cap.clone(), color: c, less: g.face.clone() });
            }
        }
        if let Some(face) = &g.face {
            out.extend(self.fill(face, look.fill()));
            out.extend(self.inner(face, look));
        }
        let overlay = look.overlay().filter(|o| !o.transparent() && look.press() != "face");
        if let Some(o) = overlay.filter(|_| pressed && g.pressed.bounds().has_size()) {
            out.push(if look.press() == "ripple" {
                Op::Ripple { shape: g.pressed.clone(), color: o }
            } else {
                Op::Fill { shape: g.pressed.clone(), color: o, less: None }
            });
        }
        let border = look.border();
        if let (Some(_), Some(line), Some(bc)) = (&g.face, &g.line, &border.color)
            && let Some(c) = self.opaque(bc)
        {
            out.push(Op::Stroke { shape: line.clone(), width: g.border, color: c });
        }
        out
    }

    fn inner(&self, face: &Shape, look: &KeyLook<'_>) -> Option<Op> {
        let s = look.inner_shadow()?;
        let c = s.color.as_ref().and_then(|c| self.opaque(c))?;
        let blur = s.blur * self.density;
        let hole = face.moved(s.dx * self.density, s.dy * self.density);
        let far = 2.0 * blur + 1.0;
        let ring = face.bounds().union(&hole.bounds()).inset(-far, -far, -far, -far);
        Some(Op::InnerShadow { shape: face.clone(), hole, ring, blur, color: c })
    }

    pub fn content<'l>(&self, d: &Drawn, looks: &dyn Fn(Part) -> TextLook<'l>) -> Vec<Op> {
        let mut out = Vec::new();
        for i in &d.icons {
            let tint = looks(i.part).icon_color();
            if !tint.transparent() {
                out.push(icon(self.theme, &i.name, i.bx, tint, 0.0));
            }
        }
        let dn = self.density;
        let texts: Vec<TextOp> = d
            .texts
            .iter()
            .filter_map(|t| {
                let look = looks(t.part);
                let color = look.color();
                let stroke = look.stroke().and_then(|s| {
                    s.color.as_ref().and_then(|c| self.opaque(c)).map(|c| TextStroke { width: s.width * dn, color: c })
                });
                let shadow = look.text_shadow().and_then(|s| {
                    s.color.as_ref().and_then(|c| self.opaque(c)).map(|c| TextShadow {
                        dx: s.dx * dn,
                        dy: s.dy * dn,
                        blur: s.blur * dn,
                        color: c,
                    })
                });
                if color.transparent() && stroke.is_none() && shadow.is_none() {
                    return None;
                }
                Some(TextOp {
                    text: t.text.clone(),
                    x: t.x,
                    baseline: t.baseline,
                    font: t.font.clone(),
                    weight: t.weight,
                    size: t.size,
                    color,
                    scale_x: t.scale_x,
                    rotation: 0.0,
                    letter_spacing: t.spacing,
                    stroke,
                    shadow,
                    part: Some(t.part.xml().to_string()),
                })
            })
            .collect();
        let dressed = |t: &TextOp| t.stroke.is_some() || t.shadow.is_some();
        if texts.len() < 2 || !texts.iter().any(dressed) {
            out.extend(texts.into_iter().map(Op::Text));
            return out;
        }
        for t in texts.iter().filter(|t| dressed(t)) {
            out.push(Op::Text(TextOp { color: Argb(0), ..t.clone() }));
        }
        for t in texts.iter().filter(|t| !t.color.transparent()) {
            out.push(Op::Text(TextOp { stroke: None, shadow: None, ..t.clone() }));
        }
        out
    }
}
