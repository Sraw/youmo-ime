// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The icons outside a keyboard's scene, by the names a theme's `<icon>` replaces (ime-core's `BarIcons`). A button doing
//! a command's job has its name (`undo`, `hide-keyboard`), so a theme replaces both.

use crate::toolbar::Button;

/// The platform's picture of a place, where the theme has none of the name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fallback {
    ExpandMore,
    ExpandLess,
    Undo,
    Redo,
    CursorMove,
    Clipboard,
    MoreHoriz,
    TagFaces,
    Voice,
    VoiceBoard,
    ArrowDropDown,
    ChttransTrad,
    ChttransSimp,
    OpenWith,
    PanTool,
    ViewPrivate,
    DeleteSweep,
    Palette,
    Language,
    Dialpad,
    Keyboard,
    QuickPhrase,
    Handwriting,
    Close,
    OpenInFull,
    PuncActive,
    PuncInactive,
    FullwidthActive,
    FullwidthInactive,
    PredictionActive,
    PredictionInactive,
    Settings,
    Backspace,
    ArrowPrev,
    ArrowNext,
    VerticalAlignBottom,
    Search,
    Lock,
    LockOpen,
    WordHint,
    WordHintOff,
    NumberPad,
    CursorLeft,
    CursorRight,
    VolumeUp,
    VolumeOff,
    Vibration,
    VibrationOff,
    Translate,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Icon {
    pub name: &'static str,
    pub fallback: Fallback,
}

const fn icon(name: &'static str, fallback: Fallback) -> Icon {
    Icon { name, fallback }
}

/// The menu key, the toolbar shut.
pub const TOOLBAR_EXPAND: Icon = icon("toolbar-expand", Fallback::ExpandMore);
/// The menu key, the toolbar open.
pub const TOOLBAR_COLLAPSE: Icon = icon("toolbar-collapse", Fallback::ExpandMore);
pub const UNDO: Icon = icon("undo", Fallback::Undo);
pub const REDO: Icon = icon("redo", Fallback::Redo);
pub const CURSOR_MOVE: Icon = icon("cursor-move", Fallback::CursorMove);
/// The toolbar's, the idle bar's strip, the editing panel's button.
pub const CLIPBOARD: Icon = icon("clipboard", Fallback::Clipboard);
pub const MORE: Icon = icon("more", Fallback::MoreHoriz);
pub const EMOJI: Icon = icon("emoji", Fallback::TagFaces);
pub const VOICE: Icon = icon("voice", Fallback::Voice);
pub const VOICE_BOARD: Icon = icon("voice-board", Fallback::VoiceBoard);
pub const HIDE_KEYBOARD: Icon = icon("hide-keyboard", Fallback::ArrowDropDown);
/// 简繁, traditional on.
pub const TRAD_SIMP: Icon = icon("trad-simp", Fallback::ChttransTrad);
/// 简繁, simplified.
pub const TRAD_SIMP_OFF: Icon = icon("trad-simp-off", Fallback::ChttransSimp);
/// 中英文标点, Chinese.
pub const PUNCTUATION: Icon = icon("punctuation", Fallback::PuncActive);
pub const PUNCTUATION_OFF: Icon = icon("punctuation-off", Fallback::PuncInactive);
/// 全角, on.
pub const FULL_WIDTH: Icon = icon("full-width", Fallback::FullwidthActive);
pub const FULL_WIDTH_OFF: Icon = icon("full-width-off", Fallback::FullwidthInactive);
pub const FLOATING: Icon = icon("floating", Fallback::OpenWith);
pub const ONE_HANDED: Icon = icon("one-handed", Fallback::PanTool);
pub const HABITS_OFF: Icon = icon("habits-off", Fallback::ViewPrivate);
pub const CLEAR_RECENT: Icon = icon("clear-recent", Fallback::DeleteSweep);
/// The clipboard panel's: its search, and its lock as the symbol panel's key, one name each.
pub const CLIPBOARD_SEARCH: Icon = icon("clipboard-search", Fallback::Search);
pub const LOCK: Icon = icon("lock", Fallback::Lock);
pub const LOCK_OPEN: Icon = icon("lock-open", Fallback::LockOpen);
pub const THEME: Icon = icon("theme", Fallback::Palette);
pub const INPUT_METHOD_SETTINGS: Icon = icon("input-method-settings", Fallback::Translate);
pub const CHOOSE_KEYBOARD: Icon = icon("choose-keyboard", Fallback::Dialpad);
pub const QUICK_INPUT: Icon = icon("quick-input", Fallback::QuickPhrase);
/// 单词提示, on.
pub const WORD_HINT: Icon = icon("word-hint", Fallback::WordHint);
/// 单词提示, off: letters go in one by one.
pub const WORD_HINT_OFF: Icon = icon("word-hint-off", Fallback::WordHintOff);
/// A password field's: the number row over the bar. The number keyboard's key image, its own name.
pub const NUMBER_ROW: Icon = icon("number-row", Fallback::NumberPad);
pub const CURSOR_LEFT: Icon = icon("cursor-left", Fallback::CursorLeft);
pub const CURSOR_RIGHT: Icon = icon("cursor-right", Fallback::CursorRight);
/// 按键音, on (跟随系统 or 启用).
pub const KEY_SOUND: Icon = icon("key-sound", Fallback::VolumeUp);
pub const KEY_SOUND_OFF: Icon = icon("key-sound-off", Fallback::VolumeOff);
/// 振动, on (跟随系统 or 启用).
pub const VIBRATION: Icon = icon("vibration", Fallback::Vibration);
pub const VIBRATION_OFF: Icon = icon("vibration-off", Fallback::VibrationOff);
/// The toolbar's 手写 and the candidate bar's while it is on.
pub const HANDWRITING: Icon = icon("handwriting", Fallback::Handwriting);
pub const CANDIDATES_EXPAND: Icon = icon("candidates-expand", Fallback::ExpandMore);
pub const CANDIDATES_COLLAPSE: Icon = icon("candidates-collapse", Fallback::ExpandLess);
pub const PREDICTIONS_CLOSE: Icon = icon("predictions-close", Fallback::Close);
/// No diagonal: [FLOATING_RESIZE]'s is one, at the other end.
pub const FLOATING_DOCK: Icon = icon("floating-dock", Fallback::VerticalAlignBottom);
/// Dragged to resize: ⤢, mirrored (⤡) where the keyboard grows up and left.
pub const FLOATING_RESIZE: Icon = icon("floating-resize", Fallback::OpenInFull);
/// One-handed, the empty side's button: the whole width again.
pub const ONE_HANDED_EXIT: Icon = icon("one-handed-exit", Fallback::OpenInFull);
/// The floating candidate window's (a hardware keyboard's): the touch keyboard back.
pub const TOUCH_KEYBOARD: Icon = icon("touch-keyboard", Fallback::Keyboard);
pub const CANDIDATES_PREV: Icon = icon("candidates-prev", Fallback::ArrowPrev);
pub const CANDIDATES_NEXT: Icon = icon("candidates-next", Fallback::ArrowNext);
/// 按键, its settings page.
pub const KEYBOARD_SETTINGS: Icon = icon("keyboard-settings", Fallback::Keyboard);
pub const APP_SETTINGS: Icon = icon("app-settings", Fallback::Settings);
pub const BACKSPACE: Icon = icon("backspace", Fallback::Backspace);
/// The toolbar's 🌐, the key's picture.
pub const LANGUAGE: Icon = icon("language", Fallback::Language);

/// As made before its state is known: 简繁's simplified, the other two-picture ones' on.
pub fn of(button: Button) -> Icon {
    match button {
        Button::Undo => UNDO,
        Button::Redo => REDO,
        Button::CursorMove => CURSOR_MOVE,
        Button::Clipboard => CLIPBOARD,
        Button::More => MORE,
        Button::Emoji => EMOJI,
        Button::Voice => VOICE,
        Button::Hide => HIDE_KEYBOARD,
        Button::TradSimp => TRAD_SIMP_OFF,
        Button::FullWidth => FULL_WIDTH,
        Button::Punctuation => PUNCTUATION,
        Button::Floating => FLOATING,
        Button::OneHanded => ONE_HANDED,
        Button::Habits => HABITS_OFF,
        Button::ClearRecent => CLEAR_RECENT,
        Button::Theme => THEME,
        Button::InputMethodSettings => INPUT_METHOD_SETTINGS,
        Button::Keyboard => CHOOSE_KEYBOARD,
        Button::QuickPhrase => QUICK_INPUT,
        Button::Handwriting => HANDWRITING,
        Button::WordHint => WORD_HINT,
        Button::NumberRow => NUMBER_ROW,
        Button::CursorLeft => CURSOR_LEFT,
        Button::CursorRight => CURSOR_RIGHT,
        Button::KeySound => KEY_SOUND,
        Button::Vibration => VIBRATION,
        Button::Globe => LANGUAGE,
        Button::KeySettings => KEYBOARD_SETTINGS,
        Button::VoiceBoard => VOICE_BOARD,
    }
}

/// Its picture `on` or off: the bar's button and its cell in ⋯'s panel both draw this one.
pub fn toggled(button: Button, on: bool) -> Icon {
    let (lit, off) = match button {
        Button::TradSimp => (TRAD_SIMP, TRAD_SIMP_OFF),
        Button::WordHint => (WORD_HINT, WORD_HINT_OFF),
        Button::FullWidth => (FULL_WIDTH, FULL_WIDTH_OFF),
        Button::Punctuation => (PUNCTUATION, PUNCTUATION_OFF),
        Button::KeySound => (KEY_SOUND, KEY_SOUND_OFF),
        Button::Vibration => (VIBRATION, VIBRATION_OFF),
        _ => return of(button),
    };
    if on { lit } else { off }
}

pub fn menu(open: bool) -> Icon {
    if open { TOOLBAR_COLLAPSE } else { TOOLBAR_EXPAND }
}

/// By fcitx's icon name (chinese-addons' four, on and off); None for unknown.
pub fn engine(name: &str) -> Option<Icon> {
    ENGINE.iter().find(|e| e.0 == name).map(|e| e.1)
}

const ENGINE: [(&str, Icon); 8] = [
    ("fcitx-chttrans-active", TRAD_SIMP),
    ("fcitx-chttrans-inactive", TRAD_SIMP_OFF),
    ("fcitx-punc-active", PUNCTUATION),
    ("fcitx-punc-inactive", PUNCTUATION_OFF),
    ("fcitx-fullwidth-active", FULL_WIDTH),
    ("fcitx-fullwidth-inactive", FULL_WIDTH_OFF),
    ("fcitx-remind-active", icon("prediction", Fallback::PredictionActive)),
    ("fcitx-remind-inactive", icon("prediction-off", Fallback::PredictionInactive)),
];

/// Read ahead when a theme is picked (the bar is made at once).
pub fn bar() -> Vec<Icon> {
    let toggles = Button::ALL.into_iter().flat_map(|b| [toggled(b, true), toggled(b, false)]);
    let rest = [
        CANDIDATES_EXPAND,
        CANDIDATES_COLLAPSE,
        PREDICTIONS_CLOSE,
        HANDWRITING,
        CLIPBOARD,
        FLOATING_DOCK,
        FLOATING_RESIZE,
        ONE_HANDED_EXIT,
        TOUCH_KEYBOARD,
        CANDIDATES_PREV,
        CANDIDATES_NEXT,
    ];
    distinct([TOOLBAR_EXPAND, TOOLBAR_COLLAPSE].into_iter().chain(Button::ALL.map(of)).chain(toggles).chain(rest))
}

/// The status panel's and the panels' command buttons.
pub fn panels() -> Vec<Icon> {
    let first = [
        THEME,
        INPUT_METHOD_SETTINGS,
        KEYBOARD_SETTINGS,
        CHOOSE_KEYBOARD,
        ONE_HANDED,
        FLOATING,
        HABITS_OFF,
        CLEAR_RECENT,
    ];
    let last = [APP_SETTINGS, CLIPBOARD, BACKSPACE, CLIPBOARD_SEARCH, LOCK, LOCK_OPEN];
    distinct(first.into_iter().chain(ENGINE.map(|e| e.1)).chain(last))
}

fn distinct(all: impl Iterator<Item = Icon>) -> Vec<Icon> {
    let mut out = Vec::new();
    for icon in all {
        if !out.contains(&icon) {
            out.push(icon);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_theme_can_size_every_button_of_the_bar() {
        let sized = |i: Icon| youmo_scene::icons::BAR.contains(&i.name);
        let left: Vec<_> = bar().into_iter().filter(|i| !sized(*i)).map(|i| i.name).collect();
        // over the app, beside the keyboard, and the hardware keyboard's window
        let not_on_it =
            [FLOATING_DOCK, FLOATING_RESIZE, ONE_HANDED_EXIT, TOUCH_KEYBOARD, CANDIDATES_PREV, CANDIDATES_NEXT];
        assert_eq!(not_on_it.map(|i| i.name).to_vec(), left);
    }
}
