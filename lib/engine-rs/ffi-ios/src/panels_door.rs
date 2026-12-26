//! The emoji panels, the recently used, the idle bar's buttons and what a screen reader says of a key, for Swift: the
//! board crate's `picker`, `emoji_tones`, `toolbar`, `idle_bar`, `bar_icons` and `a11y_tree`. What the system draws as
//! one emoji is Swift's to see.

use crate::panics::calm;
use std::sync::{Arc, Mutex, MutexGuard};
use youmo_board::idle_bar::{self, Display, IdleBar};
use youmo_board::picker::{EmojiSearchQuery, Outcome, RecentItems};
use youmo_board::posted::NEVER;
use youmo_board::shortcut::KeyCommand;
use youmo_board::toolbar::{self, Button, Moved, Own, Place, Room, Situation, ToolbarConfig};
use youmo_board::{a11y_tree, a11y_words, bar_icons, emoji_tones};
use youmo_engine::phrase::EmojiData;
use youmo_scene::layout::model::Face;
use youmo_scene::scene::{KeyNode, KeyState};
use youmo_scene::shape::{Point, Rect, Shape};

fn held<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

#[derive(uniffi::Record)]
pub struct EmojiGroup {
    pub id: String,
    pub emoji: Vec<String>,
}

/// `emoji.data`, as the emoji panel lists and searches it.
#[derive(uniffi::Object)]
pub struct EmojiBook(EmojiData);

#[uniffi::export]
impl EmojiBook {
    #[uniffi::constructor]
    pub fn new(text: String) -> Arc<Self> {
        Arc::new(EmojiBook(EmojiData::read(&text)))
    }

    pub fn groups(&self) -> Vec<EmojiGroup> {
        calm(Vec::new, || self.0.groups().into_iter().map(|(id, emoji)| EmojiGroup { id, emoji }).collect())
    }

    /// By the pinyin of their words.
    pub fn search(&self, typed: String) -> Vec<String> {
        calm(Vec::new, || self.0.search(&typed, EmojiData::SEARCH_LIMIT))
    }
}

/// What a key did to the emoji search's query; `Passed`: the key is the field's.
#[derive(uniffi::Enum, Debug, PartialEq, Eq)]
pub enum QueryOutcome {
    Changed,
    Passed,
    Swallowed,
}

impl From<Outcome> for QueryOutcome {
    fn from(o: Outcome) -> Self {
        match o {
            Outcome::Changed => QueryOutcome::Changed,
            Outcome::Passed => QueryOutcome::Passed,
            Outcome::Swallowed => QueryOutcome::Swallowed,
        }
    }
}

#[derive(uniffi::Object, Default)]
pub struct EmojiQuery(Mutex<EmojiSearchQuery>);

#[uniffi::export]
impl EmojiQuery {
    #[uniffi::constructor]
    pub fn new() -> Arc<Self> {
        Arc::default()
    }

    pub fn text(&self) -> String {
        calm(String::new, || held(&self.0).text().to_string())
    }

    pub fn clear(&self) {
        calm(
            || {},
            || {
                held(&self.0).clear();
            },
        )
    }

    pub fn letters(&self, letters: String) -> QueryOutcome {
        calm(|| QueryOutcome::Swallowed, || held(&self.0).type_letters(&letters).into())
    }

    /// [repeat]: one of a held key's.
    pub fn backspace(&self, repeat: bool) -> QueryOutcome {
        calm(|| QueryOutcome::Swallowed, || held(&self.0).backspace(repeat).into())
    }

    /// A key's: 清空, 删除前一个词 and 恢复 are the query's, any other the field's.
    pub fn command(&self, name: String) -> QueryOutcome {
        calm(
            || QueryOutcome::Swallowed,
            || KeyCommand::of_key(&name).map_or(Outcome::Passed, |c| held(&self.0).command(c)).into(),
        )
    }
}

/// [emoji] in [tone] (默认 0, then the five), drawn or not.
#[uniffi::export]
pub fn emoji_in_tone(emoji: String, tone: u32) -> String {
    let same = emoji.clone();
    calm(
        || same,
        || {
            if tone as usize >= emoji_tones::TONES.len() {
                return emoji;
            }
            emoji_tones::preferred(&emoji, tone as usize, |_| true)
        },
    )
}

/// An emoji's long press: its tones but [tone], none for one without.
#[uniffi::export]
pub fn emoji_tones(emoji: String, tone: u32) -> Vec<String> {
    calm(Vec::new, || emoji_tones::others(&emoji, tone as usize, |_| true).unwrap_or_default())
}

/// A panel's 「最近」 as kept, oldest first, each with its time (epoch ms).
#[derive(uniffi::Record)]
pub struct RecentPicks {
    pub texts: Vec<String>,
    pub times: Vec<i64>,
}

impl RecentPicks {
    fn items(self, limit: u32) -> RecentItems {
        RecentItems::new(limit as usize, self.texts, &self.times)
    }

    fn of(items: &RecentItems) -> Self {
        let (texts, times) = items.stored().iter().cloned().unzip();
        RecentPicks { texts, times }
    }
}

/// Newest first; nothing while the habits are off.
#[uniffi::export]
pub fn recent_shown(kept: RecentPicks, limit: u32, habits: bool) -> Vec<String> {
    calm(Vec::new, || kept.items(limit).shown(habits))
}

/// With [text] used [at]; nil where nothing is to be kept.
#[uniffi::export]
pub fn recent_used(kept: RecentPicks, limit: u32, text: String, at: i64, habits: bool) -> Option<RecentPicks> {
    calm(
        || None,
        || {
            let mut items = kept.items(limit);
            items.use_item(&text, at, habits).then(|| RecentPicks::of(&items))
        },
    )
}

/// Without what was used at [from] or later (0: all).
#[uniffi::export]
pub fn recent_cleared(kept: RecentPicks, from: i64) -> RecentPicks {
    calm(
        || RecentPicks { texts: Vec::new(), times: Vec::new() },
        || {
            let mut items = kept.items(u32::MAX);
            items.clear_since(from);
            RecentPicks::of(&items)
        },
    )
}

/// [icon]: its name among the engine's icons.
#[derive(uniffi::Record, Debug, PartialEq, Eq)]
pub struct BarButton {
    pub key: String,
    pub icon: String,
}

impl From<Button> for BarButton {
    fn from(b: Button) -> Self {
        BarButton { key: b.key().into(), icon: bar_icons::of(b).name.into() }
    }
}

/// [cell] the width of each, as `row`; [overflow]: with no room, in ⋯'s panel; [panel]: all of it. [more_only]: nothing to open, the menu key ⋯ itself or none.
/// [menu]: the menu key has the first slot, [left] after it.
#[derive(uniffi::Record, Default)]
pub struct BarSlots {
    pub cell: i32,
    pub toolbar: Vec<BarButton>,
    pub pinned: Vec<BarButton>,
    pub left: Vec<BarButton>,
    pub overflow: Vec<BarButton>,
    pub panel: Vec<BarButton>,
    pub more_only: bool,
    /// Room at rest for the address suggestions.
    pub addresses: bool,
    pub menu: bool,
}

/// ⋯'s panel here has these unless put elsewhere, in this order: 快速输入 has no key nor swipe to it.
const PANEL: &Own = &Own {
    buttons: BUTTONS,
    repeated: &[
        Button::Habits,
        Button::ClearRecent,
        Button::WordHint,
        Button::TradSimp,
        Button::FullWidth,
        Button::Punctuation,
    ],
    first: 1,
};

const BUTTONS: &[Button] = &[
    Button::QuickPhrase,
    Button::Keyboard,
    Button::OneHanded,
    Button::Habits,
    Button::ClearRecent,
    Button::WordHint,
    Button::TradSimp,
    Button::FullWidth,
    Button::Punctuation,
];

fn config(stored: &str) -> ToolbarConfig {
    ToolbarConfig::parse_for(stored, PANEL)
}

fn has(works: &[String]) -> impl Fn(Button) -> bool + '_ {
    |b| b == Button::More || works.iter().any(|w| w == b.key())
}

fn told(b: &[Button]) -> Vec<BarButton> {
    b.iter().map(|b| BarButton::from(*b)).collect()
}

/// The setting [stored] held to the buttons this keyboard [works] with; the others keep their places in the setting.
/// [menu_hidden]: the menu key taken off and no screen reader on (`toolbar::menu_key_shown`). [digits]: the number row is
/// offered ([`BarFold::offers_number_row`]).
#[uniffi::export(default(digits = false))]
pub fn bar_slots(
    stored: String,
    works: Vec<String>,
    row: i32,
    preferred: i32,
    menu_hidden: bool,
    digits: bool,
) -> BarSlots {
    calm(BarSlots::default, || {
        let now = Situation { number_row: digits, ..Situation::everything(!menu_hidden) };
        let mut layout = config(&stored).only(has(&works)).layout(&now);
        let s = layout.slots(row, preferred, 0);
        if s.digits {
            layout.left.push(Button::NumberRow);
        }
        BarSlots {
            cell: s.cell_px,
            toolbar: told(&s.toolbar),
            pinned: told(&layout.pinned),
            left: told(&layout.left),
            overflow: told(&s.overflow),
            panel: told(&s.panel),
            more_only: s.more_only,
            menu: s.menu,
            addresses: s.addresses,
        }
    })
}

/// 按钮均匀排开's button: its slot begins `at`, and a touch from `from` until `to` is its.
#[derive(uniffi::Record, Debug, PartialEq)]
pub struct BarSpot {
    pub at: f64,
    pub from: f64,
    pub to: f64,
}

/// The closed bar's `left` and `right` buttons over all of it, `row` wide, each `cell` (`toolbar::spread`). `pet_start`
/// and `pet_end`: how far in from the ends a pet in the bar reaches.
#[uniffi::export]
pub fn bar_spread(row: f64, cell: f64, left: u32, right: u32, pet_start: f64, pet_end: f64) -> Vec<BarSpot> {
    calm(Vec::new, || {
        toolbar::spread(row as f32, cell as f32, left as usize, right as usize, [pet_start as f32, pet_end as f32])
            .iter()
            .map(|s| BarSpot { at: s.at.into(), from: s.from.into(), to: s.to.into() })
            .collect()
    })
}

/// The menu key on the bar: as set, and always for VoiceOver.
#[uniffi::export]
pub fn bar_menu_shown(setting: bool, screen_reader: bool) -> bool {
    calm(|| true, || toolbar::menu_key_shown(setting, screen_reader))
}

/// Whether a long press on the bar's button is the menu of where it goes ([bar_menu]), or, pinned, the button's own.
#[uniffi::export]
pub fn bar_press_menu(stored: String, key: String) -> bool {
    calm(
        || false,
        || {
            let c = config(&stored);
            Button::of_key(&key).is_some_and(|b| toolbar::long_press_is_menu(b, c.place(b)))
        },
    )
}

/// 工具栏按钮: the bar shut (`left`, `pinned`) and open (`toolbar`), what has no slot on it
/// (`overflow`), all of ⋯'s panel and the hidden, of the buttons this keyboard [works] with.
#[derive(uniffi::Record, Debug, PartialEq, Eq)]
pub struct BarPage {
    pub cell: i32,
    pub left: Vec<BarButton>,
    pub toolbar: Vec<BarButton>,
    pub pinned: Vec<BarButton>,
    pub overflow: Vec<BarButton>,
    pub panel: Vec<BarButton>,
    pub hidden: Vec<BarButton>,
}

#[uniffi::export]
pub fn bar_page(stored: String, works: Vec<String>, row: i32, preferred: i32, menu: bool) -> BarPage {
    let p = config(&stored)
        .page(Room { row_px: row, preferred_px: preferred, menu, reserved: 0, digits: false }, has(&works));
    BarPage {
        cell: p.slots.cell_px,
        left: told(&p.layout.left),
        toolbar: told(&p.slots.toolbar),
        pinned: told(&p.layout.pinned),
        overflow: told(&p.slots.overflow),
        panel: told(&p.slots.panel),
        hidden: told(&p.hidden),
    }
}

/// One of the menu's places (`left`, `right`, `toolbar`, `panel`, `hidden`), and whether the bar has room for it there.
#[derive(uniffi::Record, Debug, PartialEq, Eq)]
pub struct BarPlace {
    pub place: String,
    pub fits: bool,
    /// No room for want of two free slots, of which one may be in view.
    pub two_free: bool,
}

/// The one menu of where a button goes, on the bar, in ⋯'s panel and on the settings page. `here`: where it is, none for
/// a toolbar button with no slot; `to_left` and `to_right`: whether it can step past the one beside it.
#[derive(uniffi::Record, Debug, PartialEq, Eq)]
pub struct BarMenu {
    pub here: Option<String>,
    pub places: Vec<BarPlace>,
    pub to_left: bool,
    pub to_right: bool,
}

/// None for what is no button of the bar's.
#[uniffi::export(default(digits = false))]
#[allow(clippy::too_many_arguments)]
pub fn bar_menu(
    stored: String,
    works: Vec<String>,
    key: String,
    row: i32,
    preferred: i32,
    menu: bool,
    reserved: i32,
    digits: bool,
) -> Option<BarMenu> {
    calm(
        || None,
        || {
            let room = Room { row_px: row, preferred_px: preferred, menu, reserved, digits };
            let m = config(&stored).menu(Button::of_key(&key)?, room, has(&works))?;
            Some(BarMenu {
                here: m.here.map(|p| p.key().into()),
                places: m
                    .places
                    .iter()
                    .map(|(p, fits)| BarPlace {
                        place: p.key().into(),
                        fits: *fits,
                        two_free: m.two_free && *p == Place::Toolbar,
                    })
                    .collect(),
                to_left: m.steps[0],
                to_right: m.steps[1],
            })
        },
    )
}

/// The setting with a button moved, and the keys of those that lost their slot on the bar to it.
#[derive(uniffi::Record, Debug, PartialEq, Eq)]
pub struct BarMoved {
    pub stored: String,
    pub displaced: Vec<String>,
}

fn barred(m: Moved, stored: &str) -> BarMoved {
    BarMoved { stored: m.stored(stored), displaced: m.displaced.iter().map(|b| b.key().into()).collect() }
}

/// [key] put in [place], there before the [at]th beside it, or with none where the menu puts it
/// (`ToolbarConfig::moved`); none where the bar has no room.
#[uniffi::export(default(digits = false))]
#[allow(clippy::too_many_arguments)]
pub fn bar_moved(
    stored: String,
    works: Vec<String>,
    key: String,
    place: String,
    at: Option<i32>,
    row: i32,
    preferred: i32,
    menu: bool,
    reserved: i32,
    digits: bool,
) -> Option<BarMoved> {
    calm(
        || None,
        || {
            let (button, to) = (Button::of_key(&key)?, Place::of_key(&place)?);
            let at = at.and_then(|at| usize::try_from(at).ok());
            let room = Room { row_px: row, preferred_px: preferred, menu, reserved, digits };
            config(&stored).moved(button, to, at, room, has(&works)).map(|m| barred(m, &stored))
        },
    )
}

/// [key] one to the left or the [right] on the settings page's bar; none at the end.
#[uniffi::export]
pub fn bar_stepped(
    stored: String,
    works: Vec<String>,
    key: String,
    right: bool,
    row: i32,
    preferred: i32,
    menu: bool,
) -> Option<BarMoved> {
    let room = Room { row_px: row, preferred_px: preferred, menu, reserved: 0, digits: false };
    config(&stored).stepped(Button::of_key(&key)?, right, room, has(&works)).map(|m| barred(m, &stored))
}

/// Where a button held over the settings page's bar would go, `x` of the way along it (`open`: the lower one;
/// `even`: the upper one's buttons evenly spaced).
#[derive(uniffi::Record, Debug, PartialEq, Eq)]
pub struct BarHeld {
    pub place: String,
    pub at: u32,
}

#[uniffi::export]
#[allow(clippy::too_many_arguments)]
pub fn bar_held(
    stored: String,
    works: Vec<String>,
    key: String,
    open: bool,
    even: bool,
    x: f64,
    row: i32,
    preferred: i32,
    menu: bool,
) -> Option<BarHeld> {
    let room = Room { row_px: row, preferred_px: preferred, menu, reserved: 0, digits: false };
    let (place, at) = config(&stored).held_over(Button::of_key(&key)?, open, even, x as f32, room, has(&works));
    Some(BarHeld { place: place.key().into(), at: at as u32 })
}

/// A finger moved [x] and [y] pt on the bar's empty middle: a swipe across, which opens or folds the toolbar.
#[uniffi::export]
pub fn bar_swiped_across(x: f64, y: f64, threshold: f64) -> bool {
    calm(|| false, || idle_bar::swiped_across(x as f32, y as f32, threshold as f32))
}

/// Whether the toolbar is open: as the user left it.
#[derive(uniffi::Object, Default)]
pub struct BarFold(Mutex<IdleBar>);

#[uniffi::export]
impl BarFold {
    #[uniffi::constructor]
    pub fn new() -> Arc<Self> {
        Arc::default()
    }

    pub fn open(&self, more_only: bool) -> bool {
        calm(
            || false,
            || {
                let mut bar = held(&self.0);
                bar.decide(more_only);
                bar.shown() == Display::Toolbar
            },
        )
    }

    /// 按钮均匀排开 now: told before [open](Self::open).
    pub fn evenly(&self, even: bool) {
        calm(
            || {},
            || {
                held(&self.0).evenly(even);
            },
        )
    }

    /// Other address suggestions than before, or none.
    pub fn addresses(&self, offered: bool) {
        calm(
            || {},
            || {
                held(&self.0).addresses(offered);
            },
        )
    }

    /// Whether they cover the bar, after [open](Self::open).
    pub fn addresses_shown(&self) -> bool {
        calm(|| false, || held(&self.0).shown() == Display::Addresses)
    }

    /// The menu key's tap and the 工具栏 command's, at `now` (uptime ms).
    pub fn menu_tapped(&self, now: i64) {
        calm(
            || {},
            || {
                held(&self.0).menu_tapped(now);
            },
        )
    }

    /// Something was copied, first seen `ago` ms before `now` (uptime ms): whether it is offered still.
    pub fn copied(&self, now: i64, ago: i64) -> bool {
        let offered = |bar: &mut IdleBar| {
            // a clock turned back tells nothing
            let fresh = ago >= 0 && idle_bar::clip_recent(-ago, 0);
            bar.drop_clip();
            if fresh {
                bar.copied(false, now - ago);
            }
            fresh
        };
        calm(|| false, || offered(&mut held(&self.0)))
    }

    /// Uptime ms it is to be dropped at, asked again after each change; nil for none.
    pub fn clip_wake_at(&self) -> Option<i64> {
        calm(|| None, || Some(held(&self.0).wake_at()).filter(|at| *at != NEVER))
    }

    /// Its time up, used, or put away.
    pub fn drop_clip(&self) {
        calm(|| {}, || held(&self.0).drop_clip())
    }

    pub fn field_started(&self, password: bool) {
        calm(
            || {},
            || {
                held(&self.0).field_started(password, false);
            },
        )
    }

    /// The keys' board is the number one, or no more.
    pub fn layout_switched(&self, number: bool) {
        calm(|| {}, || held(&self.0).layout_switched(number))
    }

    /// Whether the toolbar has 数字行: in a password, on a board without digits.
    pub fn offers_number_row(&self) -> bool {
        calm(|| false, || held(&self.0).offers_number_row())
    }

    /// The number row over the bar, or away.
    pub fn ask_number_row(&self, asked: bool) {
        calm(|| {}, || held(&self.0).ask_number_row(asked))
    }

    /// Whether it covers the bar, after [open](Self::open).
    pub fn number_row_shown(&self) -> bool {
        calm(|| false, || held(&self.0).shown() == Display::NumberRow)
    }

    /// A swipe across the empty bar: the menu key's tap where the bar is empty or the toolbar open; whether it changed
    /// anything.
    pub fn swiped(&self, now: i64) -> bool {
        calm(|| false, || held(&self.0).swiped(now).is_some())
    }
}

/// The menu key's icon.
#[uniffi::export]
pub fn menu_icon(open: bool) -> String {
    bar_icons::menu(open).name.into()
}

/// A board's layout [text] with the place of its panel: over the emoji boards' own keys, left of the expanded
/// candidates' (Android lays these out in views). [backspace_top]: their ⌫ first, as on the board they opened from;
/// [bar]: the expanded candidates' bar's layout (`expanded-bottom`), a row under them all, none where empty.
#[uniffi::export]
pub fn panel_layout(board: String, text: String, backspace_top: bool, bar: String) -> String {
    let same = text.clone();
    calm(
        || same,
        || {
            const SLOT: &str = r#"<slot id="grid" kind="symbol-grid""#;
            let over = |rows: u32| {
                text.replacen("<row>", &format!("<row height=\"{rows}\">{SLOT} width=\"fill\"/></row>\n  <row>"), 1)
            };
            match board.as_str() {
                "Emoji" | "Emoticon" => over(3),
                "EmojiSearch" => over(1),
                "Expanded" => {
                    let (first, other) = ("<row when=\"backspace-top\">", "<row when=\"!backspace-top\">");
                    let (kept, gone) = if backspace_top { (first, other) } else { (other, first) };
                    let mut text =
                        text.replacen("columns=\"1\"", "columns=\"20\"", 1).replacen("width=\"1\"", "width=\"3\"", 1);
                    if let Some(from) = text.find(gone)
                        && let Some(len) = text[from..].find("</row>")
                    {
                        text.replace_range(from..from + len + "</row>".len(), "");
                    }
                    let text = text.replacen(kept, "<row>", 1).replacen(
                        "<row>",
                        &format!("<row>{SLOT} width=\"17\" rows=\"4\"/>"),
                        1,
                    );
                    match bar_row(&bar) {
                        Some(row) => text.replacen("</keyboard>", &format!("{row}\n</keyboard>"), 1),
                        None => text,
                    }
                }
                _ => text,
            }
        },
    )
}

/// The bar's first row in the side column's 20 columns, its keys' widths given, as low as Android's bar is to a row.
fn bar_row(bar: &str) -> Option<String> {
    let attr = |tag: &str, name: &str| {
        let at = tag.find(&format!(" {name}=\""))? + name.len() + 3;
        tag[at..].split('"').next().map(str::to_string)
    };
    let head = &bar[bar.find("<keyboard")?..];
    let head = &head[..head.find('>')?];
    let columns: f64 = attr(head, "columns").and_then(|c| c.parse().ok()).unwrap_or(10.0);
    let defaults = bar.find("<defaults").map(|i| &bar[i..i + bar[i..].find('>').unwrap_or(0)]);
    let width = defaults.and_then(|d| attr(d, "width")).unwrap_or_else(|| "1".into());
    let from = bar.find("<row")?;
    // a malformed tag's '>' past "</row>" gives none, not a slice's panic
    let inner = bar.get(from + bar[from..].find('>')? + 1..from + bar[from..].find("</row>")?)?;
    let scale = |w: &str| match w.parse::<f64>() {
        Ok(n) => format!("{}", n * 20.0 / columns),
        Err(_) => w.to_string(),
    };
    let mut row = String::new();
    let mut rest = inner;
    // a gap's width is scaled as a key's
    while let Some(i) = ["<key", "<gap"].iter().filter_map(|t| rest.find(t)).min() {
        row.push_str(&rest[..i]);
        let end = i + rest[i..].find('>')?;
        let (tag, closed) = rest[i..end].strip_suffix('/').map_or((&rest[i..end], ""), |t| (t, "/"));
        match attr(tag, "width") {
            Some(w) => row.push_str(&tag.replacen(&format!(" width=\"{w}\""), &format!(" width=\"{}\"", scale(&w)), 1)),
            None => row.push_str(&format!("{tag} width=\"{}\"", scale(&width))),
        }
        row.push_str(closed);
        rest = &rest[end..];
    }
    row.push_str(rest);
    let height = youmo_board::expanded_layout::filter_bar_height(1000) as f64 / 1000.0;
    Some(format!("<row height=\"{height}\">{row}</row>"))
}

/// What the scene has of a key, for [keys_speech]; [states] as the scene's bytes have them.
#[derive(uniffi::Record)]
pub struct KeySaid {
    pub id: String,
    pub role: Option<String>,
    pub label: Option<String>,
    pub a11y: String,
    pub states: Vec<u8>,
    pub long_press: Option<String>,
}

/// [value]: its state (大写锁定), none for most; [held]: what holding it does, where that has words.
#[derive(uniffi::Record, Debug, PartialEq, Eq)]
pub struct KeyWords {
    pub label: String,
    pub value: Option<String>,
    pub held: Option<String>,
    pub enabled: bool,
}

/// What a screen reader says of each key, in Android's words; [number_pad]: they are the number pad's, whose lock is its own.
#[uniffi::export]
pub fn keys_speech(keys: Vec<KeySaid>, number_pad: bool) -> Vec<KeyWords> {
    calm(Vec::new, || {
        let string = |name: &str| a11y_words::word(name, number_pad);
        keys.into_iter()
            .map(|k| {
                let said = a11y_tree::speech(&node(k), None, string);
                KeyWords { label: said.description, value: said.state, held: said.long_click, enabled: said.enabled }
            })
            .collect()
    })
}

fn node(k: KeySaid) -> KeyNode {
    let bounds = Rect::default();
    KeyNode {
        id: k.id,
        copy: 0,
        kind: String::new(),
        role: k.role,
        shape: Shape::rect(bounds),
        bounds,
        hit: Shape::rect(bounds),
        anchor: Point::default(),
        up: Point::default(),
        states: k.states.iter().filter_map(|s| KeyState::ALL.get(*s as usize).copied()).collect(),
        faces: Default::default(),
        a11y: k.a11y,
        actions: k.long_press.map(|a| ("long-press".to_string(), a)).into_iter().collect(),
        label: k.label,
        alt: None,
        alt_raw: None,
        popup: None,
        menu: Vec::new(),
        sound: String::new(),
        own_sound: None,
        shortcut: None,
        letters: None,
        lean: false,
        face: Face::Default,
        margin: false,
        motion: None,
        fates: Vec::new(),
        head: bounds,
        content: bounds,
    }
}

#[cfg(test)]
mod tests;
