// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The JVM's charsets as word lists are read (`parity/user-imports/charsets.tsv`, recorded by ime-eval's
//! CharsetParityTest): UTF-8, GB18030, UTF-16LE and BE decoded leniently and strictly over every one- and two-byte
//! sequence, three- and four-byte ones of telling bytes, GB18030's four-byte codes and random ones, and a strict
//! reader's lines up to a NUL or a malformed sequence about its buffers' ends, held to the Rust decoders.

use std::fmt::Write;
use std::path::PathBuf;
use youmo_engine::text::charset::{Charset, StrictLines, StrictReader};

const CHARSETS: [Charset; 4] = [Charset::Utf8, Charset::Gb18030, Charset::Utf16Le, Charset::Utf16Be];

const TELLING: [u8; 35] = [
    0x00, 0x0A, 0x0D, 0x2F, 0x30, 0x39, 0x3A, 0x40, 0x41, 0x7E, 0x7F, 0x80, 0x81, 0x84, 0x85, 0x8F, 0x90, 0x9F, 0xA0,
    0xBF, 0xC0, 0xC2, 0xD8, 0xDC, 0xDF, 0xE0, 0xE3, 0xE4, 0xED, 0xEF, 0xF0, 0xF4, 0xF5, 0xFE, 0xFF,
];

/// kotlin.random.Random(seed): XorWowRandom.
struct KotlinRandom {
    x: i32,
    y: i32,
    z: i32,
    w: i32,
    v: i32,
    addend: i32,
}

impl KotlinRandom {
    fn new(seed: i32) -> Self {
        let seed2 = seed >> 31;
        let mut r = KotlinRandom {
            x: seed,
            y: seed2,
            z: 0,
            w: 0,
            v: !seed,
            addend: (seed << 10) ^ ((seed2 as u32) >> 4) as i32,
        };
        for _ in 0..64 {
            r.next();
        }
        r
    }

    fn next(&mut self) -> i32 {
        let mut t = self.x;
        t ^= ((t as u32) >> 2) as i32;
        self.x = self.y;
        self.y = self.z;
        self.z = self.w;
        let v0 = self.v;
        self.w = v0;
        t = (t ^ (t << 1)) ^ v0 ^ (v0 << 4);
        self.v = t;
        self.addend = self.addend.wrapping_add(362437);
        t.wrapping_add(self.addend)
    }

    fn next_int(&mut self, n: i32) -> i32 {
        if n & -n == n {
            let bits = 31 - n.leading_zeros() as i32;
            if bits == 0 {
                self.next();
                return 0;
            }
            return ((self.next() as u32) >> (32 - bits)) as i32;
        }
        loop {
            let bits = ((self.next() as u32) >> 1) as i32;
            let v = bits % n;
            if bits.wrapping_sub(v).wrapping_add(n - 1) >= 0 {
                return v;
            }
        }
    }

    fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.next_int(items.len() as i32) as usize]
    }
}

fn java_hash(s: &str) -> i32 {
    s.encode_utf16().fold(0i32, |h, c| h.wrapping_mul(31).wrapping_add(c as i32))
}

/// java.util.zip.CRC32, a byte at a time.
struct Crc(u32, [u32; 256]);

impl Crc {
    fn new() -> Self {
        let table = std::array::from_fn(|i| {
            (0..8).fold(i as u32, |c, _| if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 })
        });
        Crc(!0, table)
    }

    fn byte(&mut self, b: u32) {
        self.0 = self.1[((self.0 ^ b) & 0xFF) as usize] ^ (self.0 >> 8);
    }

    fn put(&mut self, s: &[u16]) {
        self.byte(s.len() as u32);
        self.byte(s.len() as u32 >> 8);
        for &c in s {
            self.byte(c as u32);
            self.byte(c as u32 >> 8);
        }
    }

    fn value(&self) -> u32 {
        !self.0
    }
}

struct Sums {
    lenient: Crc,
    strict: Crc,
    count: u32,
    refused: u32,
}

impl Sums {
    fn add(&mut self, cs: Charset, b: &[u8]) {
        self.count += 1;
        self.lenient.put(&cs.decode(b));
        match cs.decode_strict(b) {
            Some(s) => self.strict.put(&s),
            None => {
                self.refused += 1;
                self.strict.put(&[0xFFFF, 0xFFFF]);
            }
        }
    }
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len() / 2).map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).unwrap()).collect()
}

fn units(s: &[u16]) -> String {
    s.iter().map(|c| format!("{c:04x}")).collect::<Vec<_>>().join(" ")
}

fn random_bytes(r: &mut KotlinRandom) -> Vec<u8> {
    let n = 1 + r.next_int(12);
    (0..n).map(|_| if r.next_int(3) == 0 { r.next_int(256) as u8 } else { *r.pick(&TELLING) }).collect()
}

fn named(name: &str) -> Charset {
    CHARSETS.into_iter().find(|c| c.name() == name).unwrap()
}

fn fillers(cs: Charset) -> &'static [&'static str] {
    match cs {
        Charset::Utf8 => &["61", "c3a9", "e4b8ad", "f09f9880"],
        Charset::Gb18030 => &["61", "b0a1", "8130a830", "9030b032"],
        Charset::Utf16Le => &["6100", "2d4e", "3dd800de"],
        Charset::Utf16Be => &["0061", "4e2d", "d83dde00"],
    }
}

fn bad(cs: Charset) -> &'static [&'static str] {
    match cs {
        Charset::Utf8 => &["ff", "c341", "e441", "e4b841", "f041", "f09f9841", "eda080", "e4b8"],
        Charset::Gb18030 => &["80", "817f", "8100", "8130414141", "85308130", "e3339a30", "813a", "81"],
        Charset::Utf16Le => &["00dc", "00d84100", "00d800d8", "41"],
        Charset::Utf16Be => &["dc00", "d8000041", "d800d800", "41"],
    }
}

fn windows() -> Vec<String> {
    let mut out = Vec::new();
    let mut r = KotlinRandom::new(20261202);
    for cs in CHARSETS {
        let name = cs.name();
        for b in bad(cs) {
            for at in [65534, 65535, 65536, 65537, 131071, 131072, 131073] {
                let n = 1 + r.next_int(3);
                let mix = (0..n).map(|_| *r.pick(fillers(cs))).collect::<Vec<_>>().join(",");
                let nul = if at > 100000 { 70000 + r.next_int(3) } else { 5 };
                out.push(format!("{name}\t{mix}\t{nul}\t{at}\t{b}"));
            }
        }
        for _ in 0..12 {
            let f = r.pick(fillers(cs));
            let nul = r.next_int(200000);
            let at = r.next_int(200000);
            let b = r.pick(bad(cs));
            out.push(format!("{name}\t{f}\t{nul}\t{at}\t{b}"));
        }
        out.push(format!("{name}\t{}\t300000\t200000\t", fillers(cs)[0]));
    }
    out
}

fn window_bytes(spec: &str) -> Vec<u8> {
    let f: Vec<&str> = spec.split('\t').collect();
    let cs = named(f[0]);
    let fillers: Vec<Vec<u8>> = f[1].split(',').map(unhex).collect();
    let nul: usize = f[2].parse().unwrap();
    let bad: usize = f[3].parse().unwrap();
    let ascii = |c: u8| match cs {
        Charset::Utf16Le => vec![c, 0],
        Charset::Utf16Be => vec![0, c],
        _ => vec![c],
    };
    let mut out = Vec::new();
    let (mut chars, mut i) = (0, 0);
    while chars < bad {
        let unit = if chars == nul {
            ascii(0)
        } else if chars % 40 == 39 {
            ascii(b'\n')
        } else {
            i += 1;
            fillers[(i - 1) % fillers.len()].clone()
        };
        chars += cs.decode(&unit).len();
        out.extend(unit);
    }
    out.extend(unhex(f[4]));
    for _ in 0..20 {
        out.extend(ascii(b'b'));
    }
    out
}

fn window(spec: &str) -> String {
    let cs = named(spec.split('\t').next().unwrap());
    let bytes = window_bytes(spec);
    let mut input: &[u8] = &bytes;
    let mut lines = StrictLines::new(StrictReader::new(&mut input, cs), usize::MAX);
    let mut n = 0;
    loop {
        match lines.next_line() {
            Ok(None) => return format!("clean@{n}"),
            Ok(Some(line)) => {
                n += 1;
                if line.contains(&0) {
                    return format!("binary@{n}");
                }
            }
            Err(_) => return format!("error@{n}"),
        }
    }
}

fn dump() -> String {
    let mut out = String::new();
    for cs in CHARSETS {
        let mut sums = |name: &str, each: &mut dyn FnMut(&mut Sums)| {
            let mut s = Sums { lenient: Crc::new(), strict: Crc::new(), count: 0, refused: 0 };
            each(&mut s);
            writeln!(
                out,
                "S\t{}\t{name}\t{}\t{}\t{:x}\t{:x}",
                cs.name(),
                s.count,
                s.refused,
                s.lenient.value(),
                s.strict.value()
            )
            .unwrap();
        };
        sums("one", &mut |s| (0..=255u8).for_each(|a| s.add(cs, &[a])));
        sums("two", &mut |s| {
            for a in 0..=255u8 {
                for b in 0..=255u8 {
                    s.add(cs, &[a, b]);
                }
            }
        });
        sums("three", &mut |s| {
            for a in 0..=255u8 {
                for b in TELLING {
                    for c in TELLING {
                        s.add(cs, &[a, b, c]);
                    }
                }
            }
        });
        sums("four", &mut |s| {
            for a in TELLING {
                for b in TELLING {
                    for c in TELLING {
                        for d in TELLING {
                            s.add(cs, &[a, b, c, d]);
                        }
                    }
                }
            }
        });
        if cs == Charset::Gb18030 {
            sums("gb-four", &mut |s| {
                for a in 0x81..=0xFEu8 {
                    for b in 0x30..=0x39u8 {
                        for c in 0x81..=0xFEu8 {
                            for d in 0x30..=0x39u8 {
                                s.add(cs, &[a, b, c, d, 0x41]);
                            }
                        }
                    }
                }
            });
        }
        let mut r = KotlinRandom::new(java_hash(cs.name()));
        sums("random", &mut |s| {
            for _ in 0..20000 {
                s.add(cs, &random_bytes(&mut r));
            }
        });
        for _ in 0..150 {
            let b = random_bytes(&mut r);
            let strict = cs.decode_strict(&b).map_or("!".to_string(), |s| units(&s));
            writeln!(out, "D\t{}\t{}\t{}\t{strict}", cs.name(), hex(&b), units(&cs.decode(&b))).unwrap();
        }
    }
    for spec in windows() {
        writeln!(out, "W\t{spec}\t{}", window(&spec)).unwrap();
    }
    out
}

#[test]
fn charsets_decode_as_the_jvm() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../parity/user-imports/charsets.tsv");
    let expected = std::fs::read_to_string(path).unwrap();
    let actual = dump();
    for (i, (e, a)) in expected.lines().zip(actual.lines()).enumerate() {
        assert_eq!(e, a, "charsets.tsv line {}", i + 1);
    }
    assert_eq!(expected.lines().count(), actual.lines().count());
}
