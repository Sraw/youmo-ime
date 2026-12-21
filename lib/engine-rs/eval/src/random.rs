// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

/// `java.util.Random`: the sets' slips and taps were drawn with it, and earlier measurements with them.
pub struct Random {
    seed: u64,
    next: Option<f64>,
}

impl Random {
    pub fn new(seed: i64) -> Self {
        Random { seed: (seed as u64 ^ 0x5_DEEC_E66D) & ((1 << 48) - 1), next: None }
    }

    fn bits(&mut self, n: u32) -> i32 {
        self.seed = self.seed.wrapping_mul(0x5_DEEC_E66D).wrapping_add(0xB) & ((1 << 48) - 1);
        (self.seed >> (48 - n)) as i32
    }

    pub fn int(&mut self, bound: usize) -> usize {
        let bound = bound as i32;
        let mut r = self.bits(31);
        if bound & (bound - 1) == 0 {
            return ((bound as i64 * r as i64) >> 31) as usize;
        }
        loop {
            let u = r;
            r = u % bound;
            if u.wrapping_sub(r).wrapping_add(bound - 1) >= 0 {
                return r as usize;
            }
            r = self.bits(31);
        }
    }

    pub fn double(&mut self) -> f64 {
        let high = (self.bits(26) as i64) << 27;
        (high + self.bits(27) as i64) as f64 * (1.0 / (1u64 << 53) as f64)
    }

    pub fn gaussian(&mut self) -> f64 {
        if let Some(v) = self.next.take() {
            return v;
        }
        loop {
            let (v1, v2) = (2.0 * self.double() - 1.0, 2.0 * self.double() - 1.0);
            let s = v1 * v1 + v2 * v2;
            if s < 1.0 && s != 0.0 {
                let m = (-2.0 * s.ln() / s).sqrt();
                self.next = Some(v2 * m);
                return v1 * m;
            }
        }
    }
}

/// Kotlin's `kotlin.random.Random(seed)`, which English's slips and the glides' wobbles were drawn with.
pub struct XorWow {
    x: [i32; 5],
    addend: i32,
}

impl XorWow {
    pub fn new(seed: i64) -> Self {
        let (a, b) = (seed as i32, (seed >> 32) as i32);
        let mut r = XorWow { x: [a, b, 0, 0, !a], addend: (a << 10) ^ ((b as u32) >> 4) as i32 };
        (0..64).for_each(|_| {
            r.next();
        });
        r
    }

    fn next(&mut self) -> i32 {
        let t = self.x[0] ^ ((self.x[0] as u32) >> 2) as i32;
        let v = self.x[4];
        self.x.rotate_left(1);
        self.x[4] = t ^ (t << 1) ^ v ^ (v << 4);
        self.addend = self.addend.wrapping_add(362437);
        self.x[4].wrapping_add(self.addend)
    }

    fn bits(&mut self, n: u32) -> i32 {
        ((self.next() as u32) >> (32 - n)) as i32
    }

    pub fn int(&mut self, bound: usize) -> usize {
        let bound = bound as i32;
        if bound & bound.wrapping_neg() == bound {
            let n = 31 - bound.leading_zeros();
            return if n == 0 {
                self.next();
                0
            } else {
                self.bits(n) as usize
            };
        }
        loop {
            let bits = ((self.next() as u32) >> 1) as i32;
            let v = bits % bound;
            if bits.wrapping_sub(v).wrapping_add(bound - 1) >= 0 {
                return v as usize;
            }
        }
    }

    pub fn double(&mut self) -> f64 {
        let high = (self.bits(26) as i64) << 27;
        (high + self.bits(27) as i64) as f64 / (1u64 << 53) as f64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn draws_as_java_does() {
        let mut r = Random::new(42);
        assert_eq!((r.int(10), r.int(64), r.double()), (0, 3, 0.6832234717598454));
        assert_eq!(
            [r.gaussian(), r.gaussian(), r.gaussian()],
            [-0.9498666368908959, -1.1069902863993377, 0.2809776380727795]
        );
    }

    #[test]
    fn draws_as_kotlin_does() {
        let rows = [
            (42, [3, 25, 0], 0.9737425933886793, 981060, 0.9704900678643866),
            (20260927, [7, 22, 0], 0.38693109376971735, 470203, 0.056230434635311854),
            (-7 << 33, [1, 0, 0], 0.9271757063122097, 428488, 0.7855276672545238),
        ];
        // a seed of 32 bits, one as a date is written, one of 64 bits and less than 0
        let drawn = rows.map(|(seed, ..)| {
            let mut r = XorWow::new(seed);
            (seed, [r.int(10), r.int(64), r.int(1)], r.double(), r.int(1_000_003), r.double())
        });
        assert_eq!(drawn, rows);
    }
}
