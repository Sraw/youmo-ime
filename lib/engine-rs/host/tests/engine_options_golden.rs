// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! `EngineOptionsGoldenTest`'s goldens, which `tools/fcitx-ini/gen.py` made from fcitx-config over `options.inc`
//! and the Kotlin host is held to: a found file (`in.ini`), the pages saved on top (`steps.tsv`), fcitx's result
//! (`fcitx.ini` with comments, `saved.ini` without).
//!
//! Two kinds of lines are not fcitx's. Options added after gen.py last ran over the whole set (StrokeSingles,
//! Abbreviations, OfferWords and the like) were written into in.ini, saved.ini and pages.ini by hand; running gen.py
//! now would drop them, as options.inc does not have them. And `pages/fcitx.ini` keeps `TopOnNext=True` written out
//! where fcitx comments a default: a table group with AutoSelect=False and no TopOnNext reads as a file from before
//! TopOnNext, which copies AutoSelect into it, so the host writes it whenever AutoSelect is not True. For the same
//! reason the TopOnNext lines in saved.ini of `tables`, `group-path-in-key` and `pages` are the host's, not fcitx's:
//! written out beside AutoSelect=False (False where copied from it, True where a page kept it apart).

mod common;
use common::unescape_golden;
use std::path::PathBuf;
use youmo_host::engine_options::EngineOptions;
use youmo_host::ini;

fn text(case: &str, file: &str) -> Option<String> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../ime-core/src/test/resources/host/ini")
        .join(case)
        .join(file);
    std::fs::read_to_string(path).ok()
}

fn cases() -> Vec<String> {
    let cases: Vec<String> =
        text("", "cases.txt").expect("cases.txt").lines().filter(|l| !l.is_empty()).map(str::to_string).collect();
    assert!(cases.len() >= 24, "{} cases", cases.len());
    cases
}

fn options(case: &str) -> EngineOptions {
    let mut options = EngineOptions::new();
    options.load(&text(case, "in.ini").expect("in.ini"), false);
    for line in text(case, "steps.tsv").unwrap_or_default().lines().filter(|l| !l.is_empty()) {
        let (im, page) = line.split_once('\t').expect("a step");
        options.set_page(im, &ini::read(&unescape_golden(page)));
    }
    options
}

#[test]
fn saves_what_fcitx_saves() {
    for case in cases() {
        assert_eq!(options(&case).text(), text(&case, "saved.ini").unwrap(), "{case}");
    }
}

#[test]
fn reads_a_file_fcitx_wrote_descriptions_and_all_as_fcitx_does() {
    for case in cases() {
        let mut options = EngineOptions::new();
        options.load(&text(&case, "fcitx.ini").unwrap(), false);
        assert_eq!(options.text(), text(&case, "saved.ini").unwrap(), "{case}");
    }
}

#[test]
fn shows_each_input_methods_page_as_fcitx_does() {
    let mut pages = 0;
    for case in cases() {
        let options = options(&case);
        for section in text(&case, "pages.ini").unwrap().split("### ").filter(|s| !s.is_empty()) {
            let (im, expected) = section.split_once('\n').unwrap();
            assert_eq!(ini::write(&options.page(im).expect("a page")), expected, "{case} {im}");
            pages += 1;
        }
    }
    assert!(pages > 24, "{pages} pages");
}

#[test]
fn writing_what_was_read_changes_nothing() {
    for case in cases() {
        let once = options(&case).text();
        let mut again = EngineOptions::new();
        again.load(&once, false);
        assert_eq!(again.text(), once, "{case}");
    }
}
