//! What was just copied, hinted at on the idle bar for ArkTS (Android's `ClipboardSuggestionUi` through `IdleBar`): till
//! its time is up (uptime ms, [`BarFold::clip_wake_at`]), it is used, or the hint is turned off.
use crate::toolbar::BarFold;
use napi_derive_ohos::napi;
use youmo_board::idle_bar::{self, Display};
use youmo_board::posted::NEVER;

#[napi]
impl BarFold {
    /// A copy read at `now` (uptime ms); an `empty` one ends the hint before its time.
    #[napi(catch_unwind)]
    pub fn copied(&mut self, empty: bool, now: i64) {
        self.0.copied(empty, now);
    }

    /// Whether the bar shows the hint now, after [open](BarFold::open) decided.
    #[napi(catch_unwind)]
    pub fn clip_shown(&self) -> bool {
        self.0.shown() == Display::Clipboard
    }

    /// Uptime ms the hint is to be dropped at, asked again after each change; none for none.
    #[napi(catch_unwind)]
    pub fn clip_wake_at(&self) -> Option<i64> {
        let at = self.0.wake_at();
        (at != NEVER).then_some(at)
    }

    /// Its time up, used, or the hint turned off.
    #[napi(catch_unwind)]
    pub fn drop_clip(&mut self) {
        self.0.drop_clip();
    }
}

/// Copied at `copied_at` (wall-clock ms), before the keyboard read it: still worth a hint at `now`.
#[napi(catch_unwind)]
pub fn clip_recent(copied_at: i64, now: i64) -> bool {
    idle_bar::clip_recent(copied_at, now)
}

/// The hint's text: an emoji never cut in two; `masked`, dots.
#[napi(catch_unwind)]
pub fn clip_preview(text: String, masked: bool) -> String {
    idle_bar::clip_preview(&text, masked)
}
