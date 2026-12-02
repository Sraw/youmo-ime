// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::LearnState;

/// The time and zone learning stamps records with: the device's or a test's (`LearnClock`).
pub trait LearnClock: Send + Sync {
    /// Milliseconds since the epoch.
    fn now(&self) -> i64;
    /// The zone's offset from UTC at [at], in milliseconds.
    fn offset(&self, at: i64) -> i32;
}

/// A record's write time as the log keeps it (`LearnClock.Stamp`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stamp {
    pub minute: i32,
    pub day: i32,
    pub local_day: i32,
}

pub const MINUTE: i64 = 60_000;
pub const DAY: i64 = 86_400_000;
pub const DAY_MINUTES: i32 = 1440;
const HOUR_MINUTES: i32 = 60;

/// The stamp of a record written now after [state]; [commit]: a record that makes a typing day.
pub fn stamp(clock: &dyn LearnClock, state: &LearnState, commit: bool) -> Stamp {
    let now = clock.now().div_euclid(MINUTE) as i32;
    // only a commit puts a clock right: others carry no local day, and the next commit, finding the minute
    // already put right, would not restart the days
    let put_right = commit && state.last_minute != i32::MIN && now < state.last_minute.wrapping_sub(DAY_MINUTES);
    let minute = if put_right || state.last_minute == i32::MIN { now } else { state.last_minute.max(now) };
    let local = local_day(clock, minute);
    let local_day = if put_right || state.local_day == i32::MIN { local } else { state.local_day.max(local) };
    let day = if !commit {
        state.day
    } else if state.day == 0 {
        1
    } else if !put_right && local_day > state.local_day {
        state.day.wrapping_add(1)
    } else {
        state.day
    };
    Stamp { minute, day, local_day: if commit { local_day } else { state.local_day } }
}

pub fn local_day(clock: &dyn LearnClock, minute: i32) -> i32 {
    let at = minute as i64 * MINUTE;
    (at + clock.offset(at) as i64).div_euclid(DAY) as i32
}

/// The epoch minute [local_day] starts in [clock]'s zone, as of [near].
pub fn midnight(clock: &dyn LearnClock, local_day: i32, near: i64) -> i32 {
    (local_day as i64 * DAY - clock.offset(near) as i64).div_euclid(MINUTE) as i32
}

/// The fold's cut: the earlier of local midnight and an hour ago, so what may still be cleared stays after it.
pub fn cut(clock: &dyn LearnClock) -> i32 {
    let now = clock.now();
    let minute = now.div_euclid(MINUTE) as i32;
    midnight(clock, local_day(clock, minute), now).min(minute.wrapping_sub(HOUR_MINUTES))
}

/// A calendar's fields (`LearnClock.calendar`): [now] in the zone's offset then, for the date and time phrases. The
/// proleptic Gregorian calendar: Java's switches to the Julian before 1582, which no clock here reaches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Calendar {
    pub year: i32,
    /// 1 to 12 (Java's `MONTH` + 1).
    pub month: i32,
    pub day_of_month: i32,
    /// 0 for Sunday (Java's `DAY_OF_WEEK` - 1).
    pub weekday: i32,
    pub hour: i32,
    pub minute: i32,
    pub second: i32,
}

/// [clock]'s now as a calendar in its offset then: a replay uses its clock's, never the system's.
pub fn calendar(clock: &dyn LearnClock) -> Calendar {
    let at = clock.now();
    let local = at + clock.offset(at) as i64;
    let days = local.div_euclid(DAY);
    let ms = local.rem_euclid(DAY);
    // days to a civil date (Howard Hinnant's), March-based years
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + if month <= 2 { 1 } else { 0 };
    Calendar {
        year: year as i32,
        month: month as i32,
        day_of_month: day as i32,
        weekday: (days + 4).rem_euclid(7) as i32,
        hour: (ms / 3_600_000) as i32,
        minute: (ms / MINUTE % 60) as i32,
        second: (ms / 1000 % 60) as i32,
    }
}

/// The system's time, in a fixed offset from UTC (the platform tells the zone).
pub struct SystemClock {
    pub offset: i32,
}

impl LearnClock for SystemClock {
    fn now(&self) -> i64 {
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
    }

    fn offset(&self, _: i64) -> i32 {
        self.offset
    }
}
