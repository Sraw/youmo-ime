// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Candidates as lines, the format ime-eval's `decode-dump` writes for the Kotlin decoder: the two engines'
//! outputs compare byte for byte (`parity/`, specs/rust-engine.md).

use crate::lattice::Decoding;
use std::fmt::Write;

fn joined<T: ToString>(values: &[T]) -> String {
    values.iter().map(T::to_string).collect::<Vec<_>>().join(",")
}

/// `#input`, then a line per sentence (`S`) and per first word (`W`); scores as their float bits.
pub fn write(out: &mut String, input: &str, decoding: &Decoding) {
    // writing to a String does not fail
    let _ = writeln!(out, "#{input}");
    for (i, c) in decoding.sentences.iter().enumerate() {
        let _ =
            writeln!(out, "S\t{i}\t{}\t{:08x}\t{}\t{}", c.text, c.score.to_bits(), joined(&c.words), joined(&c.ends));
    }
    for (i, c) in decoding.words.iter().enumerate() {
        let _ = writeln!(out, "W\t{i}\t{}\t{}\t{:08x}\t{}", c.text, c.end, c.score.to_bits(), joined(&c.words));
    }
}
