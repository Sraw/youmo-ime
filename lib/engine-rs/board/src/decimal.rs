// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The decimals the bar's calculator works in: Java's `BigDecimal` with a `MathContext`, half even, as far as ime-core's
//! `Calculation` uses it. Digits are kept one a byte: a sum is a line's end long.

use std::cmp::Ordering;

/// `digits` × 10^-`scale`, as Java's unscaled value and scale: equal numbers may differ in both. A zero's scale counts
/// (0.00^999 is out of [`magnitude`](Decimal::magnitude)'s range), so every step keeps Java's.
#[derive(Clone)]
pub struct Decimal {
    negative: bool,
    // the last digit first; no zero leads, but a zero is one
    digits: Vec<u8>,
    scale: i64,
}

/// Its unscaled value and scale.
impl std::fmt::Debug for Decimal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let digits: String = self.digits.iter().rev().map(|d| char::from(b'0' + d)).collect();
        write!(f, "{}{digits}/{}", if self.negative { "-" } else { "" }, self.scale)
    }
}

impl Decimal {
    pub fn one() -> Self {
        Self { negative: false, digits: vec![1], scale: 0 }
    }

    /// ASCII digits with a point at most, one digit at least.
    pub fn parse(text: &str) -> Option<Self> {
        let (whole, fraction) = text.split_once('.').unwrap_or((text, ""));
        let digits: Vec<u8> = fraction.bytes().rev().chain(whole.bytes().rev()).map(|b| b.wrapping_sub(b'0')).collect();
        if digits.is_empty() || digits.iter().any(|d| *d > 9) {
            return None;
        }
        Some(Self { negative: false, digits: trimmed(digits), scale: fraction.len() as i64 })
    }

    pub fn is_zero(&self) -> bool {
        self.digits == [0]
    }

    /// The first digit's power of ten.
    pub fn magnitude(&self) -> i64 {
        self.precision() - self.scale - 1
    }

    pub fn negated(mut self) -> Self {
        self.negative = !self.negative && !self.is_zero();
        self
    }

    pub fn add(&self, other: &Self, precision: usize) -> Self {
        let scale = self.scale.max(other.scale);
        if self.is_zero() && other.is_zero() {
            return Self { negative: false, digits: vec![0], scale };
        }
        if self.is_zero() || other.is_zero() {
            let mut sum = if self.is_zero() { other } else { self }.clone().rounded(precision);
            let room = precision as i64 - sum.precision();
            sum.pad(room.min(scale - sum.scale));
            return sum;
        }
        let (mut a, mut b) = (self.clone(), other.clone());
        a.pad(scale - a.scale);
        b.pad(scale - b.scale);
        let order = compared(&a.digits, &b.digits);
        let digits = match order {
            _ if a.negative == b.negative => added(&a.digits, &b.digits),
            Ordering::Less => subtracted(&b.digits, &a.digits),
            _ => subtracted(&a.digits, &b.digits),
        };
        let negative = if order == Ordering::Less { b.negative } else { a.negative } && digits != [0];
        Self { negative, digits, scale }.rounded(precision)
    }

    pub fn multiply(&self, other: &Self, precision: usize) -> Self {
        let mut digits = vec![0; self.digits.len() + other.digits.len()];
        for (i, a) in self.digits.iter().enumerate() {
            let mut carry = 0;
            for (d, b) in digits[i..].iter_mut().zip(other.digits.iter().chain(std::iter::repeat(&0))) {
                let n = *d + a * b + carry;
                *d = n % 10;
                carry = n / 10;
            }
        }
        let digits = trimmed(digits);
        let negative = self.negative != other.negative && digits != [0];
        Self { negative, digits, scale: self.scale + other.scale }.rounded(precision)
    }

    /// `by` is not zero.
    pub fn divide(&self, by: &Self, precision: usize) -> Self {
        let preferred = self.scale - by.scale;
        if self.is_zero() {
            return Self { negative: false, digits: vec![0], scale: preferred };
        }
        // both with as many digits: the larger first gives a digit more
        let larger = self.digits.iter().rev().chain(std::iter::repeat(&0));
        let larger = larger.zip(by.digits.iter().rev().chain(std::iter::repeat(&0)));
        let larger = larger.take(self.digits.len().max(by.digits.len())).find(|(a, b)| a != b);
        let shift =
            by.precision() - self.precision() + precision as i64 - i64::from(larger.is_some_and(|(a, b)| a > b));
        let dividend = shifted(&self.digits, shift.max(0));
        let divisor = shifted(&by.digits, (-shift).max(0));
        let mut quotient = vec![0; dividend.len()];
        let mut rest = vec![0];
        for (q, d) in quotient.iter_mut().zip(&dividend).rev() {
            rest.insert(0, *d);
            rest = trimmed(rest);
            while compared(&rest, &divisor) != Ordering::Less {
                rest = subtracted(&rest, &divisor);
                *q += 1;
            }
        }
        let exact = rest == [0];
        let up = match compared(&added(&rest, &rest), &divisor) {
            Ordering::Less => false,
            Ordering::Equal => quotient[0] % 2 == 1,
            Ordering::Greater => true,
        };
        let quotient = trimmed(quotient);
        let digits = if up { added(&quotient, &[1]) } else { quotient };
        let mut result = Self { negative: self.negative != by.negative, digits, scale: preferred + shift };
        if exact {
            result.strip_to(preferred);
        }
        result.rounded(precision)
    }

    /// X3.274's, as Java has it: by squares with a few digits more.
    pub fn power(&self, n: u32, precision: usize) -> Self {
        let mut result = Self::one();
        if n == 0 {
            return result;
        }
        let working = precision + n.ilog10() as usize + 2;
        for bit in (0..=n.ilog2()).rev() {
            if n >> bit & 1 == 1 {
                result = result.multiply(self, working);
            }
            if bit > 0 {
                result = result.multiply(&result, working);
            }
        }
        result.rounded(precision)
    }

    pub fn percent(mut self) -> Self {
        self.scale += 2;
        self.pad(-self.scale);
        self
    }

    /// A whole number of up to nine digits, however written.
    pub fn whole(&self) -> Option<i32> {
        if self.is_zero() {
            return Some(0);
        }
        let mut n = self.clone();
        n.strip_to(0);
        if n.scale > 0 || n.magnitude() > 8 {
            return None;
        }
        n.pad(-n.scale);
        let value = n.digits.iter().rev().fold(0, |v, d| v * 10 + i32::from(*d));
        Some(if n.negative { -value } else { value })
    }

    pub fn rounded(mut self, precision: usize) -> Self {
        // again where a carry gave one digit more
        while self.digits.len() > precision {
            let kept = self.digits.split_off(self.digits.len() - precision);
            let dropped = std::mem::replace(&mut self.digits, kept);
            let (first, rest) = dropped.split_last().expect("more digits than kept");
            let half = *first == 5 && rest.iter().all(|d| *d == 0);
            if if half { self.digits[0] % 2 == 1 } else { *first >= 5 } {
                self.digits = added(&self.digits, &[1]);
            }
            self.scale -= dropped.len() as i64;
        }
        self
    }

    /// `precision` digits at most and no zeros at the end. Plain while the digits fit and fewer than `zeros` zeros
    /// follow the point, else as `1.2E+30`: 1E+3 reads as nothing to most.
    pub fn shown(&self, precision: usize, zeros: i64) -> String {
        if self.is_zero() {
            return "0".into();
        }
        let mut v = self.clone().rounded(precision);
        v.strip_to(i64::MIN);
        let magnitude = v.magnitude();
        let long = magnitude >= precision as i64 || -magnitude > zeros;
        if !long {
            v.pad(-v.scale);
            let lead = (v.scale + 1 - v.precision()).max(0) as usize;
            v.digits.resize(v.digits.len() + lead, 0);
        }
        let mut text: String = v.digits.iter().rev().map(|d| char::from(b'0' + d)).collect();
        let point = if long { 1 } else { text.len() - v.scale as usize };
        if point < text.len() {
            text.insert(point, '.');
        }
        if long {
            text += &format!("E{magnitude:+}");
        }
        if v.negative { format!("-{text}") } else { text }
    }

    fn precision(&self) -> i64 {
        self.digits.len() as i64
    }

    /// Zeros at the end gone, down to `scale`.
    fn strip_to(&mut self, scale: i64) {
        let zeros = self.digits.iter().take(self.digits.len() - 1).take_while(|d| **d == 0).count() as i64;
        let gone = zeros.min(self.scale.saturating_sub(scale)).max(0);
        self.digits.drain(..gone as usize);
        self.scale -= gone;
    }

    /// `zeros` more at the end, the number the same; none below 0.
    fn pad(&mut self, zeros: i64) {
        let zeros = zeros.max(0);
        self.digits = shifted(&self.digits, zeros);
        self.scale += zeros;
    }
}

fn trimmed(mut digits: Vec<u8>) -> Vec<u8> {
    let len = digits.iter().rposition(|d| *d != 0).map_or(1, |last| last + 1);
    digits.truncate(len);
    digits
}

fn shifted(digits: &[u8], zeros: i64) -> Vec<u8> {
    if digits == [0] {
        return vec![0];
    }
    let mut out = vec![0; zeros as usize];
    out.extend(digits);
    out
}

fn compared(a: &[u8], b: &[u8]) -> Ordering {
    a.len().cmp(&b.len()).then_with(|| a.iter().rev().cmp(b.iter().rev()))
}

fn added(a: &[u8], b: &[u8]) -> Vec<u8> {
    let mut carry = 0;
    let digit = |d: &[u8], i: usize| d.get(i).copied().unwrap_or(0);
    let sum = (0..=a.len().max(b.len())).map(|i| {
        let n = digit(a, i) + digit(b, i) + carry;
        carry = n / 10;
        n % 10
    });
    trimmed(sum.collect())
}

/// `a` is no smaller.
fn subtracted(a: &[u8], b: &[u8]) -> Vec<u8> {
    let mut borrow = 0;
    let rest = a.iter().enumerate().map(|(i, d)| {
        let n = d + 10 - b.get(i).copied().unwrap_or(0) - borrow;
        borrow = u8::from(n < 10);
        n % 10
    });
    trimmed(rest.collect())
}
