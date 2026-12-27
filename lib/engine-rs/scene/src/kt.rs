//! Kotlin's string and number behaviour where a result depends on it: the Kotlin library counts UTF-16 units and rounds
//! as `Math.round`, and a scene must come out byte for byte as the Kotlin one did.

/// `String.length`.
pub fn len16(s: &str) -> usize {
    s.chars().map(char::len_utf16).sum()
}

/// A string's text as the JVM encodes it: half a surrogate pair, which UTF-8 has no form of, is `?`.
pub fn encoded(units: &[u16]) -> String {
    char::decode_utf16(units.iter().copied()).map(|c| c.unwrap_or('?')).collect()
}

/// The first [n] UTF-16 units at most, a pair they would split left out: past [n] a reader held to it refuses it, and a
/// half is no character. `String.take(n)` where none is split.
pub fn take16(s: &str, n: usize) -> &str {
    let mut units = 0;
    for (i, c) in s.char_indices() {
        units += c.len_utf16();
        if units > n {
            return &s[..i];
        }
    }
    s
}

/// `Double.roundToLong()`: half up, as `Math.round` (exact, unlike `floor(x + 0.5)` at 0.49999999999999994). NaN
/// panics as Kotlin throws, so a scene with one fails on every platform alike (caught at the entry, `parsed::safely`).
pub fn round_long(x: f64) -> i64 {
    assert!(!x.is_nan(), "Cannot round NaN value.");
    let f = x.floor();
    (if x - f >= 0.5 { f + 1.0 } else { f }) as i64
}

/// `Double.roundToInt()`.
pub fn round_int(x: f64) -> i32 {
    round_long(x).clamp(i32::MIN as i64, i32::MAX as i64) as i32
}

/// `Char.isWhitespace()` as the JVM's: Java whitespace or a Unicode space separator.
pub fn is_whitespace(c: char) -> bool {
    matches!(c, '\t' | '\n' | '\u{0B}' | '\u{0C}' | '\r' | '\u{1C}'..='\u{1F}')
        || matches!(
            c,
            ' ' | '\u{A0}' | '\u{1680}' | '\u{2000}'
                ..='\u{200A}' | '\u{2028}' | '\u{2029}' | '\u{202F}' | '\u{205F}' | '\u{3000}'
        )
}

// the zero of each run of ten decimal digits (Unicode Nd) a UTF-16 unit can hold
const ND_ZEROS: [u32; 37] = [
    0x0030, 0x0660, 0x06F0, 0x07C0, 0x0966, 0x09E6, 0x0A66, 0x0AE6, 0x0B66, 0x0BE6, 0x0C66, 0x0CE6, 0x0D66, 0x0DE6,
    0x0E50, 0x0ED0, 0x0F20, 0x1040, 0x1090, 0x17E0, 0x1810, 0x1946, 0x19D0, 0x1A80, 0x1A90, 0x1B50, 0x1BB0, 0x1C40,
    0x1C50, 0xA620, 0xA8D0, 0xA900, 0xA9D0, 0xA9F0, 0xAA50, 0xABF0, 0xFF10,
];

/// `Character.digit(c, 10)` on a `Char`: a decimal digit of any script (full-width １ is 1); none past the BMP, which a
/// `Char` cannot hold.
pub fn decimal(c: char) -> Option<u32> {
    let c = c as u32;
    let i = ND_ZEROS.partition_point(|&z| z <= c).checked_sub(1)?;
    (c - ND_ZEROS[i] < 10).then(|| c - ND_ZEROS[i])
}

/// `String.trim()`.
pub fn trim(s: &str) -> &str {
    s.trim_matches(is_whitespace)
}

/// `String.toDoubleOrNull()` on what a caller has already matched as a plain decimal.
pub fn to_double(s: &str) -> Option<f64> {
    s.parse::<f64>().ok()
}

/// An insertion-ordered map as Kotlin's `LinkedHashMap`, looked up by a scan: one a file can make large is built with [OBuild].
pub type OMap<K, V> = Vec<(K, V)>;

pub fn oget<'a, K: PartialEq + ?Sized, Q: std::borrow::Borrow<K>, V>(m: &'a [(Q, V)], k: &K) -> Option<&'a V> {
    m.iter().find(|(q, _)| q.borrow() == k).map(|(_, v)| v)
}

/// `map[k] = v`: a key there keeps its place.
pub fn oput<K: PartialEq, V>(m: &mut OMap<K, V>, k: K, v: V) {
    match m.iter_mut().find(|(q, _)| *q == k) {
        Some(e) => e.1 = v,
        None => m.push((k, v)),
    }
}

/// An [OMap] being built with its keys hashed: [oput] scans, and a hostile file of 10⁵ keys would cost 10¹⁰ steps where
/// Kotlin's `LinkedHashMap` costs 10⁵.
pub struct OBuild<K, V> {
    map: OMap<K, V>,
    at: std::collections::HashMap<K, usize>,
}

impl<K: Eq + std::hash::Hash + Clone, V> OBuild<K, V> {
    pub fn new() -> Self {
        Self::from(Vec::new())
    }

    /// Over [map] as it is; a key there twice is found where [oget] finds it, first.
    pub fn from(map: OMap<K, V>) -> Self {
        let mut at = std::collections::HashMap::with_capacity(map.len());
        for (i, (k, _)) in map.iter().enumerate() {
            at.entry(k.clone()).or_insert(i);
        }
        OBuild { map, at }
    }

    pub fn get<Q: Eq + std::hash::Hash + ?Sized>(&self, k: &Q) -> Option<&V>
    where
        K: std::borrow::Borrow<Q>,
    {
        self.at.get(k).map(|&i| &self.map[i].1)
    }

    /// [oput].
    pub fn put(&mut self, k: K, v: V) {
        match self.at.get(&k) {
            Some(&i) => self.map[i].1 = v,
            None => self.add(k, v),
        }
    }

    /// `putIfAbsent`: whether [k] was new.
    pub fn put_new(&mut self, k: K, v: V) -> bool {
        if self.at.contains_key(&k) {
            return false;
        }
        self.add(k, v);
        true
    }

    fn add(&mut self, k: K, v: V) {
        self.at.insert(k.clone(), self.map.len());
        self.map.push((k, v));
    }

    pub fn entries(&self) -> &[(K, V)] {
        &self.map
    }

    pub fn done(self) -> OMap<K, V> {
        self.map
    }
}

impl<K: Eq + std::hash::Hash + Clone, V> Default for OBuild<K, V> {
    fn default() -> Self {
        Self::new()
    }
}

/// `a + b` on maps.
pub fn oplus<K: PartialEq + Clone, V: Clone>(a: &[(K, V)], b: &[(K, V)]) -> OMap<K, V> {
    let mut out = a.to_vec();
    for (k, v) in b {
        oput(&mut out, k.clone(), v.clone());
    }
    out
}

/// A Kotlin data class's `==` on a Double property: `Double.compare`, so NaN is NaN and -0.0 is not 0.0.
pub fn same(a: f64, b: f64) -> bool {
    (a.is_nan() && b.is_nan()) || a.to_bits() == b.to_bits()
}

/// Kotlin `coerceAtLeast`.
pub fn at_least(v: f64, least: f64) -> f64 {
    if v < least { least } else { v }
}

/// Kotlin `maxBy`/`maxByOrNull`: the first of the greatest, where Rust's `max_by_key` takes the last.
/// By `>`, not Kotlin's `compareTo`: the same for every key here (ints, and distances of drawn, finite geometry), where a
/// NaN would differ (Kotlin's greatest).
pub fn first_max_by<T, K: PartialOrd>(items: impl IntoIterator<Item = T>, key: impl Fn(&T) -> K) -> Option<T> {
    let mut best: Option<(T, K)> = None;
    for it in items {
        let k = key(&it);
        if best.as_ref().is_none_or(|(_, b)| k > *b) {
            best = Some((it, k));
        }
    }
    best.map(|b| b.0)
}

/// Kotlin `minBy`/`minByOrNull`: the first of the least.
pub fn first_min_by<T, K: PartialOrd>(items: impl IntoIterator<Item = T>, key: impl Fn(&T) -> K) -> Option<T> {
    let mut best: Option<(T, K)> = None;
    for it in items {
        let k = key(&it);
        if best.as_ref().is_none_or(|(_, b)| k < *b) {
            best = Some((it, k));
        }
    }
    best.map(|b| b.0)
}
