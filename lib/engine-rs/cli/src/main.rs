// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! `youmo-engine`: the Rust engine run from the command line, to compare it with the Kotlin one.
//!
//! - `dump <pinyin.data> <inputs> [--no-typos]`: each input line decoded from scratch, in the format of
//!   ime-eval's `decode-dump`, so the two outputs compare byte for byte.
//! - `bench <pinyin.data> <inputs> [rounds]`: decode times, whole inputs and every key prefix.
//! - `english-dump <english.data> <script>`: an English script read, in the format of ime-eval's `english-dump`.
//! - `english-bench <english.data> <script> [rounds]`: the same script's reads timed.

use std::io::{BufWriter, Write};
use std::process::ExitCode;
use std::time::Instant;
use youmo_engine::data::{ModelScorer, NO_WORD};
use youmo_engine::english::EnglishData;
use youmo_engine::lattice::{Decoder, DecoderParts};
use youmo_engine::{PinyinData, PinyinSegmenter, Segmenter};

fn usage() -> ExitCode {
    eprintln!(
        "usage: youmo-engine dump <pinyin.data> <inputs> [--no-typos]\n       youmo-engine bench <pinyin.data> <inputs> [rounds]\n       youmo-engine english-dump <english.data> <script>\n       youmo-engine english-bench <english.data> <script> [rounds]"
    );
    ExitCode::from(2)
}

fn stats(out: &mut impl Write, name: &str, ns: &mut [u64]) -> std::io::Result<()> {
    ns.sort_unstable();
    let n = ns.len().max(1);
    let sum: u64 = ns.iter().sum();
    let pct = |p: f64| ns.get(((p * n as f64) as usize).min(n - 1)).copied().unwrap_or(0) as f64 / 1000.0;
    writeln!(
        out,
        "{name}\tcalls={}\tmean_us={:.1}\tp50_us={:.1}\tp95_us={:.1}\tp99_us={:.1}\tmax_us={:.1}",
        ns.len(),
        sum as f64 / n as f64 / 1000.0,
        pct(0.5),
        pct(0.95),
        pct(0.99),
        ns.last().copied().unwrap_or(0) as f64 / 1000.0
    )
}

fn run(args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    let (mode, data_path, inputs_path) = (&args[1], &args[2], &args[3]);
    if mode.starts_with("english-") {
        return english(args);
    }
    let inputs: Vec<String> = std::fs::read_to_string(inputs_path)?
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(String::from)
        .collect();
    let started = Instant::now();
    let file = std::fs::File::open(data_path)?;
    // SAFETY: the file is read only, and nothing here writes it while it is mapped.
    let map = unsafe { memmap2::Mmap::map(&file)? };
    let data = PinyinData::open(&map, false)?;
    let opened = started.elapsed();
    let typos = !args.iter().skip(4).any(|a| a == "--no-typos");
    let segmenter = PinyinSegmenter::with_typos(typos);
    let scorer = ModelScorer(&data.model);
    let mut decoder = Decoder::new(DecoderParts::new(&data.dictionary, &data.vocabulary, &scorer));
    let mut out = BufWriter::new(std::io::stdout().lock());
    match mode.as_str() {
        "dump" => {
            let inputs: Vec<&str> = inputs.iter().map(String::as_str).collect();
            let mut lines = String::new();
            youmo_engine::dump::run(&data, &inputs, typos, &mut lines);
            out.write_all(lines.as_bytes())?;
        }
        "bench" => {
            let rounds: usize = args.get(4).map(|r| r.parse()).transpose()?.unwrap_or(5);
            writeln!(out, "open_ms\t{:.1}", opened.as_secs_f64() * 1000.0)?;
            let (mut whole, mut keys) = (Vec::new(), Vec::new());
            for round in 0..=rounds {
                for s in &inputs {
                    let a = Instant::now();
                    decoder.decode(&segmenter.segment(s), NO_WORD, NO_WORD);
                    if round > 0 {
                        whole.push(a.elapsed().as_nanos() as u64);
                    }
                    for n in 1..=s.len() {
                        let a = Instant::now();
                        decoder.decode(&segmenter.segment(&s[..n]), NO_WORD, NO_WORD);
                        if round > 0 {
                            keys.push(a.elapsed().as_nanos() as u64);
                        }
                    }
                }
            }
            stats(&mut out, "whole", &mut whole)?;
            stats(&mut out, "keys", &mut keys)?;
        }
        _ => return Err(format!("no mode {mode}").into()),
    }
    out.flush()?;
    Ok(())
}

// a script's lines as they are: a trailing space in the text before a word is part of it
fn english(args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    let (mode, data_path, script_path) = (&args[1], &args[2], &args[3]);
    let script = std::fs::read_to_string(script_path)?;
    let lines: Vec<&str> = script.lines().collect();
    let started = Instant::now();
    let file = std::fs::File::open(data_path)?;
    // SAFETY: the file is read only, and nothing here writes it while it is mapped.
    let map = unsafe { memmap2::Mmap::map(&file)? };
    let data = EnglishData::open(&map, false)?;
    let opened = started.elapsed();
    let mut out = BufWriter::new(std::io::stdout().lock());
    match mode.as_str() {
        "english-dump" => {
            let mut text = String::new();
            youmo_engine::english::dump::run(&data, &lines, &mut text);
            out.write_all(text.as_bytes())?;
        }
        "english-bench" => {
            let rounds: usize = args.get(4).map(|r| r.parse()).transpose()?.unwrap_or(5);
            writeln!(out, "open_ms\t{:.1}", opened.as_secs_f64() * 1000.0)?;
            let mut ns = Vec::new();
            for round in 0..=rounds {
                let a = Instant::now();
                youmo_engine::english::dump::run(&data, &lines, &mut String::new());
                if round > 0 {
                    ns.push(a.elapsed().as_nanos() as u64);
                }
            }
            stats(&mut out, "script", &mut ns)?;
        }
        _ => return Err(format!("no mode {mode}").into()),
    }
    out.flush()?;
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 4 {
        return usage();
    }
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("youmo-engine: {e}");
            ExitCode::FAILURE
        }
    }
}
