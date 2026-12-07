//! Kotlin `Drawn`, `PlacedText`, `PlacedIcon` and `Part`: a key's content placed, before its look paints it.
use super::measure::TextMeasurer;
use crate::rules::key_mark_yield::{Grows, Ink};
use crate::shape::Rect;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Part {
    Label,
    Icon,
    Badge,
    Mark,
    Shortcut,
    Hint,
}

impl Part {
    pub fn xml(self) -> &'static str {
        match self {
            Part::Label => "label",
            Part::Icon => "icon",
            Part::Badge => "badge",
            Part::Mark => "mark",
            Part::Shortcut => "shortcut",
            Part::Hint => "hint",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct PlacedText {
    pub text: String,
    pub x: f64,
    pub baseline: f64,
    pub size: f64,
    pub scale_x: f64,
    pub font: String,
    pub weight: i32,
    pub part: Part,
    pub spacing: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PlacedIcon {
    pub name: String,
    pub bx: Rect,
    pub part: Part,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Drawn {
    pub texts: Vec<PlacedText>,
    pub icons: Vec<PlacedIcon>,
    pub ink: Rect,
}

const SQUEEZE_SLACK: f64 = 1e-6;

impl Drawn {
    pub fn of_text(text: PlacedText, ink: Rect) -> Drawn {
        Drawn { texts: vec![text], icons: Vec::new(), ink }
    }

    pub fn of_icon(icon: PlacedIcon) -> Drawn {
        let ink = icon.bx;
        Drawn { texts: Vec::new(), icons: vec![icon], ink }
    }

    pub fn map_to(&self, target: Rect, scale: Option<f64>) -> Drawn {
        if target == self.ink {
            return self.clone();
        }
        let ink = self.ink;
        let s = scale.unwrap_or(if ink.width() > 0.0 {
            target.width() / ink.width()
        } else if ink.height() > 0.0 {
            target.height() / ink.height()
        } else {
            1.0
        });
        let x = |v: f64| target.left + (v - ink.left) * s;
        let y = |v: f64| target.top + (v - ink.top) * s;
        Drawn {
            texts: self
                .texts
                .iter()
                .map(|t| PlacedText { x: x(t.x), baseline: y(t.baseline), size: t.size * s, ..t.clone() })
                .collect(),
            icons: self
                .icons
                .iter()
                .map(|i| PlacedIcon {
                    bx: Rect::new(x(i.bx.left), y(i.bx.top), x(i.bx.right), y(i.bx.bottom)),
                    ..i.clone()
                })
                .collect(),
            ink: target,
        }
    }

    pub fn grows<'a>(&'a self, measurer: &'a dyn TextMeasurer) -> Option<DrawnGrows<'a>> {
        if self.texts.is_empty() {
            return None;
        }
        let g = DrawnGrows { drawn: self, measurer, whole: Rect::new(0.0, 0.0, 0.0, 0.0) };
        let whole = g.box_at(1.0);
        Some(DrawnGrows { whole, ..g })
    }

    pub fn drawn_at(&self, target: Rect, scale: f64, grows: Option<&dyn Grows>) -> Drawn {
        let Some(d) = grows.map(|g| g.at(scale)) else { return self.map_to(target, Some(scale)) };
        let mut out = self.map_to(
            Rect::new(target.left + d.left, target.top + d.top, target.right - d.right, target.bottom - d.bottom),
            Some(scale),
        );
        out.ink = target;
        out
    }

    pub fn mark_at(&self, target: Rect, scale: f64, grows: Option<&dyn Grows>) -> Drawn {
        let at = self.drawn_at(target, scale, grows);
        if self.texts.is_empty() || !self.icons.is_empty() {
            return at;
        }
        let d = grows.map(|g| g.at(scale));
        let wide = self.ink.width() * scale + d.map_or(0.0, |d| d.left + d.right);
        if wide <= target.width() + SQUEEZE_SLACK || wide <= 0.0 {
            return at;
        }
        let f = target.width() / wide;
        Drawn {
            texts: at
                .texts
                .iter()
                .map(|t| PlacedText { x: target.left + (t.x - target.left) * f, scale_x: t.scale_x * f, ..t.clone() })
                .collect(),
            ..at
        }
    }
}

/// Kotlin `Drawn.grows`.
pub struct DrawnGrows<'a> {
    drawn: &'a Drawn,
    measurer: &'a dyn TextMeasurer,
    whole: Rect,
}

impl DrawnGrows<'_> {
    fn box_at(&self, s: f64) -> Rect {
        let d = self.drawn;
        let ink = d.ink;
        let mut boxes = d.texts.iter().map(|t| {
            let m = self.measurer.measure_spaced(&t.text, &t.font, t.weight, t.size * s, t.spacing).ink;
            let x = (t.x - ink.left) * s;
            let y = (t.baseline - ink.top) * s;
            Rect::new(x + m.left * t.scale_x, y + m.top, x + m.right * t.scale_x, y + m.bottom)
        });
        let first = boxes.next().expect("a text");
        let mut b = boxes.fold(first, |a, x| a.union(&x));
        for i in &d.icons {
            b = b.union(&Rect::new(
                (i.bx.left - ink.left) * s,
                (i.bx.top - ink.top) * s,
                (i.bx.right - ink.left) * s,
                (i.bx.bottom - ink.top) * s,
            ));
        }
        b
    }
}

impl Grows for DrawnGrows<'_> {
    fn at(&self, s: f64) -> Ink {
        let b = self.box_at(s);
        let w = self.whole;
        Ink {
            left: w.left * s - b.left,
            top: w.top * s - b.top,
            right: b.right - w.right * s,
            bottom: b.bottom - w.bottom * s,
        }
    }
}

pub fn to_ink(b: &Rect) -> Ink {
    Ink { left: b.left, top: b.top, right: b.right, bottom: b.bottom }
}

pub fn to_box(i: &Ink) -> Rect {
    Rect::new(i.left, i.top, i.right, i.bottom)
}
