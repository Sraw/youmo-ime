//! The bar's buttons with nothing typed, for ArkTS: the board crate's `toolbar`, `idle_bar` and `bar_icons`, held to the
//! buttons this keyboard `works` with. The setting keeps the others where the user, or another phone's backup, put them.
use napi_derive_ohos::napi;
use youmo_board::bar_icons;
use youmo_board::idle_bar::{Display, IdleBar};
use youmo_board::toolbar::{Button, Item, Situation, ToolbarConfig};

/// `icon`: its name among the engine's icons.
#[napi(object)]
pub struct BarButton {
    pub key: String,
    pub icon: String,
}

impl From<Button> for BarButton {
    fn from(b: Button) -> Self {
        BarButton { key: b.key().into(), icon: bar_icons::of(b).name.into() }
    }
}

/// One of the setting's, in its order: `pinned` at the bar's right.
#[napi(object)]
pub struct BarItem {
    pub button: BarButton,
    pub shown: bool,
    pub pinned: bool,
}

/// `cell` the width of each, as `row`; `overflow`: with no room, in ⋯'s panel. `more_only`: the menu key is ⋯ itself.
#[napi(object)]
pub struct BarSlots {
    pub cell: f64,
    pub toolbar: Vec<BarButton>,
    pub pinned: Vec<BarButton>,
    pub overflow: Vec<BarButton>,
    pub more_only: bool,
}

#[napi(catch_unwind)]
pub fn toolbar_items(stored: String) -> Vec<BarItem> {
    let c = ToolbarConfig::parse(&stored);
    let items = |items: Vec<Item>, pinned| {
        items.into_iter().map(move |i| BarItem { button: i.button.into(), shown: i.shown, pinned })
    };
    items(c.toolbar, false).chain(items(c.pinned, true)).collect()
}

#[napi(catch_unwind)]
pub fn toolbar_stored(items: Vec<BarItem>) -> String {
    let of = |pinned: bool| {
        let of = items.iter().filter(move |i| i.pinned == pinned);
        of.filter_map(|i| {
            Some(Item { button: Button::ALL.into_iter().find(|b| b.key() == i.button.key)?, shown: i.shown })
        })
        .collect()
    };
    ToolbarConfig { toolbar: of(false), pinned: of(true) }.serialize()
}

#[napi(catch_unwind)]
pub fn toolbar_slots(stored: String, works: Vec<String>, row: i32, preferred: i32, reserved: Option<i32>) -> BarSlots {
    let mut c = ToolbarConfig::parse(&stored);
    c.toolbar.iter_mut().chain(&mut c.pinned).for_each(|i| i.shown &= works.iter().any(|w| w == i.button.key()));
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
    };
    let layout = c.layout(&situation);
    // `reserved`: cells a pet sunk into the bar's end takes
    let s = layout.slots(row, preferred, reserved.unwrap_or(0));
    let told = |b: Vec<Button>| b.into_iter().map(BarButton::from).collect();
    BarSlots {
        cell: s.cell_px as f64,
        toolbar: told(s.toolbar),
        pinned: told(layout.pinned.clone()),
        overflow: told(s.overflow),
        more_only: layout.more_only(),
    }
}

/// Whether the toolbar is open: as the user left it.
#[napi]
#[derive(Default)]
pub struct BarFold(pub(crate) IdleBar);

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

    /// `now`: uptime ms, which a clip's hint is timed by
    #[napi(catch_unwind)]
    pub fn menu_tapped(&mut self, now: Option<i64>) {
        self.0.menu_tapped(now.unwrap_or(0));
    }

    /// A password field opens the toolbar for its number row's button alone, which this keyboard has not: told as any.
    #[napi(catch_unwind)]
    pub fn field_started(&mut self) {
        self.0.field_started(false);
    }
}

/// The menu key's icon.
#[napi(catch_unwind)]
pub fn menu_icon(open: bool) -> String {
    bar_icons::menu(open).name.into()
}
