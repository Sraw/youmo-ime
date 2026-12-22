// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The sum just written (`3+3`, `12*3.5=`) worked out, for the bar to offer while the cursor stays after it (ime-core's
//! `Calculation` and `CalculationOffer`). Text is UTF-16.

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
const EQUALS: [u16; 2] = [b'=' as u16, 0xFF1D];

/// `sum` as written, its `=` too where typed: 「6」 puts `result` in its place, 「3+3=6」 [appended](Worked::appended)
/// after it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Worked {
    pub result: String,
    pub sum: Vec<u16>,
}

impl Worked {
    /// The result, after an `=` where the sum has none.
    pub fn appended(&self) -> String {
        if self.sum.last().is_some_and(|c| EQUALS.contains(c)) {
            self.result.clone()
        } else {
            format!("={}", self.result)
        }
    }
}

/// The longest run before the cursor that is a sum (`价格12*3=` is `12*3`), with an operator between two numbers, its `=`
/// typed or not; division by zero, a power past [MAX_POWER] or a sum glued to a number before it (`2(3+4)=`) offer
/// nothing, no shorter sum standing in. Without the `=`, nor does what may be a date, a time, a phone number, a range or
/// an id ([plain]). `cut`: `before` is a window that may have cut the first number, so a sum at its very start offers
/// nothing. `after`: the unit after the cursor, none at the text's end; one that goes on with the sum offers nothing.
pub fn of(before: &[u16], cut: bool, after: Option<u16>) -> Option<Worked> {
    let equals = before.last().is_some_and(|c| EQUALS.contains(c));
    if after.is_some_and(|c| goes_on(c, equals)) {
        return None;
    }
    let text = if equals { &before[..before.len() - 1] } else { before };
    // without the `=` the sum ends at the cursor: `3+3 ` is left behind, `3+3.` not yet written
    let ends = |c: &u16| normal(*c, equals).is_some_and(|c| b"0123456789)%".contains(&c));
    if text.is_empty() || !equals && !text.last().is_some_and(ends) {
        return None;
    }
    let start = text.iter().rposition(|c| normal(*c, equals).is_none()).map_or(0, |i| i + 1);
    // a run from the window's start may begin mid-sum (`+23+1=`): any sum read from it could be a shorter one's
    if cut && start == 0 {
        return None;
    }
    let run = &text[start..];
    // spaces left out, but one between two numbers parts them (`1 2+3` is no 12+3)
    let (at, chars): (Vec<usize>, Vec<u8>) = (run.iter().enumerate())
        .filter(|(i, c)| **c != SPACE || parts(run, *i))
        .filter_map(|(i, c)| Some((i, if *c == SPACE { APART } else { normal(*c, equals)? })))
        .unzip();
    // a word's letters (`x`) or a stray operator may lead it
    for from in (0..chars.len()).filter(|from| starts_sum(&chars, *from)) {
        let mut parser = Parser { text: &chars[from..], pos: 0, operators: 0, undefined: false };
        if let Some(value) = parser.value() {
            let begins = start + at[from];
            // the longest sum is the one meant: 1/0+5 offers nothing, not the 5 a shorter one gives
            let meant = !parser.undefined && (equals || plain(&text[..begins], &chars[from..]));
            return meant.then(|| Worked { result: value.shown(SHOWN, MAX_ZEROS), sum: before[begins..].into() });
        }
    }
    None
}

// the cursor mid-number (`10*2|5`) or mid-sum (`3+3|*2`): the sum before it is not the one written; the result after an
// `=` would run into a number after it (`3+3=|5`); `10*2|x5` is written on, though `x` with no `=` is no times sign
fn goes_on(after: u16, equals: bool) -> bool {
    match normal(after, true) {
        _ if after == 0xFF0C => false,
        Some(c) if equals => c.is_ascii_digit() || c == b'.',
        Some(c) => c != b' ',
        None => false,
    }
}

/// With no `=` typed, a sum is no date (`2024-12-18`, `12/18`, `3·15`), range (`3-5`, `1.5-2`, `50%-60%`), size
/// (`1920*1080`), phone number (`138-0013-8000`) nor id (`007+1`, `A12*3`, `#3+4`, `10:30+5`): one with no `+` nor times
/// sign, whole numbers of two digits or more between `*` only, a number with a leading 0, or one glued after a letter, a
/// digit, ASCII punctuation or `·` (`before`) need the `=`.
fn plain(before: &[u16], chars: &[u8]) -> bool {
    let apart = before.last().and_then(|c| char::from_u32((*c).into())).is_none_or(|c| match c {
        // `总价：12*3`, not `10:30+5`
        ':' | '：' => {
            !before.iter().rev().nth(1).is_some_and(|c| normal(*c, true).is_some_and(|c| c.is_ascii_digit()))
        }
        '·' => false,
        'Ａ'..='Ｚ' | 'ａ'..='ｚ' | '＃' | '＠' | '＄' => false,
        _ => c.is_whitespace() || !c.is_ascii(),
    });
    let summed = chars.iter().any(|c| b"+*".contains(c));
    let size =
        chars.contains(&b'*') && chars.split(|c| *c == b'*').all(|n| n.len() >= 2 && n.iter().all(u8::is_ascii_digit));
    let zero = (0..chars.len()).any(|i| {
        chars[i] == b'0'
            && chars.get(i + 1).is_some_and(u8::is_ascii_digit)
            && (i == 0 || !NUMBER.contains(&chars[i - 1]))
    });
    apart && summed && !size && !zero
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
    let number = |c: Option<&u16>| c.and_then(|c| normal(*c, true)).is_some_and(|c| NUMBER.contains(&c));
    number(run[..i].iter().rfind(|c| **c != SPACE)) && number(run[i..].iter().find(|c| **c != SPACE))
}

// `letters`: `x` and `·` are times signs, not with no `=` typed (`1920x1080` is a size, `3·15` a date, `3x3` a name)
fn normal(c: u16, letters: bool) -> Option<u8> {
    let c = char::from_u32(c.into())?;
    Some(match c {
        '0'..='9' | '+' | '-' | '*' | '/' | '^' | '%' | '(' | ')' | '.' | ',' | ' ' => c as u8,
        '０'..='９' => b'0' + (u32::from(c) - u32::from('０')) as u8,
        'x' | 'X' | '·' if !letters => return None,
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

/// Offered while the cursor stays at `at`, the end of the sum (its `=` where typed).
#[derive(Clone, Debug)]
pub struct CalculationOffer {
    pub worked: Worked,
    at: i32,
    // the editor reported the cursor at the sum's end: reports of the keys before it may still come after the offer
    reached: bool,
}

impl CalculationOffer {
    pub fn new(worked: Worked, at: i32, reported: bool) -> Self {
        Self { worked, at, reached: reported }
    }

    pub fn keeps(&mut self, start: i32, end: i32) -> bool {
        let here = start == self.at && end == start;
        self.reached |= here;
        // or a late report of a key typed before the sum's last, offered before the field reported
        here || !self.reached && end == start && start < self.at
    }

    /// The sum's end deleted before its report, or a move no report told apart from a late one: the result would land
    /// wrongly.
    pub fn still_there(&self, before: Option<&[u16]>) -> bool {
        before == Some(&self.worked.sum)
    }
}

/// Nothing read where `sensitive` or not a text field; a read filling `chars` may have cut the first number. The unit
/// after the cursor is read only where a sum ends there (a round trip each digit otherwise).
pub fn read(
    sensitive: bool,
    not_text: bool,
    chars: usize,
    text_before: impl FnOnce(usize) -> Option<Vec<u16>>,
    text_after: impl FnOnce() -> Option<u16>,
) -> Option<Worked> {
    if sensitive || not_text {
        return None;
    }
    let before = text_before(chars)?;
    let cut = before.len() == chars;
    of(&before, cut, None)?;
    of(&before, cut, text_after())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn worked(before: &str) -> Option<(String, String, String)> {
        after(before, None)
    }

    fn after(before: &str, after: Option<char>) -> Option<(String, String, String)> {
        let w = of(&before.encode_utf16().collect::<Vec<_>>(), false, after.map(|c| c as u16))?;
        Some((w.result.clone(), String::from_utf16(&w.sum).unwrap(), w.appended()))
    }

    fn told(result: &str, sum: &str, appended: &str) -> Option<(String, String, String)> {
        Some((result.into(), sum.into(), appended.into()))
    }

    // @Uat("TB-25", "TB-26")
    #[test]
    fn a_sum_is_worked_out_with_its_equals_typed_or_not() {
        assert_eq!(worked("3+3"), told("6", "3+3", "=6"));
        assert_eq!(worked("价格 12*3.5"), told("42", "12*3.5", "=42"));
        assert_eq!(worked("12*3.5="), told("42", "12*3.5=", "42"));
        assert_eq!(worked("３＋３＝"), told("6", "３＋３＝", "6"));
        assert_eq!(worked("(1+2)*3"), told("9", "(1+2)*3", "=9"));
        assert_eq!(worked("200*15%"), told("30", "200*15%", "=30"));
        assert_eq!(worked("10.5-3="), told("7.5", "10.5-3=", "7.5"));
        assert_eq!(worked("1/2+1/4"), told("0.75", "1/2+1/4", "=0.75"));
        assert_eq!(worked("0.1+0.2"), told("0.3", "0.1+0.2", "=0.3"));
        assert_eq!(worked("你好 3 + 3"), told("6", "3 + 3", "=6"));
    }

    // @Uat("TB-25")
    #[test]
    fn without_its_equals_a_sum_ends_at_the_cursor() {
        for before in ["3+3 ", "3+3.", "3+3+", "3+", "33", "1/0+5", "2(3+4)"] {
            assert_eq!(worked(before), None, "{before}");
        }
    }

    // @Uat("TB-97")
    #[test]
    fn what_may_be_a_date_a_time_a_phone_number_a_version_a_range_or_an_id_needs_the_equals() {
        let not = [
            "2024-12-18",
            "12-18",
            "12/18",
            "2024/12/18",
            "3-5",
            "100/4",
            "-5-3",
            "138-0013-8000",
            "+86 138-0013-8000",
            "10:30",
            "10:30+5",
            "9:30-10",
            "1.2.3",
            "1.2.3+4",
            "007+1",
            "10+05",
            "A12-34",
            "a3+3",
            "v2+1",
            "#3+4",
            "x=3+3",
            "(3+3",
            "1920x1080",
            "2x3",
            "订单12345-6789",
            "１２／１８",
            "Ａ3+3",
            "10：30+5",
            "活动12.18-12.25",
            "1.5-2",
            "0.5-1",
            "3.5-4",
            "1.0-2.0",
            "2-3.5",
            "50%-60%",
            "5-10%",
            "3%-5%",
            "10.5-3",
            "1/2",
            "2^10",
            "3·15",
            "5·1",
            "9·18",
            "3·15+2",
            "1920*1080",
            "60*90",
            "60*90*120",
            "1920×1080",
            "1920x1080+1",
        ];
        for before in not {
            assert_eq!(worked(before), None, "{before}");
        }
        assert_eq!(worked("2024-12-18="), told("1994", "2024-12-18=", "1994"));
        assert_eq!(worked("12/18="), told("0.6666666666666667", "12/18=", "0.6666666666666667"));
        assert_eq!(worked("007+1="), told("8", "007+1=", "8"));
        assert_eq!(worked("2x3="), told("6", "2x3=", "6"));
        assert_eq!(worked("2×3"), told("6", "2×3", "=6"));
        assert_eq!(worked("10-3+2"), told("9", "10-3+2", "=9"));
        assert_eq!(worked("0+1"), told("1", "0+1", "=1"));
        assert_eq!(worked("1,000+1.05"), told("1001.05", "1,000+1.05", "=1001.05"));
        assert_eq!(worked("12.18-12.25="), told("-0.07", "12.18-12.25=", "-0.07"));
        assert_eq!(worked("3·15="), told("45", "3·15=", "45"));
        assert_eq!(worked("1920*1080="), told("2073600", "1920*1080=", "2073600"));
        assert_eq!(worked("1.5*2"), told("3", "1.5*2", "=3"));
        assert_eq!(worked("12*3"), told("36", "12*3", "=36"));
    }

    #[test]
    fn after_chinese_punctuation_a_sum_is_worked_out() {
        for (before, sum) in [
            ("好的，3+3", "3+3"),
            ("答案：3+3", "3+3"),
            ("总价：12*3", "12*3"),
            ("价格:12*3", "12*3"),
            ("好的。3+3", "3+3"),
            ("对；2*4", "2*4"),
            ("一、1+1", "1+1"),
            ("（3+3", "3+3"),
            ("好！1+2", "1+2"),
        ] {
            assert!(worked(before).is_some_and(|w| w.1 == sum), "{before}");
        }
        for before in ["10：30+5", "10:30+5", "Ａ3+3", "ｂ3+3", "＃3+4"] {
            assert_eq!(worked(before), None, "{before}");
        }
    }

    // @Uat("TB-98")
    #[test]
    fn a_sum_goes_on_past_the_cursor_or_not() {
        for c in ['5', '.', ',', '*', '+', ')', '%', '５', '－', 'x', '·'] {
            assert_eq!(after("10*2", Some(c)), None, "10*2|{c}");
        }
        for c in [' ', '\n', '元', '，', '。', '='] {
            assert_eq!(after("10*2", Some(c)), told("20", "10*2", "=20"), "10*2|{c}");
        }
        assert_eq!(after("10*2=", Some('5')), None, "the result would run into the 5");
        assert_eq!(after("10*2=", Some('.')), None);
        assert_eq!(after("10*2=", Some('+')), told("20", "10*2=", "20"));
        assert_eq!(after("10*2=", Some('元')), told("20", "10*2=", "20"));
    }

    #[test]
    fn the_text_after_is_read_only_where_a_sum_ends_at_the_cursor() {
        let read_with = |before: &str, after: Option<u16>| {
            let units: Vec<u16> = before.encode_utf16().collect();
            let mut asked = false;
            let w = read(
                false,
                false,
                128,
                |_| Some(units.clone()),
                || {
                    asked = true;
                    after
                },
            );
            (w.map(|w| w.result), asked)
        };
        assert_eq!(read_with("你好", Some(b'5' as u16)), (None, false));
        assert_eq!(read_with("3+3", Some(b'5' as u16)), (None, true));
        assert_eq!(read_with("3+3", None), (Some("6".into()), true));
    }
}
