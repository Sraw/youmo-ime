// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! A number the polish tagger marked, written as its kind (`ChineseNumbers`); whether it is a number is the tagger's
//! say, and a run that does not read as its kind stays as said. Kotlin's `Long` wraps, so the reading does too.

use crate::jtext::{Text, index_of, lossy, u16s};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    None,
    Value,
    Digits,
    Date,
    Time,
    Money,
    Percent,
    Model,
    Ratio,
}

impl Kind {
    /// By name as the tagger's json lists them; an unknown class (a newer tagger's) is [Kind::None], as said.
    pub fn of(name: &str) -> Kind {
        match name.to_ascii_uppercase().as_str() {
            "VALUE" => Kind::Value,
            "DIGITS" => Kind::Digits,
            "DATE" => Kind::Date,
            "TIME" => Kind::Time,
            "MONEY" => Kind::Money,
            "PERCENT" => Kind::Percent,
            "MODEL" => Kind::Model,
            "RATIO" => Kind::Ratio,
            _ => Kind::None,
        }
    }
}

const MINUTES: i32 = 60;
const HOURS: i64 = 24;
const HUNDRED: i64 = 100;

fn c(s: &str) -> u16 {
    u16s(s)[0]
}

fn digit_of(ch: u16) -> Option<i64> {
    let d = match char::from_u32(u32::from(ch))? {
        '零' | '〇' => 0,
        '一' | '幺' => 1,
        '二' | '两' => 2,
        '三' => 3,
        '四' => 4,
        '五' => 5,
        '六' => 6,
        '七' => 7,
        '八' => 8,
        '九' => 9,
        _ => return None,
    };
    Some(d)
}

fn small_of(ch: u16) -> Option<i64> {
    match char::from_u32(u32::from(ch))? {
        '十' => Some(10),
        '百' => Some(100),
        '千' => Some(1000),
        _ => None,
    }
}

fn big_of(ch: u16) -> Option<i64> {
    match char::from_u32(u32::from(ch))? {
        '万' => Some(10_000),
        '亿' => Some(100_000_000),
        _ => None,
    }
}

fn is_big(ch: u16) -> bool {
    big_of(ch).is_some()
}

/// As it was if it does not read so.
pub fn written(run: &[u16], kind: Kind) -> Text {
    let out = match kind {
        Kind::None => None,
        // a place among them: the class wrong, read as a value; a 点: a version or address, as a model
        Kind::Digits => {
            if run.iter().any(|&ch| small_of(ch).is_some() || is_big(ch)) {
                value(run)
            } else if run.contains(&c("点")) {
                model(run)
            } else {
                let mut out = Text::new();
                for &ch in run {
                    match digit_of(ch) {
                        Some(d) => out.extend(u16s(&d.to_string())),
                        None => out.push(ch),
                    }
                }
                Some(out)
            }
        }
        Kind::Time => time(run),
        Kind::Percent => {
            let p = u16s("百分之");
            let body = if run.starts_with(&p) { &run[p.len()..] } else { run };
            value(body).map(|mut v| {
                v.push(u16::from(b'%'));
                v
            })
        }
        Kind::Model => model(run),
        Kind::Ratio => ratio(run),
        // a date's digits said one by one (二零二六) read so as a value: with no place, digit by digit
        Kind::Value | Kind::Date | Kind::Money => value(run),
    };
    out.unwrap_or_else(|| run.to_vec())
}

fn take_last_big(s: &[u16]) -> usize {
    s.iter().rev().take_while(|&&ch| is_big(ch)).count()
}

/// 十五, 三十三万 (33万), 三点五亿 (3.5亿), 零点五; none if no number.
fn value(s: &[u16]) -> Option<Text> {
    let big = take_last_big(s);
    let body = &s[..s.len() - big];
    let Some(point) = body.iter().position(|&ch| ch == c("点")) else { return whole(s) };
    let first = integer_digits(&body[..point])?;
    let fraction = digit_by_digit(&body[point + 1..])?;
    let mut out = u16s(&first);
    out.push(u16::from(b'.'));
    out.extend(u16s(&fraction));
    out.extend_from_slice(&s[s.len() - big..]);
    Some(out)
}

/// 十点十五 10:15, 八点五分 8:05; 八点五 (no 分) may be 八点五十 misheard: as said.
fn time(s: &[u16]) -> Option<Text> {
    let Some(point) = s.iter().position(|&ch| ch == c("点")) else { return value(s) };
    let hour = integer_digits(&s[..point]).filter(|h| h.parse::<i64>().unwrap_or(i64::MAX) <= HOURS)?;
    let said = &s[point + 1..];
    // 二十四点 is a day's end, no time past it
    if hour == HOURS.to_string() && !said.is_empty() {
        return None;
    }
    let said_str = lossy(said);
    if ["", "半", "整", "一刻", "三刻"].contains(&said_str.as_str()) {
        return Some(u16s(&format!("{hour}点{said_str}")));
    }
    if said.len() == 1 && said_str != "十" {
        return None;
    }
    let fen = c("分");
    let minutes = if said.last() == Some(&fen) { &said[..said.len() - 1] } else { said };
    let m = integer_digits(minutes)?.parse::<i32>().ok().filter(|&m| m < MINUTES)?;
    Some(u16s(&format!("{hour}:{m:02}")))
}

/// 二点一点三 2.1.3, V一点二三 1.23: the first part a value, the rest digit by digit (or a value: 三点十二).
fn model(s: &[u16]) -> Option<Text> {
    let parts: Vec<&[u16]> = s.split(|&ch| ch == c("点")).collect();
    let mut out = vec![integer_digits(parts[0])?];
    for p in &parts[1..] {
        out.push(digit_by_digit(p).or_else(|| integer_digits(p))?);
    }
    Some(u16s(&out.join(".")))
}

fn ratio(s: &[u16]) -> Option<Text> {
    let fraction = u16s("分之");
    let (sep, out): (Text, &str) = if index_of(s, &fraction, 0).is_some() {
        (fraction, "/")
    } else if s.contains(&c("比")) {
        (u16s("比"), ":")
    } else {
        return None;
    };
    let at = index_of(s, &sep, 0)?;
    let a = integer_digits(&s[..at])?;
    let b = integer_digits(&s[at + sep.len()..])?;
    Some(u16s(&if out == "/" { format!("{b}{out}{a}") } else { format!("{a}{out}{b}") }))
}

// 两 is no digit said one by one: 三点两 is no 3.2
fn digit_by_digit(s: &[u16]) -> Option<String> {
    if !s.is_empty() && s.iter().all(|&ch| digit_of(ch).is_some() && ch != c("两")) {
        Some(s.iter().map(|&ch| digit_of(ch).expect("a digit").to_string()).collect())
    } else {
        None
    }
}

/// 三十三万 as 33万; with more after the place, its decimal to two places (十二万三千 12.3万), in full where not enough.
fn whole(raw: &[u16]) -> Option<Text> {
    let value = integer_digits(raw)?;
    let places = &raw[raw.len() - take_last_big(raw)..];
    let before = &raw[..raw.len() - places.len()];
    if !places.is_empty() && !before.is_empty() && !before.iter().any(|&ch| is_big(ch)) {
        if let Some(b) = integer_digits(before) {
            let mut out = u16s(&b);
            out.extend_from_slice(places);
            return Some(out);
        }
    }
    if !raw.iter().any(|&ch| is_big(ch)) {
        return Some(u16s(&value));
    }
    let Ok(n) = value.parse::<i64>() else { return Some(u16s(&value)) };
    // 万亿 one place: 三万亿五千万 is 3000050000000, not 30000.5亿
    let places = [("万", 10_000i64), ("亿", 100_000_000), ("万亿", 1_000_000_000_000)];
    let Some(&(name, unit)) = places.iter().rev().find(|p| p.1 <= n) else { return Some(u16s(&value)) };
    let hundredth = unit / HUNDRED;
    if n % hundredth != 0 {
        return Some(u16s(&value));
    }
    let fraction = format!("{:02}", n % unit / hundredth);
    let fraction = fraction.trim_end_matches('0');
    let dot = if fraction.is_empty() { String::new() } else { format!(".{fraction}") };
    Some(u16s(&format!("{}{dot}{name}", n / unit)))
}

/// None if it does not read as one (万一, 十十, 二十亿万).
fn integer_digits(raw: &[u16]) -> Option<String> {
    if raw.is_empty() {
        return None;
    }
    if raw.iter().all(|&ch| digit_of(ch).is_some()) {
        return Some(raw.iter().map(|&ch| digit_of(ch).expect("a digit").to_string()).collect());
    }
    // a place first is no number, but 十 (十五); 幺 only among digits
    if raw.contains(&c("幺")) {
        return None;
    }
    if is_big(raw[0]) || (small_of(raw[0]).is_some() && raw[0] != c("十")) {
        return None;
    }
    if raw.iter().any(|&ch| digit_of(ch).is_none() && small_of(ch).is_none() && !is_big(ch)) {
        return None;
    }
    let mut reading = Reading::default();
    if raw.iter().all(|&ch| reading.read(ch)) { reading.value().map(|v| v.to_string()) } else { None }
}

/// As said: 三十三万六千零五, 一万二 (12000).
struct Reading {
    total: i64,
    section: i64,
    pending_digit: i64,
    zero: bool,
    // a digit after the place last read is the next place down (三千五 3500), but after 零 a one
    place: i64,
    last_small: i64,
    last_big: i64,
}

impl Default for Reading {
    fn default() -> Self {
        Reading {
            total: 0,
            section: 0,
            pending_digit: -1,
            zero: false,
            place: 1,
            last_small: i64::MAX,
            last_big: i64::MAX,
        }
    }
}

impl Reading {
    fn read(&mut self, ch: u16) -> bool {
        if let Some(d) = digit_of(ch) {
            self.digit(d)
        } else if let Some(s) = small_of(ch) {
            self.small(s)
        } else {
            self.big(big_of(ch).expect("a place"))
        }
    }

    // two digits side by side among places (二十三四), 零零 too: no number
    fn digit(&mut self, d: i64) -> bool {
        if self.pending_digit >= 0 || (d == 0 && self.zero) {
            return false;
        }
        if d == 0 {
            self.zero = true;
        } else {
            self.pending_digit = d;
        }
        true
    }

    fn trailing(&self) -> i64 {
        if self.pending_digit < 0 {
            0
        } else if self.zero {
            self.pending_digit
        } else {
            self.pending_digit.wrapping_mul((self.place / 10).max(1))
        }
    }

    fn small(&mut self, unit: i64) -> bool {
        if unit >= self.last_small {
            return false;
        }
        let d = if self.pending_digit < 0 { 1 } else { self.pending_digit };
        self.section = self.section.wrapping_add(d.wrapping_mul(unit));
        self.next(unit);
        self.last_small = unit;
        true
    }

    fn big(&mut self, unit: i64) -> bool {
        // 三万亿: a place on a place, the larger on the smaller
        let bare = self.section == 0 && self.pending_digit < 0;
        if unit > self.last_big && bare && !self.zero {
            self.total = self.total.wrapping_mul(unit);
            self.last_big = unit;
            self.place = unit;
            return true;
        }
        // 二十亿万, 万万: a misrecognition, no number
        if unit >= self.last_big || bare {
            return false;
        }
        // 十万二 is 120000: the place below that of the number before 万, not below 万
        let lowest =
            if self.pending_digit >= 0 || self.zero || self.last_small == i64::MAX { 1 } else { self.last_small };
        // 一亿七万: the 七 of 七万, not the place below 亿
        let add = if self.section == 0 { self.pending_digit } else { self.trailing() };
        self.total = self.total.wrapping_add(self.section.wrapping_add(add).wrapping_mul(unit));
        self.section = 0;
        self.next(unit.wrapping_mul(lowest));
        self.last_small = i64::MAX;
        self.last_big = unit;
        true
    }

    fn next(&mut self, unit: i64) {
        self.pending_digit = -1;
        self.zero = false;
        self.place = unit;
    }

    // 一千零: a 零 with nothing after it is no number
    fn value(&self) -> Option<i64> {
        if self.zero && self.pending_digit < 0 {
            None
        } else {
            Some(self.total.wrapping_add(self.section).wrapping_add(self.trailing()))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w(s: &str, k: Kind) -> String {
        lossy(&written(&u16s(s), k))
    }

    #[test]
    fn reads_as_said() {
        assert_eq!(w("三十三万", Kind::Value), "33万");
        assert_eq!(w("十二万三千", Kind::Value), "12.3万");
        assert_eq!(w("三点五亿", Kind::Value), "3.5亿");
        assert_eq!(w("一百二十三", Kind::Digits), "123");
        assert_eq!(w("十点十五", Kind::Time), "10:15");
        assert_eq!(w("八点五分", Kind::Time), "8:05");
        assert_eq!(w("八点半", Kind::Time), "8点半");
        assert_eq!(w("八点五", Kind::Time), "八点五");
        assert_eq!(w("百分之五十", Kind::Percent), "50%");
        assert_eq!(w("三分之一", Kind::Ratio), "1/3");
        assert_eq!(w("二点一点三", Kind::Model), "2.1.3");
        assert_eq!(w("万一", Kind::Value), "万一");
        assert_eq!(w("一万二", Kind::Value), "1.2万");
    }
}
