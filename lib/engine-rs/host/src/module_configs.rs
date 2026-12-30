// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! `ModuleConfigs`: `conf/punctuation.conf` and `conf/chttrans.conf` read and written as fcitx's modules do.

use crate::ini::{self, ConfigTree};
use crate::profile::from_upstream;
use crate::punctuation::PunctuationConfig;

/// `ModuleConfigs.PUNCTUATION`.
pub const PUNCTUATION: &str = "conf/punctuation.conf";
/// `ModuleConfigs.CHTTRANS`.
pub const CHTTRANS: &str = "conf/chttrans.conf";

const ENABLED: &str = "Enabled";
const IN_TERMINAL: &str = "EnabledInTerminal";
const HALF_WIDTH: &str = "HalfWidthPuncAfterLetterOrNumber";
const PAIRED: &str = "TypePairedPunctuationsTogether";
const ENABLED_IM: &str = "EnabledIM";
const TRUE: &str = "True";
const FALSE: &str = "False";

/// `ModuleConfigs.punctuation`: a bool not exactly `True`/`False` is its default, as fcitx marshals it; [text] None
/// for no file.
pub fn punctuation(text: Option<&str>) -> PunctuationConfig {
    let tree = ini::read(text.unwrap_or(""));
    let default = PunctuationConfig::default();
    PunctuationConfig {
        enabled: flag(&tree, ENABLED, default.enabled),
        enabled_in_terminal: flag(&tree, IN_TERMINAL, default.enabled_in_terminal),
        half_width_after_latin_or_number: flag(&tree, HALF_WIDTH, default.half_width_after_latin_or_number),
        type_paired_together: flag(&tree, PAIRED, default.type_paired_together),
    }
}

/// `ModuleConfigs.punctuationText`: [old] None for no file; the rest of it (the hotkey) kept.
pub fn punctuation_text(old: Option<&str>, config: PunctuationConfig) -> String {
    let mut tree = ini::read(old.unwrap_or(""));
    let default = PunctuationConfig::default();
    put(&mut tree, ENABLED, config.enabled, default.enabled);
    put(&mut tree, HALF_WIDTH, config.half_width_after_latin_or_number, default.half_width_after_latin_or_number);
    put(&mut tree, PAIRED, config.type_paired_together, default.type_paired_together);
    // not in the file until it is first turned, which leaves the others' files as they were
    if config.enabled_in_terminal || tree.find(IN_TERMINAL).is_some() {
        put(&mut tree, IN_TERMINAL, config.enabled_in_terminal, default.enabled_in_terminal);
    }
    ini::write(&tree)
}

/// [new] with what another process wrote to the file since this one had [was] of it: [there], the file now, but for
/// what [new] turned.
pub fn punctuation_over(there: Option<&str>, was: Option<&str>, new: &str) -> String {
    let (at, was, new) = (punctuation(there), punctuation(was), punctuation(Some(new)));
    let turned = |of: fn(&PunctuationConfig) -> bool| if of(&new) == of(&was) { of(&at) } else { of(&new) };
    let config = PunctuationConfig {
        enabled: turned(|c| c.enabled),
        enabled_in_terminal: turned(|c| c.enabled_in_terminal),
        half_width_after_latin_or_number: turned(|c| c.half_width_after_latin_or_number),
        type_paired_together: turned(|c| c.type_paired_together),
    };
    punctuation_text(there, config)
}

/// `ModuleConfigs.chttrans`: `EnabledIM/0`, `/1`, … till the first missing, upstream names mapped, each once.
pub fn chttrans(text: Option<&str>) -> Vec<String> {
    let tree = ini::read(text.unwrap_or(""));
    let Some(list) = tree.find(ENABLED_IM) else { return Vec::new() };
    let mut out: Vec<String> = Vec::new();
    for item in (0..).map_while(|i: usize| list.find(&i.to_string())) {
        let im = from_upstream(&item.value).to_string();
        if !out.contains(&im) {
            out.push(im);
        }
    }
    out
}

/// `ModuleConfigs.chttransText`: [old] None for no file; the rest of it kept.
pub fn chttrans_text(old: Option<&str>, enabled: &[String]) -> String {
    let read = ini::read(old.unwrap_or(""));
    let mut tree = ConfigTree::new();
    for child in read.sub_items() {
        if child.name != ENABLED_IM {
            copy(child, tree.at(&child.name));
        }
    }
    // a list at its default (empty) is implicit: nothing written
    if !enabled.is_empty() {
        let list = tree.at(ENABLED_IM);
        for (i, im) in enabled.iter().enumerate() {
            list.at(&i.to_string()).value = im.clone();
        }
    }
    ini::write(&tree)
}

/// [punctuation_over] for `conf/chttrans.conf`: an input method [new] turned is as [new] has it, the others as they are.
pub fn chttrans_over(there: Option<&str>, was: Option<&str>, new: &str) -> String {
    let (mut at, was, new) = (chttrans(there), chttrans(was), chttrans(Some(new)));
    at.retain(|im| new.contains(im) || !was.contains(im));
    for im in new {
        if !was.contains(&im) && !at.contains(&im) {
            at.push(im);
        }
    }
    chttrans_text(there, &at)
}

fn flag(tree: &ConfigTree, key: &str, default: bool) -> bool {
    match tree.find(key).map(|n| n.value.as_str()) {
        Some(TRUE) => true,
        Some(FALSE) => false,
        _ => default,
    }
}

fn put(tree: &mut ConfigTree, key: &str, value: bool, default: bool) {
    let node = tree.at(key);
    node.value = if value { TRUE } else { FALSE }.to_string();
    node.implicit = value == default;
}

fn copy(from: &ConfigTree, to: &mut ConfigTree) {
    to.value = from.value.clone();
    to.implicit = from.implicit;
    for child in from.sub_items() {
        copy(child, to.at(&child.name));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(s: &[&str]) -> Vec<String> {
        s.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn punctuations_three_values_a_bad_one_its_default_a_missing_file_all_defaults() {
        assert_eq!(punctuation(None), PunctuationConfig::default());
        let read = punctuation(Some(
            "HalfWidthPuncAfterLetterOrNumber=False\nEnabled=false\nTypePairedPunctuationsTogether=True\n",
        ));
        let expected = PunctuationConfig { type_paired_together: true, ..PunctuationConfig::default() };
        assert_eq!(read, expected);
    }

    #[test]
    fn punctuation_written_with_defaults_commented_and_the_hotkey_kept() {
        let old = "HalfWidthPuncAfterLetterOrNumber=False\n\n[Hotkey]\n0=Control+period\n";
        let config = PunctuationConfig { enabled: false, ..PunctuationConfig::default() };
        let text = punctuation_text(Some(old), config);
        assert_eq!(
            text,
            "# HalfWidthPuncAfterLetterOrNumber=False\nEnabled=False\n# TypePairedPunctuationsTogether=False\n\n[Hotkey]\n0=Control+period\n\n"
        );
        assert_eq!(punctuation(Some(&text)), config);
    }

    #[test]
    fn a_terminals_marks_are_a_line_of_their_own_only_once_turned() {
        // as 0.8.0 wrote it
        let old = "# HalfWidthPuncAfterLetterOrNumber=False\nEnabled=False\n# TypePairedPunctuationsTogether=False\n\n";
        let read = punctuation(Some(old));
        assert!(!read.enabled && !read.enabled_in_terminal);
        assert!(!punctuation_text(Some(old), read).contains("Terminal"));
        let turned = PunctuationConfig { enabled_in_terminal: true, ..read };
        let text = punctuation_text(Some(old), turned);
        assert!(text.lines().any(|l| l == "EnabledInTerminal=True") && text.lines().any(|l| l == "Enabled=False"));
        assert_eq!(punctuation(Some(&text)), turned);
        assert_eq!(punctuation(Some(&punctuation_text(Some(&text), read))), read, "turned back");
    }

    #[test]
    fn what_another_process_turned_is_not_turned_back() {
        let with = |enabled, enabled_in_terminal| {
            let config = PunctuationConfig { enabled, enabled_in_terminal, ..PunctuationConfig::default() };
            punctuation_text(None, config)
        };
        let over = |there: &str, was: Option<&str>, new: &str| {
            let c = punctuation(Some(&punctuation_over(Some(there), was, new)));
            (c.enabled, c.enabled_in_terminal)
        };
        assert_eq!(over(&with(false, false), None, &with(true, true)), (false, true));
        assert_eq!(over(&with(true, true), Some(&with(true, false)), &with(false, false)), (false, true));
        assert_eq!(over(&with(false, false), Some(&with(false, false)), &with(true, false)), (true, false), "the last");
    }

    #[test]
    fn chttrans_list_from_upstream_fcitx5_names_the_engines_input_methods() {
        assert_eq!(
            chttrans(Some("[EnabledIM]\n0=pinyin\n1=shuangpin\n2=engine-pinyin\n")),
            v(&["engine-pinyin", "engine-shuangpin"])
        );
    }

    #[test]
    fn chttrans_list_read_till_the_first_gap_written_in_place_the_engine_kept() {
        let old = "Engine=OpenCC\n\n[EnabledIM]\n0=engine-pinyin\n1=engine-t9\n3=engine-wubi\n";
        assert_eq!(chttrans(Some(old)), v(&["engine-pinyin", "engine-t9"]));
        let text = chttrans_text(Some(old), &v(&["engine-wubi"]));
        assert_eq!(text, "Engine=OpenCC\n\n[EnabledIM]\n0=engine-wubi\n\n");
        assert_eq!(chttrans(Some(&text)), v(&["engine-wubi"]));
        assert_eq!(chttrans_text(Some(old), &[]), "Engine=OpenCC\n\n");
        assert!(chttrans(None).is_empty());
    }

    #[test]
    fn an_input_method_turned_here_is_turned_in_what_another_wrote_and_the_others_stay() {
        let on = |ims: &[&str]| chttrans_text(None, &v(ims));
        let over = |there: &str, was: Option<&str>, new: &str| chttrans(Some(&chttrans_over(Some(there), was, new)));
        assert_eq!(over(&on(&["a", "b"]), None, &on(&["c"])), v(&["a", "b", "c"]));
        assert_eq!(over(&on(&["a", "b"]), Some(&on(&["a", "c"])), &on(&["c"])), v(&["b"]));
        assert_eq!(over(&on(&["a"]), None, &on(&["a"])), v(&["a"]), "once");
        assert!(chttrans_over(Some("[Hotkey]\n0=x\n"), None, &on(&["a"])).contains("[Hotkey]\n0=x\n"));
    }
}
