//! Whether settings say the data is old: by the day of its newest release, not the build's, as an old tree built today has
//! old data.

const STALE_DAYS: i64 = 183;
const DAY_MS: i64 = 24 * 60 * 60 * 1000;

/// Whether the data of [releases] (`engine-data-20261005-3`, or a month, `words-202610`) is over half a year old at [now];
/// [built_at] stands in where none has a day. All in epoch ms; a clock behind the release is no age.
pub fn stale<'a>(releases: impl IntoIterator<Item = &'a str>, built_at: i64, now: i64) -> bool {
    now.saturating_sub(made_at(releases).unwrap_or(built_at)) > STALE_DAYS * DAY_MS
}

/// The day of the newest of [releases]; none where none has one.
pub fn made_at<'a>(releases: impl IntoIterator<Item = &'a str>) -> Option<i64> {
    releases.into_iter().filter_map(release_day).max().map(|d| d * DAY_MS)
}

/// The day [release] names, in days since 1970; a month's its first, the earliest it may have been made.
fn release_day(release: &str) -> Option<i64> {
    release.split('-').skip(1).find(|p| matches!(p.len(), 6 | 8) && p.bytes().all(|b| b.is_ascii_digit())).and_then(
        |p| {
            let number = |a: usize, b: usize| p.get(a..b)?.parse::<i64>().ok();
            let (y, m, d) = (number(0, 4)?, number(4, 6)?, if p.len() == 8 { number(6, 8)? } else { 1 });
            let long = [
                31,
                if y % 4 == 0 && (y % 100 != 0 || y % 400 == 0) { 29 } else { 28 },
                31,
                30,
                31,
                30,
                31,
                31,
                30,
                31,
                30,
                31,
            ];
            let length = usize::try_from(m).ok().and_then(|m| long.get(m.checked_sub(1)?))?;
            (1..=*length).contains(&d).then(|| days(y, m, d))
        },
    )
}

// days since 1970-01-01 of a Gregorian day, the year taken to begin in March
fn days(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let (era, month) = (y.div_euclid(400), (m + 9) % 12);
    let of_era = y.rem_euclid(400);
    era * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + (153 * month + 2) / 5 + d - 1 - 719_468
}

/// [days]' other way: the year, month and day that is [day] days after 1970-01-01.
pub fn date(day: i64) -> (i64, i64, i64) {
    let z = day + 719_468;
    let (era, of_era) = (z.div_euclid(146_097), z.rem_euclid(146_097));
    let year = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year + year / 4 - year / 100);
    let month = (5 * of_year + 2) / 153;
    let m = if month < 10 { month + 3 } else { month - 9 };
    (year + era * 400 + i64::from(m <= 2), m, of_year - (153 * month + 2) / 5 + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_newest_release_is_the_datas_day() {
        for (release, day) in [
            ("engine-data-20261005-3", Some(20_731)),
            ("words-202610", Some(20_727)),
            ("x-20240229", Some(19_782)),
            ("x-19700101", Some(0)),
            ("x-20250229", None),
            ("x-20261301", None),
            ("20261005", None),
            ("words-2026", None),
        ] {
            assert_eq!(release_day(release), day, "{release}");
        }
        let month = 20_727 * DAY_MS;
        let half = STALE_DAYS * DAY_MS;
        assert!(!stale(["words-202610", "engine-data-20260101-1"], 0, month + half));
        assert!(stale(["words-202610", "engine-data-20260101-1"], 0, month + half + 1));
    }

    #[test]
    fn a_day_and_its_date_are_each_others() {
        assert_eq!(date(20_731), (2026, 10, 5));
        for day in (-800_000..800_000).step_by(17) {
            let (y, m, d) = date(day);
            assert_eq!(days(y, m, d), day);
        }
    }

    #[test]
    fn without_a_day_the_builds_own_and_a_clock_behind_is_no_age() {
        assert!(!stale(["N/A"], 1000, 1000 + STALE_DAYS * DAY_MS));
        assert!(stale(["N/A"], 1000, 1001 + STALE_DAYS * DAY_MS));
        assert!(!stale(["words-202610"], 0, 0));
    }
}
