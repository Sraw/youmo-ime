//! `youmo-settings`' guide for the app (engine-binding's `RustGuide`, `RustGuideOpening`): conversions only. Who a page
//! is for comes in as the features available (the platform knows its keyboards), so nothing calls back.

use std::sync::Mutex;
use youmo_settings::guide::{self, Decision, Entry, GuideOpening, GuidePage, GuideState, Intro};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "binding", derive(uniffi::Enum))]
pub enum RsGuideEntry {
    Launcher,
    PackGate,
    KeyboardRoute,
}

#[derive(Clone, Debug)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsGuideState {
    pub intro_seen: Option<String>,
    pub intro_never: bool,
    pub guide_pending: bool,
    pub guide_step: String,
}

/// A `GuidePage` then those standing in for it, in order (a record cannot hold itself); never empty, [ids] and
/// [features] pairs, as [rs_page] writes them and the platforms give back what it wrote.
#[derive(Clone, Debug)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsGuidePage {
    pub ids: Vec<String>,
    pub features: Vec<String>,
}

#[derive(Clone, Debug)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsIntro {
    pub version: String,
    pub pages: Vec<RsGuidePage>,
}

#[derive(Clone, Debug)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsShown {
    pub id: String,
    pub version: Option<String>,
}

/// `Decision`; `Home` is its `None` (a name Swift's optionals hold).
#[derive(Clone, Debug)]
#[cfg_attr(feature = "binding", derive(uniffi::Enum))]
pub enum RsGuideDecision {
    Full { start_at: String },
    Intro { pages: Vec<RsShown>, system: bool, newest: String },
    SystemOnly { seen: Option<String> },
    Home { seen: Option<String>, by_skip: bool },
}

fn entry(e: RsGuideEntry) -> Entry {
    match e {
        RsGuideEntry::Launcher => Entry::Launcher,
        RsGuideEntry::PackGate => Entry::PackGate,
        RsGuideEntry::KeyboardRoute => Entry::KeyboardRoute,
    }
}

fn rs_entry(e: Entry) -> RsGuideEntry {
    match e {
        Entry::Launcher => RsGuideEntry::Launcher,
        Entry::PackGate => RsGuideEntry::PackGate,
        Entry::KeyboardRoute => RsGuideEntry::KeyboardRoute,
    }
}

fn state(s: RsGuideState) -> GuideState {
    GuideState {
        intro_seen: s.intro_seen,
        intro_never: s.intro_never,
        guide_pending: s.guide_pending,
        guide_step: s.guide_step,
    }
}

fn page(p: RsGuidePage) -> GuidePage {
    p.ids
        .into_iter()
        .zip(p.features)
        .rev()
        .fold(None, |or_else, (id, feature)| Some(GuidePage { id, feature, or_else: or_else.map(Box::new) }))
        .expect("a page has an id")
}

fn pages(p: Vec<RsGuidePage>) -> Vec<GuidePage> {
    p.into_iter().map(page).collect()
}

fn rs_page(p: &GuidePage) -> RsGuidePage {
    let mut features = vec![p.feature.clone()];
    let mut at = &p.or_else;
    while let Some(o) = at {
        features.push(o.feature.clone());
        at = &o.or_else;
    }
    RsGuidePage { ids: p.ids(), features }
}

fn intros(i: Vec<RsIntro>) -> Vec<Intro> {
    i.into_iter().map(|i| Intro { version: i.version, pages: pages(i.pages) }).collect()
}

#[cfg_attr(feature = "binding", uniffi::export)]
pub fn guide_had_data(first_run: Option<bool>, engine_dir: bool, packs: bool) -> bool {
    GuideState::had_data(first_run, engine_dir, packs)
}

#[cfg_attr(feature = "binding", uniffi::export)]
pub fn guide_classify(had_data: bool, newest_intro: String) -> RsGuideState {
    let s = GuideState::classify(had_data, &newest_intro);
    RsGuideState {
        intro_seen: s.intro_seen,
        intro_never: s.intro_never,
        guide_pending: s.guide_pending,
        guide_step: s.guide_step,
    }
}

#[cfg_attr(feature = "binding", uniffi::export)]
pub fn guide_decide(
    state_now: RsGuideState,
    enabled: bool,
    selected: bool,
    skipped_this_process: bool,
    shown_intros: Vec<RsIntro>,
    by: RsGuideEntry,
    guide: Vec<RsGuidePage>,
) -> RsGuideDecision {
    let d = guide::decide(
        &state(state_now),
        enabled,
        selected,
        skipped_this_process,
        &intros(shown_intros),
        entry(by),
        &pages(guide),
    );
    match d {
        Decision::Full { start_at } => RsGuideDecision::Full { start_at },
        Decision::Intro { pages, system, newest } => RsGuideDecision::Intro {
            pages: pages.into_iter().map(|s| RsShown { id: s.id, version: s.version }).collect(),
            system,
            newest,
        },
        Decision::SystemOnly { seen } => RsGuideDecision::SystemOnly { seen },
        Decision::None { seen, by_skip } => RsGuideDecision::Home { seen, by_skip },
    }
}

#[cfg_attr(feature = "binding", uniffi::export)]
pub fn guide_may_show_intro(state_now: RsGuideState, by: RsGuideEntry, all_intros: Vec<RsIntro>) -> bool {
    guide::may_show_intro(&state(state_now), entry(by), &intros(all_intros))
}

#[cfg_attr(feature = "binding", uniffi::export)]
pub fn guide_land_on(page_id: String, shown: Vec<String>, guide: Vec<RsGuidePage>) -> i64 {
    guide::land_on(&page_id, &shown, &pages(guide))
}

/// Each page or its stand-in for one with `available` (feature names; `EVERYONE` needs none), the rest left out.
#[cfg_attr(feature = "binding", uniffi::export)]
pub fn guide_shown_to(guide: Vec<RsGuidePage>, available: Vec<String>) -> Vec<RsGuidePage> {
    let has = |f: &str| available.iter().any(|a| a == f);
    pages(guide).iter().filter_map(|p| p.shown_to(&has)).map(|p| rs_page(&p)).collect()
}

/// `GuideOpening`, kept by the activity it decides for.
#[cfg_attr(feature = "binding", derive(uniffi::Object))]
pub struct RsGuideOpening {
    opening: Mutex<GuideOpening>,
}

impl RsGuideOpening {
    fn with<T>(&self, f: impl FnOnce(&mut GuideOpening) -> T) -> T {
        f(&mut self.opening.lock().unwrap_or_else(|e| e.into_inner()))
    }
}

#[cfg_attr(feature = "binding", uniffi::export)]
impl RsGuideOpening {
    #[cfg_attr(feature = "binding", uniffi::constructor)]
    pub fn new(by: RsGuideEntry, decide: Option<bool>) -> Self {
        RsGuideOpening { opening: Mutex::new(GuideOpening::new(entry(by), decide)) }
    }

    pub fn resumed(&self) -> Option<RsGuideEntry> {
        self.with(|o| o.resumed().map(rs_entry))
    }

    pub fn restarted(&self) {
        self.with(GuideOpening::restarted);
    }

    pub fn user_left(&self) -> String {
        self.with(|o| o.user_left().to_string())
    }

    pub fn paused(&self, changing_configurations: bool) -> Option<String> {
        self.with(|o| o.paused(changing_configurations).map(str::to_string))
    }

    pub fn opened(&self) {
        self.with(GuideOpening::opened);
    }

    pub fn not_opened(&self) {
        self.with(GuideOpening::not_opened);
    }

    pub fn new_intent(&self, by: RsGuideEntry) {
        self.with(|o| o.new_intent(entry(by)));
    }

    pub fn saved(&self, reading: bool) -> bool {
        self.with(|o| o.saved(reading))
    }

    pub fn answered(&self, started: bool, changing_configurations: bool) -> bool {
        self.with(|o| o.answered(started, changing_configurations))
    }
}
