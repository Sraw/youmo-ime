//! What the guide and each version's intro show: Android's `IntroPages`, held to it by a test, for the platforms whose
//! screens draw from here. The words are Android's strings ([crate::search::words]).

use super::{ENABLE, GuidePage, GuideState, IMS, Intro, SELECT, SETUP, WELCOME};
use crate::schema::{IOS, OHOS};
use crate::search::words::{Language, word};

pub struct FeaturePage {
    pub id: &'static str,
    /// The picture's file name, the same on every platform.
    pub picture: &'static str,
    title: &'static str,
    body: &'static str,
    alt: &'static str,
    /// `GuideFeature`'s name.
    pub feature: &'static str,
}

const EVERYONE: &str = "EVERYONE";
const STROKE_FILTER: &str = "STROKE_FILTER";
const PINYIN_CHAIZI: &str = "PINYIN_CHAIZI";
const PINYIN_CHAIZI_KEYS: &str = "PINYIN_CHAIZI_KEYS";
const SHUANGPIN_CHAIZI: &str = "SHUANGPIN_CHAIZI";

const fn page(
    id: &'static str,
    picture: &'static str,
    [title, body, alt]: [&'static str; 3],
    feature: &'static str,
) -> FeaturePage {
    FeaturePage { id, picture, title, body, alt, feature }
}

pub const PAGES: [FeaturePage; 10] = [
    page(
        "stroke_filter",
        "intro_stroke_filter",
        ["intro_stroke_filter_title", "intro_stroke_filter_body", "intro_stroke_filter_alt"],
        STROKE_FILTER,
    ),
    page("chaizi", "intro_chaizi", ["intro_chaizi_title", "intro_chaizi_body", "intro_chaizi_alt"], PINYIN_CHAIZI),
    page(
        "chaizi_keys",
        "intro_chaizi",
        ["intro_chaizi_title", "intro_chaizi_keys_body", "intro_chaizi_alt"],
        PINYIN_CHAIZI_KEYS,
    ),
    page(
        "chaizi_sp",
        "intro_sp_chaizi",
        ["intro_chaizi_sp_title", "intro_chaizi_sp_body", "intro_chaizi_sp_alt"],
        SHUANGPIN_CHAIZI,
    ),
    page(
        "swipe_keys",
        "intro_swipe_keys",
        ["intro_swipe_keys_title", "intro_swipe_keys_body", "intro_swipe_keys_alt"],
        EVERYONE,
    ),
    page(
        "long_phrase",
        "intro_long_phrase",
        ["intro_long_phrase_title", "intro_long_phrase_body", "intro_long_phrase_alt"],
        EVERYONE,
    ),
    page(
        "voice_fun",
        "intro_voice_fun",
        ["intro_voice_fun_title", "intro_voice_fun_body", "intro_voice_fun_alt"],
        EVERYONE,
    ),
    page(
        "sp_chaizi",
        "intro_sp_chaizi",
        ["intro_sp_chaizi_title", "intro_sp_chaizi_body", "intro_sp_chaizi_alt"],
        SHUANGPIN_CHAIZI,
    ),
    page(
        "keys_chaizi",
        "intro_chaizi",
        ["intro_keys_chaizi_title", "intro_keys_chaizi_body", "intro_chaizi_alt"],
        PINYIN_CHAIZI_KEYS,
    ),
    page(
        "expanded_zones",
        "intro_expanded_zones",
        ["intro_expanded_zones_title", "intro_expanded_zones_body", "intro_expanded_zones_alt"],
        STROKE_FILTER,
    ),
];

/// The full guide's feature pages, in order.
const GUIDE: &[&str] = &["stroke_filter", "chaizi", "swipe_keys"];
/// Shown in a page's place to whom it is not for.
const STAND_INS: &[(&str, &str)] =
    &[("chaizi", "chaizi_keys"), ("chaizi_keys", "chaizi_sp"), ("sp_chaizi", "keys_chaizi")];
/// Each version's intro, old to new; a version with no large change has none.
const INTROS: &[(&str, &[&str])] =
    &[("0.7.0", &["long_phrase", "voice_fun", "sp_chaizi"]), ("0.8.0", &["expanded_zones"])];

/// Pages of what a platform does not have: an iPhone's keyboard gets no microphone.
const NOT_ON: &[(&str, &str)] = &[(IOS, "voice_fun")];
/// Where a page's words name a place this platform has elsewhere.
const OWN_BODIES: &[(&str, &str, &str)] = &[
    (OHOS, "voice_fun", "own_intro_voice_fun_body"),
    // no 全选 there
    (IOS, "swipe_keys", "own_intro_swipe_keys_body"),
];

/// What a user from before there were intros here is taken to have seen: told of 0.8.0 on, 0.7.0's under 关于 alone (the
/// user's choice). Android's saw each as it came.
const SEEN_BEFORE_INTROS: &str = "0.7.0";

/// What a page shows; [alt]: its picture for a screen reader.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Said {
    pub id: &'static str,
    pub picture: &'static str,
    pub title: &'static str,
    pub body: &'static str,
    pub alt: &'static str,
}

pub fn said(platform: &str, id: &str, language: Language) -> Option<Said> {
    let p = PAGES.iter().find(|p| p.id == id)?;
    let own = OWN_BODIES.iter().find(|b| b.0 == platform && b.1 == id);
    let [title, body, alt] = [p.title, own.map_or(p.body, |b| b.2), p.alt].map(|w| word(w, language));
    Some(Said { id: p.id, picture: p.picture, title, body, alt })
}

fn made(platform: &str, ids: &[&str]) -> Vec<GuidePage> {
    ids.iter().filter(|id| !NOT_ON.contains(&(platform, id))).filter_map(|id| guide_page(id)).collect()
}

fn guide_page(id: &str) -> Option<GuidePage> {
    let p = PAGES.iter().find(|p| p.id == id)?;
    let or_else = STAND_INS.iter().find(|s| s.0 == id).and_then(|s| guide_page(s.1)).map(Box::new);
    Some(GuidePage { id: p.id.into(), feature: p.feature.into(), or_else })
}

/// The full guide's pages before the feature ones. An iPhone and HarmonyOS bring the text pack with them, and iOS has no
/// keyboard chosen as the default.
pub fn setup(platform: &str) -> &'static [&'static str] {
    match platform {
        IOS => &[WELCOME, ENABLE, IMS],
        OHOS => &[WELCOME, ENABLE, SELECT, IMS],
        _ => &SETUP,
    }
}

/// The full guide's feature pages.
pub fn guide(platform: &str) -> Vec<GuidePage> {
    made(platform, GUIDE)
}

/// The versions' intros, old to new; none for a version with no page here.
pub fn intros(platform: &str) -> Vec<Intro> {
    let all = INTROS.iter().map(|(version, ids)| Intro { version: version.to_string(), pages: made(platform, ids) });
    all.filter(|i| !i.pages.is_empty()).collect()
}

/// The state to keep where none is: [GuideState::classify], for a platform that had no intros before 0.8.1.
/// [imported_pack]: a pack the user imported, never the app's own, which a new install has too.
pub fn classify(platform: &str, used: bool, imported_pack: bool) -> GuideState {
    let had_data = GuideState::had_data(None, used, imported_pack);
    let all = intros(platform);
    let state = GuideState::classify(had_data, all.last().map_or("", |i| i.version.as_str()));
    if had_data { GuideState { intro_seen: Some(SEEN_BEFORE_INTROS.into()), ..state } } else { state }
}

/// A version's intro opened from 关于: each page and what stands in for it, as every user may have seen theirs.
pub fn whole(platform: &str, version: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for id in intros(platform).iter().filter(|i| i.version == version).flat_map(|i| &i.pages).flat_map(GuidePage::ids) {
        if !out.contains(&id) {
            out.push(id);
        }
    }
    out
}

/// [intros] as one user is shown them: the pages for whom [available] says; a version with none for them stays, as newest.
pub fn intros_for(platform: &str, available: &dyn Fn(&str) -> bool) -> Vec<Intro> {
    let theirs = |i: Intro| Intro { pages: i.pages.iter().filter_map(|p| p.shown_to(available)).collect(), ..i };
    intros(platform).into_iter().map(theirs).collect()
}

/// The strings the pages say, by name.
#[cfg(test)]
pub(crate) fn words() -> Vec<&'static str> {
    PAGES.iter().flat_map(|p| [p.title, p.body, p.alt]).chain(OWN_BODIES.iter().map(|b| b.2)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schema::ANDROID;

    fn ids(pages: &[GuidePage]) -> Vec<&str> {
        pages.iter().map(|p| p.id.as_str()).collect()
    }

    fn kotlin() -> String {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).ancestors().nth(3).unwrap();
        let at = "app/src/main/java/org/fcitx/fcitx5/android/ui/guide/IntroPages.kt";
        std::fs::read_to_string(root.join(at)).unwrap()
    }

    /// The names after [mark] in [text], in order.
    fn named<'a>(text: &'a str, mark: &str) -> Vec<&'a str> {
        let name = |s: &'a str| s.split(|c: char| !(c.is_alphanumeric() || c == '_' || c == '.')).next().unwrap();
        text.split(mark).skip(1).map(name).collect()
    }

    fn quoted(text: &str) -> Vec<&str> {
        text.split('"').skip(1).step_by(2).collect()
    }

    #[test]
    fn the_pages_are_androids() {
        let text = kotlin();
        let part = |from: &str| text.split_once(from).unwrap().1.split_once("\n\n").unwrap().0;
        let pages: Vec<_> = part("val PAGES").split(" FeaturePage(").skip(1).collect();
        assert_eq!(pages.len(), PAGES.len());
        for (theirs, ours) in pages.iter().zip(&PAGES) {
            assert_eq!(quoted(theirs)[0], ours.id);
            assert_eq!(named(theirs, "R.drawable."), [ours.picture], "{}", ours.id);
            assert_eq!(named(theirs, "R.string."), [ours.title, ours.body, ours.alt], "{}", ours.id);
            assert_eq!(named(theirs, "GuideFeature.").first().unwrap_or(&EVERYONE), &ours.feature, "{}", ours.id);
        }
        assert_eq!(quoted(part("val GUIDE")), GUIDE);
        assert_eq!(quoted(part("val STAND_INS")), STAND_INS.iter().flat_map(|s| [s.0, s.1]).collect::<Vec<_>>());
        let intros: Vec<_> = INTROS.iter().flat_map(|i| std::iter::once(i.0).chain(i.1.iter().copied())).collect();
        assert_eq!(quoted(part("val INTROS")), intros);
    }

    #[test]
    fn every_page_is_reached_and_says_something() {
        for platform in [ANDROID, IOS, OHOS] {
            let mut reached: Vec<String> = guide(platform).iter().flat_map(GuidePage::ids).collect();
            reached.extend(intros(platform).iter().flat_map(|i| whole(platform, &i.version)));
            for p in PAGES.iter().filter(|p| !NOT_ON.contains(&(platform, p.id))) {
                assert!(reached.iter().any(|r| r == p.id), "{} is on no page of {platform}'s", p.id);
                for language in [Language::Chinese, Language::English] {
                    let said = said(platform, p.id, language).unwrap();
                    assert!(![said.title, said.body, said.alt].contains(&""), "{}: {said:?}", p.id);
                }
            }
        }
        assert_eq!(said(IOS, "nothing", Language::Chinese), None);
    }

    #[test]
    fn voice_is_not_on_an_iphone_and_its_pack_is_on_harmonys_first_page() {
        assert_eq!(ids(&intros(IOS)[0].pages), ["long_phrase", "sp_chaizi"]);
        assert_eq!(whole(IOS, "0.7.0"), ["long_phrase", "sp_chaizi", "keys_chaizi"]);
        assert_eq!(whole(OHOS, "0.7.0"), ["long_phrase", "voice_fun", "sp_chaizi", "keys_chaizi"]);
        assert_eq!(whole(OHOS, "0.7.1"), [""; 0]);
        let body = |platform| said(platform, "voice_fun", Language::Chinese).unwrap().body;
        assert!(body(OHOS).contains("首页") && body(ANDROID).contains("资源包"));
    }

    #[test]
    fn one_who_typed_before_is_told_of_the_newest_and_a_new_one_led() {
        for platform in [IOS, OHOS] {
            assert!(INTROS.iter().any(|i| i.0 == SEEN_BEFORE_INTROS));
            let new = classify(platform, false, false);
            assert!(new.guide_pending && new.intro_seen.as_deref() == Some("0.8.0"));
            for (used, imported) in [(true, false), (false, true), (true, true)] {
                let old = classify(platform, used, imported);
                assert!(!old.guide_pending && old.intro_seen.as_deref() == Some("0.7.0"));
            }
        }
        let body = said(IOS, "swipe_keys", Language::Chinese).unwrap().body;
        assert!(!body.contains("全选") && said(OHOS, "swipe_keys", Language::Chinese).unwrap().body.contains("全选"));
    }

    #[test]
    fn the_guide_asks_for_no_pack_where_the_app_has_its_own() {
        assert_eq!(setup(ANDROID), SETUP);
        for (platform, after_enable) in [(IOS, IMS), (OHOS, SELECT)] {
            let pages: Vec<String> = setup(platform).iter().map(|p| p.to_string()).collect();
            assert!(!pages.iter().any(|p| p == super::super::PACK));
            assert_eq!(pages[2], after_enable);
            // left on a page this platform does not show: the next one it does
            let at = super::super::land_on(super::super::PACK, &pages, &guide(platform));
            assert_eq!(pages[at as usize], IMS);
        }
    }

    #[test]
    fn a_user_is_shown_what_is_for_them_or_stands_in() {
        let nine = |f: &str| [STROKE_FILTER, PINYIN_CHAIZI_KEYS].contains(&f);
        let theirs = intros_for(OHOS, &nine);
        assert_eq!(ids(&theirs[0].pages), ["long_phrase", "voice_fun", "keys_chaizi"]);
        assert_eq!(ids(&theirs[1].pages), ["expanded_zones"]);
        // 笔画 alone: the newest version has nothing for them, and is still the newest
        let strokes = intros_for(OHOS, &|_| false);
        assert_eq!((strokes[1].version.as_str(), strokes[1].pages.len()), ("0.8.0", 0));
    }
}
