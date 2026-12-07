// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! `NativeMatrixKernelTest` for the Rust kernel: every loop the CPU has gives the scalar kernel's bits.

use youmo_engine::rerank::kernel::{MatrixKernel, Scalar};
use youmo_engine_kernel::{Kind, Neon, has_dotprod};

/// SplitMix64: the same numbers on every run and machine.
struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    fn byte(&mut self) -> u8 {
        self.next() as u8
    }

    /// Uniform in [0, 1).
    fn float(&mut self) -> f32 {
        (self.next() >> 40) as f32 / (1u64 << 24) as f32
    }

    /// Roughly normal: the sum of four uniforms, centred.
    fn gaussian(&mut self) -> f32 {
        (self.float() + self.float() + self.float() + self.float() - 2.0) * 1.7
    }
}

fn kernels() -> Vec<&'static Neon> {
    let mut all = vec![Neon::of(Kind::Portable)];
    if cfg!(target_arch = "aarch64") {
        all.push(Neon::of(Kind::Mlal));
        if has_dotprod() {
            all.push(Neon::of(Kind::Sdot));
        }
    }
    all
}

// a machine without SDOT (or not arm64) passes every test here on fewer loops: said, and refused where it must not
#[test]
fn the_kernels_tested_are_those_this_cpu_has() {
    let kinds: Vec<Kind> = kernels().iter().map(|k| k.kind()).collect();
    eprintln!("kernels tested: {kinds:?}");
    if std::env::var("YOUMO_EXPECT_SDOT").as_deref() == Ok("1") {
        assert!(kinds.contains(&Kind::Sdot), "YOUMO_EXPECT_SDOT=1 but only {kinds:?}");
    }
}

/// To the bit; a NaN only as a NaN, its payload being the hardware's.
fn assert_bits(what: &str, expected: &[f32], actual: &[f32]) {
    for (k, (e, a)) in expected.iter().zip(actual).enumerate() {
        if !(e.is_nan() && a.is_nan()) {
            assert_eq!(e.to_bits(), a.to_bits(), "{what} [{k}]: {e} against {a}");
        }
    }
}

/// Activations of every shape the int8 loops and quantize meet, one vector after another.
fn activations(random: &mut Random, kind: usize, columns: usize, m: usize) -> Vec<f32> {
    (0..m * columns)
        .map(|i| {
            let c = i % columns;
            let g = random.gaussian();
            match kind {
                0 => g,
                // all at one magnitude, so all ±127: MLAL's largest int16 sums
                1 => {
                    if (c + i / columns).is_multiple_of(2) {
                        -3.0
                    } else {
                        3.0
                    }
                }
                2 => 0.0,
                3 => g * 1e30,
                4 => g * 1e-30,
                // subnormals beside zeros: 127 / max is infinite and 0 × ∞ a NaN, which quantize makes 0
                5 => {
                    if c.is_multiple_of(3) {
                        0.0
                    } else {
                        f32::from_bits(1) * (1 + c % 5) as f32
                    }
                }
                6 => {
                    if c == 0 {
                        f32::MAX
                    } else {
                        g
                    }
                }
                _ => {
                    if c.is_multiple_of(2) {
                        -f32::MAX
                    } else {
                        g
                    }
                }
            }
        })
        .collect()
}

fn weights(random: &mut Random, kind: usize, rows: usize, columns: usize) -> Vec<u8> {
    (0..rows * columns)
        .map(|i| {
            let c = i % columns;
            match kind {
                0 => random.byte(),
                1 => 0x80,
                2 => {
                    if c.is_multiple_of(2) {
                        0x80
                    } else {
                        0x7f
                    }
                }
                _ => {
                    if c.is_multiple_of(3) {
                        0x80
                    } else {
                        random.byte()
                    }
                }
            }
        })
        .collect()
}

// 16s for SDOT, the rest for its fallbacks and the loops' tails; then the sentence models' own
const SHAPES: [(usize, usize); 12] = [
    (5, 16),
    (64, 448),
    (3, 1792),
    (7, 13),
    (9, 1027),
    (4, 33),
    (1, 1),
    (0, 8),
    (3, 0),
    (576, 192),
    (192, 768),
    (2, 7),
];

#[test]
fn int8_products_are_the_scalar_bits_on_every_kernel() {
    let mut random = Random(1);
    for kernel in kernels() {
        for m in 1..=7 {
            for (rows, columns) in SHAPES {
                for kind in 0..8 {
                    let q = weights(&mut random, (m + kind) % 4, rows, columns);
                    let scales: Vec<f32> = (0..rows).map(|_| (random.float() - 0.5) / 16.0).collect();
                    let x = activations(&mut random, kind, columns, m);
                    let mut expected = vec![0f32; m * rows];
                    Scalar.times_many_q8(&q, &scales, rows, columns, &x, m, &mut expected);
                    let mut actual = vec![0f32; m * rows];
                    kernel.times_many_q8(&q, &scales, rows, columns, &x, m, &mut actual);
                    let what = format!("{:?} {rows} × {columns} m {m} activations {kind}", kernel.kind());
                    assert_bits(&what, &expected, &actual);
                }
            }
        }
    }
}

#[test]
fn minus_128_activations_are_summed_exactly_on_every_kernel() {
    // quantize never gives -128; a -128 × -128 pair would overflow MLAL's int16, so those go to the portable loop
    let mut random = Random(2);
    for kernel in kernels() {
        for m in 1..=7 {
            for (rows, columns) in [(5, 16), (9, 448), (4, 33), (6, 1027), (3, 1792)] {
                let q: Vec<u8> = (0..rows * columns).map(|i| if i % 4 == 0 { 0x80 } else { random.byte() }).collect();
                let xq: Vec<i8> =
                    (0..m * columns).map(|i| if i % 2 == 0 { i8::MIN } else { random.byte() as i8 }).collect();
                let expected: Vec<i32> = (0..m * rows)
                    .map(|k| {
                        let (v, r) = (k / rows, k % rows);
                        (0..columns).map(|i| q[r * columns + i] as i8 as i32 * xq[v * columns + i] as i32).sum()
                    })
                    .collect();
                let mut actual = vec![0; m * rows];
                kernel.dots_q8(&q, columns, &xq, m, rows, &mut actual);
                assert_eq!(expected, actual, "{:?} {rows} × {columns} m {m}", kernel.kind());
            }
        }
    }
}

// the loop dots_q8 ran for [columns] and [m] vectors on random values, a -128 activation first if [minus_128]; each
// call its own numbers
fn ran(kernel: &Neon, seed: u64, columns: usize, m: usize, minus_128: bool) -> Kind {
    let mut random = Random(seed);
    let q: Vec<u8> = (0..3 * columns).map(|_| random.byte()).collect();
    let xq: Vec<i8> = (0..m * columns)
        .map(|i| if minus_128 && i == 0 { i8::MIN } else { ((random.next() % 255) as i32 - 127) as i8 })
        .collect();
    kernel.dots_q8(&q, columns, &xq, m, 3, &mut vec![0; m * 3])
}

// the sums are the same on every loop: a dispatch gone wrong (all portable) shows here, not in the bits
#[test]
fn each_kernel_runs_where_the_table_says() {
    use Kind::{Mlal, Portable, Sdot};
    // (the kernel chosen, columns, vectors, a -128 among them, the loop that runs, why)
    let table = [
        (Sdot, 448, 1, false, Sdot, "16s: SDOT, one vector too"),
        (Sdot, 448, 3, false, Sdot, "16s: SDOT for several"),
        (Sdot, 448, 3, true, Sdot, "SDOT's int32 sums take -128"),
        (Sdot, 33, 1, false, Portable, "not 16s, one vector: MLAL is slower than the portable loop"),
        (Sdot, 33, 2, false, Mlal, "not 16s, several vectors: MLAL"),
        (Sdot, 33, 2, true, Portable, "a -128 would overflow MLAL's int16"),
        (Mlal, 448, 1, false, Portable, "one vector: the portable loop"),
        (Mlal, 448, 2, false, Mlal, "several: MLAL, 16s or not"),
        (Mlal, 33, 7, false, Mlal, "several, not 16s"),
        (Mlal, 448, 3, true, Portable, "-128"),
        (Portable, 448, 1, false, Portable, "the portable loop whatever the shape"),
        (Portable, 448, 3, false, Portable, "several vectors"),
        (Portable, 33, 2, false, Portable, "not 16s"),
    ];
    let have: Vec<Kind> = kernels().iter().map(|k| k.kind()).collect();
    let failed: Vec<String> = table
        .iter()
        .enumerate()
        .filter(|(_, row)| have.contains(&row.0))
        .filter_map(|(seed, &(kind, columns, m, minus_128, expected, why))| {
            let got = ran(Neon::of(kind), seed as u64, columns, m, minus_128);
            (got != expected).then(|| format!("{kind:?} {columns} × {m}: {got:?}, not {expected:?} ({why})"))
        })
        .collect();
    assert!(failed.is_empty(), "{failed:#?}");
}

#[test]
fn float_products_are_the_scalar_bits() {
    let mut random = Random(4);
    for kernel in kernels() {
        for m in 1..=5 {
            for (rows, columns) in SHAPES {
                for special in [false, true] {
                    let q: Vec<u8> = (0..rows * columns).map(|_| random.byte()).collect();
                    let scales: Vec<f32> = (0..rows).map(|_| (random.float() - 0.5) / 16.0).collect();
                    let x: Vec<f32> = (0..m * columns)
                        .map(|i| match (special, i % 11) {
                            (true, 0) => f32::NAN,
                            (true, 3) => f32::INFINITY,
                            (true, 5) => -0.0,
                            (true, 7) => f32::from_bits(3),
                            (true, 9) => 3e38,
                            _ => random.gaussian(),
                        })
                        .collect();
                    let mut expected = vec![0f32; m * rows];
                    Scalar.times_many(&q, &scales, rows, columns, &x, m, &mut expected);
                    let mut actual = vec![0f32; m * rows];
                    kernel.times_many(&q, &scales, rows, columns, &x, m, &mut actual);
                    let what = format!("{:?} float {rows} × {columns} m {m} special {special}", kernel.kind());
                    assert_bits(&what, &expected, &actual);
                    let mut one = vec![0f32; rows];
                    kernel.times(&q, &scales, rows, columns, &x[..columns], &mut one);
                    assert_bits(&what, &expected[..rows], &one);
                }
            }
        }
    }
}

#[test]
fn sdot_only_where_the_cpu_has_it() {
    assert_eq!(Neon::best().kind(), Neon::of(Kind::Sdot).kind());
    let expected = match (cfg!(target_arch = "aarch64"), has_dotprod()) {
        (false, _) => [Kind::Portable; 3],
        (true, true) => [Kind::Sdot, Kind::Mlal, Kind::Portable],
        (true, false) => [Kind::Mlal, Kind::Mlal, Kind::Portable],
    };
    let got = [Kind::Sdot, Kind::Mlal, Kind::Portable].map(|k| Neon::of(k).kind());
    assert_eq!(expected, got);
}

// contract: the parity fixture's models, which Kotlin's engine scores with the scalar kernel's bits
#[test]
fn the_parity_models_score_the_same_on_every_kernel() {
    let context: Vec<u16> = "今天我们".encode_utf16().collect();
    let readings: Vec<Vec<u16>> =
        ["一起去公园", "一气去公元", "以前"].iter().map(|s| s.encode_utf16().collect()).collect();
    // widths 12 and 16: the scalar loop's tail, and SDOT's 16s
    for file in ["sentence-model.safetensors", "sentence-model-large.safetensors"] {
        let path = format!("{}/../parity/engine-ops/files/engine/{file}", env!("CARGO_MANIFEST_DIR"));
        let bytes = std::fs::read(&path).expect("the parity model");
        let score = |kernel: &'static dyn MatrixKernel| {
            let model = youmo_engine::rerank::SentenceModel::load_with(&bytes, false, kernel).expect("a model");
            model.scorer(false).score(&context, &readings, false)
        };
        let expected = score(&Scalar);
        for kernel in kernels() {
            assert_bits(&format!("{file} {:?}", kernel.kind()), &expected, &score(kernel));
        }
    }
}

// sizes whose product wraps on any pointer width: refused before a loop reads past the slices
#[test]
fn sizes_past_usize_are_refused_not_read() {
    const WRAPS: usize = usize::MAX / 2 + 1;
    type Call = fn(&Neon);
    let rows: [(&str, Call); 2] = [
        ("the int8 products", |k| {
            k.dots_q8(&[0; 16], 2, &[0; 16], 1, WRAPS, &mut [0; 16]);
        }),
        ("the float products", |k| k.times_many(&[0; 16], &[1.0; 16], WRAPS, 2, &[0.0; 16], 1, &mut [0.0; 16])),
    ];
    let failed: Vec<String> = rows
        .iter()
        .filter_map(|(why, call)| {
            let caught = std::panic::catch_unwind(|| call(Neon::of(Kind::Portable))).err();
            let message = caught.and_then(|p| {
                p.downcast_ref::<String>().cloned().or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string()))
            });
            (!message.as_deref().is_some_and(|m| m.contains("a matrix's size"))).then(|| format!("{why}: {message:?}"))
        })
        .collect();
    assert!(failed.is_empty(), "{failed:?}");
}
