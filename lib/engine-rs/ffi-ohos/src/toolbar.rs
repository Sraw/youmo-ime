//! The bar's buttons with nothing typed, for ArkTS: the board crate's `toolbar`, `idle_bar` and `bar_icons`, held to the
//! buttons this keyboard `works` with. The setting keeps the others where the user, or another phone's backup, put them.
#[cfg(target_env = "ohos")]
use napi_derive_ohos::napi;
use youmo_board::bar_icons;
use youmo_board::idle_bar;
#[cfg(target_env = "ohos")]
use youmo_board::idle_bar::{Display, IdleBar};
use youmo_board::toolbar::{self, Button, Moved, Own, Place, Room, Situation, ToolbarConfig};

/// `icon`: its name among the engine's icons.
#[cfg_attr(target_env = "ohos", napi(object))]
pub struct BarButton {
    pub key: String,
    pub icon: String,
}

impl From<Button> for BarButton {
    fn from(b: Button) -> Self {
        BarButton { key: b.key().into(), icon: bar_icons::of(b).name.into() }
    }
}

/// `cell` the width of each, as `row`; `overflow`: with no room, in ⋯'s panel; `panel`: all of it. `more_only`: nothing to open, the menu key ⋯ itself or none.
/// `menu`: the menu key has the first slot, `left` after it.
#[cfg_attr(target_env = "ohos", napi(object))]
pub struct BarSlots {
    pub cell: f64,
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

fn has(works: &[String]) -> impl Fn(Button) -> bool + '_ {
    |b| b == Button::More || works.iter().any(|w| w == b.key())
}

/// ⋯'s panel here has these unless put elsewhere, in this order: 快速输入 has no key nor swipe to it.
const PANEL: &Own = &Own { buttons: BUTTONS, repeated: BUTTONS, first: 0 };

const BUTTONS: &[Button] = &[
    Button::QuickPhrase,
    Button::Theme,
    Button::InputMethodSettings,
    Button::Keyboard,
    Button::OneHanded,
    Button::Floating,
    Button::VoiceBoard,
    Button::Habits,
    Button::ClearRecent,
    Button::TradSimp,
    Button::FullWidth,
    Button::Punctuation,
];

fn config(stored: &str) -> ToolbarConfig {
    ToolbarConfig::parse_for(stored, PANEL)
}

fn told(b: &[Button]) -> Vec<BarButton> {
    b.iter().map(|b| BarButton::from(*b)).collect()
}

/// `menu_hidden`: the menu key taken off and no screen reader on (`bar_menu_shown`).
#[cfg_attr(target_env = "ohos", napi(catch_unwind))]
pub fn toolbar_slots(
    stored: String,
    works: Vec<String>,
    row: i32,
    preferred: i32,
    reserved: Option<i32>,
    menu_hidden: Option<bool>,
) -> BarSlots {
    let c = config(&stored).only(has(&works));
    let layout = c.layout(&Situation::everything(!menu_hidden.unwrap_or(false)));
    // `reserved`: cells a pet sunk into the bar's end takes
    let s = layout.slots(row, preferred, reserved.unwrap_or(0));
    BarSlots {
        cell: s.cell_px as f64,
        toolbar: told(&s.toolbar),
        pinned: told(&layout.pinned),
        left: told(&layout.left),
        overflow: told(&s.overflow),
        panel: told(&s.panel),
        more_only: s.more_only,
        menu: s.menu,
        addresses: s.addresses,
    }
}

/// 按钮均匀排开's button: its slot begins `at`, and a touch from `from` until `to` is its.
#[cfg_attr(target_env = "ohos", napi(object))]
pub struct BarSpot {
    pub at: f64,
    pub from: f64,
    pub to: f64,
}

/// The closed bar's `left` and `right` buttons over all of it, `row` wide, each `cell` (`toolbar::spread`). `pet_start`
/// and `pet_end`: how far in from the ends a pet in the bar reaches.
#[cfg_attr(target_env = "ohos", napi(catch_unwind))]
pub fn bar_spread(row: f64, cell: f64, left: u32, right: u32, pet_start: f64, pet_end: f64) -> Vec<BarSpot> {
    toolbar::spread(row as f32, cell as f32, left as usize, right as usize, [pet_start as f32, pet_end as f32])
        .iter()
        .map(|s| BarSpot { at: s.at.into(), from: s.from.into(), to: s.to.into() })
        .collect()
}

/// The menu key on the bar: as set, and always for the screen reader.
#[cfg_attr(target_env = "ohos", napi(catch_unwind))]
pub fn bar_menu_shown(setting: bool, screen_reader: bool) -> bool {
    toolbar::menu_key_shown(setting, screen_reader)
}

/// Whether a long press on the bar's button is the menu of where it goes (`bar_menu`), or, pinned, the button's own.
#[cfg_attr(target_env = "ohos", napi(catch_unwind))]
pub fn bar_press_menu(stored: String, key: String) -> bool {
    let c = config(&stored);
    Button::of_key(&key).is_some_and(|b| toolbar::long_press_is_menu(b, c.place(b)))
}

/// 工具栏按钮: the bar shut (`left`, `pinned`) and open (`toolbar`), what has no slot on it
/// (`overflow`), all of ⋯'s panel and the hidden, of the buttons this keyboard `works` with.
#[cfg_attr(target_env = "ohos", napi(object))]
pub struct BarPage {
    pub cell: f64,
    pub left: Vec<BarButton>,
    pub toolbar: Vec<BarButton>,
    pub pinned: Vec<BarButton>,
    pub overflow: Vec<BarButton>,
    pub panel: Vec<BarButton>,
    pub hidden: Vec<BarButton>,
}

#[cfg_attr(target_env = "ohos", napi(catch_unwind))]
pub fn bar_page(stored: String, works: Vec<String>, row: i32, preferred: i32, menu: bool) -> BarPage {
    let p = config(&stored)
        .page(Room { row_px: row, preferred_px: preferred, menu, reserved: 0, digits: false }, has(&works));
    BarPage {
        cell: p.slots.cell_px as f64,
        left: told(&p.layout.left),
        toolbar: told(&p.slots.toolbar),
        pinned: told(&p.layout.pinned),
        overflow: told(&p.slots.overflow),
        panel: told(&p.slots.panel),
        hidden: told(&p.hidden),
    }
}

/// One of the menu's places (`left`, `right`, `toolbar`, `panel`, `hidden`), and whether the bar has room for it there.
#[cfg_attr(target_env = "ohos", napi(object))]
pub struct BarPlace {
    pub place: String,
    pub fits: bool,
    /// No room for want of two free slots, of which one may be in view.
    pub two_free: bool,
}

/// The one menu of where a button goes, on the bar, in ⋯'s panel and on the settings page. `here`: where it is, none for
/// a toolbar button with no slot; `to_left` and `to_right`: whether it can step past the one beside it.
#[cfg_attr(target_env = "ohos", napi(object))]
pub struct BarMenu {
    pub here: Option<String>,
    pub places: Vec<BarPlace>,
    pub to_left: bool,
    pub to_right: bool,
}

/// None for what is no button of the bar's.
#[cfg_attr(target_env = "ohos", napi(catch_unwind))]
pub fn bar_menu(
    stored: String,
    works: Vec<String>,
    key: String,
    row: i32,
    preferred: i32,
    menu: bool,
    reserved: i32,
) -> Option<BarMenu> {
    let room = Room { row_px: row, preferred_px: preferred, menu, reserved, digits: false };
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
}

/// The setting with a button moved, and the keys of those that lost their slot on the bar to it.
#[cfg_attr(target_env = "ohos", napi(object))]
pub struct BarMoved {
    pub stored: String,
    pub displaced: Vec<String>,
}

fn barred(m: Moved, stored: &str) -> BarMoved {
    BarMoved { stored: m.stored(stored), displaced: m.displaced.iter().map(|b| b.key().into()).collect() }
}

/// `key` put in `place`, there before the `at`th beside it, or with none where the menu puts it
/// (`ToolbarConfig::moved`); none where the bar has no room.
#[cfg_attr(target_env = "ohos", napi(catch_unwind))]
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
) -> Option<BarMoved> {
    let (button, to) = (Button::of_key(&key)?, Place::of_key(&place)?);
    let at = at.and_then(|at| usize::try_from(at).ok());
    let room = Room { row_px: row, preferred_px: preferred, menu, reserved, digits: false };
    config(&stored).moved(button, to, at, room, has(&works)).map(|m| barred(m, &stored))
}

/// `key` one to the left or the `right` on the settings page's bar; none at the end.
#[cfg_attr(target_env = "ohos", napi(catch_unwind))]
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
#[cfg_attr(target_env = "ohos", napi(object))]
pub struct BarHeld {
    pub place: String,
    pub at: i32,
}

#[allow(clippy::too_many_arguments)]
#[cfg_attr(target_env = "ohos", napi(catch_unwind))]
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
    Some(BarHeld { place: place.key().into(), at: at as i32 })
}

/// A finger moved `x` and `y` vp on the bar's empty middle: a swipe across, which opens or folds the toolbar.
#[cfg_attr(target_env = "ohos", napi(catch_unwind))]
pub fn bar_swiped_across(x: f64, y: f64, threshold: f64) -> bool {
    idle_bar::swiped_across(x as f32, y as f32, threshold as f32)
}

/// Whether the toolbar is open: as the user left it.
#[cfg(target_env = "ohos")]
#[napi]
#[derive(Default)]
pub struct BarFold(pub(crate) IdleBar);

#[cfg(target_env = "ohos")]
#[napi]
impl BarFold {
    #[napi(constructor, catch_unwind)]
    pub fn new() -> Self {
        Self::default()
    }

    #[napi(catch_unwind)]
    pub fn open(&mut self, more_only: bool) -> bool {
        self.0.decide(more_only);
        self.0.shown() == Display::Toolbar
    }

    /// 按钮均匀排开 now: told before `open`.
    #[napi(catch_unwind)]
    pub fn evenly(&mut self, even: bool) {
        self.0.evenly(even);
    }

    /// Other address suggestions than before, or none.
    #[napi(catch_unwind)]
    pub fn addresses(&mut self, offered: bool) {
        self.0.addresses(offered);
    }

    /// Whether they cover the bar, after `open`.
    #[napi(catch_unwind)]
    pub fn addresses_shown(&self) -> bool {
        self.0.shown() == Display::Addresses
    }

    /// The menu key's tap and the 工具栏 command's; `now`: uptime ms, which a clip's hint is timed by
    #[napi(catch_unwind)]
    pub fn menu_tapped(&mut self, now: Option<i64>) {
        self.0.menu_tapped(now.unwrap_or(0));
    }

    /// A swipe across the empty bar: the menu key's tap where the bar is empty or the toolbar open; whether it changed
    /// anything. `now`: uptime ms, as `menu_tapped`'s.
    #[napi(catch_unwind)]
    pub fn swiped(&mut self, now: Option<i64>) -> bool {
        self.0.swiped(now.unwrap_or(0)).is_some()
    }

    /// A password field opens the toolbar for its number row's button alone, which this keyboard has not: told as any.
    #[napi(catch_unwind)]
    pub fn field_started(&mut self) {
        self.0.field_started(false, false);
    }
}

/// The menu key's icon.
#[cfg_attr(target_env = "ohos", napi(catch_unwind))]
pub fn menu_icon(open: bool) -> String {
    bar_icons::menu(open).name.into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(b: &[&str]) -> Vec<String> {
        b.iter().map(|b| b.to_string()).collect()
    }

    fn of(b: &[BarButton]) -> Vec<&str> {
        b.iter().map(|b| b.key.as_str()).collect()
    }

    #[test]
    fn each_side_has_its_own_buttons_and_the_menu_key_goes_where_taken_off() {
        let slots =
            |works: &[&str], hidden| toolbar_slots("undo,|,hide,|,globe".into(), keys(works), 393, 44, None, hidden);
        let s = slots(&["hide", "globe", "undo"], Some(true));
        assert_eq!(
            (s.menu, of(&s.left), of(&s.toolbar), of(&s.pinned)),
            (false, vec!["globe"], vec!["undo", "more"], vec!["hide"])
        );
        let s = slots(&["hide", "undo"], None);
        assert_eq!((s.menu, of(&s.left), of(&s.pinned)), (true, vec![], vec!["hide"]));
    }

    // @Uat("TB-392")
    #[test]
    fn a_button_goes_where_the_menu_says_and_is_refused_where_nothing_fits() {
        let works = keys(&["undo", "redo", "clipboard", "globe", "emoji", "voice", "hide", "theme", "quick_input"]);
        let moved = |stored: &str, key: &str, place: &str| {
            bar_moved(stored.into(), works.clone(), key.into(), place.into(), None, 393, 44, true, 0).map(|m| m.stored)
        };
        assert!(bar_press_menu(String::new(), "globe".into()));
        let pinned = moved("", "globe", "left").unwrap();
        assert!(!bar_press_menu(pinned.clone(), "globe".into()), "its own long press: the list of input methods");
        // 9 slots of 44 in 393: ⋯'s, 🌐, 表情 语音 ⌄ (手写 is not here): four more fit, not five
        let two = moved(&pinned, "undo", "left").unwrap();
        let three = moved(&two, "redo", "right").unwrap();
        let full = moved(&moved(&three, "clipboard", "left").unwrap(), "quick_input", "right").unwrap();
        assert_eq!(moved(&full, "theme", "left"), None);
        let menu = bar_menu(full.clone(), works.clone(), "theme".into(), 393, 44, true, 0).unwrap();
        assert_eq!(menu.here.as_deref(), Some("panel"));
        let fits: Vec<&str> = menu.places.iter().filter(|p| p.fits).map(|p| p.place.as_str()).collect();
        assert_eq!(fits, ["panel", "hidden"]);
        let s = toolbar_slots(full, works.clone(), 393, 44, None, None);
        assert!(s.more_only && s.menu && !s.addresses, "the menu key is ⋯");
        assert!(bar_menu(three.clone(), works.clone(), "settings".into(), 393, 44, true, 0).is_none(), "the gear");
        let s = toolbar_slots(three, works.clone(), 393, 44, None, None);
        assert_eq!((of(&s.left), of(&s.pinned)), (vec!["globe", "undo"], vec!["redo", "emoji", "voice", "hide"]));
        assert_eq!(of(&s.panel), ["quick_input", "theme"], "this keyboard's own");
    }

    // @Uat("TB-393")
    #[test]
    fn the_page_has_every_button_once_and_a_hidden_one_comes_back() {
        let works = keys(&["undo", "clipboard", "globe", "hide", "theme", "vibration"]);
        let page = |stored: &str| bar_page(stored.into(), works.clone(), 393, 44, true);
        let p = page("");
        assert_eq!((of(&p.toolbar), of(&p.pinned)), (vec!["undo", "clipboard", "globe", "more"], vec!["hide"]));
        assert_eq!((of(&p.panel), of(&p.hidden)), (vec!["theme"], vec!["vibration"]));
        let put = |stored: &str, key: &str, place: &str| {
            bar_moved(stored.into(), works.clone(), key.into(), place.into(), None, 393, 44, true, 0).unwrap().stored
        };
        let away = put("", "theme", "hidden");
        assert_eq!((of(&page(&away).panel), of(&page(&away).hidden)), (vec![], vec!["theme", "vibration"]));
        assert_eq!(of(&page(&put(&away, "theme", "panel")).panel), ["theme"]);
        let stepped = bar_stepped(away, works.clone(), "undo".into(), true, 393, 44, true).unwrap();
        assert_eq!(of(&page(&stepped.stored).toolbar), ["clipboard", "undo", "globe", "more"]);
        let past = bar_stepped(stepped.stored, works.clone(), "globe".into(), true, 393, 44, true).unwrap();
        assert_eq!(of(&page(&past.stored).toolbar), ["clipboard", "undo", "more", "globe"], "past ⋯ too");
        assert!(bar_stepped(past.stored, works.clone(), "globe".into(), true, 393, 44, true).is_none(), "the last");
    }
}
