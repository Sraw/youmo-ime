// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::lunar_years::YEARS;
use super::text_variables::{Now, TextVariables, days_from_civil};

const STEMS: [char; 10] = ['甲', '乙', '丙', '丁', '戊', '己', '庚', '辛', '壬', '癸'];
const BRANCHES: [char; 12] = ['子', '丑', '寅', '卯', '辰', '巳', '午', '未', '申', '酉', '戌', '亥'];
const ZODIAC: [char; 12] = ['鼠', '牛', '虎', '兔', '龙', '蛇', '马', '羊', '猴', '鸡', '狗', '猪'];
const MONTHS: [char; 12] = ['正', '二', '三', '四', '五', '六', '七', '八', '九', '十', '冬', '腊'];

/// A day of the lunar calendar (农历), from [`YEARS`]: 1900-01-31 to 2101-01-28. Its year starts at 正月初一, not 立春.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Lunar {
    /// The Gregorian year its first day is in.
    year: i32,
    /// 1 to 12.
    month: usize,
    /// The second month of that number in its year.
    leap: bool,
    /// 1 to 30.
    day: i32,
}

impl Lunar {
    /// The day of [now], from midnight to midnight; none out of the table.
    pub fn of(now: &Now) -> Option<Lunar> {
        let mut left = days_from_civil(now.year, now.month, now.day) - days_from_civil(1900, 1, 31);
        if left < 0 {
            return None;
        }
        for (year, months) in (1900..).zip(YEARS) {
            // the leap month's place among its year's, from 0: after the one it repeats
            let leap = Some((months >> 13) as usize).filter(|&m| m > 0);
            for at in 0..if leap.is_some() { 13 } else { 12 } {
                let days = 29 + i64::from(months >> at & 1);
                if left < days {
                    let month = if leap.is_some_and(|l| at >= l) { at } else { at + 1 };
                    return Some(Lunar { year, month, leap: leap == Some(at), day: left as i32 + 1 });
                }
                left -= days;
            }
        }
        None
    }

    // 1984 a 甲子, a 鼠
    fn since_jiazi(&self) -> usize {
        (self.year - 1984).rem_euclid(60) as usize
    }

    /// 丙午.
    pub fn year_name(&self) -> String {
        let n = self.since_jiazi();
        [STEMS[n % 10], BRANCHES[n % 12]].iter().collect()
    }

    pub fn zodiac(&self) -> String {
        ZODIAC[self.since_jiazi() % 12].to_string()
    }

    /// 正月, 冬月, 闰六月.
    pub fn month_name(&self) -> String {
        format!("{}{}月", if self.leap { "闰" } else { "" }, MONTHS[self.month - 1])
    }

    /// 初八, 十五, 二十, 廿三, 三十.
    pub fn day_name(&self) -> String {
        let said = TextVariables::chinese_number(self.day, false);
        match self.day {
            ..=10 => format!("初{said}"),
            21..=29 => said.replace("二十", "廿"),
            _ => said,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn on(year: i32, month: i32, day: i32) -> Option<Lunar> {
        Lunar::of(&Now::new(year, month, day, 0, 0, 0))
    }

    fn said(year: i32, month: i32, day: i32) -> String {
        let l = on(year, month, day).expect("in the table");
        format!("{}{} {}{}", l.year_name(), l.zodiac(), l.month_name(), l.day_name())
    }

    /// Each year's 正月初一 (month and day) and leap month, as the Hong Kong Observatory's tables have them
    /// (https://www.hko.gov.hk/tc/gts/time/conversion1_text.htm), which start in 1901.
    #[rustfmt::skip]
    const FIRST_DAYS: [(i32, usize); 201] = [
        (131, 8),
        (219, 0), (208, 0), (129, 5), (216, 0), (204, 0), (125, 4), (213, 0), (202, 0), (122, 2), (210, 0),
        (130, 6), (218, 0), (206, 0), (126, 5), (214, 0), (203, 0), (123, 2), (211, 0), (201, 7), (220, 0),
        (208, 0), (128, 5), (216, 0), (205, 0), (124, 4), (213, 0), (202, 0), (123, 2), (210, 0), (130, 6),
        (217, 0), (206, 0), (126, 5), (214, 0), (204, 0), (124, 3), (211, 0), (131, 7), (219, 0), (208, 0),
        (127, 6), (215, 0), (205, 0), (125, 4), (213, 0), (202, 0), (122, 2), (210, 0), (129, 7), (217, 0),
        (206, 0), (127, 5), (214, 0), (203, 0), (124, 3), (212, 0), (131, 8), (218, 0), (208, 0), (128, 6),
        (215, 0), (205, 0), (125, 4), (213, 0), (202, 0), (121, 3), (209, 0), (130, 7), (217, 0), (206, 0),
        (127, 5), (215, 0), (203, 0), (123, 4), (211, 0), (131, 8), (218, 0), (207, 0), (128, 6), (216, 0),
        (205, 0), (125, 4), (213, 0), (202, 10), (220, 0), (209, 0), (129, 6), (217, 0), (206, 0), (127, 5),
        (215, 0), (204, 0), (123, 3), (210, 0), (131, 8), (219, 0), (207, 0), (128, 5), (216, 0), (205, 0),
        (124, 4), (212, 0), (201, 0), (122, 2), (209, 0), (129, 7), (218, 0), (207, 0), (126, 5), (214, 0),
        (203, 0), (123, 4), (210, 0), (131, 9), (219, 0), (208, 0), (128, 6), (216, 0), (205, 0), (125, 4),
        (212, 0), (201, 0), (122, 2), (210, 0), (129, 6), (217, 0), (206, 0), (126, 5), (213, 0), (203, 0),
        (123, 3), (211, 0), (131, 11), (219, 0), (208, 0), (128, 6), (215, 0), (204, 0), (124, 5), (212, 0),
        (201, 0), (122, 2), (210, 0), (130, 7), (217, 0), (206, 0), (126, 5), (214, 0), (202, 0), (123, 3),
        (211, 0), (201, 8), (219, 0), (208, 0), (128, 6), (215, 0), (204, 0), (124, 4), (212, 0), (202, 0),
        (121, 3), (209, 0), (129, 7), (217, 0), (205, 0), (126, 5), (214, 0), (203, 0), (123, 4), (211, 0),
        (131, 8), (219, 0), (207, 0), (127, 6), (215, 0), (205, 0), (124, 4), (212, 0), (202, 0), (122, 3),
        (209, 0), (129, 7), (217, 0), (206, 0), (126, 5), (214, 0), (203, 0), (124, 4), (210, 0), (130, 8),
        (218, 0), (207, 0), (127, 6), (215, 0), (205, 0), (125, 4), (212, 0), (201, 0), (121, 2), (209, 0),
    ];

    #[test]
    fn every_year_starts_and_has_its_leap_month_as_the_observatory_has_it() {
        for (year, (first, leap)) in (1900..).zip(FIRST_DAYS) {
            let first = days_from_civil(year, first / 100, first % 100);
            // days_from_civil takes a day past its month's end
            let at = |days: i64| on(1900, 1, 31 + (days - days_from_civil(1900, 1, 31)) as i32);
            assert_eq!(at(first), Some(Lunar { year, month: 1, leap: false, day: 1 }));
            if year > 1900 {
                let eve = at(first - 1).expect("the year before");
                assert!(eve.year == year - 1 && eve.month == 12 && eve.day >= 29, "{eve:?}");
            }
            let leaps: HashSet<usize> =
                (first..first + 385).filter_map(at).filter(|l| l.year == year && l.leap).map(|l| l.month).collect();
            assert_eq!(leaps, HashSet::from_iter((leap > 0).then_some(leap)), "{year}");
        }
    }

    #[test]
    fn a_day_is_said_as_the_lunar_calendar_names_it() {
        for ((year, month, day), want) in [
            ((1900, 1, 31), "庚子鼠 正月初一"),
            ((1949, 10, 1), "己丑牛 八月初十"),
            ((2000, 1, 1), "己卯兔 冬月廿五"),
            ((2020, 5, 23), "庚子鼠 闰四月初一"),
            // the year turns at 正月初一, not at January nor 立春 (February 4)
            ((2026, 2, 16), "乙巳蛇 腊月廿九"),
            ((2026, 2, 17), "丙午马 正月初一"),
            ((2026, 12, 16), "丙午马 冬月初八"),
            ((2025, 7, 24), "乙巳蛇 六月三十"),
            ((2025, 7, 25), "乙巳蛇 闰六月初一"),
            ((2025, 8, 13), "乙巳蛇 闰六月二十"),
            ((2025, 8, 23), "乙巳蛇 七月初一"),
            ((2033, 12, 22), "癸丑牛 闰冬月初一"),
            ((2101, 1, 28), "庚申猴 腊月廿九"),
        ] {
            assert_eq!(said(year, month, day), want, "{year}-{month}-{day}");
        }
    }

    #[test]
    fn out_of_the_table_there_is_none() {
        for (year, month, day) in [(1900, 1, 30), (1582, 10, 4), (0, 0, 0), (2101, 1, 29), (9999, 12, 31)] {
            assert_eq!(on(year, month, day), None, "{year}-{month}-{day}");
        }
    }

    /// New moons minutes from midnight, where tables part. 1914 to 1920: as the calendar issued then had it (Beijing's
    /// own time). The rest by GB/T 33661-2017 at UTC+8: 2057's at 00:00:44 and 2097's at 00:01:49, each a day later than
    /// the Hong Kong Observatory has it; 2089's at 23:59:25.
    #[test]
    fn a_month_whose_new_moon_is_near_midnight_starts_on_the_day_chosen() {
        for ((year, month, day), number) in [
            ((1914, 11, 17), 10),
            ((1916, 2, 3), 1),
            ((1920, 11, 10), 10),
            ((1978, 9, 3), 8),
            ((2057, 9, 29), 9),
            ((2089, 9, 4), 8),
            ((2097, 8, 8), 7),
        ] {
            let l = on(year, month, day).expect("in the table");
            assert_eq!((l.month, l.leap, l.day), (number, false, 1), "{year}");
        }
    }
}
