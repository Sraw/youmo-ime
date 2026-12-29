// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The numbers of a text by value, in order, in Chinese or in digits: whatever writes a number another way is held to
//! the ones that came in, and what differs is left as it came. Shares nothing with the rules it checks (`said.rs`,
//! `numbers.rs`), so a fault of theirs is not its own too.

use std::mem::take;

/// Whether [written] has the numbers of [said], none lost, doubled or changed.
pub fn same(said: &[u16], written: &[u16]) -> bool {
    let (a, b) = (numbers(said), numbers(written));
    let point = |s: &str| matches!(s, "点" | "点钟");
    // 三点五 is 3.5 or 3:05, 三点五十 and 三点三刻 an hour
    a.len() == b.len()
        && a.iter().zip(&b).all(|(a, b)| a == b || (point(a) && (point(b) || b == ":")) || (a == "点" && b == "."))
}

/// 十点十五 is 10 点 15, 百分之三 3 %, 三分之一 1 / 3, 十二万三千 and 12.3万 123000.
fn numbers(text: &[u16]) -> Vec<String> {
    let c: Vec<char> = String::from_utf16_lossy(text).chars().map(narrow).collect();
    let starts = |i: usize, with: &str| with.chars().enumerate().all(|(k, w)| c.get(i + k) == Some(&w));
    let numeral = |i: usize| c.get(i).is_some_and(|&c| c.is_ascii_digit() || digit(c).is_some() || place(c).is_some());
    let mut out: Vec<String> = Vec::new();
    let (mut i, mut percent, mut over) = (0, false, None);
    while i < c.len() {
        if starts(i, "百分之") && numeral(i + 3) {
            (i, percent) = (i + 3, true);
            continue;
        }
        if !numeral(i) {
            let between = i > 0 && numeral(i - 1) && numeral(i + 1);
            match c[i] {
                // 1:三十 is no 1:30
                '.' | ':' if between && c[i - 1].is_ascii_digit() != c[i + 1].is_ascii_digit() => out.push("?".into()),
                '.' | ':' | '点' | '/' if between => out.push(c[i].into()),
                '比' if between => out.push(":".into()),
                '%' | '半' => out.push(c[i].into()),
                _ => {}
            }
            i += 1;
            continue;
        }
        let from = i;
        i = (from..c.len()).find(|&i| !numeral(i)).unwrap_or(c.len());
        // 周三十点, 初一八点: a day and its hour
        let day = from > 0 && "周期拜初".contains(c[from - 1]) && digit(c[from]) > Some(0);
        if day && i > from + 1 && matches!(c.get(i), Some('点' | ':')) {
            i = from + 1;
        }
        let (mut value, big) = read(&c[from..i]);
        if out.last().is_some_and(|s| s == "点")
            && c[from - 1] == '点'
            && (c[from..i].contains(&'十') || starts(i, "刻"))
        {
            *out.last_mut().unwrap() = "点钟".into();
        }
        let after =
            out.last().is_some_and(|s| matches!(&s[..], "点" | "点钟" | "." | ":")) && from > 0 && !numeral(from - 1);
        if after {
            let head: u128 = out[out.len() - 2].parse().unwrap_or(u128::MAX);
            if let Some((digits, unit)) = big
                && let (Ok(tail), Some(tens)) = (digits.parse::<u128>(), 10u128.checked_pow(digits.len() as u32))
                && let Some(whole) = head.checked_mul(tens).and_then(|h| (h + tail).checked_mul(unit))
            {
                out.truncate(out.len() - 2);
                value = (whole / tens).to_string();
            } else if value.len() == 1 && starts(i, "分") {
                value = format!("0{value}");
            } else if head > 24 && c[from..i].contains(&'十') && c[from - 1] == '点' {
                // 一零二七九点五十八: a train's number and its hour
                *out.last_mut().unwrap() = "?".into();
            }
        }
        if starts(i, "分之") && numeral(i + 2) {
            (i, over) = (i + 2, Some(value));
            continue;
        }
        out.push(value);
        if let Some(over) = over.take() {
            out.extend(["/".into(), over]);
        }
        if percent && !(starts(i, "点") && numeral(i + 1)) && !(starts(i, ".") && numeral(i + 1)) {
            out.push("%".into());
            percent = false;
        }
    }
    out
}

/// The numbers of [run], numerals and digits only, one after another: 二十四两 242, 三千五 3500, 3000五 30005, 二零二六
/// 2026. The second: it is digits and a 万 or 亿, which a decimal before them multiplies too.
fn read(run: &[char]) -> (String, Option<(String, u128)>) {
    let mut out = String::new();
    let mut n = Reading::default();
    let mut i = 0;
    while i < run.len() {
        let ascii = run[i..].iter().take_while(|c| c.is_ascii_digit()).count();
        if ascii > 0 {
            n.digits(run[i..i + ascii].iter().collect(), &mut out);
            i += ascii;
            continue;
        }
        match (digit(run[i]), place(run[i])) {
            (Some(0), _) if n.unit > 0 && n.digits.is_empty() => n.zero = true,
            // 二十两张 is 20 and 2
            (Some(d), _) => {
                if run[i] == '两' && n.unit > 0 && run.get(i + 1).is_none_or(|&c| place(c).is_none()) {
                    n.end(&mut out);
                }
                n.digits(d.to_string(), &mut out);
            }
            (_, Some(p)) => n.place(p, &mut out),
            _ => {}
        }
        i += 1;
    }
    let digits: String = run.iter().take_while(|c| place(**c).is_none()).map(|&c| narrow_digit(c)).collect();
    let big = match run {
        [head @ .., last] if place(*last) >= Some(10_000) && !head.is_empty() && digits.len() == head.len() => {
            Some((digits, place(*last).unwrap()))
        }
        _ => None,
    };
    n.end(&mut out);
    (out, big)
}

#[derive(Default)]
struct Reading {
    total: u128,
    section: u128,
    // not placed yet, as said or written
    digits: String,
    // the place last read, the least 十 百 千 of the section, whether 零 follows it
    unit: u128,
    least: u128,
    zero: bool,
}

impl Reading {
    fn digits(&mut self, digits: String, out: &mut String) {
        if !self.digits.is_empty() {
            self.end(out);
        }
        self.digits = digits;
    }

    fn place(&mut self, place: u128, out: &mut String) {
        let big = place >= 10_000;
        // 二九十 is 2 and 90, 78十 78 and 10
        if (!big && self.least > 0 && place >= self.least) || (!big && self.digits.len() > 1) {
            let own = if self.digits.len() > 1 { String::new() } else { take(&mut self.digits) };
            self.end(out);
            self.digits = own;
        }
        let bare = self.digits.is_empty();
        let digits = take(&mut self.digits).parse().unwrap_or(0u128);
        if big {
            let nothing = self.total == 0 && self.section == 0 && bare;
            let section = if nothing { 1 } else { self.section + digits };
            // 三万亿, 一亿三万
            self.total = if self.unit > 0 && self.total > 0 && (section == 0 || self.total < place) {
                (self.total + section).saturating_mul(place)
            } else {
                self.total.saturating_add(section.saturating_mul(place))
            };
            (self.section, self.least) = (0, 0);
        } else {
            self.section += if bare { 1 } else { digits } * place;
            self.least = place;
        }
        (self.unit, self.zero) = (place, false);
    }

    fn end(&mut self, out: &mut String) {
        let n = take(self);
        if n.unit == 0 {
            out.push_str(&n.digits);
            return;
        }
        // 三千五 3500, 三千零五 3005, 1万2000
        let down = if n.zero || n.digits.len() > 1 { 1 } else { n.unit / 10 };
        let rest = n.digits.parse().unwrap_or(0u128) * down;
        out.push_str(&(n.total.saturating_add(n.section).saturating_add(rest)).to_string());
    }
}

fn digit(c: char) -> Option<u128> {
    match c {
        '〇' => Some(0),
        '幺' => Some(1),
        '两' => Some(2),
        c => "零一二三四五六七八九".chars().position(|d| d == c).map(|d| d as u128),
    }
}

fn place(c: char) -> Option<u128> {
    [('十', 10), ('百', 100), ('千', 1000), ('万', 10_000), ('亿', 100_000_000)].iter().find(|p| p.0 == c).map(|p| p.1)
}

fn narrow(c: char) -> char {
    match c {
        '０'..='９' | '％' | '：' | '／' | '．' => char::from_u32(c as u32 - 0xFEE0).unwrap(),
        c => c,
    }
}

fn narrow_digit(c: char) -> char {
    digit(c).map_or(c, |d| char::from(b'0' + d as u8))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn is(said: &str, written: &str) -> bool {
        let units = |s: &str| s.encode_utf16().collect::<Vec<u16>>();
        same(&units(said), &units(written))
    }

    // @Uat("VO-07")
    #[test]
    fn a_number_written_another_way_is_the_same() {
        for (said, written) in [
            ("十点十五", "10:15"),
            ("八点五分到", "8:05到"),
            ("三点五亿", "3.5亿"),
            ("周五九点二十", "周五9:20"),
            ("十二万三千", "12.3万"),
            ("一百二十三万四千五百六十七", "1234567"),
            ("一万五千台", "1万5000台"),
            ("九万八千公里", "9万8千公里"),
            ("三千五", "3500"),
            ("三千零五", "3005"),
            ("二零二六年", "2026年"),
            ("幺三八零零", "13800"),
            ("百分之三点五", "3.5%"),
            ("百分之二十", "20%"),
            ("三分之一", "1/3"),
            ("三比二", "3:2"),
            ("二十四两班", "24两班"),
            ("二十两张", "20两张"),
            ("科目二九十分", "科目二90分"),
            ("三百五一斤", "350一斤"),
            ("一百一一点都不", "110一点都不"),
            ("V二点一点三", "V2.1.3"),
            ("10点半，2天", "十点半，两天"),
            ("１０天", "十天"),
            ("三万亿", "3万亿"),
        ] {
            assert!(is(said, written), "{said} {written}");
        }
    }

    // @Uat("VO-07")
    #[test]
    fn a_number_lost_doubled_or_changed_is_not() {
        for (said, written) in [
            ("周五和12号", "周五和零号"),
            ("初一到15", "初一到零"),
            ("周三和18:30", "周三和零：30"),
            ("明天10分钟", "明天10十分钟"),
            ("他买了1个", "他买了1一个"),
            ("三千五", "3000五"),
            ("二十一个人", "20一个人"),
            ("一百一一点", "111点"),
            ("七八百人", "78百人"),
            ("千分之三", "千分之3%"),
            ("一零二七九点五十八", "10279.58"),
            ("两千，三百六十块", "2360块"),
            ("三千零五", "3500"),
            ("12.3万", "十二万"),
            ("10点半", "十点"),
            ("三点三刻", "3.3刻"),
            ("两点四十", "2.40"),
            ("1:30到两三点", "1:三十到两三点"),
            ("3.5到四五公里", "3.五到四五公里"),
        ] {
            assert!(!is(said, written), "{said} {written}");
        }
    }
}
