// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! What the bar shows with no input in progress (ime-core's `IdleUiPolicy`, `IdleBar` and `ClipboardHint`).

use crate::calculation::{CalculationOffer, Worked};
use crate::posted::NEVER;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Display {
    #[default]
    Empty,
    Toolbar,
    Clipboard,
    NumberRow,
    InlineSuggestion,
    Calculation,
}

impl Display {
    /// Over the whole bar, both sides' buttons too, which are back in their places after it: only the first slot, the
    /// arrow back even where the bar has no menu key, and the rightmost button stay.
    pub fn covers(self) -> bool {
        matches!(self, Display::Clipboard | Display::InlineSuggestion | Display::Calculation)
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Inputs {
    /// Asked for (the toolbar's 数字行, ⌄ swiped sideways) and not swiped away since.
    pub number_row_asked: bool,
    pub clipboard_fresh: bool,
    pub inline_suggestion: bool,
    pub password_field: bool,
    pub number_layout: bool,
    /// Opened by the user this session.
    pub toolbar_toggled: bool,
    /// Offered till the cursor moves.
    pub calculation: bool,
    /// Folded by the user in this field.
    pub toolbar_shut: bool,
}

/// The number row asked for, a sum's result, a fresh clip, an inline suggestion, a password field's toolbar (open unless
/// folded there, the number row a button on it; not on a numeric layout), the user's toolbar, nothing.
pub fn decide(i: &Inputs) -> Display {
    if i.number_row_asked {
        Display::NumberRow
    } else if i.calculation {
        Display::Calculation
    } else if i.clipboard_fresh {
        Display::Clipboard
    } else if i.inline_suggestion {
        Display::InlineSuggestion
    } else if offers_number_row(i.password_field, i.number_layout) && !i.toolbar_shut || i.toolbar_toggled {
        Display::Toolbar
    } else {
        Display::Empty
    }
}

/// The toolbar's 数字行 button: in a password field, unless its keyboard has the digits already.
pub fn offers_number_row(password_field: bool, number_layout: bool) -> bool {
    password_field && !number_layout
}

/// What the idle bar has to choose from and what it shows: a clip till its time is up, a sum till the cursor moves, the
/// toolbar as the user left it. Every change is followed by [decide](IdleBar::decide) but
/// [menu_tapped](IdleBar::menu_tapped), which answers for itself.
#[derive(Debug)]
pub struct IdleBar {
    shown: Display,
    wake_at: i64,
    calculation: Option<CalculationOffer>,
    has: Inputs,
    // by the arrow, till a new answer or field: the ones there stay the password manager's to take back
    logins_away: bool,
    // as last decided: nothing of the toolbar's to show, so a swipe opens nothing
    more_only: bool,
    // the toolbar the user had open before folding a password's: open again from the next field on
    open_past_shut: bool,
}

impl Default for IdleBar {
    fn default() -> Self {
        Self {
            shown: Display::Empty,
            wake_at: NEVER,
            calculation: None,
            has: Inputs::default(),
            logins_away: false,
            more_only: false,
            open_past_shut: false,
        }
    }
}

impl IdleBar {
    pub fn shown(&self) -> Display {
        self.shown
    }

    /// Uptime ms the platform is to [drop_clip](Self::drop_clip) at, asked again after each call here; [NEVER] for none.
    pub fn wake_at(&self) -> i64 {
        self.wake_at
    }

    pub fn calculation(&self) -> Option<&CalculationOffer> {
        self.calculation.as_ref()
    }

    pub fn offers_number_row(&self) -> bool {
        offers_number_row(self.has.password_field, self.has.number_layout)
    }

    /// What to show instead, None for no change; `more_only`: nothing of the toolbar's to show
    /// ([Layout::more_only](crate::toolbar::Layout::more_only)).
    pub fn decide(&mut self, more_only: bool) -> Option<Display> {
        self.more_only = more_only;
        let display = decide(&Inputs {
            toolbar_toggled: self.has.toolbar_toggled && !more_only,
            password_field: self.has.password_field && !more_only,
            calculation: self.calculation.is_some(),
            inline_suggestion: self.has.inline_suggestion && !self.logins_away,
            ..self.has
        });
        (std::mem::replace(&mut self.shown, display) != display).then_some(display)
    }

    /// Over what [covers](Display::covers) the bar the arrow back, else the menu key where the toolbar has buttons (⋯
    /// where not). The [Display] as [decide](Self::decide)'s.
    pub fn menu_tapped(&mut self, now: i64) -> Option<Display> {
        let over = ![Display::Empty, Display::Toolbar].contains(&self.shown);
        // put away for good, or the next evaluation would take the bar back to it; a clip under it, not yet seen, kept
        match self.shown {
            Display::Clipboard => self.drop_clip(),
            Display::Calculation => self.calculation = None,
            Display::InlineSuggestion => self.logins_away = true,
            _ => {}
        }
        if over && self.more_only {
            self.shown = Display::Empty;
            return Some(self.shown);
        }
        let fold = self.shown == Display::Toolbar;
        if fold {
            // the first fold only: a later one would take the user's expand in this field for one elsewhere
            if self.offers_number_row() && !self.has.toolbar_shut {
                self.open_past_shut = self.has.toolbar_toggled;
            }
            self.has.toolbar_shut = true;
        }
        self.has.toolbar_toggled = !fold;
        // a clip not yet seen, its time anew
        if self.wake_at != NEVER {
            self.wake_at = now + CLIP_MS;
        }
        if !over {
            return self.decide(false);
        }
        self.shown = Display::Toolbar;
        Some(self.shown)
    }

    /// A swipe across the bar's empty middle ([swiped_across]): the menu key's tap while the bar is empty or the toolbar
    /// open, so the toolbar opens with the menu key taken off; over a hint or the number row, or where the toolbar has
    /// nothing to show, nothing.
    pub fn swiped(&mut self, now: i64) -> Option<Display> {
        let bare = [Display::Empty, Display::Toolbar].contains(&self.shown) && !self.more_only;
        bare.then(|| self.menu_tapped(now)).flatten()
    }

    /// An `empty` one ends the hint before its time, which still runs out.
    pub fn copied(&mut self, empty: bool, now: i64) {
        self.has.clipboard_fresh = !empty;
        if !empty {
            self.wake_at = now + CLIP_MS;
        }
    }

    /// Its time up, used, or the hint turned off.
    pub fn drop_clip(&mut self) {
        self.has.clipboard_fresh = false;
        self.wake_at = NEVER;
    }

    pub fn field_started(&mut self, password: bool) {
        self.calculation = None;
        self.logins_away = false;
        self.has = Inputs {
            clipboard_fresh: self.has.clipboard_fresh,
            password_field: password,
            number_layout: self.has.number_layout,
            toolbar_toggled: self.has.toolbar_toggled || self.has.toolbar_shut && self.open_past_shut,
            ..Inputs::default()
        };
        self.open_past_shut = false;
    }

    pub fn layout_switched(&mut self, number: bool) {
        self.has.number_layout = number;
    }

    /// The toolbar as a new bar's, folded or not as set.
    pub fn keyboards_remade(&mut self) {
        self.has.toolbar_toggled = false;
    }

    pub fn ask_number_row(&mut self, asked: bool) {
        self.has.number_row_asked = asked;
    }

    pub fn inline_suggestions(&mut self, present: bool) {
        self.has.inline_suggestion = present;
        self.logins_away = false;
    }

    /// Offered till the cursor leaves `at`, the sum's end (its `=` where typed). `reported`: the field told its cursor
    /// there before the sum was read, so what it tells next is a move, never a late report.
    pub fn offer(&mut self, worked: Worked, at: i32, reported: bool) {
        self.calculation = Some(CalculationOffer::new(worked, at, reported));
    }

    /// False where none was offered.
    pub fn drop_calculation(&mut self) -> bool {
        self.calculation.take().is_some()
    }

    /// Whether a sum went with it.
    pub fn cursor_moved(&mut self, start: i32, end: i32) -> bool {
        self.calculation.take_if(|c| !c.keeps(start, end)).is_some()
    }
}

/// A finger moved `total_x` and `total_y` px on the bar: sideways past `threshold`, and more than twice as far across as
/// down, so a slip of a tap or a swipe down is none.
pub fn swiped_across(total_x: f32, total_y: f32, threshold: f32) -> bool {
    total_x.abs() >= threshold && total_x.abs() > 2.0 * total_y.abs()
}

/// How long what was just copied is hinted at.
pub const CLIP_MS: i64 = 30_000;

const CLIP_CHARS: usize = 42;

/// Copied before the bar was made, and still worth a hint; on the wall clock.
pub fn clip_recent(copied_at: i64, now: i64) -> bool {
    now - copied_at < CLIP_MS
}

/// An emoji never cut in two; `masked`: dots, one a UTF-16 unit.
pub fn clip_preview(text: &str, masked: bool) -> String {
    if masked {
        return "•".repeat(text.encode_utf16().take(CLIP_CHARS).count());
    }
    text.chars().take(CLIP_CHARS).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sum_read_after_its_report_goes_with_the_first_deletion() {
        let sum = || Worked { result: "6".into(), sum: "3+3".encode_utf16().collect() };
        let mut bar = IdleBar::default();
        bar.offer(sum(), 3, false);
        assert!(!bar.cursor_moved(2, 2), "a late report of the key before");
        assert!(!bar.cursor_moved(3, 3));
        assert!(bar.cursor_moved(2, 2));
        bar.offer(sum(), 3, true);
        assert!(!bar.cursor_moved(3, 3), "told twice");
        assert!(bar.cursor_moved(2, 2));
    }

    // @Uat("TB-395")
    #[test]
    fn the_arrow_over_an_offer_goes_back_and_the_next_is_offered_again() {
        for (more_only, back) in [(true, Display::Empty), (false, Display::Toolbar)] {
            let mut bar = IdleBar::default();
            bar.copied(false, 0);
            assert_eq!(bar.decide(more_only), Some(Display::Clipboard));
            assert!(bar.shown().covers() && !back.covers());
            assert_eq!(bar.menu_tapped(1), Some(back));
            assert_eq!(bar.decide(more_only), None, "gone for good");
            bar.copied(false, 2);
            assert_eq!(bar.decide(more_only), Some(Display::Clipboard), "a new one is offered");
        }
        for (more_only, back) in [(true, Display::Empty), (false, Display::Toolbar)] {
            let mut bar = IdleBar::default();
            let sum = || Worked { result: "6".into(), sum: "3+3".encode_utf16().collect() };
            bar.offer(sum(), 3, true);
            bar.decide(more_only);
            assert_eq!((bar.menu_tapped(0), bar.decide(more_only)), (Some(back), None));
            bar.layout_switched(true);
            assert_eq!(bar.decide(more_only), None, "nor by another keyboard");
            bar.offer(sum(), 5, true);
            assert_eq!(bar.decide(more_only), Some(Display::Calculation));
        }
    }

    // @Uat("TB-90")
    #[test]
    fn logins_put_away_by_the_arrow_come_back_with_a_new_answer_or_field_alone() {
        for (more_only, back) in [(true, Display::Empty), (false, Display::Toolbar)] {
            let mut bar = IdleBar::default();
            bar.inline_suggestions(true);
            assert_eq!(bar.decide(more_only), Some(Display::InlineSuggestion));
            assert_eq!((bar.menu_tapped(0), bar.decide(more_only)), (Some(back), None));
            bar.layout_switched(true);
            assert_eq!(bar.decide(more_only), None, "nor by another keyboard");
            if !more_only {
                assert_eq!(bar.menu_tapped(0), Some(Display::Empty), "nor by folding the toolbar");
            }
            bar.inline_suggestions(true);
            assert_eq!(bar.decide(more_only), Some(Display::InlineSuggestion), "a new answer");
            bar.menu_tapped(0);
            bar.field_started(false);
            bar.inline_suggestions(true);
            assert_eq!(bar.decide(more_only), Some(Display::InlineSuggestion), "a new field's");
        }
    }

    // @Uat("TB-395")
    #[test]
    fn a_password_field_whose_toolbar_has_no_slot_stays_shut() {
        let mut bar = IdleBar::default();
        bar.field_started(true);
        assert_eq!((bar.decide(true), bar.offers_number_row()), (None, true));
        assert_eq!(bar.decide(false), Some(Display::Toolbar));
    }

    #[test]
    fn a_swipe_across_the_empty_bar_opens_the_toolbar_and_folds_it_again() {
        let mut bar = IdleBar::default();
        bar.decide(false);
        assert_eq!(bar.swiped(0), Some(Display::Toolbar));
        assert_eq!(bar.swiped(0), Some(Display::Empty));
    }

    #[test]
    fn a_swipe_over_a_hint_or_the_number_row_changes_nothing() {
        let mut bar = IdleBar::default();
        bar.copied(false, 0);
        bar.decide(false);
        assert_eq!(bar.shown(), Display::Clipboard);
        assert_eq!(bar.swiped(0), None);
        assert_eq!(bar.shown(), Display::Clipboard);
        bar.drop_clip();
        bar.ask_number_row(true);
        bar.decide(false);
        assert_eq!(bar.swiped(0), None);
        assert_eq!(bar.shown(), Display::NumberRow);
    }

    #[test]
    fn a_swipe_where_the_toolbar_has_nothing_to_show_opens_none_then_or_later() {
        let mut bar = IdleBar::default();
        bar.decide(true);
        assert_eq!(bar.swiped(0), None);
        assert_eq!(bar.decide(true), None);
        // a button ticked since: still folded, as the user left it
        assert_eq!(bar.decide(false), None);
        assert_eq!(bar.swiped(0), Some(Display::Toolbar));
    }

    #[test]
    fn only_a_swipe_mostly_across_and_far_enough_counts() {
        assert!(swiped_across(-60.0, 10.0, 50.0));
        assert!(swiped_across(60.0, -29.0, 50.0));
        assert!(!swiped_across(40.0, 0.0, 50.0), "a tap that slipped");
        assert!(!swiped_across(60.0, 30.0, 50.0), "as much down as across");
    }
}
