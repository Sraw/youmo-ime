//! 笔画筛选's strokes on 展开候选's list for ArkTS: the touch ([PageStrokeTouch]) and its hint, as Android's
//! `StrokePageRecyclerView` and `GridExpandedCandidateWindow` use them. The page draws them where the keys do
//! (`Draws::on`: no handwriting goes on the page here, so the keys' rule and no screen reader).
use napi_derive_ohos::napi;
use youmo_board::page_stroke::{self, PageLimits, PageStrokeTouch, Route};

// in vp, as key_touches has them for the keys: GlideInput's start of a stroke, ViewConfiguration's touch slop
const STROKE_START: f64 = 12.0;
const SLOP: f64 = 8.0;

/// `list` its own; `hold` nothing yet; `cancel-list` its tap and long press given up; `tap` the cell where it came
/// down picks; `stroke` of `h s p n z` (in `stroke`); `none` nothing.
#[napi(object)]
pub struct PageRoute {
    pub kind: String,
    pub stroke: String,
}

impl From<Route> for PageRoute {
    fn from(r: Route) -> Self {
        let (kind, stroke) = match r {
            Route::List => ("list", String::new()),
            Route::Hold => ("hold", String::new()),
            Route::CancelList => ("cancel-list", String::new()),
            Route::Tap => ("tap", String::new()),
            Route::Stroke(c) => ("stroke", c.to_string()),
            Route::None => ("none", String::new()),
        };
        PageRoute { kind: kind.into(), stroke }
    }
}

/// One finger's touch on the list, in vp and milliseconds; the others are swallowed.
#[napi]
pub struct PageStroke(PageStrokeTouch);

#[napi]
impl PageStroke {
    #[napi(constructor, catch_unwind)]
    pub fn new() -> Self {
        PageStroke(PageStrokeTouch::default())
    }

    /// [lift]: 笔画筛选灵敏度 in vp, a stroke lifted short of it nothing; held [long_press_ms] first, the cell's long press.
    #[napi(catch_unwind)]
    pub fn down(&mut self, x: f64, y: f64, time: f64, lift: f64, long_press_ms: f64) -> PageRoute {
        let limits = PageLimits {
            start: STROKE_START as f32,
            lift: lift as f32,
            slop: SLOP as f32,
            long_press_ms: long_press_ms as i64,
        };
        self.0.down(0, x as f32, y as f32, time as i64, limits).into()
    }

    /// A place passed before [PageStroke::moved]'s.
    #[napi(catch_unwind)]
    pub fn add(&mut self, x: f64, y: f64) {
        self.0.add(x as f32, y as f32)
    }

    #[napi(catch_unwind)]
    pub fn moved(&mut self, x: f64, y: f64, time: f64) -> PageRoute {
        self.0.moved(x as f32, y as f32, time as i64).into()
    }

    #[napi(catch_unwind)]
    pub fn up(&mut self, x: f64, y: f64, time: f64) -> PageRoute {
        self.0.up(x as f32, y as f32, time as i64).into()
    }

    #[napi(catch_unwind)]
    pub fn cancel(&mut self) {
        self.0.cancel()
    }

    /// The trail is drawn.
    #[napi(catch_unwind)]
    pub fn shown(&self) -> bool {
        self.0.shown()
    }

    /// The touch goes on.
    #[napi(catch_unwind)]
    pub fn active(&self) -> bool {
        self.0.active()
    }

    /// The trail, x and y in turn.
    #[napi(catch_unwind)]
    pub fn points(&self) -> Vec<f64> {
        self.0.points().iter().map(|&p| p as f64).collect()
    }
}

/// 「这里划笔画，翻页用右边 ↑↓」 is said, the page drawing and it [shown] so many times before.
#[napi(catch_unwind)]
pub fn page_stroke_hint(draws: bool, shown: i32) -> bool {
    page_stroke::hint_shows(draws, shown)
}
