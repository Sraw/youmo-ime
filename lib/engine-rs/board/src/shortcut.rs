// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! What a key's swipe does (ime-core's `shortcut/`): the shortcuts themselves, 0.5's stored ones and their presets. Stored
//! text holds no unpaired surrogate (a settings file cannot), so it is a `str`; its limits are in UTF-16 units.

use youmo_engine::phrase::{Now, TextVariables};
use youmo_engine::runtime::im;
use youmo_scene::keys::slot_defaults::{self, Slot};
use youmo_scene::keys::{FUNCTION, KeyId};
use youmo_scene::kt::{OBuild, OMap, oget};
use youmo_scene::layout::check::NAME_PREFIXES;

/// A signature or an address, not a document.
pub const MAX_TEXT: usize = 200;

pub(crate) const UP: &str = ".up";
pub(crate) const DOWN: &str = ".down";

/// What a key's swipe does on its shortcut layer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KeyShortcut {
    Command(KeyCommand),
    /// Committed as is; with `variables`, `$year` and the like filled in when run or drawn. Never empty.
    Text {
        text: String,
        variables: bool,
    },
    /// 按键: as the key of this character ([presses]) tapped, so it goes on with what is typed.
    Press(char),
    /// A character key's swipe taken as a tap, a function key's as before.
    None,
}

const PRESS: &str = "press_";

/// The characters 按键 may be set to: the letters, and the marks codes are typed with (微软's and 二笔's `;`, 分词, 通配, 二笔's
/// `/`).
pub fn presses(c: char) -> bool {
    press_keys().any(|k| k == c)
}

/// Those [presses] takes, in the order offered.
pub fn press_keys() -> impl Iterator<Item = char> {
    ('a'..='z').chain(";'*/".chars())
}

/// Whether 按键 taps a key on the keyboard of `form`, the letters one: elsewhere no key is one letter's, and the character
/// is typed as a swipe's text is.
pub fn taps(form: &str) -> bool {
    form == "full" || form == "luan17"
}

/// Whether the settings page offers 按键 on the key named `key`: a letters' keyboard's, or a function key, on them all.
/// `letters`: the user's layout whose tab it is on is one, so the names of its own are too.
pub fn offers_press(key: &str, letters: bool) -> bool {
    let own = |form| letters && !NAME_PREFIXES.contains(&form);
    key.split_once('/').is_some_and(|(form, _)| taps(form) || form == "fn" || own(form))
}

/// 按键 as stored and as a layout's `shortcut:` names it: `press_z`, a mark by its code point (`press_u003b`). 0.8.0 and
/// before read it as a command they do not know.
pub fn press_key(c: char) -> String {
    if c.is_ascii_lowercase() { format!("{PRESS}{c}") } else { format!("{PRESS}u{:04x}", u32::from(c)) }
}

pub fn press_of(key: &str) -> Option<char> {
    let name = key.strip_prefix(PRESS)?;
    let mut chars = name.chars();
    let c = match (chars.next(), chars.next()) {
        (Some(c), None) => c,
        _ => name.strip_prefix('u').and_then(|hex| u32::from_str_radix(hex, 16).ok()).and_then(char::from_u32)?,
    };
    // one way to write each, or a slot would be stored as another than it was read
    (presses(c) && press_key(c) == key).then_some(c)
}

/// What a text slot types: at most [MAX_TEXT] units where it has `variables`.
pub fn typed(text: &str, variables: bool, now: &Now) -> String {
    if variables { clip(&TextVariables::expand(text, now), MAX_TEXT).into() } else { text.into() }
}

/// At most `length` UTF-16 units, a pair never cut; a longer emoji sequence may still be.
pub fn clip(text: &str, length: usize) -> &str {
    let mut units = 0;
    let over = text.char_indices().find(|(_, c)| {
        units += c.len_utf16();
        units > length
    });
    over.map_or(text, |(i, _)| &text[..i])
}

/// The candidate `command` picks; None, nothing done, for predictions (nothing `typing`) and English's suggestions.
pub fn picks(command: KeyCommand, typing: bool, english: bool) -> Option<i32> {
    command.candidate().filter(|_| typing && !english)
}

/// What a command is, the heading it is listed under in every platform's pickers, in this order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    /// 编辑: the text changed, or copied.
    Edit,
    /// 光标与选择.
    Cursor,
    /// 面板: what opens in the keys' place, or a mode typed in.
    Panel,
    /// 输入法与键盘.
    Keyboard,
    /// 开关: a setting turned, as the toolbar's buttons.
    Switch,
    /// 笔画.
    Stroke,
}

impl Group {
    pub const ALL: [Group; 6] =
        [Group::Edit, Group::Cursor, Group::Panel, Group::Keyboard, Group::Switch, Group::Stroke];

    /// The platforms' names go by it.
    pub fn key(self) -> &'static str {
        match self {
            Group::Edit => "edit",
            Group::Cursor => "cursor",
            Group::Panel => "panel",
            Group::Keyboard => "keyboard",
            Group::Switch => "switch",
            Group::Stroke => "stroke",
        }
    }
}

/// `commands` under their groups, in [Group::ALL]'s order, each group's in the order given; a group with none is left
/// out.
pub fn grouped(commands: impl IntoIterator<Item = KeyCommand>) -> Vec<(Group, Vec<KeyCommand>)> {
    let commands: Vec<KeyCommand> = commands.into_iter().collect();
    let of = |g| commands.iter().copied().filter(|c: &KeyCommand| c.group() == g).collect::<Vec<_>>();
    Group::ALL.into_iter().map(|g| (g, of(g))).filter(|(_, c)| !c.is_empty()).collect()
}

/// By the stored `key`, never renamed (0.7.3 skips a line with an unknown key and drops it on its next save); offered in
/// [KeyCommand::ALL]'s order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum KeyCommand {
    SelectAll,
    Copy,
    Cut,
    Paste,
    Undo,
    Redo,
    Clear,
    Restore,
    /// 重复上屏: what last went into a field, again ([crate::last_commit]).
    RepeatCommit,
    /// One character or line, as the toolbar's 左移 and 右移: a terminal gets the arrow key.
    CursorLeft,
    CursorRight,
    CursorUp,
    CursorDown,
    FieldStart,
    FieldEnd,
    /// To the field's edge as `FieldStart` and `FieldEnd` go, selecting.
    SelectToStart,
    SelectToEnd,
    EditMenu,
    /// Only by a swipe, selecting as the finger moves sideways; run any other way, nothing.
    SwipeSelect,
    /// ⋯'s tap, whatever the bar shows; the panel open, back to the keys.
    Panel,
    Clipboard,
    QuickInput,
    Emoji,
    Voice,
    Symbols,
    NumberPad,
    /// 拆字, as a long press's U ([chaizi_key](crate::letter_board::chaizi_key)).
    Chaizi,
    /// This and the two after it are the toolbar's, as [Handwriting](Self::Handwriting) and [Floating](Self::Floating)
    /// are: one action, one icon.
    TradSimp,
    FullWidth,
    Punctuation,
    /// 候选词注音 off, and back on in the style it last had.
    CandidateReading,
    Handwriting,
    Floating,
    ChooseKeyboard,
    /// As 🌐's tap.
    SwitchInputMethod,
    /// By a swipe, a menu of the input methods; run any other way, as 🌐's long press.
    ChooseInputMethod,
    HideKeyboard,
    /// A stroke for 笔画筛选, as one drawn on the keys; nothing where the input method filters by none. Fixed: never the
    /// stroke wanted next.
    StrokeHeng,
    StrokeShu,
    StrokePie,
    StrokeDian,
    StrokeZhe,
    /// 筛选方式 the other way, strokes or tones ([crate::filter_kind]): said above the keys.
    FilterKind,
    /// 展开候选's 全/单, the bar folded or not: lone characters only, or all again.
    Singles,
    /// A tone for 声调筛选, as one drawn on the keys with tones chosen; nothing where the input method has none.
    Tone1,
    Tone2,
    Tone3,
    Tone4,
    /// The toolbar opened or folded, as the menu key's tap: the way to it with that key taken off the bar.
    Toolbar,
    /// The second of the candidates of what is typed, and the third ([KeyCommand::candidate]).
    Candidate2,
    Candidate3,
    /// A line break, never the field's own Return: where it takes none, said ([crate::field::newline_commits]).
    NewLine,
    /// The word before the cursor ([crate::word_before]), or the selection; what is typed, while something is.
    DeleteWord,
    Kaomoji,
    ClipboardFavorites,
    /// Chinese to English, and back to the Chinese one last used ([crate::hardware_keys::toggle]).
    SwitchLanguage,
    /// To the input method named ([KeyCommand::method]), the user's list having it; else that is said.
    ImPinyin,
    ImShuangpin,
    ImWubi,
    ImCangjie,
    ImZiranma,
    ImErbi,
    ImWubiPinyin,
    ImStroke,
    ImEnglish,
    /// This and the two after it are the toolbar's.
    OneHanded,
    KeySound,
    KeyVibration,
    /// 悬浮语音键盘 opened, or closed again ([crate::voice_board]).
    VoiceBoard,
}

impl KeyCommand {
    pub const ALL: [(KeyCommand, &str, Group); 69] = [
        (KeyCommand::SelectAll, "select_all", Group::Cursor),
        (KeyCommand::Copy, "copy", Group::Edit),
        (KeyCommand::Cut, "cut", Group::Edit),
        (KeyCommand::Paste, "paste", Group::Edit),
        (KeyCommand::Undo, "undo", Group::Edit),
        (KeyCommand::Redo, "redo", Group::Edit),
        (KeyCommand::Clear, "clear", Group::Edit),
        (KeyCommand::Restore, "restore", Group::Edit),
        (KeyCommand::RepeatCommit, "repeat_commit", Group::Edit),
        (KeyCommand::CursorLeft, "cursor_left", Group::Cursor),
        (KeyCommand::CursorRight, "cursor_right", Group::Cursor),
        (KeyCommand::CursorUp, "cursor_up", Group::Cursor),
        (KeyCommand::CursorDown, "cursor_down", Group::Cursor),
        (KeyCommand::FieldStart, "field_start", Group::Cursor),
        (KeyCommand::FieldEnd, "field_end", Group::Cursor),
        (KeyCommand::SelectToStart, "select_to_start", Group::Cursor),
        (KeyCommand::SelectToEnd, "select_to_end", Group::Cursor),
        (KeyCommand::EditMenu, "edit_menu", Group::Edit),
        (KeyCommand::SwipeSelect, "swipe_select", Group::Cursor),
        (KeyCommand::Panel, "panel", Group::Panel),
        (KeyCommand::Clipboard, "clipboard", Group::Panel),
        (KeyCommand::QuickInput, "quick_input", Group::Panel),
        (KeyCommand::Emoji, "emoji", Group::Panel),
        (KeyCommand::Voice, "voice", Group::Panel),
        (KeyCommand::Symbols, "symbols", Group::Panel),
        (KeyCommand::NumberPad, "number_pad", Group::Panel),
        (KeyCommand::Chaizi, "chaizi", Group::Panel),
        (KeyCommand::TradSimp, "trad_simp", Group::Switch),
        (KeyCommand::FullWidth, "full_width", Group::Switch),
        (KeyCommand::Punctuation, "punctuation", Group::Switch),
        (KeyCommand::CandidateReading, "candidate_reading", Group::Switch),
        (KeyCommand::Handwriting, "handwriting", Group::Switch),
        (KeyCommand::Floating, "floating", Group::Keyboard),
        (KeyCommand::ChooseKeyboard, "choose_keyboard", Group::Keyboard),
        (KeyCommand::SwitchInputMethod, "switch_input_method", Group::Keyboard),
        (KeyCommand::ChooseInputMethod, "choose_input_method", Group::Keyboard),
        (KeyCommand::HideKeyboard, "hide_keyboard", Group::Keyboard),
        (KeyCommand::StrokeHeng, "stroke_h", Group::Stroke),
        (KeyCommand::StrokeShu, "stroke_s", Group::Stroke),
        (KeyCommand::StrokePie, "stroke_p", Group::Stroke),
        (KeyCommand::StrokeDian, "stroke_n", Group::Stroke),
        (KeyCommand::StrokeZhe, "stroke_z", Group::Stroke),
        (KeyCommand::FilterKind, "filter_kind", Group::Stroke),
        (KeyCommand::Singles, "singles", Group::Stroke),
        (KeyCommand::Tone1, "tone_1", Group::Stroke),
        (KeyCommand::Tone2, "tone_2", Group::Stroke),
        (KeyCommand::Tone3, "tone_3", Group::Stroke),
        (KeyCommand::Tone4, "tone_4", Group::Stroke),
        (KeyCommand::Toolbar, "toolbar", Group::Keyboard),
        (KeyCommand::Candidate2, "candidate_2", Group::Edit),
        (KeyCommand::Candidate3, "candidate_3", Group::Edit),
        (KeyCommand::NewLine, "new_line", Group::Edit),
        (KeyCommand::DeleteWord, "delete_word", Group::Edit),
        (KeyCommand::Kaomoji, "kaomoji", Group::Panel),
        (KeyCommand::ClipboardFavorites, "clipboard_favorites", Group::Panel),
        (KeyCommand::SwitchLanguage, "switch_language", Group::Keyboard),
        (KeyCommand::ImPinyin, "im_pinyin", Group::Keyboard),
        (KeyCommand::ImShuangpin, "im_shuangpin", Group::Keyboard),
        (KeyCommand::ImWubi, "im_wubi", Group::Keyboard),
        (KeyCommand::ImCangjie, "im_cangjie", Group::Keyboard),
        (KeyCommand::ImZiranma, "im_ziranma", Group::Keyboard),
        (KeyCommand::ImErbi, "im_erbi", Group::Keyboard),
        (KeyCommand::ImWubiPinyin, "im_wubi_pinyin", Group::Keyboard),
        (KeyCommand::ImStroke, "im_stroke", Group::Keyboard),
        (KeyCommand::ImEnglish, "im_english", Group::Keyboard),
        (KeyCommand::OneHanded, "one_handed", Group::Keyboard),
        (KeyCommand::KeySound, "key_sound", Group::Switch),
        (KeyCommand::KeyVibration, "vibration", Group::Switch),
        (KeyCommand::VoiceBoard, "voice_board", Group::Keyboard),
    ];

    pub fn of_key(key: &str) -> Option<Self> {
        Self::ALL.iter().find(|c| c.1 == key).map(|c| c.0)
    }

    pub fn key(self) -> &'static str {
        Self::ALL[self as usize].1
    }

    pub fn group(self) -> Group {
        Self::ALL[self as usize].2
    }

    /// `h s p n z`.
    pub fn stroke(self) -> Option<char> {
        self.key().strip_prefix("stroke_")?.chars().next()
    }

    /// 1–4.
    pub fn tone(self) -> Option<i32> {
        self.key().strip_prefix("tone_")?.parse().ok()
    }

    /// The place on the bar it picks, 0 the first. Only of what is typed ([picks]).
    pub fn candidate(self) -> Option<i32> {
        match self {
            Self::Candidate2 => Some(1),
            Self::Candidate3 => Some(2),
            _ => None,
        }
    }

    /// The input method it switches to.
    pub fn method(self) -> Option<&'static str> {
        Some(match self {
            Self::ImPinyin => im::PINYIN,
            Self::ImShuangpin => im::SHUANGPIN,
            Self::ImWubi => im::WUBI,
            Self::ImCangjie => im::CANGJIE,
            Self::ImZiranma => im::ZIRANMA,
            Self::ImErbi => im::ERBI,
            Self::ImWubiPinyin => im::WUBI_PINYIN,
            Self::ImStroke => im::STROKE,
            Self::ImEnglish => im::ENGLISH,
            _ => return None,
        })
    }

    /// Not run in a password, which the editor will not give.
    pub fn reads_field(self) -> bool {
        matches!(self, Self::Copy | Self::Cut)
    }

    /// Changes the text, the selection or the cursor, or opens what does (编辑菜单): none of it while something is typed
    /// on a key a stroke starts on ([crate::key_swipe::guard]).
    pub fn edits(self) -> bool {
        matches!(
            self,
            Self::SelectAll
                | Self::Copy
                | Self::Cut
                | Self::Paste
                | Self::Undo
                | Self::Redo
                | Self::Clear
                | Self::Restore
                | Self::RepeatCommit
                | Self::CursorLeft
                | Self::CursorRight
                | Self::CursorUp
                | Self::CursorDown
                | Self::FieldStart
                | Self::FieldEnd
                | Self::SelectToStart
                | Self::SelectToEnd
                | Self::EditMenu
                | Self::SwipeSelect
                | Self::NewLine
                | Self::DeleteWord
        )
    }
}

// `key` and `group` index `ALL` by the discriminant: a variant moved without it would map stored swipes to the wrong key.
const _: () = {
    let mut i = 0;
    while i < KeyCommand::ALL.len() {
        assert!(KeyCommand::ALL[i].0 as usize == i, "KeyCommand::ALL is out of the enum's order");
        i += 1;
    }
};

/// `full/a`, or a function key's one way (`fn/space.up`).
pub fn preset(name: &str) -> KeyShortcut {
    let command = if form_of(name) == FUNCTION {
        let up = name.ends_with(UP);
        let slot = (up || name.ends_with(DOWN)).then(|| slot_defaults::of(&KeyId(before_dot(name).into()), up, true));
        match slot {
            Some(Slot::Command(key)) => Some(key),
            _ => None,
        }
    } else if name.contains('/') {
        slot_defaults::command(&KeyId(name.into()))
    } else {
        None
    };
    command.and_then(|key| KeyCommand::of_key(&key)).map_or(KeyShortcut::None, KeyShortcut::Command)
}

pub fn form_of(name: &str) -> &str {
    name.split('/').next().unwrap_or(name)
}

pub(crate) fn before_dot(name: &str) -> &str {
    name.rsplit_once('.').map_or(name, |n| n.0)
}

pub(crate) const NONE: &str = "none";
pub(crate) const TEXT: &str = "text:";

/// 0.5's shortcuts over [preset]'s, which a backup still holds: a line per key, its name, tab, then a command's key,
/// `text:` and the escaped text, or `none`.
#[derive(Clone, Debug, Default)]
pub struct KeyShortcuts {
    table: OMap<String, KeyShortcut>,
}

impl KeyShortcuts {
    pub fn is_empty(&self) -> bool {
        self.table.is_empty()
    }

    /// In the order stored.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.table.iter().map(|(name, _)| name.as_str())
    }

    pub fn resolve(&self, name: &str) -> KeyShortcut {
        oget(&self.table, name).cloned().unwrap_or_else(|| preset(name))
    }

    pub fn serialize(&self) -> String {
        let line = |(name, shortcut): &(String, KeyShortcut)| match shortcut {
            KeyShortcut::Command(command) => format!("{name}\t{}", command.key()),
            KeyShortcut::Text { text, .. } => format!("{name}\t{TEXT}{}", escape(text)),
            KeyShortcut::Press(c) => format!("{name}\t{}", press_key(*c)),
            KeyShortcut::None => format!("{name}\t{NONE}"),
        };
        self.table.iter().map(line).collect::<Vec<_>>().join("\n")
    }

    /// A bad line is skipped; a later line for the same key wins.
    pub fn parse(text: &str) -> Self {
        let mut table = OBuild::new();
        // lines end at \n alone: a text may hold a \r
        for (name, shortcut) in text.split('\n').filter_map(parse_line) {
            table.put(name.to_string(), shortcut);
        }
        Self { table: table.done() }
    }
}

fn parse_line(line: &str) -> Option<(&str, KeyShortcut)> {
    let (name, value) = line.split_once('\t').filter(|(name, _)| name.contains('/'))?;
    // a CRLF backup: its line-ending \r dropped; a text's own \r is stored escaped, never bare
    let value = value.strip_suffix('\r').unwrap_or(value);
    let shortcut = if value == NONE {
        KeyShortcut::None
    } else if let Some(stored) = value.strip_prefix(TEXT) {
        KeyShortcut::Text { text: text_of(stored)?, variables: false }
    } else {
        KeyShortcut::Command(KeyCommand::of_key(value)?)
    };
    Some((name, shortcut))
}

/// A stored text, None where empty.
pub(crate) fn text_of(stored: &str) -> Option<String> {
    Some(clip(&unescape(stored), MAX_TEXT).to_string()).filter(|t| !t.is_empty())
}

pub(crate) fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            // a stored \r once ended the line it was in, the rest of the text lost
            '\r' => out.push_str("\\r"),
            _ => out.push(c),
        }
    }
    out
}

/// A backslash before anything else, or at the end, is kept as it is.
pub(crate) fn unescape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        let meant = match chars.peek() {
            Some('\\') => Some('\\'),
            Some('t') => Some('\t'),
            Some('n') => Some('\n'),
            Some('r') => Some('\r'),
            _ => None,
        };
        match meant {
            Some(m) if c == '\\' => {
                chars.next();
                out.push(m);
            }
            _ => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_of_variables_types_the_lunar_day_it_is_swiped() {
        let text = "$zodiac_cn年$lunar_month_cn$lunar_day_cn";
        assert_eq!(typed(text, true, &Now::new(2026, 12, 16, 23, 59, 59)), "马年冬月初八");
        assert_eq!(typed(text, true, &Now::new(2026, 12, 17, 0, 0, 0)), "马年冬月初九");
        assert_eq!(typed(text, false, &Now::new(2026, 12, 17, 0, 0, 0)), text);
    }

    fn keys(groups: &[(Group, Vec<KeyCommand>)]) -> Vec<(&'static str, Vec<&'static str>)> {
        groups.iter().map(|(g, c)| (g.key(), c.iter().map(|c| c.key()).collect())).collect()
    }

    // @Uat("KB-394")
    #[test]
    fn the_commands_are_listed_under_six_groups_each_in_the_tables_order() {
        let all = grouped(KeyCommand::ALL.map(|c| c.0));
        let edit = vec![
            "copy",
            "cut",
            "paste",
            "undo",
            "redo",
            "clear",
            "restore",
            "repeat_commit",
            "edit_menu",
            "candidate_2",
            "candidate_3",
            "new_line",
            "delete_word",
        ];
        let cursor = vec![
            "select_all",
            "cursor_left",
            "cursor_right",
            "cursor_up",
            "cursor_down",
            "field_start",
            "field_end",
            "select_to_start",
            "select_to_end",
            "swipe_select",
        ];
        let panel = vec![
            "panel",
            "clipboard",
            "quick_input",
            "emoji",
            "voice",
            "symbols",
            "number_pad",
            "chaizi",
            "kaomoji",
            "clipboard_favorites",
        ];
        let keyboard = vec![
            "floating",
            "choose_keyboard",
            "switch_input_method",
            "choose_input_method",
            "hide_keyboard",
            "toolbar",
            "switch_language",
            "im_pinyin",
            "im_shuangpin",
            "im_wubi",
            "im_cangjie",
            "im_ziranma",
            "im_erbi",
            "im_wubi_pinyin",
            "im_stroke",
            "im_english",
            "one_handed",
            "voice_board",
        ];
        let switch = vec![
            "trad_simp",
            "full_width",
            "punctuation",
            "candidate_reading",
            "handwriting",
            "key_sound",
            "vibration",
        ];
        let stroke = vec![
            "stroke_h",
            "stroke_s",
            "stroke_p",
            "stroke_n",
            "stroke_z",
            "filter_kind",
            "singles",
            "tone_1",
            "tone_2",
            "tone_3",
            "tone_4",
        ];
        assert_eq!(
            keys(&all),
            vec![
                ("edit", edit),
                ("cursor", cursor),
                ("panel", panel),
                ("keyboard", keyboard),
                ("switch", switch),
                ("stroke", stroke)
            ]
        );
    }

    #[test]
    fn every_command_is_under_one_group_once_in_the_tables_order() {
        let all: Vec<KeyCommand> = KeyCommand::ALL.iter().map(|c| c.0).collect();
        let grouped = grouped(all.iter().copied());
        let flat: Vec<KeyCommand> = grouped.iter().flat_map(|(_, c)| c.iter().copied()).collect();
        assert_eq!(flat.len(), all.len());
        assert!(all.iter().all(|c| flat.contains(c)));
        for (group, commands) in &grouped {
            let at: Vec<usize> = commands.iter().map(|c| all.iter().position(|a| a == c).unwrap()).collect();
            assert!(at.windows(2).all(|w| w[0] < w[1]), "{group:?}");
        }
        let groups: Vec<Group> = grouped.iter().map(|(g, _)| *g).collect();
        assert_eq!(groups, Group::ALL);
    }

    #[test]
    fn a_group_none_is_in_is_left_out_and_the_order_given_kept() {
        let some = grouped([KeyCommand::Paste, KeyCommand::HideKeyboard, KeyCommand::Copy]);
        assert_eq!(keys(&some), vec![("edit", vec!["paste", "copy"]), ("keyboard", vec!["hide_keyboard"])]);
        assert!(grouped([]).is_empty());
    }

    // @Uat("KB-508")
    #[test]
    fn the_second_and_third_are_picked_of_what_is_typed_alone() {
        assert_eq!(picks(KeyCommand::Candidate2, true, false), Some(1));
        assert_eq!(picks(KeyCommand::Candidate3, true, false), Some(2));
        assert_eq!(picks(KeyCommand::Candidate2, false, false), None, "predictions");
        assert_eq!(picks(KeyCommand::Candidate2, true, true), None, "English's suggestions");
        assert_eq!(picks(KeyCommand::Copy, true, false), None);
    }
}
