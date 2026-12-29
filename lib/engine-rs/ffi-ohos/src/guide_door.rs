//! The guide and the version intros for ArkTS: youmo-settings' `guide` over this app's pages, the board crate's
//! `guide_picks`, and the pack page's rules. The app keeps the state; the feature names [guide_features] gives go back in
//! as [available].

use crate::search_door::language;
use youmo_board::guide_picks::{self as picks, Picks};
use youmo_pack::guide_page;
use youmo_settings::guide::{self, Decision, GuideState, intros};
use youmo_settings::schema::OHOS;

/// [intro_seen]: the newest version whose intro was shown, "" for none; null, the key not there, not judged yet ([guide_classify]).
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(object))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuideKept {
    pub intro_seen: Option<String>,
    pub intro_never: bool,
    pub guide_pending: bool,
    pub guide_step: String,
}

/// [version]: said over it where several versions' are shown.
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(object))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IntroShown {
    pub id: String,
    pub version: Option<String>,
}

/// What opening shows, [kind]: `full` (the guide, from the page [start_at]), `intro` ([pages], then the two system's steps
/// where [system]), `system` (those two alone) or `none`. [seen], where there is one, is kept as `introSeen`: after the
/// intro was shown, else at once. [by_skip]: nothing because the user skipped it in this process.
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(object))]
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GuideShows {
    pub kind: String,
    pub start_at: String,
    pub pages: Vec<IntroShown>,
    pub system: bool,
    pub seen: Option<String>,
    pub by_skip: bool,
}

/// A page's picture (its file's name), words, and what a screen reader says of the picture.
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(object))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuideSaid {
    pub id: String,
    pub picture: String,
    pub title: String,
    pub body: String,
    pub alt: String,
}

/// 选中文输入法: [ims] in the order ticked, or all the user has enabled for what there is now; pinyin's [keyboard] and
/// 双拼's [scheme] as their settings store them.
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(object))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuidePicks {
    pub ims: Vec<String>,
    pub keyboard: String,
    pub scheme: String,
}

/// What to write; null for each left as it is.
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(object))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuideChange {
    pub enabled: Option<Vec<String>>,
    pub keyboard: Option<String>,
    pub scheme: Option<String>,
}

/// The pack page: whether it says that the keyboard does not type without one, and whether the last import's result only
/// repeats the line above it.
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(object))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuidePackSays {
    pub warns: bool,
    pub restates: bool,
}

// `launcher`: its icon; `keyboardRoute`: the keyboard's way to one page, its 导入文字包 too: the guide has no page for a pack
fn entry(by: &str) -> guide::Entry {
    match by {
        "keyboardRoute" => guide::Entry::KeyboardRoute,
        _ => guide::Entry::Launcher,
    }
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
        .filter_map(|id| intros::said(OHOS, &id, language(english)))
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
/// [used]: typed with before this version. HarmonyOS: the keyboard's word lists have answered (`at` over 0; what is learnt is in
/// the keyboard's own sandbox), or the keyboard is enabled.
/// [imported_pack]: a pack the user imported is there; never the app's own, which a new install has.
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(catch_unwind))]
pub fn guide_classify(used: bool, imported_pack: bool) -> GuideKept {
    let s = intros::classify(OHOS, used, imported_pack);
    GuideKept {
        intro_seen: s.intro_seen,
        intro_never: s.intro_never,
        guide_pending: s.guide_pending,
        guide_step: s.guide_step,
    }
}

/// [by]: what opened the app: `launcher` or `keyboardRoute` (the keyboard's way to one page).
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(catch_unwind))]
pub fn guide_decide(
    kept: GuideKept,
    enabled: bool,
    selected: bool,
    skipped: bool,
    by: String,
    available: Vec<String>,
) -> GuideShows {
    let has = |f: &str| available.iter().any(|a| a == f);
    let shown = intros::intros_for(OHOS, &has);
    let none = GuideShows::default();
    match guide::decide(&state(kept), enabled, selected, skipped, &shown, entry(&by), &intros::guide(OHOS)) {
        Decision::Full { start_at } => GuideShows { kind: "full".into(), start_at, ..none },
        Decision::Intro { pages, system, newest } => GuideShows {
            kind: "intro".into(),
            pages: pages.into_iter().map(|s| IntroShown { id: s.id, version: s.version }).collect(),
            system,
            seen: Some(newest),
            ..none
        },
        Decision::SystemOnly { seen } => GuideShows { kind: "system".into(), system: true, seen, ..none },
        Decision::None { seen, by_skip } => GuideShows { kind: "none".into(), seen, by_skip, ..none },
    }
}

/// Whether an intro may be due, asked before the input methods are read for [guide_decide].
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(catch_unwind))]
pub fn guide_may_show_intro(kept: GuideKept, by: String) -> bool {
    guide::may_show_intro(&state(kept), entry(&by), &intros::intros(OHOS))
}

/// The full guide's pages before the feature ones, in order.
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(catch_unwind))]
pub fn guide_setup() -> Vec<String> {
    intros::setup(OHOS).iter().map(|p| p.to_string()).collect()
}

/// The full guide's feature pages for this user, each or what stands in for it.
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(catch_unwind))]
pub fn guide_pages(available: Vec<String>, english: bool) -> Vec<GuideSaid> {
    let has = |f: &str| available.iter().any(|a| a == f);
    said(intros::guide(OHOS).iter().filter_map(|p| p.shown_to(&has)).map(|p| p.id), english)
}

/// The pages of [ids] ([IntroShown]'s), in order.
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(catch_unwind))]
pub fn guide_said(ids: Vec<String>, english: bool) -> Vec<GuideSaid> {
    said(ids, english)
}

/// Where [page] lands among the pages [shown] now (`welcome`, `f:chaizi`), the ticks having changed them.
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(catch_unwind))]
pub fn guide_land_on(page: String, shown: Vec<String>) -> i64 {
    guide::land_on(&page, &shown, &intros::guide(OHOS))
}

/// The versions with an intro, old to new, for 关于's list.
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(catch_unwind))]
pub fn intro_versions() -> Vec<String> {
    intros::intros(OHOS).into_iter().map(|i| i.version).collect()
}

/// A version's intro opened from 关于: all of it, whoever asks.
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(catch_unwind))]
pub fn version_intro(version: String, english: bool) -> Vec<GuideSaid> {
    said(intros::whole(OHOS, &version), english)
}

/// 选中文输入法's rows.
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(catch_unwind))]
pub fn guide_methods() -> Vec<String> {
    picks::LISTED.map(String::from).to_vec()
}

/// Pinyin's keyboards offered there.
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(catch_unwind))]
pub fn guide_keyboards() -> Vec<String> {
    picks::keyboards().iter().map(|k| format!("{k:?}")).collect()
}

/// The ticks as the page opens.
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(catch_unwind))]
pub fn guide_picks(now: GuidePicks) -> GuidePicks {
    told(Picks::of(&picked(now)))
}

/// [im] ticked last, or taken off; its number is its place in the ticks.
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(catch_unwind))]
pub fn guide_toggled(picks: GuidePicks, im: String) -> GuidePicks {
    told(picked(picks).toggle(&im))
}

/// What the ticks write over [now]; null for nothing.
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(catch_unwind))]
pub fn guide_change(picks: GuidePicks, now: GuidePicks) -> Option<GuideChange> {
    let change = picked(picks).after(&picked(now))?;
    Some(GuideChange {
        enabled: change.enabled,
        keyboard: change.keyboard.map(|k| format!("{k:?}")),
        scheme: change.scheme,
    })
}

/// The features a user of [picks] has, [now] where none is ticked: with [now] for both, the user as they are.
/// [layout]: pinyin's now, as `boardShown` names it.
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(catch_unwind))]
pub fn guide_features(picks: GuidePicks, now: GuidePicks, layout: String) -> Vec<String> {
    let features = picked(picks).features(&picked(now), picks::layout_named(&layout));
    features.into_iter().map(String::from).collect()
}

/// [ready]: the text pack in use, null where none types; [imported] over [replaced]: the last import's.
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(catch_unwind))]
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
            keyboard: "NineKeys".into(),
            scheme: "Xiaohe".into(),
        }
    }

    #[test]
    fn a_new_install_is_led_and_one_updated_is_told_what_is_new() {
        let new = guide_classify(false, false);
        let shows = guide_decide(new.clone(), false, false, false, "launcher".into(), Vec::new());
        assert_eq!((shows.kind.as_str(), shows.start_at.as_str()), ("full", "welcome"));
        let later = GuideKept { guide_step: "ims".into(), ..new.clone() };
        assert_eq!(guide_decide(later, true, false, false, "launcher".into(), Vec::new()).start_at, "select");
        assert_eq!(guide_decide(new, true, true, false, "keyboardRoute".into(), Vec::new()).kind, "none");
        assert_eq!(guide_setup(), ["welcome", "enable", "select", "ims"]);

        // a pack the user imported says as much
        assert_eq!(guide_classify(false, true), guide_classify(true, false));
        let old = guide_classify(true, false);
        assert!(guide_may_show_intro(old.clone(), "launcher".into()));
        assert!(!guide_may_show_intro(old.clone(), "keyboardRoute".into()));
        let now = user(&["engine-pinyin", "keyboard-us"]);
        let has = guide_features(guide_picks(now.clone()), now, "PinyinNine".into());
        assert_eq!(has, ["STROKE_FILTER", "PINYIN_CHAIZI_KEYS"]);
        let shows = guide_decide(old, true, false, false, "launcher".into(), has);
        let ids: Vec<_> = shows.pages.iter().map(|p| p.id.as_str()).collect();
        assert_eq!(ids, ["expanded_zones"], "0.7.0's are under 关于 alone");
        assert_eq!((shows.kind.as_str(), shows.system, shows.seen.as_deref()), ("intro", true, Some("0.8.0")));
        let seen = GuideKept { intro_seen: shows.seen, guide_pending: false, ..guide_classify(true, false) };
        let shows = guide_decide(seen.clone(), true, true, false, "launcher".into(), Vec::new());
        assert_eq!(shows, GuideShows { kind: "none".into(), ..GuideShows::default() });
        let shows = guide_decide(seen, false, false, false, "launcher".into(), Vec::new());
        assert_eq!((shows.kind.as_str(), shows.system), ("system", true));
    }

    #[test]
    fn the_ticks_are_written_once_changed() {
        let now = user(&["engine-pinyin", "keyboard-us"]);
        let as_is = guide_picks(now.clone());
        assert_eq!(guide_change(as_is.clone(), now.clone()), None);
        let nine_to_full = GuidePicks { keyboard: "Full".into(), ..as_is.clone() };
        let change = guide_change(nine_to_full, now.clone()).unwrap();
        assert_eq!(change, GuideChange { enabled: None, keyboard: Some("Full".into()), scheme: None });
        let both = guide_toggled(as_is, "engine-wubi".into());
        let change = guide_change(both, now).unwrap();
        assert_eq!(change.enabled.unwrap(), ["engine-pinyin", "engine-wubi", "keyboard-us"]);
    }

    #[test]
    fn a_versions_intro_is_all_of_it_with_this_platforms_words() {
        assert_eq!(intro_versions(), ["0.7.0", "0.8.0"]);
        let pages = version_intro("0.7.0".into(), false);
        let ids: Vec<_> = pages.iter().map(|p| p.id.as_str()).collect();
        assert_eq!(ids, ["long_phrase", "voice_fun", "sp_chaizi", "keys_chaizi"]);
        assert!(pages[1].body.contains("在首页导入"));
        assert_eq!(guide_said(vec!["voice_fun".into()], false), [pages[1].clone()]);
    }

    #[test]
    fn the_pack_page_says_each_thing_once() {
        assert_eq!(guide_pack_says(None, None, None), GuidePackSays { warns: true, restates: false });
        assert_eq!(guide_pack_says(Some(3), Some(3), Some(2)), GuidePackSays { warns: false, restates: true });
    }
}
