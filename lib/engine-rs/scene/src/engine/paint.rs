//! A key's look and content as ops.
use super::bar_look;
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
use std::cell::RefCell;
use std::collections::HashMap;

/// The colours worked out so far, by what each was, what is laid on its key, and whether its alpha is its own.
pub type Inks = RefCell<HashMap<(Argb, Option<Argb>, bool), Argb>>;

/// What is behind a key whose face the user's key style took away, and laid on it while pressed.
pub struct Bare<'a> {
    pub grounds: &'a [Argb],
    pub overlay: Option<Argb>,
    pub inks: &'a Inks,
}

pub struct Paint<'a> {
    pub theme: &'a Theme,
    pub density: f64,
    pub bare: Option<Bare<'a>>,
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

    fn ink(&self, c: Argb, own_alpha: bool) -> Argb {
        let Some(b) = &self.bare else { return c };
        let made = || match b.overlay {
            Some(o) => bar_look::on_pressed(c, b.grounds, o, self.theme, own_alpha),
            None => bar_look::on_bare(c, b.grounds, self.theme, own_alpha),
        };
        *b.inks.borrow_mut().entry((c, b.overlay, own_alpha)).or_insert_with(made)
    }

    // a file's own colours, which an SVG may have, are drawn whatever the tint: a new alpha alone would show
    fn icon_ink(&self, name: &str, tint: Argb) -> Argb {
        self.ink(tint, oget(&self.theme.icons, name).is_some() && !self.theme.tinted_icons.iter().any(|t| t == name))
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
        if let Some(o) = look.pressed_overlay().filter(|_| pressed && g.pressed.bounds().has_size()) {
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
            let tint = self.icon_ink(&i.name, looks(i.part).icon_color());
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
                let stroke = look.stroke().and_then(|s| {
                    s.color.as_ref().and_then(|c| self.opaque(c)).map(|c| TextStroke { width: s.width * dn, color: c })
                });
                let outlined = stroke.as_ref().is_some_and(|s| self.ink(s.color, false) == s.color);
                let color = if outlined { look.color() } else { self.ink(look.color(), false) };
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
