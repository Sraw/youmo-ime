//! The number keyboard kept across fields and its lock (long press 返回): board's [StickyNumbers]. IME Kit names no view,
//! so a field is the same where all it tells of itself is.
#[cfg(target_env = "ohos")]
use napi_derive_ohos::napi;
use youmo_board::field_track::Field;
use youmo_board::sticky_numbers::StickyNumbers;

/// The keyboard's thread alone.
#[derive(Default)]
#[cfg_attr(target_env = "ohos", napi)]
pub struct NumbersKept {
    kept: StickyNumbers,
    // [NumbersKept::started]'s of the last field, for a keyboard shown again without a start
    last: Option<(Option<String>, bool, bool)>,
    hidden: bool,
}

#[cfg_attr(target_env = "ohos", napi)]
impl NumbersKept {
    #[cfg_attr(target_env = "ohos", napi(constructor, catch_unwind))]
    pub fn new() -> Self {
        Self::default()
    }

    /// At each field's start, in [app]: [plain] text, or a field with a number pad of its own ([pad]); [same]: all it
    /// tells of itself is the last one's. Whether the number keyboard shows, though the field has no pad.
    #[cfg_attr(target_env = "ohos", napi(catch_unwind))]
    pub fn started(&mut self, app: Option<String>, plain: bool, pad: bool, same: bool) -> bool {
        self.hidden = false;
        self.last = Some((app.clone(), plain, pad));
        let kept = self.kept.field_started(plain, pad, Field { package: app, ..Default::default() }, same, false);
        self.kept.shown(kept || pad, false);
        kept
    }

    /// The user's switch shown.
    #[cfg_attr(target_env = "ohos", napi(catch_unwind))]
    pub fn switched(&mut self, numbers: bool) {
        self.kept.shown(numbers, true);
    }

    #[cfg_attr(target_env = "ohos", napi(catch_unwind))]
    pub fn hidden(&mut self) {
        self.hidden = true;
        self.kept.hidden();
    }

    /// Shown again in the field it was hidden in, [numbers] on it; where a field started meanwhile, nothing.
    #[cfg_attr(target_env = "ohos", napi(catch_unwind))]
    pub fn shown_again(&mut self, numbers: bool) {
        if !self.hidden {
            return;
        }
        if let Some((app, plain, pad)) = self.last.clone() {
            self.started(app, plain, pad, true);
            self.kept.shown(numbers, false);
        }
    }

    #[cfg_attr(target_env = "ohos", napi(catch_unwind))]
    pub fn toggle_lock(&mut self) {
        self.kept.toggle_lock();
    }

    #[cfg_attr(target_env = "ohos", napi(catch_unwind))]
    pub fn locked(&self) -> bool {
        self.kept.locked()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const APP: &str = "a.chat";

    // a field of [APP] started: its text field unless said otherwise
    fn starts(n: &mut NumbersKept, plain: bool, pad: bool) -> bool {
        n.started(Some(APP.into()), plain, pad, false)
    }

    #[test]
    fn numbers_opened_stay_over_plain_fields_till_the_keyboard_goes() {
        let mut n = NumbersKept::new();
        assert!(!starts(&mut n, true, false));
        n.switched(true);
        assert!(starts(&mut n, true, false));
        // a number field's own pad between, then text again
        assert!(!starts(&mut n, false, true));
        assert!(starts(&mut n, true, false));
        assert!(!starts(&mut n, false, false), "an address: the letters");
        assert!(!starts(&mut n, true, false));
        n.switched(true);
        n.hidden();
        assert!(!starts(&mut n, true, false));
    }

    #[test]
    fn a_pad_the_field_brought_is_not_kept() {
        let mut n = NumbersKept::new();
        starts(&mut n, false, true);
        n.switched(true);
        assert!(!starts(&mut n, true, false));
    }

    #[test]
    fn locked_they_stay_through_hiding_and_other_fields_till_let_go_or_another_app() {
        let mut n = NumbersKept::new();
        starts(&mut n, true, false);
        n.switched(true);
        n.toggle_lock();
        n.hidden();
        assert!(starts(&mut n, true, false) && n.locked());
        assert!(!starts(&mut n, false, false));
        assert!(starts(&mut n, true, false) && n.locked());
        n.toggle_lock();
        assert!(!n.locked() && starts(&mut n, true, false), "still opened by the user");
        n.toggle_lock();
        n.switched(false);
        assert!(!n.locked() && !starts(&mut n, true, false));
        n.switched(true);
        n.toggle_lock();
        assert!(!n.started(Some("b.mail".into()), true, false, false) && !n.locked());
    }

    #[test]
    fn shown_again_with_no_field_started_the_lock_still_works() {
        let mut n = NumbersKept::new();
        starts(&mut n, true, false);
        n.switched(true);
        n.toggle_lock();
        n.hidden();
        n.shown_again(true);
        assert!(n.locked());
        n.toggle_lock();
        assert!(!n.locked());
        n.shown_again(false);
        assert!(starts(&mut n, true, false), "not hidden: nothing told");
    }
}
