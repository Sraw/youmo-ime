// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The bar's buttons, where the user put them and which show (ime-core's `ToolbarConfig` and `WordHint`).

use youmo_engine::runtime::im;

/// The bar's optional buttons; the menu key and [More](Button::More) are always there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Undo,
    Redo,
    CursorMove,
    Clipboard,
    /// Fixed, the toolbar's last, never set by the user.
    More,
    Emoji,
    /// Never in a password field: nothing said out loud goes into one.
    Voice,
    Hide,
    TradSimp,
    /// 全角 and 中英文标点: the engine's toggles, where its status area has them as 简繁.
    FullWidth,
    Punctuation,
    Floating,
    /// Not where the keyboard floats; split, it goes one-handed over the split.
    OneHanded,
    Habits,
    ClearRecent,
    Theme,
    InputMethodSettings,
    Keyboard,
    QuickPhrase,
    /// Not in English nor a password field.
    Handwriting,
    /// English's alone, and not where it never suggests ([word_hint_offered]).
    WordHint,
    /// A password field's own, the toolbar's first ([offers_number_row](crate::idle_bar::offers_number_row)); never set
    /// by the user.
    NumberRow,
    /// One character, held to repeat, as the editing panel's arrows.
    CursorLeft,
    CursorRight,
    /// 按键音 and 振动: the settings page's switches (`sound_on_keypress`, `haptic_on_keypress`), lit unless 禁用.
    KeySound,
    Vibration,
}

impl Button {
    pub const ALL: [Self; 26] = [
        Self::Undo,
        Self::Redo,
        Self::CursorMove,
        Self::Clipboard,
        Self::More,
        Self::Emoji,
        Self::Voice,
        Self::Hide,
        Self::TradSimp,
        Self::FullWidth,
        Self::Punctuation,
        Self::Floating,
        Self::OneHanded,
        Self::Habits,
        Self::ClearRecent,
        Self::Theme,
        Self::InputMethodSettings,
        Self::Keyboard,
        Self::QuickPhrase,
        Self::Handwriting,
        Self::WordHint,
        Self::NumberRow,
        Self::CursorLeft,
        Self::CursorRight,
        Self::KeySound,
        Self::Vibration,
    ];

    /// Stored: never rename one.
    pub fn key(self) -> &'static str {
        match self {
            Self::Undo => "undo",
            Self::Redo => "redo",
            Self::CursorMove => "cursor_move",
            Self::Clipboard => "clipboard",
            Self::More => "more",
            Self::Emoji => "emoji",
            Self::Voice => "voice",
            Self::Hide => "hide",
            Self::TradSimp => "trad_simp",
            Self::FullWidth => "full_width",
            Self::Punctuation => "punctuation",
            Self::Floating => "floating",
            Self::OneHanded => "one_handed",
            Self::Habits => "habits",
            Self::ClearRecent => "clear_recent",
            Self::Theme => "theme",
            Self::InputMethodSettings => "input_method_settings",
            Self::Keyboard => "keyboard",
            Self::QuickPhrase => "quick_input",
            Self::Handwriting => "handwriting",
            Self::WordHint => "word_hint",
            Self::NumberRow => "number_row",
            Self::CursorLeft => "cursor_left",
            Self::CursorRight => "cursor_right",
            Self::KeySound => "key_sound",
            Self::Vibration => "vibration",
        }
    }

    /// Those the user places.
    pub fn settable() -> impl Iterator<Item = Self> {
        Self::ALL.into_iter().filter(|b| ![Self::More, Self::NumberRow].contains(b))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Item {
    pub button: Button,
    pub shown: bool,
}

/// Stored as one list, [DIVIDER] between the two. A button new in a later version comes in hidden, the toolbar's last.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolbarConfig {
    pub toolbar: Vec<Item>,
    /// At the bar's right.
    pub pinned: Vec<Item>,
}

const DIVIDER: &str = "|";
const HIDDEN: char = '-';

/// Shut, room for a clipboard suggestion or a sum; open, one toolbar button and ⋯.
pub const MIDDLE_SLOTS: i32 = 2;

/// 快速输入 comes hidden, first of those, as any button added later; 手写 at the right.
impl Default for ToolbarConfig {
    fn default() -> Self {
        use Button::*;
        let items = |shown, all: &[Button]| all.iter().map(|&button| Item { button, shown }).collect::<Vec<_>>();
        let hidden = [
            QuickPhrase,
            TradSimp,
            FullWidth,
            Punctuation,
            Floating,
            OneHanded,
            Habits,
            ClearRecent,
            Theme,
            InputMethodSettings,
            Keyboard,
            WordHint,
            CursorLeft,
            CursorRight,
            KeySound,
            Vibration,
        ];
        Self {
            toolbar: [items(true, &[Undo, Redo, CursorMove, Clipboard]), items(false, &hidden)].concat(),
            pinned: items(true, &[Emoji, Handwriting, Voice, Hide]),
        }
    }
}

impl ToolbarConfig {
    /// Empty is the default; an unknown or repeated key, and ⋯ and 数字行, dropped; a missing button put in hidden before
    /// the divider.
    pub fn parse(raw: &str) -> Self {
        if raw.is_empty() {
            return Self::default();
        }
        let mut lists = [Vec::new(), Vec::new()];
        let mut missing: Vec<Button> = Button::settable().collect();
        let mut past = 0;
        for token in raw.split(',') {
            if token == DIVIDER {
                past = 1;
                continue;
            }
            let key = token.strip_prefix(HIDDEN);
            let shown = key.is_none();
            if let Some(i) = missing.iter().position(|b| b.key() == key.unwrap_or(token)) {
                lists[past].push(Item { button: missing.remove(i), shown });
            }
        }
        let [mut toolbar, pinned] = lists;
        toolbar.extend(missing.into_iter().map(|button| Item { button, shown: false }));
        Self { toolbar, pinned }
    }

    pub fn serialize(&self) -> String {
        let told = |i: &Item| if i.shown { i.button.key().to_owned() } else { format!("{HIDDEN}{}", i.button.key()) };
        let all = self.toolbar.iter().map(told).chain([DIVIDER.to_owned()]).chain(self.pinned.iter().map(told));
        all.collect::<Vec<_>>().join(",")
    }

    /// Every one after the divider shows however narrow the bar; an unavailable 手写 keeps its place so nothing moves on
    /// 中/英. A password's 数字行 first, so the narrowest toolbar still has it.
    pub fn layout(&self, situation: &Situation) -> Layout {
        let shows = |i: &&Item| i.shown && (i.button == Button::Handwriting || situation.offers(i.button));
        let shown = |items: &[Item]| items.iter().filter(shows).map(|i| i.button).collect::<Vec<_>>();
        let mut toolbar = shown(&self.toolbar);
        if situation.number_row {
            toolbar.insert(0, Button::NumberRow);
        }
        toolbar.push(Button::More);
        let unavailable = if situation.handwriting { vec![] } else { vec![Button::Handwriting] };
        Layout { toolbar, pinned: shown(&self.pinned), unavailable }
    }

    /// 手写 shown first at the right, once, as 0.6.0's handwriting input method becomes it.
    pub fn with_handwriting_pinned(self) -> Self {
        self.with_handwriting(|_| 0)
    }

    /// For a bar arranged before 手写 was offered ([handwriting_never_offered]): after 表情, as the default has it.
    pub fn with_handwriting_offered(self) -> Self {
        self.with_handwriting(|pinned| pinned.iter().position(|i| i.button == Button::Emoji).map_or(0, |i| i + 1))
    }

    fn with_handwriting(mut self, at: impl Fn(&[Item]) -> usize) -> Self {
        for items in [&mut self.toolbar, &mut self.pinned] {
            items.retain(|i| i.button != Button::Handwriting);
        }
        self.pinned.insert(at(&self.pinned), Item { button: Button::Handwriting, shown: true });
        self
    }
}

/// 按键音 and 振动 (`sound_on_keypress`, `haptic_on_keypress`, InputFeedbackMode's names) as the keys have them now:
/// 跟随系统 is the system's switch, `system`; None where the platform cannot read it and plays by it, taken as on.
pub fn feedback_on(mode: &str, system: Option<bool>) -> bool {
    match mode {
        FEEDBACK_OFF => false,
        "FollowingSystem" => system.unwrap_or(true),
        _ => true,
    }
}

/// A tap's: the keys' state now flipped, so the first tap always changes what they do; on again is Enabled, never
/// back to 跟随系统.
pub fn feedback_flipped(mode: &str, system: Option<bool>) -> &'static str {
    if feedback_on(mode, system) { FEEDBACK_OFF } else { "Enabled" }
}

const FEEDBACK_OFF: &str = "Disabled";

/// The 候选词注音 command's: the engine's `CandidateReading` from `now`, off, or back to the style it `last` had (拼音 by
/// default).
pub fn reading_flipped(now: &str, last: &str) -> &'static str {
    match (now, last) {
        ("Pinyin" | "Zhuyin", _) => "Off",
        (_, "Zhuyin") => "Zhuyin",
        _ => "Pinyin",
    }
}

/// Whether a user-arranged `raw` predates 手写 on the list: 0.6.0's (none in it), or with `first_look` the first test
/// build's (unticked before the divider). One the user moved or unticked since stays so.
pub fn handwriting_never_offered(raw: &str, first_look: bool) -> bool {
    if raw.is_empty() {
        return false;
    }
    let key = Button::Handwriting.key();
    let mut before = raw.split(',').take_while(|t| *t != DIVIDER);
    let first = raw.split(',').find(|t| t.strip_prefix(HIDDEN).unwrap_or(t) == key);
    first.is_none_or(|t| first_look && t.starts_with(HIDDEN) && before.any(|b| b == t))
}

/// What the field, the input method and the keyboard let the buttons do.
#[derive(Clone, Copy, Debug, Default)]
pub struct Situation {
    pub voice: bool,
    pub trad_simp: bool,
    pub one_handed: bool,
    pub keyboards: bool,
    /// Not a password field nor English; else greyed in its place.
    pub handwriting: bool,
    pub word_hint: bool,
    pub full_width: bool,
    pub punctuation: bool,
    pub number_row: bool,
}

impl Situation {
    pub fn offers(&self, button: Button) -> bool {
        match button {
            Button::Voice => self.voice,
            Button::Handwriting => self.handwriting,
            Button::TradSimp => self.trad_simp,
            Button::OneHanded => self.one_handed,
            Button::Keyboard => self.keyboards,
            Button::WordHint => self.word_hint,
            Button::FullWidth => self.full_width,
            Button::Punctuation => self.punctuation,
            Button::NumberRow => self.number_row,
            _ => true,
        }
    }
}

/// `unavailable` drawn greyed in their place, a tap saying why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Layout {
    pub toolbar: Vec<Button>,
    pub pinned: Vec<Button>,
    pub unavailable: Vec<Button>,
}

impl Layout {
    /// Nothing of the toolbar's to show: the menu key is ⋯ itself.
    pub fn more_only(&self) -> bool {
        self.toolbar.iter().all(|b| *b == Button::More)
    }

    /// Equal slots of about `preferred_px`: menu key first, `pinned` last, at least [MIDDLE_SLOTS] between, open or shut
    /// alike so nothing moves. Toolbar buttons with no slot go to ⋯'s panel. `row_px` 0 (not laid out): all on the
    /// toolbar. `reserved` slots of the middle are a pet's in the bar: as many and as wide, fewer for the toolbar.
    pub fn slots(&self, row_px: i32, preferred_px: i32, reserved: i32) -> Slots {
        if row_px <= 0 || preferred_px <= 0 {
            return Slots { count: 0, cell_px: preferred_px, toolbar: self.toolbar.clone(), overflow: vec![] };
        }
        let pinned = self.pinned.len() as i32;
        let count = ((row_px + preferred_px / 2) / preferred_px).max(1 + MIDDLE_SLOTS + pinned);
        // ⋯ is the toolbar's last, always
        let others = &self.toolbar[..self.toolbar.len() - 1];
        let room = (count - 1 - pinned - 1 - reserved).max(0) as usize;
        let (on, overflow) = others.split_at(room.min(others.len()));
        let toolbar = [on, &[Button::More]].concat();
        Slots { count, cell_px: row_px / count, toolbar, overflow: overflow.into() }
    }
}

/// `overflow`: the toolbar's with no slot, in ⋯'s panel in this order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Slots {
    pub count: i32,
    pub cell_px: i32,
    pub toolbar: Vec<Button>,
    pub overflow: Vec<Button>,
}

/// 单词提示, English's setting flipped on the bar: not in a code field, where the switch would change nothing.
pub fn word_hint_offered(im: &str, capabilities: i64) -> bool {
    im == im::ENGLISH && !crate::english_field::is_code(capabilities)
}

/// On unless set off; `stored` is English's `EnglishSuggest`.
pub fn word_hint_on(stored: Option<&str>) -> bool {
    stored != Some("False")
}

/// The `EnglishSuggest` a tap stores.
pub fn word_hint_flipped(stored: Option<&str>) -> &'static str {
    if word_hint_on(stored) { "False" } else { "True" }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cursor_arrows_are_not_on_the_bar_till_ticked() {
        let arrows = [Button::CursorLeft, Button::CursorRight];
        let everything = Situation { voice: true, ..Situation::default() };
        for raw in ["", "undo,redo,cursor_move,clipboard,quick_input,|,emoji,handwriting,voice,hide"] {
            let config = ToolbarConfig::parse(raw);
            let found: Vec<_> = config.toolbar.iter().filter(|i| arrows.contains(&i.button)).copied().collect();
            assert_eq!(found, arrows.map(|button| Item { button, shown: false }), "{raw}");
            assert!(config.layout(&everything).toolbar.iter().all(|b| !arrows.contains(b)), "{raw}");
        }
        let ticked = ToolbarConfig::parse("cursor_left,cursor_right,undo,|,hide").layout(&everything);
        assert_eq!(ticked.toolbar, [Button::CursorLeft, Button::CursorRight, Button::Undo, Button::More]);
        let stored = ToolbarConfig::parse("cursor_left,-cursor_right,|,hide").serialize();
        assert!(stored.starts_with("cursor_left,-cursor_right,"), "{stored}");
    }

    #[test]
    fn sound_and_vibration_flip_what_the_keys_do_now() {
        assert!(feedback_on("Enabled", Some(false)) && !feedback_on("Disabled", Some(true)));
        assert!(feedback_on("FollowingSystem", Some(true)) && !feedback_on("FollowingSystem", Some(false)));
        assert!(feedback_on("FollowingSystem", None), "unread, played by the system's own switch");
        assert_eq!(feedback_flipped("FollowingSystem", Some(true)), "Disabled");
        // the system's off: the first tap turns it on rather than writing an off that changes nothing
        assert_eq!(feedback_flipped("FollowingSystem", Some(false)), "Enabled");
        assert_eq!(feedback_flipped("Enabled", Some(false)), "Disabled");
        assert_eq!(feedback_flipped("Disabled", None), "Enabled");
    }

    #[test]
    fn sound_and_vibration_come_hidden_on_the_toolbar_also_to_a_stored_list_without_them() {
        let hidden = |c: &ToolbarConfig, b: Button| c.toolbar.contains(&Item { button: b, shown: false });
        for config in [ToolbarConfig::default(), ToolbarConfig::parse("undo,redo,|,emoji,hide")] {
            assert!(hidden(&config, Button::KeySound) && hidden(&config, Button::Vibration));
        }
        assert_eq!(Button::KeySound.key(), "key_sound");
        assert_eq!(Button::Vibration.key(), "vibration");
    }
}
