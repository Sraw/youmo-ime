//! The guide and the version intros for Swift: youmo-settings' `guide` over this app's pages, the board crate's
//! `guide_picks`, and the pack page's rules. The app keeps the state; the feature names [guide_features] gives go back in
//! as [available].

use crate::search_door::language;
use youmo_board::guide_picks::{self as picks, Picks};
use youmo_engine::runtime::im;
use youmo_pack::guide_page;
use youmo_settings::guide::{self, Decision, Entry, GuideState, intros};
use youmo_settings::schema::IOS;

/// [intro_seen]: the newest version whose intro was shown, "" for none; nil, the key not there, not judged yet ([guide_classify]).
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct GuideKept {
    pub intro_seen: Option<String>,
    pub intro_never: bool,
    pub guide_pending: bool,
    pub guide_step: String,
}

/// [version]: said over it where several versions' are shown.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct IntroShown {
    pub id: String,
    pub version: Option<String>,
}

/// What opening shows. [seen], [newest]: to keep as `intro_seen`. Home: nothing.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum GuideShows {
    Full { start_at: String },
    Intro { pages: Vec<IntroShown>, newest: String },
    Home { seen: Option<String> },
}

/// A page's picture (its file's name), words, and what a screen reader says of the picture.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct GuideSaid {
    pub id: String,
    pub picture: String,
    pub title: String,
    pub body: String,
    pub alt: String,
}

/// 选中文输入法: [ims] in the order ticked, or all the user has enabled for what there is now; pinyin's [keyboard] and
/// 双拼's [scheme] as their settings store them.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct GuidePicks {
    pub ims: Vec<String>,
    pub keyboard: String,
    pub scheme: String,
}

/// What to write; nil for each left as it is.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct GuideChange {
    pub enabled: Option<Vec<String>>,
    pub keyboard: Option<String>,
    pub scheme: Option<String>,
}

/// The pack page: whether it says that the keyboard does not type without one, and whether the last import's result only
/// repeats the line above it.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct GuidePackSays {
    pub warns: bool,
    pub restates: bool,
}

fn state(k: GuideKept) -> GuideState {
    GuideState {
        intro_seen: k.intro_seen,
        intro_never: k.intro_never,
        guide_pending: k.guide_pending,
        guide_step: k.guide_step,
    }
}

fn picked(p: GuidePicks) -> Picks {
    Picks { ims: p.ims, keyboard: picks::keyboard_named(&p.keyboard), scheme: p.scheme }
}

fn told(p: Picks) -> GuidePicks {
    GuidePicks { ims: p.ims, keyboard: format!("{:?}", p.keyboard), scheme: p.scheme }
}

fn said(ids: impl IntoIterator<Item = String>, english: bool) -> Vec<GuideSaid> {
    ids.into_iter()
        .filter_map(|id| intros::said(IOS, &id, language(english)))
        .map(|s| GuideSaid {
            id: s.id.into(),
            picture: s.picture.into(),
            title: s.title.into(),
            body: s.body.into(),
            alt: s.alt.into(),
        })
        .collect()
}

/// The state to keep where none is kept: where the key `intro_seen` is not there. An empty text is a state, "seen none".
/// [used]: typed with before this version. iPhone: `setup_tried`, a setting kept, or learn files in the learning
/// folder (the folder itself is made when asked for, and an old user without full access has nothing in it).
/// [imported_pack]: a pack the user imported is there; never the app's own, which a new install has.
#[uniffi::export]
pub fn guide_classify(used: bool, imported_pack: bool) -> GuideKept {
    let s = intros::classify(IOS, used, imported_pack);
    GuideKept {
        intro_seen: s.intro_seen,
        intro_never: s.intro_never,
        guide_pending: s.guide_pending,
        guide_step: s.guide_step,
    }
}

/// [enabled]: `setup_tried`, for iOS tells the app of no keyboard whether it is on, nor whether it is the default: there
/// is no such step. Not known to be on is not off, so out of the guide its step is never due: 开始使用 on the first page has it.
/// Only its icon opens the app, as a keyboard may not, and no back leaves the guide: nothing was left in this process.
#[uniffi::export]
pub fn guide_decide(kept: GuideKept, enabled: bool, available: Vec<String>) -> GuideShows {
    let has = |f: &str| available.iter().any(|a| a == f);
    let shown = intros::intros_for(IOS, &has);
    let enabled = enabled || !kept.guide_pending;
    match guide::decide(&state(kept), enabled, true, false, &shown, Entry::Launcher, &intros::guide(IOS)) {
        Decision::Full { start_at } => GuideShows::Full { start_at },
        Decision::Intro { pages, newest, .. } => GuideShows::Intro {
            pages: pages.into_iter().map(|s| IntroShown { id: s.id, version: s.version }).collect(),
            newest,
        },
        Decision::SystemOnly { seen } | Decision::None { seen, .. } => GuideShows::Home { seen },
    }
}

/// Whether an intro may be due, asked before the input methods are read for [guide_decide].
#[uniffi::export]
pub fn guide_may_show_intro(kept: GuideKept) -> bool {
    guide::may_show_intro(&state(kept), Entry::Launcher, &intros::intros(IOS))
}

/// The full guide's pages before the feature ones, in order.
#[uniffi::export]
pub fn guide_setup() -> Vec<String> {
    intros::setup(IOS).iter().map(|p| p.to_string()).collect()
}

/// The full guide's feature pages for this user, each or what stands in for it.
#[uniffi::export]
pub fn guide_pages(available: Vec<String>, english: bool) -> Vec<GuideSaid> {
    let has = |f: &str| available.iter().any(|a| a == f);
    said(intros::guide(IOS).iter().filter_map(|p| p.shown_to(&has)).map(|p| p.id), english)
}

/// The pages of [ids] ([IntroShown]'s), in order.
#[uniffi::export]
pub fn guide_said(ids: Vec<String>, english: bool) -> Vec<GuideSaid> {
    said(ids, english)
}

/// Where [page] lands among the pages [shown] now (`welcome`, `f:chaizi`), the ticks having changed them.
#[uniffi::export]
pub fn guide_land_on(page: String, shown: Vec<String>) -> i64 {
    guide::land_on(&page, &shown, &intros::guide(IOS))
}

/// The versions with an intro, old to new, for 关于's list.
#[uniffi::export]
pub fn intro_versions() -> Vec<String> {
    intros::intros(IOS).into_iter().map(|i| i.version).collect()
}

/// A version's intro opened from 关于: all of it, whoever asks.
#[uniffi::export]
pub fn version_intro(version: String, english: bool) -> Vec<GuideSaid> {
    said(intros::whole(IOS, &version), english)
}

/// An input method the user can have ([`im::LISTED`](youmo_engine::runtime::im::LISTED)).
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct MethodSaid {
    pub id: String,
    pub name: String,
    /// A line under its name where one is added.
    pub about: String,
}

/// Every one there is, in the order they are listed.
#[uniffi::export]
pub fn method_table() -> Vec<MethodSaid> {
    let said = |m: &im::Listed| MethodSaid { id: m.id.into(), name: m.name.into(), about: m.about.into() };
    crate::panics::calm(Vec::new, || im::LISTED.iter().map(said).collect())
}

/// 选中文输入法's rows.
#[uniffi::export]
pub fn guide_methods() -> Vec<String> {
    picks::LISTED.map(String::from).to_vec()
}

/// Pinyin's keyboards offered there.
#[uniffi::export]
pub fn guide_keyboards() -> Vec<String> {
    picks::keyboards().iter().map(|k| format!("{k:?}")).collect()
}

/// The ticks as the page opens.
#[uniffi::export]
pub fn guide_picks(now: GuidePicks) -> GuidePicks {
    told(Picks::of(&picked(now)))
}

/// [im] ticked last, or taken off; its number is its place in the ticks.
#[uniffi::export]
pub fn guide_toggled(picks: GuidePicks, im: String) -> GuidePicks {
    told(picked(picks).toggle(&im))
}

/// What the ticks write over [now]; nil for nothing.
#[uniffi::export]
pub fn guide_change(picks: GuidePicks, now: GuidePicks) -> Option<GuideChange> {
    let change = picked(picks).after(&picked(now))?;
    Some(GuideChange {
        enabled: change.enabled,
        keyboard: change.keyboard.map(|k| format!("{k:?}")),
        scheme: change.scheme,
    })
}

/// The features a user of [picks] has, [now] where none is ticked: with [now] for both, the user as they are.
/// [layout]: pinyin's now, as `LayoutChoices.drawn` names it.
#[uniffi::export]
pub fn guide_features(picks: GuidePicks, now: GuidePicks, layout: String) -> Vec<String> {
    let features = picked(picks).features(&picked(now), picks::layout_named(&layout));
    features.into_iter().map(String::from).collect()
}

/// [ready]: the text pack in use, nil where none types; [imported] over [replaced]: the last import's.
#[uniffi::export]
pub fn guide_pack_says(ready: Option<i32>, imported: Option<i32>, replaced: Option<i32>) -> GuidePackSays {
    let (warns, restates) = guide_page::by_versions(ready, imported, replaced);
    GuidePackSays { warns, restates }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn user(ims: &[&str]) -> GuidePicks {
        GuidePicks {
            ims: ims.iter().map(|i| i.to_string()).collect(),
            keyboard: "Full".into(),
            scheme: "Xiaohe".into(),
        }
    }

    #[test]
    fn a_new_install_is_led_and_one_updated_is_told_what_is_new() {
        let new = guide_classify(false, false);
        assert!(new.guide_pending);
        let shows = guide_decide(new.clone(), false, Vec::new());
        assert_eq!(shows, GuideShows::Full { start_at: "welcome".into() });
        assert!(!guide_may_show_intro(new));

        // a pack the user imported says as much
        assert_eq!(guide_classify(false, true), guide_classify(true, false));
        let old = guide_classify(true, false);
        assert!(guide_may_show_intro(old.clone()));
        let now = user(&["engine-pinyin", "keyboard-us"]);
        let has = guide_features(now.clone(), now, "Text".into());
        assert_eq!(has, ["STROKE_FILTER", "PINYIN_CHAIZI"]);
        let GuideShows::Intro { pages, newest } = guide_decide(old, false, has) else {
            panic!("no intro");
        };
        let ids: Vec<_> = pages.iter().map(|p| (p.id.as_str(), p.version.as_deref())).collect();
        assert_eq!(ids, [("expanded_zones", None)], "0.7.0's are under 关于 alone");
        assert_eq!(newest, "0.8.0");
        // kept as seen: nothing more
        let seen =
            GuideKept { intro_seen: Some(newest), intro_never: false, guide_pending: false, guide_step: String::new() };
        // whether it is on not known: nothing asked at every opening
        let shows = guide_decide(seen, false, Vec::new());
        assert_eq!(shows, GuideShows::Home { seen: None });
        assert_eq!(guide_setup(), ["welcome", "enable", "ims"]);
    }

    #[test]
    fn a_versions_intro_leaves_out_what_an_iphone_has_not() {
        assert_eq!(intro_versions(), ["0.7.0", "0.8.0"]);
        let pages = version_intro("0.7.0".into(), false);
        let ids: Vec<_> = pages.iter().map(|p| p.id.as_str()).collect();
        assert_eq!(ids, ["long_phrase", "sp_chaizi", "keys_chaizi"]);
        assert_eq!((pages[0].picture.as_str(), pages[0].title.as_str()), ("intro_long_phrase", "长句联想"));
        assert_eq!(guide_said(vec!["long_phrase".into(), "none".into()], true).len(), 1);
    }

    #[test]
    fn the_ticks_choose_the_pages_and_are_written_once_changed() {
        let now = user(&["engine-pinyin", "keyboard-us"]);
        let as_is = guide_picks(now.clone());
        assert_eq!(as_is.ims, ["engine-pinyin"]);
        assert_eq!(guide_change(as_is.clone(), now.clone()), None);
        let sp = guide_toggled(guide_toggled(as_is, "engine-pinyin".into()), "engine-shuangpin".into());
        let change = guide_change(sp.clone(), now.clone()).unwrap();
        assert_eq!(change.enabled.unwrap(), ["engine-shuangpin", "keyboard-us"]);
        let pages = guide_pages(guide_features(sp, now, "Text".into()), false);
        let ids: Vec<_> = pages.iter().map(|p| p.id.as_str()).collect();
        assert_eq!(ids, ["stroke_filter", "chaizi_sp", "swipe_keys"]);
        let shown: Vec<String> = ids.iter().map(|id| format!("f:{id}")).collect();
        assert_eq!(guide_land_on("f:chaizi".into(), shown), 1);
        assert_eq!((guide_methods().len(), guide_keyboards()[0].as_str()), (8, "Full"));
    }

    #[test]
    fn the_pack_page_says_each_thing_once() {
        assert_eq!(guide_pack_says(None, None, None), GuidePackSays { warns: true, restates: false });
        assert_eq!(guide_pack_says(Some(3), Some(3), Some(2)), GuidePackSays { warns: false, restates: true });
    }
}
