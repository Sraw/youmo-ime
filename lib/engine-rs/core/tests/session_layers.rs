// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The sessions that wrap another pass its answers on by hand, and `Session`'s defaults say "none" where one forgets.

/// Each layer, its file, and what it leaves to the default on purpose. 单 and 笔画筛选's own calls (`unfilter_rest`,
/// `unseen`, `pick_kept`, `tapped`) stop at the filter, which is outside the others.
const LAYERS: [(&str, &str, &[&str]); 7] = [
    ("Session for GlideSession<", include_str!("../src/glide/session.rs"), &["unfilter_rest", "pick_kept", "tapped"]),
    (
        "Session for StrokeLookup<",
        include_str!("../src/stroke/lookup.rs"),
        // it reads strokes, not the keys: no 顶字, no digit picks, no aux code by key
        &[
            "tops",
            "takes_every_character",
            "picks_by_digit",
            "written_after",
            "typed_reading",
            "unfilter_rest",
            "unseen",
            "pick_kept",
            "tapped",
        ],
    ),
    (
        "Session for InkOver<",
        include_str!("../src/handwriting/ink_over.rs"),
        &["typed_reading", "aux_by_key", "unfilter_rest", "unseen", "pick_kept", "tapped"],
    ),
    (
        "Session for StrokeFilterSession<",
        include_str!("../src/stroke/filter_session.rs"),
        &["tops", "typed_reading", "aux_by_key", "pick_kept", "tapped"],
    ),
    (
        "Session for MadeOnUse<",
        include_str!("../src/runtime/factory.rs"),
        &[
            "takes_every_character",
            "picks_by_digit",
            "written_after",
            "typed_reading",
            "codes_over",
            "aux_by_key",
            "block_scope",
            "unfilter_rest",
            "unseen",
            "pick_kept",
            "tapped",
        ],
    ),
    ("Session for Lent<", include_str!("../src/runtime/factory.rs"), &["unfilter_rest", "tapped"]),
    ("Session for Box<dyn EngineSession", include_str!("../src/runtime/wrapped.rs"), &[]),
];

fn block<'t>(source: &'t str, start: &str) -> &'t str {
    let from = source.find(start).unwrap_or_else(|| panic!("no {start}"));
    let len = source[from..].find("\n}\n").expect("its end");
    &source[from..from + len]
}

/// The methods [block] has, one indented four: with a body each, or a `;`.
fn methods(block: &str) -> Vec<(&str, bool)> {
    block
        .split("\n    fn ")
        .skip(1)
        .map(|m| {
            let has_body = m.find('{').is_some_and(|open| m.find(';').is_none_or(|end| open < end));
            (m.split(['(', '<']).next().expect("a name"), has_body)
        })
        .collect()
}

#[test]
fn a_layer_passes_on_every_question_but_those_it_says() {
    let session = methods(block(include_str!("../src/session/mod.rs"), "pub trait Session {"));
    let defaulted: Vec<&str> = session.iter().filter(|m| m.1).map(|m| m.0).collect();
    assert!(defaulted.len() > 20, "{defaulted:?}");
    for (layer, source, kept) in LAYERS {
        let own = methods(block(source, layer));
        let missing: Vec<&str> = defaulted.iter().copied().filter(|d| own.iter().all(|o| o.0 != *d)).collect();
        assert_eq!(missing, kept, "{layer}: pass a new method on, or say here that it is not");
    }
}
