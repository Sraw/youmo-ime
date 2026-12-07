//! Kotlin `TextMeasurer`, `TextMetrics`, `IconSizes` and `FixedMeasurer`: the `measure` port each platform fills in
//! with its own text engine; [FixedMeasurer] is the tests' and the snapshots'.
use crate::shape::{Rect, kmax};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextMetrics {
    pub advance: f64,
    pub ink: Rect,
    pub top: f64,
    pub bottom: f64,
}

pub trait TextMeasurer {
    fn measure(&self, text: &str, font: &str, weight: i32, size: f64) -> TextMetrics;

    fn measure_spaced(&self, text: &str, font: &str, weight: i32, size: f64, letter_spacing: f64) -> TextMetrics {
        let m = self.measure(text, font, weight, size);
        let n = text.chars().count();
        if letter_spacing == 0.0 || n == 0 {
            return m;
        }
        let space = letter_spacing * size;
        let ink = m.ink;
        TextMetrics {
            advance: m.advance + n as f64 * space,
            ink: Rect::new(ink.left + space / 2.0, ink.top, ink.right + (n as f64 - 0.5) * space, ink.bottom),
            ..m
        }
    }
}

pub trait IconSizes {
    fn dp(&self, name: &str) -> (f64, f64);
}

pub struct Material;

impl IconSizes for Material {
    fn dp(&self, _: &str) -> (f64, f64) {
        (24.0, 24.0)
    }
}

/// Kotlin `FixedMeasurer`: sizes of a fixed rule, no font's.
pub struct FixedMeasurer;

const BOLD: i32 = 700;
const BOLD_WIDER: f64 = 1.05;
const WIDE_FROM: u16 = 0x2E80;
const SIDE: f64 = 0.05;
const CAP: f64 = 0.7;
const DESCENT: f64 = 0.2;
const TOP: f64 = 1.05;
const BOTTOM: f64 = 0.3;

impl TextMeasurer for FixedMeasurer {
    fn measure(&self, text: &str, _: &str, weight: i32, size: f64) -> TextMetrics {
        let bold = if weight >= BOLD { BOLD_WIDER } else { 1.0 };
        // a sum over UTF-16 units, in order, as Kotlin's sumOf
        let mut advance = 0.0;
        for u in text.encode_utf16() {
            advance += (if u >= WIDE_FROM { 1.0 } else { 0.6 }) * size * bold;
        }
        let descends = text.chars().any(|c| "gjpqy,;".contains(c));
        let ink = Rect::new(
            size * SIDE,
            -size * CAP,
            kmax(size * SIDE, advance - size * SIDE),
            if descends { size * DESCENT } else { 0.0 },
        );
        TextMetrics { advance, ink, top: -size * TOP, bottom: size * BOTTOM }
    }
}
