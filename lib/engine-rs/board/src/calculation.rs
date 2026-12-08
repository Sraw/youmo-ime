// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The sum just written (`12*3.5=`) worked out, for the bar to offer after the `=` (ime-core's `Calculation` and
//! `CalculationOffer`). Text is UTF-16.

use crate::decimal::Decimal;

/// Also none for a result with more than twice as many digits either side of the point: (10^-999)^999.
pub const MAX_POWER: i32 = 999;

// worked out to 34 digits, shown to 16: rounding each step to 16 makes 1/3*3 0.9999999999999999
const WORKED: usize = 34;
const SHOWN: usize = 16;
const MAX_ZEROS: i64 = 6;
const GLUED: &[u8] = b"0123456789.)%";
const NUMBER: &[u8] = b"0123456789.,";
const APART: u8 = b'|';
const SPACE: u16 = b' ' as u16;

/// `sum` as written, its `=` too: replaced by `result` where the user would have the sum replaced.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Worked {
    pub result: String,
    pub sum: Vec<u16>,
}

/// The longest run before the cursor that is a sum (`价格12*3=` is `12*3`), with an operator between two numbers;
/// division by zero, a power past [MAX_POWER] or a sum glued to a number before it (`2(3+4)=`) offer nothing, no shorter
/// sum standing in. `cut`: `before` is a window that may have cut the first number, so a sum at its very start offers
/// nothing.
pub fn of(before: &[u16], cut: bool) -> Option<Worked> {
    let (last, text) = before.split_last()?;
    if text.is_empty() || ![u16::from(b'='), 0xFF1D].contains(last) {
        return None;
    }
    let start = text.iter().rposition(|c| normal(*c).is_none()).map_or(0, |i| i + 1);
    // a run from the window's start may begin mid-sum (`+23+1=`): any sum read from it could be a shorter one's
    if cut && start == 0 {
        return None;
    }
    let run = &text[start..];
    // spaces left out, but one between two numbers parts them (`1 2+3` is no 12+3)
    let (at, chars): (Vec<usize>, Vec<u8>) = (run.iter().enumerate())
        .filter(|(i, c)| **c != SPACE || parts(run, *i))
        .filter_map(|(i, c)| Some((i, if *c == SPACE { APART } else { normal(*c)? })))
        .unzip();
    // a word's letters (`x`) or a stray operator may lead it
    for from in (0..chars.len()).filter(|from| starts_sum(&chars, *from)) {
        let mut parser = Parser { text: &chars[from..], pos: 0, operators: 0, undefined: false };
        if let Some(value) = parser.value() {
            // the longest sum is the one meant: 1/0+5 offers nothing, not the 5 a shorter one gives
            let worked = || Worked { result: value.shown(SHOWN, MAX_ZEROS), sum: before[start + at[from]..].into() };
            return (!parser.undefined).then(worked);
        }
    }
    None
}

// a sum starts neither inside a number (`1.5.2`, `.5` after a digit) nor glued to one (`2(3+4)`)
fn starts_sum(chars: &[u8], from: usize) -> bool {
    let c = chars[from];
    if b")*/^%,".contains(&c) || c == b'.' && !chars.get(from + 1).is_some_and(u8::is_ascii_digit) {
        return false;
    }
    from == 0 || !GLUED.contains(&chars[from - 1])
}

fn parts(run: &[u16], i: usize) -> bool {
    let number = |c: Option<&u16>| c.and_then(|c| normal(*c)).is_some_and(|c| NUMBER.contains(&c));
    number(run[..i].iter().rfind(|c| **c != SPACE)) && number(run[i..].iter().find(|c| **c != SPACE))
}

fn normal(c: u16) -> Option<u8> {
    let c = char::from_u32(c.into())?;
    Some(match c {
        '0'..='9' | '+' | '-' | '*' | '/' | '^' | '%' | '(' | ')' | '.' | ',' | ' ' => c as u8,
        '０'..='９' => b'0' + (u32::from(c) - u32::from('０')) as u8,
        '×' | 'x' | 'X' | '＊' | '·' => b'*',
        '÷' | '／' => b'/',
        '＋' => b'+',
        '－' | '−' => b'-',
        '（' => b'(',
        '）' => b')',
        '．' => b'.',
        '，' => b',',
        '％' => b'%',
        _ => return None,
    })
}

/// sum := term (('+' | '-') term)*; term := unary (('*' | '/') unary)*; unary := '-'* power;
/// power := percent ('^' unary)?; percent := atom '%'*; atom := number | '(' sum ')'. So -2^2 is -4.
struct Parser<'a> {
    text: &'a [u8],
    pos: usize,
    operators: usize,
    /// It parses but cannot be worked out (1/0, 2^0.5): the value is then meaningless.
    undefined: bool,
}

impl Parser<'_> {
    fn value(&mut self) -> Option<Decimal> {
        self.sum().filter(|_| self.pos == self.text.len() && self.operators > 0)
    }

    fn take(&mut self, any: &[u8]) -> Option<u8> {
        let c = self.text.get(self.pos).copied().filter(|c| any.contains(c))?;
        self.pos += 1;
        Some(c)
    }

    // a stand-in with `undefined` set, so the parse can still tell a sum that cannot be worked out from none
    fn defined(&mut self, v: Option<Decimal>) -> Decimal {
        self.undefined |= v.is_none();
        v.unwrap_or_else(Decimal::one)
    }

    fn sum(&mut self) -> Option<Decimal> {
        let mut v = self.term()?;
        while let Some(op) = self.take(b"+-") {
            let r = self.term()?;
            self.operators += 1;
            v = v.add(&if op == b'+' { r } else { r.negated() }, WORKED);
        }
        Some(v)
    }

    fn term(&mut self) -> Option<Decimal> {
        let mut v = self.unary()?;
        while let Some(op) = self.take(b"*/") {
            let r = self.unary()?;
            self.operators += 1;
            v = if op == b'*' {
                v.multiply(&r, WORKED)
            } else {
                self.defined((!r.is_zero()).then(|| v.divide(&r, WORKED)))
            };
        }
        Some(v)
    }

    fn unary(&mut self) -> Option<Decimal> {
        let mut negative = false;
        while self.take(b"-").is_some() {
            negative = !negative;
        }
        let v = self.power()?;
        Some(if negative { v.negated() } else { v })
    }

    fn power(&mut self) -> Option<Decimal> {
        let v = self.percent()?;
        if self.take(b"^").is_none() {
            return Some(v);
        }
        let e = self.unary()?;
        self.operators += 1;
        Some(self.defined(raised(&v, &e)))
    }

    fn percent(&mut self) -> Option<Decimal> {
        let mut v = self.atom()?;
        while self.take(b"%").is_some() {
            v = v.percent();
        }
        Some(v)
    }

    fn atom(&mut self) -> Option<Decimal> {
        if self.take(b"(").is_some() {
            let v = self.sum()?;
            return self.take(b")").map(|_| v);
        }
        let mut digits = String::new();
        while let Some(c) = self.take(NUMBER) {
            digits.push(c.into());
        }
        if thousands(&digits) { Decimal::parse(&digits.replace(',', "")) } else { None }
    }
}

fn raised(v: &Decimal, e: &Decimal) -> Option<Decimal> {
    let n = e.whole().filter(|n| n.abs() <= MAX_POWER && (*n >= 0 || !v.is_zero()))?;
    let p = v.power(n.unsigned_abs(), WORKED);
    let p = if n < 0 { Decimal::one().divide(&p, WORKED) } else { p };
    (p.magnitude().abs() <= 2 * i64::from(MAX_POWER)).then_some(p)
}

// `1,000` and `12,345.6` are numbers; `1,2` is two, not 12
fn thousands(n: &str) -> bool {
    let (whole, fraction) = n.split_once('.').unwrap_or((n, ""));
    let mut groups = whole.split(',');
    !n.contains(',')
        || groups.next().is_some_and(|g| (1..=3).contains(&g.len()))
            && groups.all(|g| g.len() == 3)
            && !fraction.contains(',')
}

/// Offered while the cursor stays at `at`, the end of the sum's `=`.
#[derive(Clone, Debug)]
pub struct CalculationOffer {
    pub worked: Worked,
    at: i32,
    // the editor reported the cursor at the `=`: reports of the keys before it may still come after the offer
    reached: bool,
}

impl CalculationOffer {
    pub fn new(worked: Worked, at: i32) -> Self {
        Self { worked, at, reached: false }
    }

    pub fn keeps(&mut self, start: i32, end: i32) -> bool {
        let here = start == self.at && end == start;
        self.reached |= here;
        // or a late report of a key typed before the `=`
        here || !self.reached && end == start && start < self.at
    }

    /// The `=` deleted before its report, or a move no report told apart from a late one: the result would land wrongly.
    pub fn still_there(&self, before: Option<&[u16]>) -> bool {
        before == Some(&self.worked.sum)
    }
}

/// Nothing read where `sensitive` or not a text field; a read filling `chars` may have cut the first number.
pub fn read(
    sensitive: bool,
    not_text: bool,
    chars: usize,
    text_before: impl FnOnce(usize) -> Option<Vec<u16>>,
) -> Option<Worked> {
    if sensitive || not_text {
        return None;
    }
    let before = text_before(chars)?;
    of(&before, before.len() == chars)
}
