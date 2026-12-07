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
    let (year, month, day) = civil(days);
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

/// Days since the epoch as a proleptic Gregorian year, month (1 to 12) and day: Howard Hinnant's, March-based years.
pub fn civil(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(month <= 2), month, day)
}

/// Year, month, day, hour, minute, second of local epoch milliseconds [ms]: the phrases' wall time as a host sets it.
pub fn wall_time(ms: i64) -> [i32; 6] {
    let (days, rem) = (ms.div_euclid(DAY), ms.rem_euclid(DAY) / 1000);
    let (year, month, day) = civil(days);
    [year as i32, month as i32, day as i32, (rem / 3600) as i32, (rem / 60 % 60) as i32, (rem % 60) as i32]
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

#[cfg(test)]
mod tests {
    use super::*;

    struct At(i64, i32);
    impl LearnClock for At {
        fn now(&self) -> i64 {
            self.0
        }
        fn offset(&self, _: i64) -> i32 {
            self.1
        }
    }

    #[test]
    fn a_hosts_wall_time_is_the_calendar_of_the_same_moment() {
        // 2024-02-29 23:59:59 local in UTC+8, a leap day before 1970, and the epoch
        let rows = [
            (1_709_222_399_000, 8 * 3_600_000, [2024, 2, 29, 23, 59, 59]),
            (-86_400_000 * 366, 0, [1968, 12, 31, 0, 0, 0]),
            (0, 0, [1970, 1, 1, 0, 0, 0]),
        ];
        for (now, offset, want) in rows {
            let c = calendar(&At(now, offset));
            let got = [c.year, c.month, c.day_of_month, c.hour, c.minute, c.second];
            assert_eq!(got, want, "calendar of {now}");
            assert_eq!(wall_time(now + i64::from(offset)), want, "wall time of {now}");
        }
    }
}
