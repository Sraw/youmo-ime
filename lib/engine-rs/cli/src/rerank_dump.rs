// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! `rerank-dump <model.safetensors> <large.safetensors|-> <inputs>`: the sentence reranker over a real model, a
//! line per key, to compare with the Kotlin reranker's lines byte for byte. An input line is the text before, then
//! each reading with the decoder's score as its float's bits in hex, tab-separated. An output line is the model's
//! scores of the readings (absolute, then relative; float bits), the reranker's pick, and the gated pickers' over
//! the large model (full pinyin's gate, then the nine keys'); a last line counts the gates' escalations. One scorer,
//! reranker and gate each for the whole list, as in a session.

use std::io::Write;
use youmo_engine::rerank::reranker::{GatedPicker, LIMIT, Reranker, SentencePicker, WEIGHT};
use youmo_engine::rerank::{Scorer, SentenceModel};
use youmo_engine::text::{Text, u16s};

fn map(path: &str) -> std::io::Result<memmap2::Mmap> {
    let file = std::fs::File::open(path)?;
    // SAFETY: the file is read only, and nothing here writes it while it is mapped.
    unsafe { memmap2::Mmap::map(&file) }
}

fn bits(scores: &[f32]) -> String {
    scores.iter().map(|s| format!("{:08x}", s.to_bits())).collect::<Vec<_>>().join(",")
}

pub fn run(args: &[String], out: &mut impl Write) -> Result<(), Box<dyn std::error::Error>> {
    let small_map = map(&args[2])?;
    let large_map = if args[3] == "-" { None } else { Some(map(&args[3])?) };
    let small = SentenceModel::load(&small_map, false)?;
    let large = large_map.as_ref().map(|m| SentenceModel::load(m, false)).transpose()?;
    let mut scorer: Scorer = small.scorer(false);
    let mut reranker = Reranker::new(&small, WEIGHT, LIMIT);
    let gate = |nine| {
        GatedPicker::of(
            Reranker::new(&small, WEIGHT, LIMIT),
            large.as_ref().map(|l| Reranker::new(l, WEIGHT, LIMIT)),
            nine,
        )
    };
    let (mut full, mut nine) = (gate(false), gate(true));
    for line in std::fs::read_to_string(&args[4])?.lines().filter(|l| !l.is_empty()) {
        let fields: Vec<&str> = line.split('\t').collect();
        // a context, then each reading with its score: otherwise the readings and scores do not pair
        if fields.len() < 3 || fields.len() % 2 == 0 {
            return Err(format!("not a context then readings and scores: {line:?}").into());
        }
        let context = u16s(fields[0]);
        let readings: Vec<Text> = fields[1..].iter().step_by(2).map(|r| u16s(r)).collect();
        let scores = fields[2..]
            .iter()
            .step_by(2)
            .map(|s| u32::from_str_radix(s, 16).map(f32::from_bits))
            .collect::<Result<Vec<_>, _>>()?;
        let absolute = scorer.score(&context, &readings, false);
        let relative = scorer.score(&context, &readings, true);
        let pick = reranker.pick(&context, &readings, &scores);
        let (f, n) = (full.pick(&context, &readings, &scores), nine.pick(&context, &readings, &scores));
        writeln!(out, "{}\t{}\t{pick}\t{f}\t{n}", bits(&absolute), bits(&relative))?;
    }
    writeln!(out, "escalations\t{}\t{}", full.escalations(), nine.escalations())?;
    out.flush()?;
    Ok(())
}
