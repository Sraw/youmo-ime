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
    // the toolbar the user had open before folding a password's: open again from the next field on
    open_past_shut: bool,
}

impl Default for IdleBar {
    fn default() -> Self {
        Self { shown: Display::Empty, wake_at: NEVER, calculation: None, has: Inputs::default(), open_past_shut: false }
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
        let display = decide(&Inputs {
            toolbar_toggled: self.has.toolbar_toggled && !more_only,
            calculation: self.calculation.is_some(),
            ..self.has
        });
        (std::mem::replace(&mut self.shown, display) != display).then_some(display)
    }

    /// Where the toolbar has buttons: else the menu key is ⋯. The [Display] as [decide](Self::decide)'s.
    pub fn menu_tapped(&mut self, now: i64) -> Option<Display> {
        let over = ![Display::Empty, Display::Toolbar].contains(&self.shown);
        let fold = self.shown == Display::Toolbar;
        if fold {
            // the first fold only: a later one would take the user's expand in this field for one elsewhere
            if self.offers_number_row() && !self.has.toolbar_shut {
                self.open_past_shut = self.has.toolbar_toggled;
            }
            self.has.toolbar_shut = true;
        }
        self.has.toolbar_toggled = !fold;
        // let go, or the next evaluation would take the toolbar back to it; one under a calculation or the number row,
        // not yet seen, kept
        if self.shown == Display::Clipboard {
            self.drop_clip();
        }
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
    }

    /// Offered till the cursor leaves `at`, the end of the sum's `=`.
    pub fn offer(&mut self, worked: Worked, at: i32) {
        self.calculation = Some(CalculationOffer::new(worked, at));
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
