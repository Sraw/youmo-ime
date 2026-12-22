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
    /// 🌐: a tap the next input method, a long press the system's list of them, as the key's.
    Globe,
}

impl Button {
    pub const ALL: [Self; 27] = [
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
        Self::Globe,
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
            Self::Globe => "globe",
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

/// Where a button is: on the toolbar, shown once it is opened, or pinned at either side of the bar, always shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Toolbar,
    Left,
    Right,
}

impl Place {
    pub const ALL: [Self; 3] = [Self::Toolbar, Self::Left, Self::Right];

    /// The iOS and HarmonyOS pages' and menus' name of it.
    pub fn key(self) -> &'static str {
        ["toolbar", "left", "right"][self as usize]
    }
}

/// Stored as one list, [DIVIDER] between the toolbar's, those at the right and those at the left. A button new in a
/// later version comes in hidden, the toolbar's last; only ticked ones are pinned.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolbarConfig {
    pub toolbar: Vec<Item>,
    /// At the bar's right.
    pub pinned: Vec<Item>,
    /// At the bar's left, after the menu key. Last in the stored list: a version before it reads them as the right's.
    pub left: Vec<Item>,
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
            toolbar: [items(true, &[Undo, Redo, CursorMove, Clipboard, Globe]), items(false, &hidden)].concat(),
            pinned: items(true, &[Emoji, Handwriting, Voice, Hide]),
            left: vec![],
        }
    }
}

/// What a long press on a button offers, in this order ([choices]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    PinLeft,
    PinRight,
    /// Back on the toolbar, shown.
    Unpin,
    /// Unticked on the toolbar.
    Remove,
    /// The toolbar's settings page.
    Settings,
    /// From ⋯'s panel: on the toolbar, shown, for one that is on no part of the bar.
    Show,
}

impl Choice {
    pub const ALL: [Self; 6] = [Self::PinLeft, Self::PinRight, Self::Unpin, Self::Remove, Self::Settings, Self::Show];

    /// The iOS and HarmonyOS menus' name of it.
    pub fn key(self) -> &'static str {
        ["pin_left", "pin_right", "unpin", "remove", "settings", "show"][self as usize]
    }

    pub fn of_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|c| c.key() == key)
    }
}

impl Button {
    pub fn of_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|b| b.key() == key)
    }
}

pub fn choices(place: Place) -> &'static [Choice] {
    use Choice::*;
    match place {
        Place::Toolbar => &[PinLeft, PinRight, Remove, Settings],
        Place::Left => &[PinRight, Unpin, Remove, Settings],
        Place::Right => &[PinLeft, Unpin, Remove, Settings],
    }
}

/// On the toolbar every long press is the menu; pinned, 🌐's and the arrows' keep their own (the system's list of input
/// methods, a held arrow repeating), the others' are the menu.
pub fn long_press_is_menu(button: Button, place: Place) -> bool {
    // ⋯ and a password's 数字行 are no setting's: nowhere to move them
    let own =
        matches!(button, Button::Globe | Button::CursorLeft | Button::CursorRight | Button::More | Button::NumberRow);
    place == Place::Toolbar && Button::settable().any(|b| b == button) || !own
}

/// The bar a button has to fit on: `menu`, whether the menu key takes a slot ([menu_key_shown]); `instead`, whose
/// slot one more on the open toolbar takes now ([Slots::instead]).
#[derive(Clone, Copy, Debug)]
pub struct Room {
    pub row_px: i32,
    pub preferred_px: i32,
    pub menu: bool,
    pub instead: Option<Button>,
}

/// The menu key is on the bar unless taken off, and always for a screen reader, which has no other way to open the
/// toolbar.
pub fn menu_key_shown(setting: bool, screen_reader: bool) -> bool {
    setting || screen_reader
}

/// One line of the settings page: a section's heading, or a button under it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row {
    Section(Place),
    Button(Item),
}

impl ToolbarConfig {
    /// Empty is the default; an unknown or repeated key, and ⋯ and 数字行, dropped; a missing button put in hidden on the
    /// toolbar, but 🌐 shown after the toolbar's last shown one, as a bar arranged before it would not show it at all.
    /// An unticked one at either side is the toolbar's, unticked.
    pub fn parse(raw: &str) -> Self {
        if raw.is_empty() {
            return Self::default();
        }
        let mut lists = [Vec::new(), Vec::new(), Vec::new()];
        let mut missing: Vec<Button> = Button::settable().collect();
        let mut past = 0;
        for token in raw.split(',') {
            if token == DIVIDER {
                past = (past + 1).min(2);
                continue;
            }
            let key = token.strip_prefix(HIDDEN);
            let shown = key.is_none();
            if let Some(i) = missing.iter().position(|b| b.key() == key.unwrap_or(token)) {
                lists[past].push(Item { button: missing.remove(i), shown });
            }
        }
        let [mut toolbar, mut pinned, mut left] = lists;
        for side in [&mut left, &mut pinned] {
            toolbar.extend(side.iter().filter(|i| !i.shown));
            side.retain(|i| i.shown);
        }
        let globe_new = missing.contains(&Button::Globe);
        toolbar.extend(missing.into_iter().filter(|b| *b != Button::Globe).map(|button| Item { button, shown: false }));
        let mut config = Self { toolbar, pinned, left };
        if globe_new {
            config.put_on_toolbar(Item { button: Button::Globe, shown: true });
        }
        config
    }

    pub fn serialize(&self) -> String {
        let told = |i: &Item| if i.shown { i.button.key().to_owned() } else { format!("{HIDDEN}{}", i.button.key()) };
        let mut all: Vec<String> = self.toolbar.iter().map(told).collect();
        all.push(DIVIDER.to_owned());
        all.extend(self.pinned.iter().map(told));
        if !self.left.is_empty() {
            all.push(DIVIDER.to_owned());
            all.extend(self.left.iter().map(told));
        }
        all.join(",")
    }

    /// Every one pinned shows however narrow the bar; an unavailable 手写 keeps its place so nothing moves on 中/英. A
    /// password's 数字行 first, so the narrowest toolbar still has it.
    pub fn layout(&self, situation: &Situation) -> Layout {
        let shows = |i: &&Item| i.shown && (i.button == Button::Handwriting || situation.offers(i.button));
        let shown = |items: &[Item]| items.iter().filter(shows).map(|i| i.button).collect::<Vec<_>>();
        let mut toolbar = shown(&self.toolbar);
        if situation.number_row {
            toolbar.insert(0, Button::NumberRow);
        }
        toolbar.push(Button::More);
        let unavailable = if situation.handwriting { vec![] } else { vec![Button::Handwriting] };
        Layout {
            toolbar,
            pinned: shown(&self.pinned),
            left: shown(&self.left),
            unavailable,
            menu: !situation.menu_hidden,
        }
    }

    pub fn place(&self, button: Button) -> Place {
        let has = |items: &[Item]| items.iter().any(|i| i.button == button);
        if has(&self.left) {
            Place::Left
        } else if has(&self.pinned) {
            Place::Right
        } else {
            Place::Toolbar
        }
    }

    /// What a long press offers on a button of ⋯'s panel, as [choices] has it for one the bar has too; `None` is a button
    /// no bar can have (按键). Always this menu: none in the panel has a long press of its own.
    pub fn panel_choices(&self, button: Option<Button>) -> &'static [Choice] {
        use Choice::*;
        match button.filter(|b| Button::settable().any(|s| s == *b)) {
            None => &[Settings],
            Some(b) if self.shows(b) => choices(self.place(b)),
            Some(_) => &[PinLeft, PinRight, Show, Settings],
        }
    }

    /// Whether it shows anywhere, on the toolbar when opened or pinned.
    pub fn shows(&self, button: Button) -> bool {
        [&self.toolbar, &self.pinned, &self.left].iter().any(|l| l.iter().any(|i| i.button == button && i.shown))
    }

    /// As [Choice] has it; None where a pin would leave less than [MIDDLE_SLOTS] between the two sides in `room`,
    /// counting those the keyboard `has`, or where the open toolbar has no slot for a button at all. [Choice::Show] on a
    /// full one takes `room.instead`'s, which goes to ⋯'s panel. [Choice::Settings] changes nothing.
    pub fn edited(&self, button: Button, choice: Choice, room: Room, has: impl Fn(Button) -> bool) -> Option<Self> {
        let mut c = self.clone();
        let was = c.take(button);
        let shown = Item { button, shown: true };
        match choice {
            Choice::PinLeft => c.left.push(shown),
            Choice::PinRight => c.pinned.insert(0, shown),
            Choice::Unpin => c.put_on_toolbar(shown),
            Choice::Remove => match was {
                Some((Place::Toolbar, at)) => c.toolbar.insert(at, Item { button, shown: false }),
                _ => c.put_on_toolbar(Item { button, shown: false }),
            },
            Choice::Settings => return Some(self.clone()),
            Choice::Show => {
                // never past the last slot, back into the panel it came from
                match room.instead {
                    None => c.put_on_toolbar(shown),
                    Some(last) => {
                        let at = c.toolbar.iter().position(|i| i.button == last)?;
                        c.toolbar.insert(at, shown);
                    }
                }
                return Some(c);
            }
        }
        (c.sides(&has) <= self.sides(&has) || c.fits(room, has)).then_some(c)
    }

    /// Whether the pinned that the keyboard `has` leave [MIDDLE_SLOTS] between them; any fits a bar not yet laid out.
    pub fn fits(&self, room: Room, has: impl Fn(Button) -> bool) -> bool {
        room.row_px <= 0 || room.preferred_px <= 0 || {
            let count = (room.row_px + room.preferred_px / 2) / room.preferred_px;
            i32::from(room.menu) + self.sides(&has) + MIDDLE_SLOTS <= count
        }
    }

    fn sides(&self, has: impl Fn(Button) -> bool) -> i32 {
        self.left.iter().chain(&self.pinned).filter(|i| i.shown && has(i.button)).count() as i32
    }

    fn take(&mut self, button: Button) -> Option<(Place, usize)> {
        let lists =
            [(Place::Toolbar, &mut self.toolbar), (Place::Left, &mut self.left), (Place::Right, &mut self.pinned)];
        for (place, list) in lists {
            if let Some(at) = list.iter().position(|i| i.button == button) {
                list.remove(at);
                return Some((place, at));
            }
        }
        None
    }

    // after the last shown one: a shown one is seen where the bar has room first, a hidden one sits with the others
    fn put_on_toolbar(&mut self, item: Item) {
        let at = if item.shown {
            self.toolbar.iter().rposition(|i| i.shown).map_or(0, |i| i + 1)
        } else {
            self.toolbar.len()
        };
        self.toolbar.insert(at, item);
    }

    /// The settings page's lines of the buttons the keyboard `has`: the left's, the toolbar's, the right's, each under
    /// its heading.
    pub fn rows(&self, has: impl Fn(Button) -> bool) -> Vec<Row> {
        let section = |place, items: &[Item]| {
            let mine = items.iter().filter(|i| has(i.button)).map(|&i| Row::Button(i));
            std::iter::once(Row::Section(place)).chain(mine).collect::<Vec<_>>()
        };
        [section(Place::Left, &self.left), section(Place::Toolbar, &self.toolbar), section(Place::Right, &self.pinned)]
            .concat()
    }

    /// The page's lines as the user left them: a button is under the heading above it, the left's above every heading.
    /// Those the keyboard has not keep their places, each after the ones it has that were before it, so another
    /// phone's arrangement comes back whole. Read back by [parse], so one unticked at a side goes to the toolbar.
    pub fn arranged(&self, rows: &[Row], has: impl Fn(Button) -> bool) -> Self {
        let mut mine: [Vec<Item>; 3] = Default::default();
        let mut place = Place::Left;
        for row in rows {
            match *row {
                Row::Section(p) => place = p,
                Row::Button(i) => mine[place as usize].push(i),
            }
        }
        let side = |items: &[Item], rows: Vec<Item>| -> Vec<Item> {
            let mut rows = rows.into_iter();
            let mut out: Vec<Item> =
                items.iter().filter_map(|&i| if has(i.button) { rows.next() } else { Some(i) }).collect();
            out.extend(rows);
            out
        };
        let [toolbar, left, pinned] = mine;
        let c = Self {
            toolbar: side(&self.toolbar, toolbar),
            pinned: side(&self.pinned, pinned),
            left: side(&self.left, left),
        };
        Self::parse(&c.serialize())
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
        self.take(Button::Handwriting);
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
    /// The menu key taken off the bar ([menu_key_shown]): its slot the left's.
    pub menu_hidden: bool,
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

/// `unavailable` drawn greyed in their place, a tap saying why. `menu`: the menu key has the first slot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Layout {
    pub toolbar: Vec<Button>,
    pub pinned: Vec<Button>,
    pub left: Vec<Button>,
    pub unavailable: Vec<Button>,
    pub menu: bool,
}

impl Layout {
    /// Nothing of the toolbar's to show: the menu key is ⋯ itself. With no menu key the toolbar opens to ⋯ alone.
    pub fn more_only(&self) -> bool {
        self.menu && self.toolbar.iter().all(|b| *b == Button::More)
    }

    /// Equal slots of about `preferred_px`: the menu key first, `left` after it, `pinned` last, at least [MIDDLE_SLOTS]
    /// between, open or shut alike so nothing moves. Toolbar buttons with no slot go to ⋯'s panel. `row_px` 0 (not laid
    /// out): all on the toolbar. `reserved` slots of the middle are a pet's in the bar: as many and as wide, fewer for
    /// the toolbar.
    pub fn slots(&self, row_px: i32, preferred_px: i32, reserved: i32) -> Slots {
        if row_px <= 0 || preferred_px <= 0 {
            return Slots {
                count: 0,
                cell_px: preferred_px,
                toolbar: self.toolbar.clone(),
                overflow: vec![],
                instead: None,
            };
        }
        let sides = i32::from(self.menu) + (self.left.len() + self.pinned.len()) as i32;
        let count = ((row_px + preferred_px / 2) / preferred_px).max(sides + MIDDLE_SLOTS);
        // ⋯ is the toolbar's last, always
        let others = &self.toolbar[..self.toolbar.len() - 1];
        let room = (count - sides - 1 - reserved).max(0) as usize;
        let (on, overflow) = others.split_at(room.min(others.len()));
        let instead = (others.len() >= room).then(|| *on.last().unwrap_or(&Button::More));
        let toolbar = [on, &[Button::More]].concat();
        Slots { count, cell_px: row_px / count, toolbar, overflow: overflow.into(), instead }
    }
}

/// `overflow`: the toolbar's with no slot, in ⋯'s panel in this order; `instead`: the one with the
/// last slot, which one more shown would take, ⋯ where no button has one; None while a slot is free.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Slots {
    pub count: i32,
    pub cell_px: i32,
    pub toolbar: Vec<Button>,
    pub overflow: Vec<Button>,
    pub instead: Option<Button>,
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
        assert_eq!(
            ticked.toolbar,
            [Button::CursorLeft, Button::CursorRight, Button::Undo, Button::Globe, Button::More]
        );
        let stored = ToolbarConfig::parse("cursor_left,-cursor_right,-globe,|,hide").serialize();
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

    const STORED_073: &str = "undo,redo,cursor_move,clipboard,-quick_input,-trad_simp,-full_width,-punctuation,-floating,\
-one_handed,-habits,-clear_recent,-theme,-input_method_settings,-keyboard,-word_hint,-cursor_left,-cursor_right,\
-key_sound,-vibration,|,emoji,handwriting,voice,hide";

    // 0.7.3's and dev/0.8.0's parse, word for word: what an older version makes of the new list
    fn parse_073(raw: &str) -> [Vec<Item>; 2] {
        let mut lists = [Vec::new(), Vec::new()];
        let mut missing: Vec<Button> = Button::settable().filter(|b| *b != Button::Globe).collect();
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
        [toolbar, pinned]
    }

    const ALL: fn(Button) -> bool = |_| true;

    fn keys(buttons: &[Button]) -> Vec<&'static str> {
        buttons.iter().map(|b| b.key()).collect()
    }

    const EVERYTHING: Situation = Situation {
        voice: true,
        trad_simp: true,
        one_handed: true,
        keyboards: true,
        handwriting: true,
        word_hint: true,
        full_width: true,
        punctuation: true,
        number_row: false,
        menu_hidden: false,
    };

    // @Uat("TB-377")
    #[test]
    fn a_stored_bar_of_0_7_3_reads_as_it_was_with_the_globe_after_the_toolbars_last_shown() {
        let config = ToolbarConfig::parse(STORED_073);
        assert_eq!(config.serialize(), STORED_073.replacen("clipboard,", "clipboard,globe,", 1));
        assert!(config.left.is_empty());
        let layout = config.layout(&EVERYTHING);
        assert_eq!(keys(&layout.toolbar), ["undo", "redo", "cursor_move", "clipboard", "globe", "more"]);
        assert_eq!(keys(&layout.pinned), ["emoji", "handwriting", "voice", "hide"]);
        // one with nothing shown on the toolbar: the globe first, alone
        let bare = ToolbarConfig::parse("-undo,|,hide");
        assert_eq!(bare.toolbar[0], Item { button: Button::Globe, shown: true });
        assert_eq!(ToolbarConfig::parse("").serialize(), ToolbarConfig::default().serialize());
        assert!(ToolbarConfig::default().toolbar.contains(&Item { button: Button::Globe, shown: true }));
    }

    // @Uat("TB-377")
    #[test]
    fn stored_bars_of_0_7_3_and_dev_0_8_0_keep_every_place_and_tick() {
        let stored = [
            STORED_073,
            "-undo,redo,cursor_left,cursor_right,-clipboard,|,theme,emoji,hide",
            "theme,input_method_settings,clear_recent,|,floating,one_handed,hide",
            // unticked at the right, as the old page let it be: off the bar either way
            "undo,redo,|,emoji,-handwriting,voice,hide",
        ];
        let shown = |items: &[Item]| {
            items.iter().filter(|i| i.shown && i.button != Button::Globe).map(|i| i.button).collect::<Vec<_>>()
        };
        for raw in stored {
            let [toolbar, pinned] = parse_073(raw);
            let now = ToolbarConfig::parse(raw);
            assert_eq!(shown(&now.toolbar), shown(&toolbar), "{raw}");
            assert_eq!(shown(&now.pinned), shown(&pinned), "{raw}");
            let every = |c: &[Vec<Item>]| c.iter().flatten().filter(|i| i.button != Button::Globe).count();
            assert_eq!(every(&[now.toolbar.clone(), now.pinned.clone()]), every(&[toolbar, pinned]), "{raw}");
            assert!(now.left.is_empty() && now.toolbar.contains(&Item { button: Button::Globe, shown: true }), "{raw}");
        }
        assert_eq!(ToolbarConfig::parse(""), ToolbarConfig::default());
    }

    // @Uat("TB-377")
    #[test]
    fn the_globe_is_put_in_once_and_then_stays_where_the_user_left_it() {
        let once = ToolbarConfig::parse(STORED_073).serialize();
        let hidden = once.replace("globe", "-globe");
        assert_eq!(ToolbarConfig::parse(&hidden).serialize(), hidden);
        let moved = "globe,undo,|,hide";
        assert!(ToolbarConfig::parse(moved).serialize().starts_with("globe,undo,"));
        assert_eq!(ToolbarConfig::parse(&once).serialize(), once);
    }

    // @Uat("TB-377")
    #[test]
    fn an_older_version_reading_the_new_list_keeps_every_button_the_lefts_at_the_right() {
        let mut config = ToolbarConfig::parse(STORED_073);
        config = config
            .edited(
                Button::Clipboard,
                Choice::PinLeft,
                Room { row_px: 0, preferred_px: 0, menu: true, instead: None },
                ALL,
            )
            .unwrap();
        config = config
            .edited(Button::Globe, Choice::PinLeft, Room { row_px: 0, preferred_px: 0, menu: true, instead: None }, ALL)
            .unwrap();
        let stored = config.serialize();
        assert!(stored.ends_with(",|,clipboard,globe"), "{stored}");
        let [toolbar, pinned] = parse_073(&stored);
        assert_eq!(
            pinned.iter().map(|i| i.button.key()).collect::<Vec<_>>(),
            ["emoji", "handwriting", "voice", "hide", "clipboard"],
            "the left's shown at the right; 🌐 unknown there"
        );
        let shown: Vec<_> = toolbar.iter().filter(|i| i.shown).map(|i| i.button.key()).collect();
        assert_eq!(shown, ["undo", "redo", "cursor_move"]);
        assert_eq!(toolbar.len() + pinned.len(), Button::settable().count() - 1, "none lost but 🌐");
        assert_eq!(ToolbarConfig::parse(&stored), config, "and the new reads it back");
    }

    #[test]
    fn an_unticked_one_at_a_side_is_the_toolbars_unticked() {
        let config = ToolbarConfig::parse("undo,|,emoji,-voice,hide,|,-clipboard,theme");
        assert_eq!(keys(&config.pinned.iter().map(|i| i.button).collect::<Vec<_>>()), ["emoji", "hide"]);
        assert_eq!(config.left, [Item { button: Button::Theme, shown: true }]);
        assert!(config.toolbar.contains(&Item { button: Button::Voice, shown: false }));
        assert!(config.toolbar.contains(&Item { button: Button::Clipboard, shown: false }));
        assert!(!config.shows(Button::Voice) && config.shows(Button::Theme));
        // a third divider and on: still the left's
        assert_eq!(ToolbarConfig::parse("undo,|,hide,|,theme,|,emoji").left.len(), 2);
    }

    #[test]
    fn the_left_comes_after_the_menu_key_or_takes_its_slot_and_the_middle_keeps_two() {
        let config = ToolbarConfig::parse("undo,redo,cursor_move,|,hide,|,globe");
        let layout = config.layout(&EVERYTHING);
        assert_eq!(keys(&layout.left), ["globe"]);
        // 8 slots: the menu key, 🌐, ⌄ and ⋯ leave 4, more than the 3 shown
        let slots = layout.slots(800, 100, 0);
        assert_eq!(slots.count, 8);
        assert_eq!(keys(&slots.toolbar), ["undo", "redo", "cursor_move", "more"]);
        let hidden = config.layout(&Situation { menu_hidden: true, ..EVERYTHING });
        assert!(!hidden.menu);
        let wider = hidden.slots(800, 100, 0);
        assert_eq!(wider.toolbar.len(), slots.toolbar.len(), "all on already");
        let narrow = layout.slots(300, 100, 0);
        assert_eq!(narrow.count, 1 + 1 + MIDDLE_SLOTS + 1, "never fewer than the middle's two");
        assert_eq!(keys(&narrow.toolbar), ["undo", "more"]);
        assert_eq!(keys(&hidden.slots(300, 100, 0).toolbar), ["undo", "more"], "one fewer slot, as many in the middle");
        assert!(
            !hidden.more_only()
                && !ToolbarConfig::parse("-undo,|,hide")
                    .layout(&Situation { menu_hidden: true, ..EVERYTHING })
                    .more_only()
        );
        assert!(ToolbarConfig::parse("-undo,-globe,|,hide").layout(&EVERYTHING).more_only());
    }

    #[test]
    fn a_long_press_pins_unpins_and_removes() {
        let wide = Room { row_px: 1080, preferred_px: 120, menu: true, instead: None };
        let c = ToolbarConfig::parse(STORED_073);
        let left = c.edited(Button::Clipboard, Choice::PinLeft, wide, ALL).unwrap();
        assert_eq!(left.place(Button::Clipboard), Place::Left);
        assert!(!left.toolbar.iter().any(|i| i.button == Button::Clipboard));
        let right = left.edited(Button::Clipboard, Choice::PinRight, wide, ALL).unwrap();
        assert_eq!(right.pinned[0], Item { button: Button::Clipboard, shown: true }, "inside, ⌄ kept at the edge");
        assert!(right.left.is_empty());
        let back = right.edited(Button::Clipboard, Choice::Unpin, wide, ALL).unwrap();
        let shown: Vec<_> = back.toolbar.iter().filter(|i| i.shown).map(|i| i.button.key()).collect();
        assert_eq!(shown, ["undo", "redo", "cursor_move", "globe", "clipboard"]);
        let gone = c.edited(Button::Redo, Choice::Remove, wide, ALL).unwrap();
        assert_eq!(gone.toolbar[1], Item { button: Button::Redo, shown: false }, "unticked where it was");
        let off = c.edited(Button::Voice, Choice::Remove, wide, ALL).unwrap();
        assert!(!off.shows(Button::Voice) && off.place(Button::Voice) == Place::Toolbar);
        assert_eq!(c.edited(Button::Voice, Choice::Settings, wide, ALL), Some(c.clone()));
    }

    // @Uat("TB-381")
    #[test]
    fn a_long_press_in_the_panel_offers_what_the_button_can_do_from_where_it_is() {
        use Choice::*;
        let c = ToolbarConfig::parse("undo,globe,cursor_left,-theme,|,emoji,hide,|,floating");
        // on the toolbar, in the panel for want of a slot: as on the open bar, 🌐 and an arrow too
        for b in [Button::Undo, Button::Globe, Button::CursorLeft] {
            assert_eq!(c.panel_choices(Some(b)), [PinLeft, PinRight, Remove, Settings], "{b:?}");
        }
        assert_eq!(c.panel_choices(Some(Button::Theme)), [PinLeft, PinRight, Show, Settings], "on no part of the bar");
        assert_eq!(c.panel_choices(Some(Button::Floating)), choices(Place::Left), "the panel's own, pinned as well");
        assert_eq!(c.panel_choices(Some(Button::Emoji)), choices(Place::Right));
        for none in [None, Some(Button::More), Some(Button::NumberRow)] {
            assert_eq!(c.panel_choices(none), [Settings], "{none:?}");
        }
        assert!(Choice::ALL.iter().all(|c| Choice::of_key(c.key()) == Some(*c)));
    }

    // @Uat("TB-381")
    #[test]
    fn one_put_on_the_toolbar_from_the_panel_has_a_slot_the_last_ones_where_none_is_free() {
        let c = ToolbarConfig::parse("undo,redo,-theme,-globe,|,hide");
        // the menu key, ⌄ and ⋯ leave 2 of 5 slots, both taken; 3 of 6
        let slots = |c: &ToolbarConfig, px, pet| c.layout(&EVERYTHING).slots(px, 100, pet);
        let show = |px, pet| {
            let instead = slots(&c, px, pet).instead;
            c.edited(Button::Theme, Choice::Show, Room { row_px: px, preferred_px: 100, menu: true, instead }, ALL)
        };
        assert_eq!((slots(&c, 600, 0).instead, slots(&c, 0, 0).instead), (None, None));
        assert_eq!(keys(&slots(&show(600, 0).unwrap(), 600, 0).toolbar), ["undo", "redo", "theme", "more"]);
        assert_eq!(slots(&c, 500, 0).instead, Some(Button::Redo));
        let full = slots(&show(500, 0).unwrap(), 500, 0);
        assert_eq!((keys(&full.toolbar), keys(&full.overflow)), (vec!["undo", "theme", "more"], vec!["redo"]));
        // a pet's slot is no button's; no slot at all, or a password's 数字行 in the only one: refused
        assert_eq!(slots(&c, 600, 1).instead, Some(Button::Redo));
        assert_eq!(show(500, 2), None);
        let password = c.layout(&Situation { number_row: true, ..EVERYTHING }).slots(400, 100, 0);
        assert_eq!(password.instead, Some(Button::NumberRow));
    }

    #[test]
    fn a_pin_the_bar_has_no_room_for_is_refused_and_a_move_across_never() {
        // 9 slots: menu, 4 at the right, 2 between: two more pinned fit, a third does not
        let room = Room { row_px: 900, preferred_px: 100, menu: true, instead: None };
        let c = ToolbarConfig::parse(STORED_073);
        let one = c.edited(Button::Undo, Choice::PinLeft, room, ALL).unwrap();
        let two = one.edited(Button::Redo, Choice::PinRight, room, ALL).unwrap();
        assert!(two.fits(room, ALL));
        let no_handwriting = |b: Button| b != Button::Handwriting;
        assert!(
            two.edited(Button::Globe, Choice::PinLeft, room, no_handwriting).is_some(),
            "one the keyboard lacks takes no room"
        );
        assert_eq!(two.edited(Button::Globe, Choice::PinLeft, room, ALL), None);
        assert!(
            two.edited(Button::Globe, Choice::PinLeft, Room { menu: false, ..room }, ALL).is_some(),
            "the menu key's slot"
        );
        assert!(two.edited(Button::Undo, Choice::PinRight, room, ALL).is_some(), "across: no more pinned");
        assert!(two.edited(Button::Undo, Choice::Unpin, room, ALL).is_some());
        assert!(two.fits(Room { row_px: 0, ..room }, ALL), "not laid out");
    }

    #[test]
    fn the_settings_page_lists_the_three_and_reads_them_back() {
        let c = ToolbarConfig::parse("undo,-redo,|,hide,|,globe");
        let rows = c.rows(ALL);
        assert_eq!(rows[0], Row::Section(Place::Left));
        assert_eq!(rows[1], Row::Button(Item { button: Button::Globe, shown: true }));
        assert_eq!(rows[2], Row::Section(Place::Toolbar));
        assert_eq!(rows.iter().filter(|r| matches!(r, Row::Section(_))).count(), 3);
        assert_eq!(c.arranged(&rows, ALL), c);
        // undo dragged under the right's heading, globe above the first heading, voice unticked at the right
        let mut moved: Vec<Row> =
            rows.iter().copied().filter(|r| !matches!(r, Row::Button(Item { button: Button::Undo, .. }))).collect();
        moved.push(Row::Button(Item { button: Button::Undo, shown: true }));
        moved.push(Row::Button(Item { button: Button::Voice, shown: false }));
        moved.swap(0, 1);
        let read = c.arranged(&moved, ALL);
        assert_eq!(read.place(Button::Undo), Place::Right);
        assert_eq!(read.place(Button::Globe), Place::Left);
        assert_eq!(read.place(Button::Voice), Place::Toolbar);
        assert!(!read.shows(Button::Voice));
    }

    #[test]
    fn the_number_row_and_more_have_no_menu() {
        assert!(!long_press_is_menu(Button::NumberRow, Place::Toolbar));
        assert!(!long_press_is_menu(Button::More, Place::Toolbar));
    }

    #[test]
    fn the_globe_and_the_arrows_keep_their_long_press_when_pinned() {
        for button in [Button::Globe, Button::CursorLeft, Button::CursorRight] {
            assert!(long_press_is_menu(button, Place::Toolbar));
            assert!(!long_press_is_menu(button, Place::Left) && !long_press_is_menu(button, Place::Right));
        }
        assert!(long_press_is_menu(Button::Clipboard, Place::Right));
        assert_eq!(choices(Place::Toolbar), [Choice::PinLeft, Choice::PinRight, Choice::Remove, Choice::Settings]);
        assert_eq!(choices(Place::Left)[0], Choice::PinRight);
        assert!(menu_key_shown(false, true) && !menu_key_shown(false, false));
    }
}
