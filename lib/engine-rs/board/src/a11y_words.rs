// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The Chinese words of the drawn keys for a platform without Android's resources: what [crate::a11y_tree]'s `string` answers.

use crate::key_slots::NAMES;
use crate::swipe_slots::{SwipeSlot, Way};

/// By the name a layout gives (`a11y_…`), with the app's string of the same words (values-zh-rCN).
const WORDS: [(&str, &str, &str); 34] = [
    ("a11y_key_shift", "a11y_key_shift", "大小写"),
    ("a11y_key_backspace", "a11y_key_backspace", "退格"),
    ("a11y_candidates_prev_page", "a11y_candidates_prev_page", "上一页候选词"),
    ("a11y_candidates_next_page", "a11y_candidates_next_page", "更多候选词"),
    ("a11y_key_space", "a11y_key_space", "空格"),
    ("a11y_key_switch_language", "a11y_key_switch_language", "切换语言"),
    ("a11y_key_separator", "a11y_key_separator", "分词"),
    ("a11y_key_numbers", "a11y_key_number_pad", "数字键盘"),
    ("a11y_key_emoji_search", "emoji_search", "按拼音搜索表情"),
    ("a11y_key_emoji", "a11y_key_emoji", "表情"),
    ("a11y_state_shift_once", "a11y_state_shift_once", "仅下一个字母大写"),
    ("a11y_state_caps_lock", "a11y_state_caps_lock", "大写锁定"),
    ("a11y_state_locked", "a11y_state_locked", "已锁定"),
    ("a11y_key_stroke_h", "a11y_key_stroke_h", "横"),
    ("a11y_key_stroke_s", "a11y_key_stroke_s", "竖"),
    ("a11y_key_stroke_p", "a11y_key_stroke_p", "撇"),
    ("a11y_key_stroke_n", "a11y_key_stroke_n", "点"),
    ("a11y_key_stroke_z", "a11y_key_stroke_z", "折"),
    ("a11y_key_stroke_any", "a11y_key_stroke_any", "通配"),
    ("a11y_key_stroke_star", "a11y_key_stroke_star", "星号"),
    ("a11y_key_stroke_split", "a11y_key_stroke_split", "分词"),
    ("a11y_key_stroke_comma", "a11y_key_stroke_comma", "顿号"),
    ("a11y_key_stroke_clear", "a11y_key_stroke_clear", "重输"),
    ("a11y_key_enter", "a11y_key_enter", "回车"),
    ("a11y_filter_singles_off", "a11y_filter_singles_off", "只列单字：关"),
    ("a11y_filter_singles_on", "a11y_filter_singles_on", "只列单字：开"),
    ("a11y_filter_tones", "a11y_filter_tones", "按声调筛选，点按改按笔画"),
    ("a11y_filter_strokes", "a11y_filter_strokes", "按笔画筛选，点按改按声调"),
    ("a11y_filter_tone_1", "a11y_filter_tone_1", "一声"),
    ("a11y_filter_tone_2", "a11y_filter_tone_2", "二声"),
    ("a11y_filter_tone_3", "a11y_filter_tone_3", "三声"),
    ("a11y_filter_tone_4", "a11y_filter_tone_4", "四声"),
    ("a11y_key_tone_5", "a11y_key_tone_5", "轻声"),
    ("a11y_filter_clear", "a11y_filter_clear", "清空声调和笔画"),
];

/// A lock key's are its board's: the number pad's (NumberKeyboard) and the panels' (PickerLayout).
const LOCKS: [(&str, &str, &str); 4] = [
    ("a11y_key_panel_lock_on", "number_pad_unlock", "解锁"),
    ("a11y_key_panel_lock_off", "number_pad_lock", "锁定"),
    ("a11y_key_panel_lock_on", "picker_unlock", "选完符号后返回"),
    ("a11y_key_panel_lock_off", "picker_lock", "选完符号后停留"),
];

pub fn word(name: &str, number_pad: bool) -> Option<String> {
    let (pad, panel) = LOCKS.split_at(2);
    let locks = if number_pad { pad } else { panel };
    WORDS.iter().chain(locks).find(|w| w.0 == name).map(|w| w.2.into())
}

/// What to announce of a popup where its keys get no nodes: [label] the one the finger is on, none once off them;
/// [picks]: let go there, it is picked.
pub fn popup_said(label: Option<&str>, picks: bool) -> String {
    match label {
        None => "取消".into(),
        Some(label) if picks => label.into(),
        Some(label) => format!("{label}，已停用"),
    }
}

/// A key's swipe as a screen reader's action names it ([crate::key_swipe_touch::actions]): 右滑：粘贴. A text by what the
/// key shows of it (显示为), a command by its short name.
pub fn swipe_action(way: Way, slot: &SwipeSlot) -> String {
    let way = match way {
        Way::Up => "上滑",
        Way::Down => "下滑",
        Way::Left => "左滑",
        Way::Right => "右滑",
    };
    let what = match slot {
        SwipeSlot::Text { label: Some(label), .. } | SwipeSlot::Command { label: Some(label), .. } => label.clone(),
        SwipeSlot::Text { text, .. } => text.clone(),
        SwipeSlot::Command { command, .. } => {
            NAMES.iter().find(|(c, _)| c == command).map_or_else(|| command.key().into(), |(_, name)| (*name).into())
        }
        SwipeSlot::Press(c) => format!("按键 {c}"),
        SwipeSlot::First | SwipeSlot::Empty => String::new(),
    };
    format!("{way}：{what}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shortcut::KeyCommand;

    #[test]
    fn a_swipes_action_is_its_way_and_what_it_does() {
        let paste = SwipeSlot::Command { command: KeyCommand::Paste, as_text: false, label: None };
        assert_eq!(swipe_action(Way::Right, &paste), "右滑：粘贴");
        let text = SwipeSlot::Text { text: "${hour}点".into(), variables: true, label: Some("几点".into()) };
        assert_eq!(swipe_action(Way::Up, &text), "上滑：几点");
        let plain = SwipeSlot::Text { text: "你好".into(), variables: false, label: None };
        assert_eq!(swipe_action(Way::Left, &plain), "左滑：你好");
        assert_eq!(swipe_action(Way::Up, &SwipeSlot::Press('z')), "上滑：按键 z");
    }

    #[test]
    fn the_words_are_the_apps() {
        let res = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../app/src/main/res/values-zh-rCN/strings.xml");
        let xml = std::fs::read_to_string(res).unwrap();
        for (_, name, text) in WORDS.iter().chain(&LOCKS) {
            assert!(xml.contains(&format!("<string name=\"{name}\">{text}</string>")), "{name}");
        }
        assert_eq!(word("a11y_key_panel_lock_on", true).unwrap(), "解锁");
        assert_eq!(word("a11y_key_panel_lock_on", false).unwrap(), "选完符号后返回");
        assert_eq!(word("a11y_key_nothing", false), None);
    }

    #[test]
    fn a_popup_says_what_a_lift_does() {
        let said = |label, picks| popup_said(label, picks);
        assert_eq!(
            [said(Some("1"), true), said(Some("粘贴"), false), said(None, false)],
            ["1", "粘贴，已停用", "取消"]
        );
    }

    #[test]
    fn every_name_a_layout_gives_has_its_words() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../keyboard-scene/src/commonMain/layouts");
        let mut seen = 0;
        for file in std::fs::read_dir(dir).unwrap() {
            let path = file.unwrap().path();
            let xml = std::fs::read_to_string(&path).unwrap();
            for at in xml.split("\"a11y_").skip(1) {
                let name = format!("a11y_{}", at.split('"').next().unwrap());
                let states: &[&str] = if name == "a11y_key_panel_lock" { &["_on", "_off"] } else { &[""] };
                for (state, pad) in states.iter().flat_map(|s| [(s, false), (s, true)]) {
                    assert!(word(&format!("{name}{state}"), pad).is_some(), "{name}{state} in {path:?}");
                }
                seen += 1;
            }
        }
        assert!(seen > 20, "{seen}");
    }
}
