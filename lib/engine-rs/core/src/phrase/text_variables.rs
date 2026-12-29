// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::lunar::Lunar;

/// The moment variables are filled in at, in the user's zone: Android's `clockNumber`. The caller
/// reads the clock, so a test or a replay sets it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Now {
    pub year: i32,
    /// 1 to 12.
    pub month: i32,
    pub day: i32,
    /// 0 for Sunday.
    pub weekday: i32,
    pub hour: i32,
    pub minute: i32,
    pub second: i32,
}

/// Days from 1970-01-01, a Thursday (Howard Hinnant's days_from_civil).
pub(super) fn days_from_civil(year: i32, month: i32, day: i32) -> i64 {
    let y = (if month <= 2 { year - 1 } else { year }) as i64;
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (month as i64 + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

impl Now {
    /// The weekday as the Gregorian calendar has it.
    pub fn new(year: i32, month: i32, day: i32, hour: i32, minute: i32, second: i32) -> Self {
        let weekday = (days_from_civil(year, month, day) + 4).rem_euclid(7) as i32;
        Now { year, month, day, weekday, hour, minute, second }
    }
}

/// One piece of a template, as [`TextVariables::scan`] splits it (`TextVariables.Piece`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Piece {
    /// Typed as it is.
    Plain(String),
    /// Filled in if [`TextVariables::VARIABLES`] has `name`, else dropped.
    Variable { name: String, written: String },
    /// A `$` starting no name (`$5`, at the end, an unclosed `${`): typed as written.
    Kept(String),
}

/// `TextVariables.Problem`: [dropped], an unknown name; else typed as is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextProblem {
    pub written: String,
    pub dropped: bool,
}

/// How often what a template types changes: what a timer that shows it goes by.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Rate {
    /// No variable: never.
    #[default]
    Still,
    Minute,
    Second,
}

impl Rate {
    /// From `ms`, the wall clock since the epoch, to the turn it next changes at; None never. A zone's offset is whole
    /// minutes, so any zone's turns are these.
    pub fn wait(self, ms: i64) -> Option<i64> {
        let step = match self {
            Rate::Still => return None,
            Rate::Minute => 60_000,
            Rate::Second => 1000,
        };
        Some(step - ms.rem_euclid(step))
    }

    /// Which turn it is by `clock` (yyyyMMddHHmmss): another one, another text. 0 for good where nothing changes.
    pub fn moment(self, clock: i64) -> i64 {
        match self {
            Rate::Still => 0,
            Rate::Minute => clock / 100,
            Rate::Second => clock,
        }
    }
}

/// Date and time variables (`$name` / `${name}`, fcitx5-chinese-addons's names and the lunar ones; `$$` a `$`), filled
/// in alike for dynamic phrases, long-press items and swipe texts (Android's `RustTextVariables`).
pub struct TextVariables;

const DIGITS: [char; 10] = ['〇', '一', '二', '三', '四', '五', '六', '七', '八', '九'];
const NUMBERS: [char; 10] = ['零', '一', '二', '三', '四', '五', '六', '七', '八', '九'];
const WEEKDAYS: [char; 7] = ['日', '一', '二', '三', '四', '五', '六'];

fn two_digits(n: i32) -> String {
    if n < 10 { format!("0{n}") } else { n.to_string() }
}

fn half_hour(c: &Now) -> i32 {
    match c.hour % 12 {
        0 => 12,
        h => h,
    }
}

fn chinese_year(digits: &str) -> String {
    digits.chars().map(|d| DIGITS[(d as u32 - '0' as u32) as usize]).collect()
}

/// None for an unknown name; empty for a lunar one on a day its table lacks.
fn value(name: &str, c: &Now) -> Option<String> {
    let lunar = |part: fn(&Lunar) -> String| Lunar::of(c).as_ref().map(part).unwrap_or_default();
    Some(match name {
        "year" => c.year.to_string(),
        "year_yy" => two_digits(c.year % 100),
        "month" => c.month.to_string(),
        "month_mm" => two_digits(c.month),
        "day" => c.day.to_string(),
        "day_dd" => two_digits(c.day),
        "weekday" => c.weekday.to_string(),
        "fullhour" => two_digits(c.hour),
        "halfhour" => two_digits(half_hour(c)),
        "ampm" => (if c.hour < 12 { "AM" } else { "PM" }).to_string(),
        "ampm_cn" => (if c.hour < 12 { "上午" } else { "下午" }).to_string(),
        "minute" => two_digits(c.minute),
        "second" => two_digits(c.second),
        "year_cn" => chinese_year(&c.year.to_string()),
        "year_yy_cn" => chinese_year(&two_digits(c.year % 100)),
        "month_cn" => TextVariables::chinese_number(c.month, false),
        "day_cn" => TextVariables::chinese_number(c.day, false),
        "weekday_cn" => WEEKDAYS[c.weekday as usize].to_string(),
        "fullhour_cn" => TextVariables::chinese_number(c.hour, false),
        "halfhour_cn" => TextVariables::chinese_number(half_hour(c), false),
        "minute_cn" => TextVariables::chinese_number(c.minute, true),
        "second_cn" => TextVariables::chinese_number(c.second, true),
        "lunar_year_cn" => lunar(Lunar::year_name),
        "zodiac_cn" => lunar(Lunar::zodiac),
        "lunar_month_cn" => lunar(Lunar::month_name),
        "lunar_day_cn" => lunar(Lunar::day_name),
        _ => return None,
    })
}

fn is_letter(c: char) -> bool {
    c.is_ascii_alphabetic()
}

fn is_name_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

impl TextVariables {
    /// In the order the editor offers them and docs/words.md lists them.
    pub const VARIABLES: [&'static str; 26] = [
        "year",
        "year_yy",
        "month",
        "month_mm",
        "day",
        "day_dd",
        "weekday",
        "fullhour",
        "halfhour",
        "ampm",
        "ampm_cn",
        "minute",
        "second",
        "year_cn",
        "year_yy_cn",
        "month_cn",
        "day_cn",
        "weekday_cn",
        "fullhour_cn",
        "halfhour_cn",
        "minute_cn",
        "second_cn",
        "lunar_year_cn",
        "zodiac_cn",
        "lunar_month_cn",
        "lunar_day_cn",
    ];

    /// `expand`: unknown names dropped, `$$` a `$`.
    pub fn expand(template: &str, now: &Now) -> String {
        let mut out = String::new();
        for p in Self::scan(template) {
            match p {
                Piece::Plain(t) | Piece::Kept(t) => out.push_str(&t),
                Piece::Variable { name, .. } => out.push_str(&value(&name, now).unwrap_or_default()),
            }
        }
        out
    }

    /// Whether a variable of [template] has no value at [now]: a lunar one, out of its table's years.
    pub fn lacks_value(template: &str, now: &Now) -> bool {
        Self::scan(template)
            .iter()
            .any(|p| matches!(p, Piece::Variable { name, .. } if value(name, now).is_some_and(|v| v.is_empty())))
    }

    /// `problems`: unknown names (`$yaer`, `${lua:x}`), dropped, and `$`s starting none, typed as is.
    pub fn problems(template: &str) -> Vec<TextProblem> {
        Self::scan(template)
            .into_iter()
            .filter_map(|p| match p {
                Piece::Variable { name, written } if !Self::VARIABLES.contains(&name.as_str()) => {
                    Some(TextProblem { written, dropped: true })
                }
                Piece::Kept(written) => Some(TextProblem { written, dropped: false }),
                _ => None,
            })
            .collect()
    }

    /// `fillsIn`: whether variables change how [template] types (it names one, or has `$$`).
    pub fn fills_in(template: &str) -> bool {
        template.contains("$$") || Self::scan(template).iter().any(|p| matches!(p, Piece::Variable { .. }))
    }

    /// How often what [template] types changes.
    pub fn rate(template: &str) -> Rate {
        let of = |p: &Piece| match p {
            Piece::Variable { name, .. } if matches!(name.as_str(), "second" | "second_cn") => Rate::Second,
            Piece::Variable { name, .. } if Self::VARIABLES.contains(&name.as_str()) => Rate::Minute,
            _ => Rate::Still,
        };
        Self::scan(template).iter().map(of).max().unwrap_or_default()
    }

    /// `scan`: splits [text] as libime reads it: `$$` a `$`; `${…}` to its `}`; `$` plus letter or `_` a name; any
    /// other `$` kept. `${lua:...}` is unknown here (no Lua addon).
    pub fn scan(text: &str) -> Vec<Piece> {
        let mut pieces = Vec::new();
        let mut plain = String::new();
        let flush = |plain: &mut String, pieces: &mut Vec<Piece>| {
            if !plain.is_empty() {
                pieces.push(Piece::Plain(std::mem::take(plain)));
            }
        };
        let mut i = 0;
        while i < text.len() {
            let c = text[i..].chars().next().expect("a char");
            if c != '$' {
                plain.push(c);
                i += c.len_utf8();
                continue;
            }
            match text[i + 1..].chars().next() {
                None => {
                    flush(&mut plain, &mut pieces);
                    pieces.push(Piece::Kept("$".to_string()));
                    i += 1;
                }
                Some('$') => {
                    plain.push('$');
                    i += 2;
                }
                Some('{') => {
                    flush(&mut plain, &mut pieces);
                    // not closed: kept as written, with the rest
                    let Some(end) = text[i + 2..].find('}').map(|e| e + i + 2) else {
                        pieces.push(Piece::Kept(text[i..].to_string()));
                        return pieces;
                    };
                    pieces.push(Piece::Variable {
                        name: text[i + 2..end].to_string(),
                        written: text[i..=end].to_string(),
                    });
                    i = end + 1;
                }
                Some(next) if is_letter(next) || next == '_' => {
                    let mut end = i + 2;
                    while let Some(n) = text[end..].chars().next().filter(|&n| is_name_char(n)) {
                        end += n.len_utf8();
                    }
                    flush(&mut plain, &mut pieces);
                    pieces.push(Piece::Variable {
                        name: text[i + 1..end].to_string(),
                        written: text[i..end].to_string(),
                    });
                    i = end;
                }
                Some(next) => {
                    flush(&mut plain, &mut pieces);
                    let end = i + 1 + next.len_utf8();
                    pieces.push(Piece::Kept(text[i..end].to_string()));
                    i = end;
                }
            }
        }
        flush(&mut plain, &mut pieces);
        pieces
    }

    /// `chineseNumber`: 0 to 99 as said: 十一, 二十, and 零五 with [leading_zero].
    pub fn chinese_number(n: i32, leading_zero: bool) -> String {
        if n == 0 {
            return "零".to_string();
        }
        let (tens, ones) = (n / 10, n % 10);
        let mut out = match tens {
            0 if leading_zero => "零".to_string(),
            0 => String::new(),
            1 => "十".to_string(),
            t => format!("{}十", NUMBERS[t as usize]),
        };
        if ones != 0 {
            out.push(NUMBERS[ones as usize]);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_variable_is_filled_in() {
        let now = Now::new(2009, 1, 4, 0, 5, 0);
        let want = [
            "2009",
            "09",
            "1",
            "01",
            "4",
            "04",
            "0",
            "00",
            "12",
            "AM",
            "上午",
            "05",
            "00",
            "二〇〇九",
            "〇九",
            "一",
            "四",
            "日",
            "零",
            "十二",
            "零五",
            "零",
            "戊子",
            "鼠",
            "腊月",
            "初九",
        ];
        assert_eq!(TextVariables::VARIABLES.map(|n| TextVariables::expand(&format!("${{{n}}}"), &now)), want);
        assert_eq!(TextVariables::chinese_number(31, true), "三十一");
    }

    #[test]
    fn a_text_changes_as_often_as_its_quickest_variable() {
        for (text, rate) in [
            ("$fullhour:$minute:$second", Rate::Second),
            ("${second_cn}秒", Rate::Second),
            ("$fullhour:$minute", Rate::Minute),
            ("$year", Rate::Minute),
            ("$$second $yaer $5", Rate::Still),
            ("", Rate::Still),
        ] {
            assert_eq!(TextVariables::rate(text), rate, "{text}");
        }
        // 09:05:30.250
        let at = 1_790_000_730_250 - 1_790_000_730_250 % 60_000 + 30_250;
        assert_eq!(Rate::Second.wait(at), Some(750));
        assert_eq!(Rate::Minute.wait(at), Some(29_750));
        assert_eq!(Rate::Second.wait(at + 750), Some(1000), "on the turn: the next one");
        assert_eq!(Rate::Still.wait(at), None);
    }

    #[test]
    fn a_lunar_variable_gives_nothing_out_of_its_table() {
        let out = Now::new(2101, 1, 29, 0, 0, 0);
        let text = "$year $lunar_year_cn$zodiac_cn$lunar_month_cn${lunar_day_cn}.";
        assert_eq!(TextVariables::expand(text, &out), "2101 .");
        assert!(TextVariables::lacks_value(text, &out) && !TextVariables::lacks_value("$year$yaer", &out));
        assert!(!TextVariables::lacks_value(text, &Now::new(2101, 1, 28, 23, 59, 59)));
        // known all the same: the editor marks no mistake
        assert!(TextVariables::problems(text).is_empty());
    }
}
