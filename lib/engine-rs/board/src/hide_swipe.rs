// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! A swipe on ⌄: the toolbar's, which hides the keyboard, and the candidates' (ime-core's `HideSwipe`).

use crate::key_gesture::{Event, GestureType};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Does {
    Hide,
    NumberRow,
}

/// `turn`: the arrow's angle, None where it stays.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Answer {
    pub does: Option<Does>,
    pub turn: Option<f32>,
}

#[derive(Clone, Copy, Debug)]
pub struct Button {
    pub width: i32,
    pub height: i32,
    pub threshold_x: f32,
    pub threshold_y: f32,
}

const TURN: f32 = 10.0;
const ACROSS: f32 = 90.0;
const DOWN: f32 = 45.0;

/// Where the number row is offered, the angle from the button's centre decides: within 45° of down hides the keyboard,
/// any other shows the number row. Elsewhere a swipe mostly down hides it.
pub fn of(e: &Event, button: Button, offers_number_row: bool, rtl: bool) -> Answer {
    let lifts = e.kind == GestureType::Up && !e.cancelled;
    if !offers_number_row {
        let down = e.total_y > 0 && e.total_y > e.total_x.abs();
        return Answer { does: (lifts && down).then_some(Does::Hide), turn: None };
    }
    // the event's place is from the button's top left
    let x = f64::from(e.x - button.width as f32 / 2.0);
    let y = f64::from(e.y - button.height as f32 / 2.0);
    // the button is ↓, so 0 is down
    let angle = (-x).atan2(y) as f32 * (180.0 / std::f32::consts::PI);
    let down = angle.abs() <= DOWN;
    match e.kind {
        GestureType::Up => {
            let (does, threshold) =
                if down { (Does::Hide, button.threshold_y) } else { (Does::NumberRow, button.threshold_x) };
            Answer { does: (lifts && x.hypot(y) as f32 > threshold).then_some(does), turn: Some(0.0) }
        }
        GestureType::Move => {
            let across = angle.abs().clamp(ACROSS - TURN, ACROSS + TURN);
            let across = if rtl { -across } else { across };
            Answer { does: None, turn: Some(if down { angle.clamp(-TURN, TURN) } else { across }) }
        }
        GestureType::Down => Answer::default(),
    }
}

/// The candidates' ⌄ swiped down at all hides the keyboard.
pub fn hides(e: &Event) -> bool {
    e.kind == GestureType::Up && !e.cancelled && e.total_y > 0
}
