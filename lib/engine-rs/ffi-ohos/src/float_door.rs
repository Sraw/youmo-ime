//! Where the hardware keyboard's window goes, in px of the screen (Android's `CandidatesView` placing with
//! `RustFloatingButton`): under the cursor's line, or over it where there is more room there; with nothing typed its
//! lone keyboard button after the cursor on its line, dragged for this field only, or where last dropped with no cursor.
#[cfg(target_env = "ohos")]
use napi_derive_ohos::napi;
use youmo_board::floating::Spot;
#[cfg(target_env = "ohos")]
use youmo_board::floating_button::clamp;
use youmo_board::floating_button::{Area, FloatingButtonPlacement};

/// The cursor's line: its left, top and bottom.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cursor {
    pub x: f32,
    pub top: f32,
    pub bottom: f32,
}

/// Under the cursor, or over it when there is no room below and more above (`underCursor`).
pub fn under_cursor(c: Cursor, (w, h): (f32, f32), area: &Area) -> Spot {
    let x = if c.x + w > area.width { area.width - w } else { c.x };
    let below = area.bottom - c.bottom;
    let y = if c.bottom + h > area.bottom && c.top > below { c.top - h } else { c.bottom };
    Spot { x: x.max(0.0), y }
}

#[derive(Default)]
pub struct ButtonPlace {
    placement: FloatingButtonPlacement,
    // a drop with no cursor, as fractions of the screen
    saved: Option<Spot>,
}

impl ButtonPlace {
    /// After the cursor on its line, `gap` on from it, where it fits; else under it (`placeAlone`). None: no cursor.
    pub fn alone(&mut self, cursor: Option<Cursor>, size: (f32, f32), area: &Area, gap: f32) -> Spot {
        let Some(c) = cursor else { return self.placement.no_cursor(self.saved, size, area, gap * 2.0) };
        let (x, y) = if c.x + gap + size.0 <= area.width {
            (c.x + gap, (c.top + c.bottom - size.1) / 2.0)
        } else {
            let s = under_cursor(c, size, area);
            (s.x, s.y)
        };
        self.placement.beside_cursor(x, y, size, area)
    }

    pub fn new_field(&mut self) {
        self.placement.new_field();
    }

    /// The place kept for no cursor as the settings have it: fractions of the screen, a negative one for none.
    pub fn kept(&mut self, x: f32, y: f32) {
        self.saved = (x >= 0.0 && y >= 0.0).then_some(Spot { x, y });
    }

    /// Let go at `at` (already [clamp]ed): this field's offset beside the cursor, else the place for none, to be kept.
    pub fn drop(&mut self, at: Spot, area: &Area) -> Option<Spot> {
        let dropped = self.placement.drop(at, area);
        self.saved = dropped.or(self.saved);
        dropped
    }
}

#[cfg(target_env = "ohos")]
#[napi(object)]
pub struct WindowSpot {
    pub x: f64,
    pub y: f64,
}

#[cfg(target_env = "ohos")]
fn spot(s: Spot) -> WindowSpot {
    WindowSpot { x: f64::from(s.x), y: f64::from(s.y) }
}

#[cfg(target_env = "ohos")]
fn area_of(area: Vec<f64>) -> Area {
    if area.len() != 4 {
        // a page's bug: the window then goes to the corner, so it is said where
        crate::ohos::hilog(youmo_typist::typist::Level::Error, "the hardware window's area", &format!("{area:?}"));
    }
    let at = |i: usize| area.get(i).copied().unwrap_or(0.0) as f32;
    Area { width: at(0), height: at(1), top: at(2), bottom: at(3) }
}

#[cfg(target_env = "ohos")]
fn cursor_of(cursor: Vec<f64>) -> Option<Cursor> {
    let [x, top, bottom] = *cursor.as_slice() else {
        if !cursor.is_empty() {
            crate::ohos::hilog(
                youmo_typist::typist::Level::Error,
                "the hardware window's cursor",
                &format!("{cursor:?}"),
            );
        }
        return None;
    };
    Some(Cursor { x: x as f32, top: top as f32, bottom: bottom as f32 })
}

/// The window's place for ArkTS: `area` the screen's width, height and the band clear of the bars (top, bottom);
/// `cursor` x, top and bottom, empty for none.
#[cfg(target_env = "ohos")]
#[napi]
pub struct HardwarePlace {
    place: ButtonPlace,
}

#[cfg(target_env = "ohos")]
#[napi]
impl HardwarePlace {
    #[napi(constructor, catch_unwind)]
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        HardwarePlace { place: ButtonPlace::default() }
    }

    #[napi(catch_unwind)]
    pub fn new_field(&mut self) {
        self.place.new_field();
    }

    /// Something typed: under the cursor (or at the top right with none).
    #[napi(catch_unwind)]
    pub fn typing(&mut self, cursor: Vec<f64>, w: f64, h: f64, area: Vec<f64>, gap: f64) -> WindowSpot {
        let (area, size) = (area_of(area), (w as f32, h as f32));
        spot(match cursor_of(cursor) {
            Some(c) => {
                let s = under_cursor(c, size, &area);
                clamp(s.x, s.y, size, &area)
            }
            None => clamp(area.width - size.0 - gap as f32, area.top + gap as f32, size, &area),
        })
    }

    /// Nothing typed: the keyboard button alone.
    #[napi(catch_unwind)]
    pub fn alone(&mut self, cursor: Vec<f64>, w: f64, h: f64, area: Vec<f64>, gap: f64) -> WindowSpot {
        spot(self.place.alone(cursor_of(cursor), (w as f32, h as f32), &area_of(area), gap as f32))
    }

    /// Mid-drag: [x], [y] kept on the screen.
    #[napi(catch_unwind)]
    pub fn dragged(&self, x: f64, y: f64, w: f64, h: f64, area: Vec<f64>) -> WindowSpot {
        spot(clamp(x as f32, y as f32, (w as f32, h as f32), &area_of(area)))
    }

    /// The place kept for a field that tells no cursor (`keyboard_button_x`, `_y`).
    #[napi(catch_unwind)]
    pub fn kept(&mut self, x: f64, y: f64) {
        self.place.kept(x as f32, y as f32);
    }

    /// None where the drag was this field's alone, else what to keep.
    #[napi(catch_unwind)]
    pub fn drop(&mut self, x: f64, y: f64, area: Vec<f64>) -> Option<WindowSpot> {
        self.place.drop(Spot { x: x as f32, y: y as f32 }, &area_of(area)).map(spot)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA: Area = Area { width: 1000.0, height: 2000.0, top: 100.0, bottom: 1900.0 };

    #[test]
    fn the_window_goes_under_the_line_or_over_it_near_the_bottom() {
        let c = Cursor { x: 100.0, top: 500.0, bottom: 550.0 };
        assert_eq!(under_cursor(c, (400.0, 200.0), &AREA), Spot { x: 100.0, y: 550.0 });
        let right = Cursor { x: 900.0, ..c };
        assert_eq!(under_cursor(right, (400.0, 200.0), &AREA).x, 600.0, "kept on the screen");
        let low = Cursor { x: 100.0, top: 1800.0, bottom: 1850.0 };
        assert_eq!(under_cursor(low, (400.0, 200.0), &AREA).y, 1600.0, "over the line, not on it");
    }

    #[test]
    fn the_lone_button_stands_after_the_cursor_and_keeps_a_drag_for_the_field() {
        let mut p = ButtonPlace::default();
        let c = Cursor { x: 100.0, top: 500.0, bottom: 550.0 };
        assert_eq!(p.alone(Some(c), (60.0, 40.0), &AREA, 10.0), Spot { x: 110.0, y: 505.0 });
        p.drop(Spot { x: 300.0, y: 700.0 }, &AREA);
        let moved = Cursor { x: 150.0, ..c };
        assert_eq!(p.alone(Some(moved), (60.0, 40.0), &AREA, 10.0), Spot { x: 350.0, y: 700.0 });
        p.new_field();
        assert_eq!(p.alone(Some(c), (60.0, 40.0), &AREA, 10.0), Spot { x: 110.0, y: 505.0 });
        let edge = Cursor { x: 960.0, ..c };
        assert_eq!(p.alone(Some(edge), (60.0, 40.0), &AREA, 10.0), Spot { x: 940.0, y: 550.0 }, "no room after it");
    }

    #[test]
    fn with_no_cursor_it_is_at_the_top_right_or_where_last_dropped() {
        let mut p = ButtonPlace::default();
        assert_eq!(p.alone(None, (60.0, 40.0), &AREA, 10.0), Spot { x: 920.0, y: 120.0 });
        p.drop(Spot { x: 500.0, y: 1000.0 }, &AREA);
        p.new_field();
        assert_eq!(p.alone(None, (60.0, 40.0), &AREA, 10.0), Spot { x: 500.0, y: 1000.0 });
    }

    // @Uat("HK-03b")
    #[test]
    fn the_place_dropped_at_is_the_next_processes() {
        let kept = ButtonPlace::default().drop(Spot { x: 500.0, y: 1000.0 }, &AREA).expect("kept");
        let mut next = ButtonPlace::default();
        next.kept(kept.x, kept.y);
        assert_eq!(next.alone(None, (60.0, 40.0), &AREA, 10.0), Spot { x: 500.0, y: 1000.0 }, "the next process's");
        next.kept(-1.0, -1.0);
        assert_eq!(next.alone(None, (60.0, 40.0), &AREA, 10.0), Spot { x: 920.0, y: 120.0 }, "none kept");
        let beside = Cursor { x: 100.0, top: 500.0, bottom: 550.0 };
        next.alone(Some(beside), (60.0, 40.0), &AREA, 10.0);
        assert_eq!(next.drop(Spot { x: 300.0, y: 700.0 }, &AREA), None, "a drag beside the cursor is the field's");
    }
}
