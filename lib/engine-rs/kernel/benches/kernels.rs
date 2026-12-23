// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! `cargo bench -p youmo-engine-kernel`: the int8 products on the sentence models' shapes, scalar against each loop
//! this CPU has; then, where the text pack's models are found (`YOUMO_MODELS`, else the Gradle download), whole
//! scores, the same bits on each kernel. Medians of several runs, in microseconds.

use std::hint::black_box;
use std::time::{Duration, Instant};
use youmo_engine::rerank::SentenceModel;
use youmo_engine::rerank::kernel::{MatrixKernel, Scalar};
use youmo_engine_kernel::{Kind, Simd};

fn median(mut f: impl FnMut()) -> f64 {
    f();
    let mut times = Vec::new();
    let start = Instant::now();
    while times.len() < 5 || (start.elapsed() < Duration::from_millis(300) && times.len() < 2000) {
        let t = Instant::now();
        f();
        times.push(t.elapsed().as_secs_f64() * 1e6);
    }
    times.sort_by(f64::total_cmp);
    times[times.len() / 2]
}

/// Which loops this CPU has: what the numbers are of.
fn loops() {
    let (has, not): (Vec<Kind>, Vec<Kind>) = Kind::ALL.into_iter().partition(|k| k.runs());
    let names = |kinds: Vec<Kind>| kinds.into_iter().map(Kind::name).collect::<Vec<_>>().join(" ");
    println!("loops: {}; not on this CPU: {}; the engine's: {}", names(has), names(not), Simd::best().kind().name());
}

fn kernels() -> Vec<(&'static str, &'static dyn MatrixKernel)> {
    let simd = Kind::ALL.into_iter().filter(|&k| k != Kind::Portable && k.runs());
    let simd = simd.map(|k| (k.name(), Simd::of(k) as &dyn MatrixKernel));
    std::iter::once(("scalar", &Scalar as &dyn MatrixKernel)).chain(simd).collect()
}

fn products() {
    // (model, matrix, rows, columns): width 192 for the 4M model, 448 for the 25M one; tok is the vocabulary
    let shapes = [
        ("4M", "qkv", 576, 192),
        ("4M", "proj", 192, 192),
        ("4M", "fc", 768, 192),
        ("4M", "out", 192, 768),
        ("4M", "tok", 8192, 192),
        ("25M", "qkv", 1344, 448),
        ("25M", "proj", 448, 448),
        ("25M", "fc", 1792, 448),
        ("25M", "out", 448, 1792),
        ("25M", "tok", 11855, 448),
    ];
    let names: Vec<&str> = kernels().iter().map(|k| k.0).collect();
    println!("times_many_q8, µs per call (the speed-up over scalar in brackets)");
    println!("{:<5} {:<5} {:>11} {:>3} {}", "model", "", "rows×cols", "m", names.join(" / "));
    let mut seed = 1u32;
    for (model, name, rows, columns) in shapes {
        let q: Vec<u8> = (0..rows * columns)
            .map(|_| {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (seed >> 24) as u8
            })
            .collect();
        let scales = vec![0.01f32; rows];
        for m in if name == "tok" { vec![1, 8, 32] } else { vec![1, 2, 4, 8] } {
            let x: Vec<f32> = (0..m * columns).map(|i| ((i * 7919) % 255) as f32 / 127.0 - 1.0).collect();
            let mut y = vec![0f32; m * rows];
            let times: Vec<f64> = kernels()
                .iter()
                .map(|(_, k)| median(|| k.times_many_q8(&q, &scales, rows, columns, black_box(&x), m, &mut y)))
                .collect();
            let cells: Vec<String> = times.iter().map(|t| format!("{t:.1} ({:.1}×)", times[0] / t)).collect();
            println!("{model:<5} {name:<5} {:>11} {m:>3} {}", format!("{rows}×{columns}"), cells.join(" / "));
        }
    }
}

fn scores() {
    let dir = std::env::var("YOUMO_MODELS").unwrap_or_else(|_| {
        concat!(env!("CARGO_MANIFEST_DIR"), "/../../../.gradle/engine-downloads/sentence-models").into()
    });
    let context: Vec<u16> = "今天下午我们一起去".encode_utf16().collect();
    let readings: Vec<Vec<u16>> =
        ["公园散步", "公元散步", "工员散布", "公园三步", "攻员散部", "公园散布", "公员散步", "公园伞布"]
            .iter()
            .map(|s| s.encode_utf16().collect())
            .collect();
    for file in ["sentence-model.safetensors", "sentence-model-large.safetensors"] {
        let Ok(bytes) = std::fs::read(format!("{dir}/{file}")) else {
            println!("{file}: not found in {dir}, set YOUMO_MODELS");
            continue;
        };
        let mut expected = None;
        let times: Vec<String> = kernels()
            .iter()
            .map(|(name, k)| {
                let model = SentenceModel::load_with(&bytes, false, *k).expect("a sentence model");
                let bits: Vec<u32> =
                    model.scorer(false).score(&context, &readings, false).iter().map(|s| s.to_bits()).collect();
                assert_eq!(expected.get_or_insert_with(|| bits.clone()), &bits, "{file}: {name}'s scores differ");
                let t = median(|| {
                    black_box(model.scorer(false).score(&context, &readings, false));
                });
                format!("{name} {:.2} ms", t / 1000.0)
            })
            .collect();
        println!("{file}: 8 readings after a 9-character context, fresh scorer: {}", times.join(" / "));
    }
}

fn main() {
    loops();
    products();
    scores();
}
