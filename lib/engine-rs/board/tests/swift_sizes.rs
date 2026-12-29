// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Swift's own copies of the candidates' reading sizes are bar_layout's.

use youmo_board::bar_layout::{HINT_FLOOR_SP, READING_LINE, READING_SCALE};

#[test]
fn swift_has_the_same_reading_sizes() {
    let face = include_str!("../../../../ios/Keyboard/CandidateFace.swift");
    for (name, v) in [("readingScale", READING_SCALE), ("readingLine", READING_LINE), ("hintFloor", HINT_FLOOR_SP)] {
        assert!(face.contains(&format!("{name}: CGFloat = {v}")), "{name}");
    }
}
