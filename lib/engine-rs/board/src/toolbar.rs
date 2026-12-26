// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The bar's buttons, where the user put them and which show (ime-core's `ToolbarConfig` and `WordHint`).

use youmo_engine::runtime::im;

/// The bar's buttons but the menu key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Undo,
    Redo,
    CursorMove,
    Clipboard,
    /// ⋯, its panel's own button: anywhere but in there.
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
    /// 按键: its settings page.
    KeySettings,
    /// 悬浮语音键盘. Not on iOS, whose keyboards have no microphone.
    VoiceBoard,
}

impl Button {
    pub const ALL: [Self; 29] = [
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
        Self::KeySettings,
        Self::VoiceBoard,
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
            Self::KeySettings => "key_settings",
            Self::VoiceBoard => "voice_board",
        }
    }

    /// Those the user places.
    pub fn settable() -> impl Iterator<Item = Self> {
        Self::ALL.into_iter().filter(|b| *b != Self::NumberRow)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Item {
    pub button: Button,
    pub shown: bool,
}

/// Where a button is, one place at a time: on the toolbar, shown once it is opened; pinned at either side of the bar,
/// always shown; in ⋯'s panel; hidden, seen on the settings page alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Toolbar,
    Left,
    Right,
    Panel,
    Hidden,
}

impl Place {
    pub const ALL: [Self; 5] = [Self::Toolbar, Self::Left, Self::Right, Self::Panel, Self::Hidden];

    /// The iOS and HarmonyOS pages' and menus' name of it.
    pub fn key(self) -> &'static str {
        ["toolbar", "left", "right", "panel", "hidden"][self as usize]
    }

    pub fn of_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.key() == key)
    }
}

/// Stored as one list, [DIVIDER] between the toolbar's, those at the right and those at the left; then [IN_PANEL] and
/// [AWAY] before the name of one off the bar (`-` in the list) whose place the user chose. Older versions skip those, so
/// their `-` stays what it was: off the bar. Without one it is in the panel where the platform's [Own] has it, else
/// hidden, as both were before there was a choice. [ONE_HOME] beside them: the user has moved one since, and each has
/// one home; till then the panel repeats its own that are on the bar. [TWO_KEPT] too: none put on a side yet. A list without [More](Button::More) has it as every
/// one did before it could be moved: the open toolbar's last.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolbarConfig {
    pub toolbar: Vec<Item>,
    /// At the bar's right.
    pub pinned: Vec<Item>,
    /// At the bar's left, after the menu key. Last in the stored list: a version before it reads them as the right's.
    pub left: Vec<Item>,
    /// Put in the panel by the user, the newest last.
    in_panel: Vec<Button>,
    /// Hidden by the user.
    away: Vec<Button>,
    one_home: bool,
    /// The user has put one on a side, which may take the middle's two slots since.
    middle_free: bool,
    /// A newer version's names, of the toolbar's, the right's and the left's part of the list: written back as they were.
    unknown: [Vec<String>; 3],
    own: &'static Own,
}

/// What a platform's ⋯ panel has unless put elsewhere, in this order.
#[derive(Debug, PartialEq, Eq)]
pub struct Own {
    pub buttons: &'static [Button],
    /// Those in it even while on the bar, till the user moves one.
    pub repeated: &'static [Button],
    /// How many of `buttons` stand before the toolbar's with no slot.
    pub first: usize,
}

const DIVIDER: &str = "|";
const HIDDEN: char = '-';
const IN_PANEL: char = '+';
const AWAY: char = '!';
const ONE_HOME: &str = "+";
const TWO_KEPT: &str = "++";

/// Android's.
pub const PANEL: &Own = &Own { buttons: ANDROIDS, repeated: ANDROIDS, first: 0 };

const ANDROIDS: &[Button] = &[
    Button::Theme,
    Button::InputMethodSettings,
    Button::KeySettings,
    Button::Keyboard,
    Button::OneHanded,
    Button::Floating,
    Button::VoiceBoard,
    Button::Habits,
    Button::ClearRecent,
    Button::TradSimp,
    Button::Punctuation,
    Button::FullWidth,
];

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
            KeySettings,
            VoiceBoard,
        ];
        Self {
            toolbar: [items(true, &[Undo, Redo, CursorMove, Clipboard, Globe]), items(false, &hidden)].concat(),
            pinned: items(true, &[Emoji, Handwriting, Voice, Hide]),
            left: vec![],
            in_panel: vec![],
            away: vec![],
            one_home: false,
            middle_free: false,
            unknown: Default::default(),
            own: PANEL,
        }
    }
}

impl Button {
    pub fn of_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|b| b.key() == key)
    }
}

/// Pinned, 🌐's long press and the arrows' are their own (the system's list of input methods, a held arrow repeating);
/// every other is the menu of [ToolbarConfig::menu].
pub fn long_press_is_menu(button: Button, place: Place) -> bool {
    let own = matches!(button, Button::Globe | Button::CursorLeft | Button::CursorRight);
    // a password's 数字行 is no setting's: nowhere to move it
    Button::settable().any(|b| b == button) && !(own && matches!(place, Place::Left | Place::Right))
}

/// The bar a button has to fit on: `menu`, whether the menu key takes a slot ([menu_key_shown]); `reserved`, as
/// [Layout::slots]'.
#[derive(Clone, Copy, Debug)]
pub struct Room {
    pub row_px: i32,
    pub preferred_px: i32,
    pub menu: bool,
    pub reserved: i32,
    /// 数字行 has one of the toolbar's slots, in a password field ([Situation::number_row]).
    pub digits: bool,
}

/// The one menu of where a button goes: a long press's on the bar and in ⋯'s panel, a tap's on the settings page. The
/// places in this order; the page ticks `here`, the keyboard leaves it out. `here` is none for a toolbar button
/// with no slot: it is in the panel, and choosing the toolbar brings it back to one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Menu {
    pub here: Option<Place>,
    /// Whether the bar has room for it there.
    pub places: Vec<(Place, bool)>,
    /// The toolbar has no room for want of two free slots, its own and the menu key's, with ⋯ in that key's place now:
    /// one may be in view, so the bar is not said to be full.
    pub two_free: bool,
    /// Whether it can go one to the left or the right among those beside it.
    pub steps: [bool; 2],
}

/// A button put somewhere, and those that lost their slot on the bar by it, now first in ⋯'s panel.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Moved {
    pub config: ToolbarConfig,
    pub displaced: Vec<Button>,
}

impl Moved {
    /// `raw` itself where nothing moved, so a bar never arranged stays one.
    pub fn stored(&self, raw: &str) -> String {
        if ToolbarConfig::parse_for(raw, self.config.own) == self.config {
            raw.to_owned()
        } else {
            self.config.serialize()
        }
    }
}

/// The settings page: the bar shut and open and ⋯'s panel as `slots` has them, and the hidden; each once, as the first
/// change makes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Page {
    pub layout: Layout,
    pub slots: Slots,
    pub hidden: Vec<Button>,
}

/// The menu key is on the bar unless taken off, and always for a screen reader, which has no other way to open the
/// toolbar; where there is nothing to open ([Layout::menu]) there is none.
pub fn menu_key_shown(setting: bool, screen_reader: bool) -> bool {
    setting || screen_reader
}

impl ToolbarConfig {
    /// Empty is the default; a repeated key and 数字行 dropped; a missing button but ⋯ put in off the bar, 🌐 shown after
    /// the toolbar's last shown one, as a bar arranged before it would not show it at all. An unticked one at either
    /// side is the toolbar's, unticked.
    pub fn parse(raw: &str) -> Self {
        Self::parse_for(raw, PANEL)
    }

    /// [Self::parse] where ⋯'s panel has `own` in it as it comes.
    pub fn parse_for(raw: &str, own: &'static Own) -> Self {
        if raw.is_empty() {
            return Self { own, ..Self::default() };
        }
        let mut lists = [Vec::new(), Vec::new(), Vec::new()];
        let mut missing: Vec<Button> = Button::settable().collect();
        let (mut in_panel, mut away) = (Vec::new(), Vec::new());
        let mut unknown: [Vec<String>; 3] = Default::default();
        let (mut past, mut one_home, mut two_kept) = (0, false, false);
        for token in raw.split(',') {
            if token == DIVIDER {
                past = (past + 1).min(2);
                continue;
            }
            one_home |= token == ONE_HOME;
            two_kept |= token == TWO_KEPT;
            let bare = token.strip_prefix([HIDDEN, IN_PANEL, AWAY]).unwrap_or(token);
            let Some(button) = Button::of_key(bare) else {
                let name = !bare.is_empty() && bare.bytes().all(|c| c.is_ascii_lowercase() || c == b'_');
                if name && !unknown.iter().flatten().any(|t| t == token) {
                    unknown[past].push(token.to_owned());
                }
                continue;
            };
            match token.strip_suffix(bare) {
                Some("+") => in_panel.push(button),
                Some("!") => away.push(button),
                mark => {
                    if let Some(i) = missing.iter().position(|b| *b == button) {
                        missing.remove(i);
                        lists[past].push(Item { button, shown: mark == Some("") });
                    }
                }
            }
        }
        let [mut toolbar, mut pinned, mut left] = lists;
        for side in [&mut left, &mut pinned] {
            toolbar.extend(side.iter().filter(|i| !i.shown));
            side.retain(|i| i.shown);
        }
        let globe_new = missing.contains(&Button::Globe);
        let off = |b: &Button| ![Button::Globe, Button::More].contains(b);
        toolbar.extend(missing.into_iter().filter(off).map(|button| Item { button, shown: false }));
        let mut config =
            Self { toolbar, pinned, left, in_panel: vec![], away: vec![], one_home, middle_free: false, unknown, own };
        if globe_new {
            config.put_on_toolbar(Item { button: Button::Globe, shown: true });
        }
        // a mark beside a shown one is a leftover, and the first of two is meant
        for (button, panel) in in_panel.into_iter().map(|b| (b, true)).chain(away.into_iter().map(|b| (b, false))) {
            let own_panel = panel && button == Button::More;
            let off = Button::settable().any(|b| b == button) && !config.shows(button) && !own_panel;
            if off && !config.in_panel.contains(&button) && !config.away.contains(&button) {
                (if panel { &mut config.in_panel } else { &mut config.away }).push(button);
                config.one_home = true;
            }
        }
        config.middle_free = config.one_home && !two_kept;
        config
    }

    pub fn serialize(&self) -> String {
        let told = |i: &Item| if i.shown { i.button.key().to_owned() } else { format!("{HIDDEN}{}", i.button.key()) };
        let part = |items: &[Item], unknown: &[String]| -> Vec<String> {
            items.iter().map(told).chain(unknown.iter().cloned()).collect()
        };
        let mut all = part(&self.toolbar, &self.unknown[0]);
        all.push(DIVIDER.to_owned());
        all.extend(part(&self.pinned, &self.unknown[1]));
        let left = part(&self.left, &self.unknown[2]);
        if !left.is_empty() {
            all.push(DIVIDER.to_owned());
            all.extend(left);
        }
        all.extend(self.one_home.then(|| ONE_HOME.to_owned()));
        all.extend((self.one_home && !self.middle_free).then(|| TWO_KEPT.to_owned()));
        all.extend(self.in_panel.iter().map(|b| format!("{IN_PANEL}{}", b.key())));
        all.extend(self.away.iter().map(|b| format!("{AWAY}{}", b.key())));
        all.join(",")
    }

    /// Without the buttons this keyboard `has` not, to lay out; never to store.
    pub fn only(mut self, has: impl Fn(Button) -> bool) -> Self {
        for list in [&mut self.toolbar, &mut self.pinned, &mut self.left] {
            list.retain(|i| has(i.button));
        }
        self
    }

    /// Every one pinned shows however narrow the bar; an unavailable 手写 keeps its place so nothing moves on 中/英. A
    /// password's 数字行 is the toolbar's first; with no toolbar to open, [Slots::digits].
    pub fn layout(&self, situation: &Situation) -> Layout {
        let shows = |i: &&Item| i.shown && (i.button == Button::Handwriting || situation.offers(i.button));
        let shown = |items: &[Item]| items.iter().filter(shows).map(|i| i.button).collect::<Vec<_>>();
        let mut toolbar = shown(&self.toolbar);
        if situation.number_row {
            toolbar.insert(0, Button::NumberRow);
        }
        toolbar.extend(self.more_last().then_some(Button::More));
        let menu = !situation.menu_hidden && !toolbar.is_empty();
        let unavailable = if situation.handwriting { vec![] } else { vec![Button::Handwriting] };
        let panel = self.panel().into_iter().filter(|&b| b == Button::Handwriting || situation.offers(b));
        let panel: Vec<_> = panel.collect();
        let first = panel.iter().take_while(|b| self.own.buttons[..self.own.first].contains(b)).count();
        Layout {
            toolbar,
            pinned: shown(&self.pinned),
            left: shown(&self.left),
            unavailable,
            menu,
            arranged: self.middle_free,
            panel,
            first,
        }
    }

    pub fn place(&self, button: Button) -> Place {
        let shown = |items: &[Item]| items.iter().any(|i| i.button == button && i.shown);
        if shown(&self.left) {
            Place::Left
        } else if shown(&self.pinned) {
            Place::Right
        } else if shown(&self.toolbar) || button == Button::More && self.more_last() {
            Place::Toolbar
        } else if self.in_panel.contains(&button) || self.own.buttons.contains(&button) && !self.away.contains(&button)
        {
            Place::Panel
        } else {
            Place::Hidden
        }
    }

    // never moved by the user
    fn more_last(&self) -> bool {
        ![&self.toolbar, &self.pinned, &self.left].iter().any(|l| l.iter().any(|i| i.button == Button::More))
    }

    /// Its own in their order, then those the user put there, the newest last.
    fn panel(&self) -> Vec<Button> {
        let has = |b: Button| [&self.toolbar, &self.pinned, &self.left].iter().any(|l| l.iter().any(|i| i.button == b));
        let repeated = |b: Button| !self.one_home && self.own.repeated.contains(&b);
        let put = self.in_panel.iter().filter(|b| !self.own.buttons.contains(b));
        let there = |b: &Button| has(*b) && (self.place(*b) == Place::Panel || repeated(*b));
        self.own.buttons.iter().chain(put).copied().filter(there).collect()
    }

    /// Whether it shows anywhere, on the toolbar when opened or pinned.
    pub fn shows(&self, button: Button) -> bool {
        button == Button::More && self.more_last()
            || [&self.toolbar, &self.pinned, &self.left].iter().any(|l| l.iter().any(|i| i.button == button && i.shown))
    }

    /// With `button` put `to` a place, there before the `at`th of the buttons this keyboard `has` and shows in it (itself
    /// not counted); with no `at` the left's last, the right's first and the toolbar's last slot, never one past it,
    /// where nobody would see it. None where it would have no slot, or only with narrower ones than there are now. ⋯ is
    /// not put in its own panel.
    pub fn moved(
        &self,
        button: Button,
        to: Place,
        at: Option<usize>,
        room: Room,
        has: impl Fn(Button) -> bool,
    ) -> Option<Moved> {
        let still = Some(Moved { config: self.clone(), displaced: vec![] });
        if matches!(to, Place::Panel | Place::Hidden) && self.place(button) == to
            || (button, to) == (Button::More, Place::Panel)
        {
            return still;
        }
        let mut c = Self { one_home: true, ..self.clone() };
        // ⋯ still the last has no place in the list till it moves itself or another goes past it
        if self.more_last() && button != Button::More && to == Place::Toolbar {
            let mut rest = c.clone();
            rest.take(button);
            let seen = rest.seen_at(Place::Toolbar, room, &has).len();
            if at.is_some_and(|at| at >= seen) && seen < rest.toolbar_slots(room, &has) {
                let end = c.toolbar.iter().enumerate().filter(|(_, i)| i.shown && i.button != button && has(i.button));
                let after = end.take(seen - 1).last().map_or(0, |(n, _)| n + 1);
                c.toolbar.insert(after, Item { button: Button::More, shown: true });
            }
        }
        let more = if button == Button::More {
            None
        } else if c.more_last() {
            Some(usize::MAX)
        } else {
            let mut others = c.toolbar.iter().filter(|i| i.shown && i.button != button && has(i.button));
            others.position(|i| i.button == Button::More)
        };
        let side = |p: Place| matches!(p, Place::Left | Place::Right);
        c.middle_free |= side(to) && !side(self.place(button));
        let was = c.take(button);
        let shown = Item { button, shown: true };
        let before = |items: &[Item], at: usize| {
            let mut seen = items.iter().enumerate().filter(|(_, i)| i.shown && has(i.button)).map(|(n, _)| n);
            seen.nth(at).unwrap_or_else(|| items.iter().rposition(|i| i.shown).map_or(0, |n| n + 1))
        };
        match to {
            Place::Left => c.left.insert(before(&c.left, at.unwrap_or(usize::MAX)), shown),
            Place::Right => c.pinned.insert(at.map_or(0, |at| before(&c.pinned, at)), shown),
            Place::Toolbar => {
                // the last slot is ⋯'s where it would be pushed past it
                let slots = c.toolbar_slots(room, &has);
                let last = slots.saturating_sub(1 + usize::from(more.is_some_and(|m| m >= slots - 1)));
                c.toolbar.insert(before(&c.toolbar, at.unwrap_or(last).min(last)), shown);
            }
            Place::Panel | Place::Hidden => {
                let off = Item { button, shown: false };
                match was {
                    Some((Place::Toolbar, at)) => c.toolbar.insert(at, off),
                    _ => c.put_on_toolbar(off),
                }
                (if to == Place::Panel { &mut c.in_panel } else { &mut c.away }).push(button);
            }
        }
        let bare = Room { reserved: 0, ..room };
        if !c.fits(room, &has) && c.slot_count(bare, &has).count > self.slot_count(bare, &has).count {
            return None;
        }
        let seen = self.seen_at(to, room, &has);
        if seen.contains(&button) && seen == c.seen_at(to, room, &has) {
            return still;
        }
        let after = c.on_bar(room, &has);
        if to == Place::Toolbar && has(button) && !after.contains(&button) {
            return None;
        }
        let gone = |b: &Button| *b != button && !after.contains(b);
        let displaced = self.on_bar(room, &has).into_iter().filter(gone).collect();
        Some(Moved { config: c, displaced })
    }

    /// Where `button` held over the settings page's bar would go, `x` of the way along it: over the `open` one the slot
    /// under the finger; over the shut one among the pinned, its empty middle half the left's and half the right's, or
    /// with them `even` ([spread]) in the order of all, between the two sides the bar's half deciding.
    pub fn held_over(
        &self,
        button: Button,
        open: bool,
        even: bool,
        x: f32,
        room: Room,
        has: impl Fn(Button) -> bool,
    ) -> (Place, usize) {
        let mut rest = self.clone();
        rest.take(button);
        if button == Button::More {
            // off the bar, not back at its first place
            rest.toolbar.push(Item { button, shown: false });
        }
        let page = rest.page(room, has);
        let (left, right) = (page.layout.left.len(), page.layout.pinned.len());
        if even && !open {
            let spots = spread(room.row_px as f32, page.slots.cell_px as f32, left, right + 1, [0.0; 2]);
            let to = x.clamp(0.0, 1.0) * room.row_px as f32;
            let at = spots.iter().position(|s| to < s.to).unwrap_or(left + right);
            let lefts = at < left || at == left && x < 0.5;
            return if lefts { (Place::Left, at) } else { (Place::Right, at - left) };
        }
        let menu = page.slots.menu;
        let slot = x.clamp(0.0, 1.0) * page.slots.count as f32 - f32::from(u8::from(menu));
        if open {
            let shown = page.slots.toolbar.len();
            return (Place::Toolbar, ((slot - left as f32).max(0.0) as usize).min(shown));
        }
        let end = (page.slots.count - i32::from(menu)) as f32 - right as f32;
        if slot < (left as f32 + end) / 2.0 {
            (Place::Left, (slot.round().max(0.0) as usize).min(left))
        } else {
            (Place::Right, ((slot - end).round().max(0.0) as usize).min(right))
        }
    }

    /// `button` one to the left or (`right`) the right of where it is seen; None at the end, or off the bar.
    pub fn stepped(&self, button: Button, right: bool, room: Room, has: impl Fn(Button) -> bool) -> Option<Moved> {
        let place = self.place(button);
        let beside = self.seen_at(place, room, &has);
        let at = beside.iter().position(|b| *b == button)?;
        let to = if right { Some(at + 1).filter(|to| *to < beside.len()) } else { at.checked_sub(1) }?;
        // past ⋯, whose slot may not be its place in the list: ⋯ goes the other way
        let (button, to) = if beside[to] == Button::More { (Button::More, at) } else { (button, to) };
        self.moved(button, place, Some(to), room, has)
    }

    /// None for 数字行 and what is no button of the bar's; ⋯'s has no place in its own panel.
    pub fn menu(&self, button: Button, room: Room, has: impl Fn(Button) -> bool) -> Option<Menu> {
        if !Button::settable().any(|b| b == button) {
            return None;
        }
        let place = self.place(button);
        let here = Some(place).filter(|p| *p != Place::Toolbar || self.on_bar(room, &has).contains(&button));
        let fits = |to| (to, here == Some(to) || self.moved(button, to, None, room, &has).is_some());
        let all = [Place::Left, Place::Right, Place::Toolbar, Place::Panel, Place::Hidden];
        let places = all.into_iter().filter(|p| (button, *p) != (Button::More, Place::Panel)).map(fits).collect();
        let steps = [false, true].map(|right| self.stepped(button, right, room, &has).is_some());
        let two_free = room.menu && button != Button::More && !fits(Place::Toolbar).1;
        Some(Menu { here, places, two_free, steps })
    }

    /// Every button this keyboard `has`, those only at times on offer too, on a bar of `room`.
    pub fn page(&self, room: Room, has: impl Fn(Button) -> bool) -> Page {
        let c = Self { one_home: true, ..self.clone() }.only(has);
        let layout = c.layout(&Situation { number_row: room.digits, ..Situation::everything(room.menu) });
        let slots = layout.slots(room.row_px, room.preferred_px, room.reserved);
        let hidden = c.toolbar.iter().map(|i| i.button).filter(|b| c.place(*b) == Place::Hidden).collect();
        Page { layout, slots, hidden }
    }

    // as the user sees them there, a toolbar one with no slot left out
    fn seen_at(&self, place: Place, room: Room, has: impl Fn(Button) -> bool) -> Vec<Button> {
        let page = self.page(room, has);
        match place {
            Place::Left => page.layout.left,
            Place::Right => page.layout.pinned,
            // but 数字行, which is no place to be beside
            Place::Toolbar => page.slots.toolbar.into_iter().filter(|b| *b != Button::NumberRow).collect(),
            Place::Panel | Place::Hidden => vec![],
        }
    }

    fn on_bar(&self, room: Room, has: impl Fn(Button) -> bool) -> Vec<Button> {
        [Place::Left, Place::Right, Place::Toolbar].map(|p| self.seen_at(p, room, &has)).concat()
    }

    // how many the open toolbar shows
    fn toolbar_slots(&self, room: Room, has: impl Fn(Button) -> bool) -> usize {
        if room.row_px <= 0 || room.preferred_px <= 0 {
            return usize::MAX;
        }
        let more = self.more_waits(&has);
        let shown = shown_slots(self.slot_count(room, has), room.menu, more);
        shown - usize::from(room.digits && shown > usize::from(more))
    }

    fn slot_count(&self, room: Room, has: impl Fn(Button) -> bool) -> SlotCount {
        let (more, sides) = (self.more_waits(&has), self.sides(has));
        slot_count(room.row_px, room.preferred_px, sides, room.menu, more, room.reserved, self.middle_free)
    }

    /// Whether the pinned that the keyboard `has` leave ⋯ its slot, where the toolbar has it; any fits a bar not yet
    /// laid out. A pet's slots do not count: it comes and goes, and the slots get narrower for it.
    pub fn fits(&self, room: Room, has: impl Fn(Button) -> bool) -> bool {
        room.row_px <= 0
            || room.preferred_px <= 0
            || self.needs(has) <= slots_of(room.row_px, room.preferred_px).max(LEAST_SLOTS)
    }

    fn needs(&self, has: impl Fn(Button) -> bool) -> i32 {
        self.sides(&has) + i32::from(self.more_waits(has))
    }

    // ⋯ is the toolbar's
    fn more_waits(&self, has: impl Fn(Button) -> bool) -> bool {
        self.place(Button::More) == Place::Toolbar && has(Button::More)
    }

    fn sides(&self, has: impl Fn(Button) -> bool) -> i32 {
        self.left.iter().chain(&self.pinned).filter(|i| i.shown && has(i.button)).count() as i32
    }

    fn take(&mut self, button: Button) -> Option<(Place, usize)> {
        self.in_panel.retain(|b| *b != button);
        self.away.retain(|b| *b != button);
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
    /// Every button on offer, those only at times too; `menu`: with the menu key.
    pub fn everything(menu: bool) -> Self {
        Self {
            voice: true,
            trad_simp: true,
            one_handed: true,
            keyboards: true,
            handwriting: true,
            word_hint: true,
            full_width: true,
            punctuation: true,
            number_row: false,
            menu_hidden: !menu,
        }
    }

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

/// `unavailable` drawn greyed in their place, a tap saying why. `menu`: the menu key, where a slot shows something to
/// open ([Slots::menu]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Layout {
    pub toolbar: Vec<Button>,
    pub pinned: Vec<Button>,
    pub left: Vec<Button>,
    pub unavailable: Vec<Button>,
    pub menu: bool,
    /// The user has put a button on a side in 0.8.0 or later: before, two slots stay between the sides whatever is pinned,
    /// as ever, a pet's taken from the toolbar's.
    pub arranged: bool,
    /// ⋯'s, the toolbar's with no slot ([Slots::overflow]) after its `first`: [Slots::panel].
    pub panel: Vec<Button>,
    pub first: usize,
}

const ADDRESS_SLOTS: i32 = 2;

/// On a floating or split keyboard the slots get narrower for as many: the arrow, the four at the right a new bar has, and
/// a toolbar button and ⋯ between.
const LEAST_SLOTS: i32 = 7;

#[derive(Clone, Copy)]
struct SlotCount {
    count: i32,
    // between the sides and beside a pet, the menu key's too
    free: i32,
}

fn slots_of(row_px: i32, preferred_px: i32) -> i32 {
    (row_px + preferred_px / 2) / preferred_px
}

// a pet coming into an arranged bar makes the slots narrower rather than take the last there is to open, or the arrow with
// it; into one never arranged only where ⋯ is not there to stay, or with the menu key off, as no bar was before
fn slot_count(
    row_px: i32,
    preferred_px: i32,
    sides: i32,
    menu: bool,
    more: bool,
    reserved: i32,
    arranged: bool,
) -> SlotCount {
    let (menu, more) = (i32::from(menu), i32::from(more));
    let two = sides + menu + 2;
    let bare = slots_of(row_px, preferred_px).max(sides + more).max(if arranged { two.min(LEAST_SLOTS) } else { two });
    let open = (bare - sides - menu).min(1 + more);
    let with_pet = match (arranged, more) {
        (true, _) => sides + reserved + if open > more { menu + open } else { more },
        (false, 1) if menu == 1 => 0,
        (false, _) => sides + reserved + menu + 1,
    };
    let count = bare.max(with_pet);
    SlotCount { count, free: count - sides - reserved }
}

// of the toolbar's buttons; where the menu key leaves none, ⋯ is it
fn shown_slots(slots: SlotCount, menu: bool, more: bool) -> usize {
    (slots.free - i32::from(menu)).max(i32::from(more)) as usize
}

impl Layout {
    /// Equal slots of about `preferred_px`: the menu key first, `left` after it, `pinned` last, open or shut alike so
    /// nothing moves. The two sides may take every slot; narrower ones where they, ⋯ and the `reserved`, a pet's in the
    /// bar, have too few. Toolbar buttons with no slot go to ⋯'s panel; ⋯ itself never has none: past the last slot it
    /// takes that one. `row_px` 0 (not laid out): all on the toolbar.
    pub fn slots(&self, row_px: i32, preferred_px: i32, reserved: i32) -> Slots {
        if row_px <= 0 || preferred_px <= 0 {
            return Slots {
                count: 0,
                cell_px: preferred_px,
                toolbar: self.toolbar.clone(),
                overflow: vec![],
                panel: self.panel.clone(),
                menu: self.menu,
                more_only: self.more_only(&self.toolbar),
                digits: false,
                addresses: true,
            };
        }
        let more = self.toolbar.contains(&Button::More);
        let sides = (self.left.len() + self.pinned.len()) as i32;
        let slots = slot_count(row_px, preferred_px, sides, self.menu, more, reserved, self.arranged);
        let (count, room) = (slots.count, shown_slots(slots, self.menu, more));
        let mut toolbar = self.toolbar.clone();
        if let Some(at) = toolbar.iter().position(|b| *b == Button::More).filter(|at| *at >= room) {
            toolbar[room - 1..=at].rotate_right(1);
        }
        let mut overflow = toolbar.split_off(room.min(toolbar.len()));
        // counted with the menu key's slot taken: the one it frees does not bring it back
        let menu = self.menu && !toolbar.is_empty();
        let more_only = self.more_only(&toolbar);
        let digits = more_only && slots.free > i32::from(menu) && overflow.contains(&Button::NumberRow);
        overflow.retain(|b| !digits || *b != Button::NumberRow);
        let (first, rest) = self.panel.split_at(self.first);
        let panel = [first, &overflow.iter().filter(|b| !self.panel.contains(b)).copied().collect::<Vec<_>>(), rest];
        let addresses = slots.free - i32::from(menu) - i32::from(digits) >= ADDRESS_SLOTS;
        Slots {
            count,
            cell_px: row_px / count,
            toolbar,
            overflow,
            panel: panel.concat(),
            menu,
            more_only,
            digits,
            addresses,
        }
    }

    fn more_only(&self, shown: &[Button]) -> bool {
        shown.is_empty() || self.menu && shown.iter().all(|b| *b == Button::More)
    }
}

/// `overflow`: the toolbar's with no slot, in ⋯'s panel in this order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Slots {
    pub count: i32,
    pub cell_px: i32,
    pub toolbar: Vec<Button>,
    pub overflow: Vec<Button>,
    /// All of ⋯'s panel.
    pub panel: Vec<Button>,
    /// The menu key has the first slot: there is something to open.
    pub menu: bool,
    /// Nothing to show but ⋯: the menu key is ⋯ itself. Not even that: no menu key, nothing to open. With the menu key
    /// taken off the toolbar opens to ⋯ alone.
    pub more_only: bool,
    /// A password's 数字行 is beside the left's even at rest: there is a slot for it but no room to open a toolbar. With no
    /// slot at all it is in ⋯'s panel.
    pub digits: bool,
    /// Room in the middle at rest for the address suggestions, which stay for the whole field and so cover nothing.
    pub addresses: bool,
}

/// A button's place on the closed bar of 按钮均匀排开: its slot begins at `at`, and a touch from `from` until `to` is its.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub at: f32,
    pub from: f32,
    pub to: f32,
}

/// 按钮均匀排开, with the menu key taken off: the `left` and then the `right` ones over the whole bar, the first in its
/// first slot and the last in its last, the gaps equal and each half its neighbours'. One alone stays on its own side.
/// `pet`: how far a pet in the bar reaches in from its start and its end, the slot there among it; the button there
/// stays, and the others have the rest.
pub fn spread(row: f32, cell: f32, left: usize, right: usize, pet: [f32; 2]) -> Vec<Spot> {
    let count = left + right;
    if count == 1 {
        let at = if right == 1 { row - cell } else { 0.0 };
        return vec![Spot { at, from: at, to: at + cell }];
    }
    let last = count.saturating_sub(1);
    let [start, end] = pet.map(|reach| (reach - cell).max(0.0));
    let gap = ((row - count as f32 * cell - start - end) / last as f32).max(0.0);
    let at = |i: usize| match i {
        0 => 0.0,
        i if i == last => row - cell,
        i => start + i as f32 * (cell + gap),
    };
    let between = |i: usize| (at(i) + cell + at(i + 1)) / 2.0;
    let spot = |i: usize| Spot {
        at: at(i),
        from: if i == 0 { 0.0 } else { between(i - 1) },
        to: if i == last { row } else { between(i) },
    };
    (0..count).map(spot).collect()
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

    // @Uat("TB-355")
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

    fn parsed_073() -> impl Iterator<Item = Button> {
        Button::settable()
            .filter(|b| ![Button::Globe, Button::KeySettings, Button::VoiceBoard, Button::More].contains(b))
    }

    // 0.7.3's and dev/0.8.0's parse, word for word: what an older version makes of the new list
    fn parse_073(raw: &str) -> [Vec<Item>; 2] {
        let mut lists = [Vec::new(), Vec::new()];
        let mut missing: Vec<Button> = parsed_073().collect();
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

    const UNMEASURED: Room = Room { row_px: 0, preferred_px: 0, menu: true, reserved: 0, digits: false };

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

    // as this version writes what 0.7.3 stored
    fn stored_080() -> String {
        STORED_073.replacen("clipboard,", "clipboard,globe,", 1).replacen(
            "-vibration,",
            "-vibration,-key_settings,-voice_board,",
            1,
        )
    }

    // @Uat("TB-377")
    #[test]
    fn a_stored_bar_of_0_7_3_reads_as_it_was_with_the_globe_after_the_toolbars_last_shown() {
        let config = ToolbarConfig::parse(STORED_073);
        assert_eq!(config.serialize(), stored_080());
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
            let every = |c: &[Vec<Item>]| c.iter().flatten().filter(|i| parsed_073().any(|b| b == i.button)).count();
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
        for button in [Button::Clipboard, Button::Globe] {
            config = config.moved(button, Place::Left, None, UNMEASURED, ALL).unwrap().config;
        }
        let stored = config.serialize();
        assert!(stored.ends_with(",|,clipboard,globe,+"), "{stored}");
        let [toolbar, pinned] = parse_073(&stored);
        assert_eq!(
            pinned.iter().map(|i| i.button.key()).collect::<Vec<_>>(),
            ["emoji", "handwriting", "voice", "hide", "clipboard"],
            "the left's shown at the right; 🌐 unknown there"
        );
        let shown: Vec<_> = toolbar.iter().filter(|i| i.shown).map(|i| i.button.key()).collect();
        assert_eq!(shown, ["undo", "redo", "cursor_move"]);
        assert_eq!(toolbar.len() + pinned.len(), parsed_073().count(), "none lost but 🌐 and 按键");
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
    fn the_left_comes_after_the_menu_key_or_takes_its_slot() {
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
        assert_eq!((narrow.count, keys(&narrow.toolbar), narrow.more_only), (5, vec!["undo", "more"], false));
        assert_eq!(keys(&hidden.slots(300, 100, 0).toolbar), ["undo", "more"], "one fewer slot, as many in the middle");
        let nothing = ToolbarConfig::parse("-undo,-globe,|,hide").layout(&EVERYTHING);
        assert!(nothing.slots(800, 100, 0).more_only && nothing.slots(0, 0, 0).more_only);
    }

    #[test]
    fn more_has_a_menu_the_number_row_none() {
        assert!(!long_press_is_menu(Button::NumberRow, Place::Toolbar));
        assert!(long_press_is_menu(Button::More, Place::Toolbar));
    }

    #[test]
    fn the_globe_and_the_arrows_keep_their_long_press_when_pinned() {
        for button in [Button::Globe, Button::CursorLeft, Button::CursorRight] {
            assert!(long_press_is_menu(button, Place::Toolbar));
            assert!(!long_press_is_menu(button, Place::Left) && !long_press_is_menu(button, Place::Right));
        }
        assert!(long_press_is_menu(Button::Clipboard, Place::Right));
        assert!(long_press_is_menu(Button::Globe, Place::Panel), "in ⋯'s panel every one");
        assert!(menu_key_shown(false, true) && !menu_key_shown(false, false));
    }
}

#[cfg(test)]
#[path = "toolbar_edit_tests.rs"]
mod edit_tests;
