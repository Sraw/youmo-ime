//! The bar's buttons with nothing typed, for ArkTS: the board crate's `toolbar`, `idle_bar` and `bar_icons`, held to the
//! buttons this keyboard `works` with. The setting keeps the others where the user, or another phone's backup, put them.
#[cfg(target_env = "ohos")]
use napi_derive_ohos::napi;
use youmo_board::bar_icons;
use youmo_board::idle_bar;
#[cfg(target_env = "ohos")]
use youmo_board::idle_bar::{Display, IdleBar};
use youmo_board::toolbar::{self, Button, Choice, Item, Place, Room, Row, Situation, ToolbarConfig};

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

/// A line of 工具栏: a button by its key, or a section's heading (`|left`, `|toolbar`, `|right`), the buttons under it
/// that section's.
#[cfg_attr(target_env = "ohos", napi(object))]
pub struct BarPageRow {
    pub key: String,
    pub shown: bool,
}

/// `cell` the width of each, as `row`; `overflow`: with no room, in ⋯'s panel. `more_only`: the menu key is ⋯ itself.
/// `menu`: the menu key has the first slot, `left` after it. `instead`: whose slot one more on the toolbar takes, none while
/// one is free.
#[cfg_attr(target_env = "ohos", napi(object))]
pub struct BarSlots {
    pub cell: f64,
    pub toolbar: Vec<BarButton>,
    pub pinned: Vec<BarButton>,
    pub left: Vec<BarButton>,
    pub overflow: Vec<BarButton>,
    pub more_only: bool,
    pub menu: bool,
    pub instead: Option<String>,
}

fn has(works: &[String]) -> impl Fn(Button) -> bool + '_ {
    |b| works.iter().any(|w| w == b.key())
}

fn heading(place: Place) -> String {
    format!("|{}", place.key())
}

/// The buttons of `stored` that this keyboard `works` with, in order, under the three headings.
#[cfg_attr(target_env = "ohos", napi(catch_unwind))]
pub fn toolbar_rows(stored: String, works: Vec<String>) -> Vec<BarPageRow> {
    let row = |r: Row| match r {
        Row::Section(p) => BarPageRow { key: heading(p), shown: true },
        Row::Button(i) => BarPageRow { key: i.button.key().into(), shown: i.shown },
    };
    ToolbarConfig::parse(&stored).rows(has(&works)).into_iter().map(row).collect()
}

/// `stored` with this keyboard's buttons as `rows` has them, the others where they were (`ToolbarConfig::arranged`).
#[cfg_attr(target_env = "ohos", napi(catch_unwind))]
pub fn toolbar_arranged(stored: String, works: Vec<String>, rows: Vec<BarPageRow>) -> String {
    let row = |r: &BarPageRow| match Place::ALL.into_iter().find(|p| heading(*p) == r.key) {
        Some(p) => Some(Row::Section(p)),
        None => Button::of_key(&r.key).map(|button| Row::Button(Item { button, shown: r.shown })),
    };
    let rows: Vec<Row> = rows.iter().filter_map(row).collect();
    ToolbarConfig::parse(&stored).arranged(&rows, has(&works)).serialize()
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
    let mut c = ToolbarConfig::parse(&stored);
    let lists = c.toolbar.iter_mut().chain(&mut c.pinned).chain(&mut c.left);
    lists.for_each(|i| i.shown &= works.iter().any(|w| w == i.button.key()));
    let situation = Situation {
        voice: true,
        trad_simp: true,
        one_handed: true,
        keyboards: true,
        handwriting: true,
        word_hint: true,
        full_width: true,
        punctuation: true,
        number_row: false,
        menu_hidden: menu_hidden.unwrap_or(false),
    };
    let layout = c.layout(&situation);
    // `reserved`: cells a pet sunk into the bar's end takes
    let s = layout.slots(row, preferred, reserved.unwrap_or(0));
    let told = |b: &[Button]| b.iter().map(|b| BarButton::from(*b)).collect();
    BarSlots {
        cell: s.cell_px as f64,
        toolbar: told(&s.toolbar),
        pinned: told(&layout.pinned),
        left: told(&layout.left),
        overflow: told(&s.overflow),
        more_only: layout.more_only(),
        menu: layout.menu,
        instead: s.instead.map(|b| b.key().into()),
    }
}

/// The menu key on the bar: as set, and always for the screen reader.
#[cfg_attr(target_env = "ohos", napi(catch_unwind))]
pub fn bar_menu_shown(setting: bool, screen_reader: bool) -> bool {
    toolbar::menu_key_shown(setting, screen_reader)
}

/// What a long press on a button does where the setting has it: `place` `toolbar`, `left` or `right`; `menu` whether it
/// opens the menu of `choices` (`pin_left`, `pin_right`, `unpin`, `remove`, `settings`) or does the button's own.
#[cfg_attr(target_env = "ohos", napi(object))]
pub struct BarPress {
    pub place: String,
    pub menu: bool,
    pub choices: Vec<String>,
}

#[cfg_attr(target_env = "ohos", napi(catch_unwind))]
pub fn bar_press(stored: String, key: String) -> BarPress {
    let Some(button) = Button::of_key(&key) else {
        return BarPress { place: "toolbar".into(), menu: false, choices: vec![] };
    };
    let place = ToolbarConfig::parse(&stored).place(button);
    let choices = toolbar::choices(place).iter().map(|c| c.key().into()).collect();
    BarPress { place: place.key().into(), menu: toolbar::long_press_is_menu(button, place), choices }
}

/// What a long press on a button of ⋯'s panel offers ([bar_press]'s choices, and `show`, onto the toolbar); of one no bar
/// can have, `settings` alone.
#[cfg_attr(target_env = "ohos", napi(catch_unwind))]
pub fn bar_panel_choices(stored: String, key: String) -> Vec<String> {
    let choices = ToolbarConfig::parse(&stored).panel_choices(Button::of_key(&key));
    choices.iter().map(|c| c.key().into()).collect()
}

/// The setting after `choice` on `key`; null where a pin leaves the bar, `row` wide in slots of about
/// `preferred`, less than two slots between its sides, counting the buttons this keyboard `works` with.
#[cfg_attr(target_env = "ohos", napi(catch_unwind))]
#[allow(clippy::too_many_arguments)]
pub fn bar_edited(
    stored: String,
    works: Vec<String>,
    key: String,
    choice: String,
    row: i32,
    preferred: i32,
    menu: bool,
    instead: Option<String>,
) -> Option<String> {
    let (button, choice) = (Button::of_key(&key)?, Choice::of_key(&choice)?);
    let instead = instead.and_then(|b| Button::of_key(&b));
    let room = Room { row_px: row, preferred_px: preferred, menu, instead };
    ToolbarConfig::parse(&stored).edited(button, choice, room, has(&works)).map(|c| c.serialize())
}

/// Whether the bar holds what `stored` pins with two slots between, as `bar_edited` counts.
#[cfg_attr(target_env = "ohos", napi(catch_unwind))]
pub fn bar_fits(stored: String, works: Vec<String>, row: i32, preferred: i32, menu: bool) -> bool {
    ToolbarConfig::parse(&stored).fits(Room { row_px: row, preferred_px: preferred, menu, instead: None }, has(&works))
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
        self.0.field_started(false);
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

    #[test]
    fn a_long_press_tells_its_place_and_pins_what_fits() {
        let works = keys(&["undo", "redo", "clipboard", "globe", "emoji", "voice", "hide"]);
        let press = bar_press(String::new(), "clipboard".into());
        assert_eq!((press.place.as_str(), press.menu), ("toolbar", true));
        assert_eq!(press.choices, ["pin_left", "pin_right", "remove", "settings"]);
        let edited = |stored: &str, key: &str, choice: &str| {
            bar_edited(stored.into(), works.clone(), key.into(), choice.into(), 393, 44, true, None)
        };
        let pinned = edited("", "globe", "pin_left").unwrap();
        let press = bar_press(pinned.clone(), "globe".into());
        assert_eq!(
            (press.place.as_str(), press.menu),
            ("left", false),
            "its own long press: the list of input methods"
        );
        assert!(bar_fits(pinned.clone(), works.clone(), 393, 44, true));
        let two = edited(&pinned, "undo", "pin_left").unwrap();
        let three = edited(&two, "redo", "pin_right").unwrap();
        assert_eq!(edited(&three, "clipboard", "pin_left"), None, "less than two slots left between the sides");
        let s = toolbar_slots(three, works.clone(), 393, 44, None, None);
        assert_eq!((of(&s.left), of(&s.pinned)), (vec!["globe", "undo"], vec!["redo", "emoji", "voice", "hide"]));
    }

    // @Uat("TB-381")
    #[test]
    fn the_panels_long_press_offers_the_toolbar_where_it_has_a_slot() {
        let stored = "undo,|,hide";
        assert_eq!(bar_panel_choices(stored.into(), "undo".into()), ["pin_left", "pin_right", "remove", "settings"]);
        assert_eq!(bar_panel_choices(stored.into(), "theme".into()), ["pin_left", "pin_right", "show", "settings"]);
        assert_eq!(bar_panel_choices(stored.into(), "settings".into()), ["settings"], "no button of the bar's");
        let works = keys(&["undo", "theme", "hide"]);
        let instead = |row| toolbar_slots(stored.into(), works.clone(), row, 44, None, None).instead;
        let show =
            |row| bar_edited(stored.into(), works.clone(), "theme".into(), "show".into(), row, 44, true, instead(row));
        assert!(show(393).unwrap().starts_with("undo,"));
        assert_eq!(instead(176).as_deref(), Some("undo"));
        assert!(show(176).unwrap().starts_with("theme,undo,"), "in its slot, which goes to the panel");
    }
}
