//! 笔画筛选's strokes on 展开候选's list for Swift: the touch ([PageStrokeTouch]), whether the page draws them
//! ([Draws::on]) and its hint, as Android's `StrokePageRecyclerView` and `GridExpandedCandidateWindow` use them.

use std::sync::{Arc, Mutex, MutexGuard};
use youmo_board::handwriting::Writes;
use youmo_board::page_stroke::{self, Draws, PageLimits, PageStrokeTouch, Route};

// in points, as key_touches has them for the keys: GlideInput's start of a stroke, ViewConfiguration's touch slop
const STROKE_START: f32 = 12.0;
const SLOP: f32 = 8.0;

/// What the list does with the touch: [List] its own; [Hold] nothing yet; [CancelList] cancel what it had of it;
/// [Tap] pick the cell where it came down; [Stroke] of `h s p n z`; [None] nothing.
#[derive(Debug, PartialEq, Eq, uniffi::Enum)]
pub enum PageRoute {
    List,
    Hold,
    CancelList,
    Tap,
    Stroke { stroke: String },
    None,
}

impl From<Route> for PageRoute {
    fn from(r: Route) -> Self {
        match r {
            Route::List => PageRoute::List,
            Route::Hold => PageRoute::Hold,
            Route::CancelList => PageRoute::CancelList,
            Route::Tap => PageRoute::Tap,
            Route::Stroke(c) => PageRoute::Stroke { stroke: c.to_string() },
            Route::None => PageRoute::None,
        }
    }
}

/// One finger's touch on the list, in points and milliseconds; the others are the list's to swallow.
#[derive(Default, uniffi::Object)]
pub struct PageStroke(Mutex<PageStrokeTouch>);

impl PageStroke {
    fn touch(&self) -> MutexGuard<'_, PageStrokeTouch> {
        self.0.lock().unwrap_or_else(|p| p.into_inner())
    }
}

#[uniffi::export]
impl PageStroke {
    #[uniffi::constructor]
    pub fn new() -> Arc<Self> {
        Arc::default()
    }

    /// [lift]: 笔画筛选灵敏度, a stroke lifted short of it nothing; held [long_press_ms] first, the cell's long press.
    pub fn down(&self, x: f32, y: f32, time: i64, lift: f32, long_press_ms: i64) -> PageRoute {
        let limits = PageLimits { start: STROKE_START, lift, slop: SLOP, long_press_ms };
        self.touch().down(0, x, y, time, limits).into()
    }

    /// A place passed before [PageStroke::moved]'s.
    pub fn add(&self, x: f32, y: f32) {
        self.touch().add(x, y)
    }

    pub fn moved(&self, x: f32, y: f32, time: i64) -> PageRoute {
        self.touch().moved(x, y, time).into()
    }

    pub fn up(&self, x: f32, y: f32, time: i64) -> PageRoute {
        self.touch().up(x, y, time).into()
    }

    pub fn cancel(&self) {
        self.touch().cancel()
    }

    /// The trail is drawn.
    pub fn shown(&self) -> bool {
        self.touch().shown()
    }

    /// The touch goes on.
    pub fn active(&self) -> bool {
        self.touch().active()
    }

    /// Where it came down, x then y: the cell a tap picks.
    pub fn down_at(&self) -> Vec<f32> {
        let (x, y) = self.touch().down_at();
        vec![x, y]
    }

    /// The trail, x and y in turn.
    pub fn points(&self) -> Vec<f32> {
        self.touch().points().to_vec()
    }
}

/// The page draws strokes now: [chosen] 笔画筛选 the user's key drawing, [filters] the keys under the page draw them
/// too. This keyboard writes no handwriting on the page, so nothing goes before them.
#[uniffi::export]
#[allow(clippy::too_many_arguments)]
pub fn page_draws(
    chosen: bool,
    password: bool,
    address: bool,
    composing: bool,
    temp_mode: bool,
    im: String,
    filters: bool,
    exploring: bool,
) -> bool {
    let writes =
        Writes { open: false, im: &im, password, temp_mode, recognizer_loadable: false, touch_exploring: exploring };
    Draws { chosen, address, composing, filters, text_pack: true, writes }.on()
}

/// 「这里划笔画，翻页用右边 ↑↓」 is said as the page opens, said [shown] times before.
#[uniffi::export]
pub fn page_stroke_hint(draws: bool, shown: i32) -> bool {
    page_stroke::hint_shows(draws, shown)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_move_past_the_start_is_a_stroke_the_list_lets_go_of() {
        let page = PageStroke::new();
        assert_eq!(page.down(100.0, 100.0, 0, 24.0, 300), PageRoute::List);
        assert_eq!(page.moved(105.0, 100.0, 20), PageRoute::Hold);
        assert_eq!(page.moved(120.0, 100.0, 40), PageRoute::CancelList);
        for x in [130.0, 140.0, 150.0] {
            page.add(x, 100.0);
        }
        assert!(page.shown());
        assert_eq!(page.up(160.0, 100.0, 80), PageRoute::Stroke { stroke: "h".into() });
        assert!(!page.active());
    }

    #[test]
    fn a_lift_where_it_came_down_is_a_tap_there() {
        let page = PageStroke::new();
        page.down(30.0, 40.0, 0, 24.0, 300);
        assert_eq!(page.up(32.0, 41.0, 50), PageRoute::Tap);
        assert_eq!(page.down_at(), [30.0, 40.0]);
    }

    #[test]
    fn the_page_draws_where_the_keys_do_and_not_for_a_reader() {
        let draws = |exploring| page_draws(true, false, false, true, false, "engine-pinyin".into(), true, exploring);
        assert!(draws(false));
        assert!(!draws(true));
        assert!(!page_draws(true, true, false, true, false, "engine-pinyin".into(), true, false), "a password field");
        assert!(page_stroke_hint(true, 2) && !page_stroke_hint(true, 3) && !page_stroke_hint(false, 0));
    }
}
