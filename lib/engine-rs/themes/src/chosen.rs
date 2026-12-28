//! Which theme the settings show (Kotlin `ThemeManager.evaluateActiveTheme`, `systemVersion` and `ThemeSlots`), each
//! setting as the schema has it: a built-in's id or `user:<id>`, then `#light` or `#dark` for one of two versions.

/// A built-in theme: `name` as the user reads it, its versions.
pub struct BuiltIn {
    pub id: &'static str,
    pub name: &'static str,
    pub light: bool,
    pub dark: bool,
}

const fn of(id: &'static str, name: &'static str, light: bool, dark: bool) -> BuiltIn {
    BuiltIn { id, name, light, dark }
}

/// Android's in its order, but `monet`, whose colours are Android's own; `material`, `pixel` and `amoled-black` are
/// `youmo_scene::built_in`'s, the others packs (the app's `BuiltinPacks`).
pub const BUILT_IN: [BuiltIn; 15] = [
    of("material", "Material", true, true),
    of("pixel", "Pixel", true, true),
    of("amoled-black", "AMOLED 黑", false, true),
    of("jianlan", "简蓝", true, true),
    of("chengfeng", "橙风", true, true),
    of("suya", "素雅", true, true),
    of("qingxin", "清心", true, true),
    of("mohui", "墨灰", false, true),
    of("liquid-glass", "液态玻璃", true, true),
    of("neon-cyber", "霓虹赛博", false, true),
    of("tianqing", "国风·天青", true, false),
    of("keycap", "机械键帽", true, true),
    of("cream", "奶油", true, false),
    of("paper", "护眼·纸色", true, true),
    of("dopamine", "多巴胺", true, false),
];

/// The settings `follow_system_dark_mode`, `light_mode_theme`, `dark_mode_theme`, `normal_mode_theme`; none: not set.
/// `*_kept`: `<the setting>_kept`, written with each choice, so an imported pair is shown in the version its setting
/// names. False for a setting 0.8.0 wrote, which named a version the user never saw: it goes on following the system.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Slots {
    pub follow: Option<bool>,
    pub light: Option<String>,
    pub dark: Option<String>,
    pub normal: Option<String>,
    pub light_kept: bool,
    pub dark_kept: bool,
    pub normal_kept: bool,
}

/// The theme drawn: a user's or a built-in's id, and its version.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shown {
    pub id: String,
    pub user: bool,
    pub dark: bool,
}

const USER: &str = "user:";

/// A setting's theme: its id, whether a user's, and the version it names.
pub fn named(slot: &str) -> (&str, bool, Option<bool>) {
    let (name, version) = match (slot.strip_suffix("#light"), slot.strip_suffix("#dark")) {
        (Some(n), _) => (n, Some(false)),
        (_, Some(n)) => (n, Some(true)),
        _ => (slot, None),
    };
    (name.strip_prefix(USER).unwrap_or(name), name.starts_with(USER), version)
}

/// A built-in's (has light, has dark) by its id; none for one not built in.
pub fn built_in(id: &str) -> Option<(bool, bool)> {
    BUILT_IN.iter().find(|b| b.id == id).map(|b| (b.light, b.dark))
}

/// `versions(id, user)`: a theme's (has light, has dark), none for one that is not there or not to be drawn: a user's,
/// or a built-in whose pack is not unpacked yet or was stopped ([built_in] where the packs are always there). Such a
/// one, or no theme at all, is the setting's default.
pub fn shown(slots: &Slots, system_dark: bool, versions: impl Fn(&str, bool) -> Option<(bool, bool)>) -> Shown {
    let (slot, kept, default) = match (slots.follow.unwrap_or(true), system_dark) {
        (true, false) => (&slots.light, slots.light_kept, false),
        (true, true) => (&slots.dark, slots.dark_kept, true),
        (false, _) => (&slots.normal, slots.normal_kept, true),
    };
    let found = slot.as_deref().and_then(|s| {
        let (id, user, version) = named(s);
        if !user && built_in(id).is_none() {
            return None;
        }
        let (light, dark) = versions(id, user)?;
        let dark = match (light, dark) {
            (true, true) if user && !kept => system_dark,
            (true, true) => version.unwrap_or(system_dark),
            (false, false) => return None,
            (_, dark) => dark,
        };
        Some(Shown { id: id.to_string(), user, dark })
    });
    found.unwrap_or(Shown { id: "pixel".into(), user: false, dark: default })
}

/// A theme picked, as the light and the dark setting name it: a pair's two versions each its own; any other both, so a
/// one-version theme is used whatever the system's.
pub fn picked(id: &str, user: bool, (light, dark): (bool, bool)) -> (String, String) {
    let name = format!("{}{id}", if user { USER } else { "" });
    if light && dark { (format!("{name}#light"), format!("{name}#dark")) } else { (name.clone(), name) }
}

/// What `<the setting>_kept` is written with a setting's choice: a theme of one version may be imported anew with two,
/// and then follows the system.
pub fn kept(slot: &str) -> bool {
    named(slot).2.is_some()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::fs::{self, File};
    use std::path::Path;
    use youmo_scene::built_in::THEMES;
    use youmo_scene::engine::bar_look::{BarLook, Base, over};
    use youmo_scene::kt::oget;
    use youmo_scene::theme::cascade::Cascade;
    use youmo_scene::theme::pack_check::contrast_ratio;
    use youmo_scene::theme::selector::Target;
    use youmo_scene::theme::values::{Fill, Value};
    use youmo_scene::theme::{Argb, Theme, model::SystemColors, reader};
    use youmo_scene::wire::{self, ThemeText};
    use youmo_zip::ZipStream;

    fn at(follow: bool, slot: &str, system_dark: bool) -> (String, bool, bool) {
        let s = Some(slot.to_string());
        let slots = Slots { follow: Some(follow), light: s.clone(), dark: s.clone(), normal: s, ..Slots::default() };
        let users = HashMap::from([("pair", (true, true)), ("night", (false, true))]);
        let x = shown(&slots, system_dark, |id, user| if user { users.get(id).copied() } else { built_in(id) });
        (x.id, x.user, x.dark)
    }

    #[test]
    fn the_settings_theme_is_shown_by_the_systems_dark() {
        let pixel = |dark| Shown { id: "pixel".into(), user: false, dark };
        let none = Slots::default();
        assert_eq!(shown(&none, false, |_, _| None), pixel(false));
        assert_eq!(shown(&none, true, |_, _| None), pixel(true));
        assert_eq!(shown(&Slots { follow: Some(false), ..none }, false, |_, _| None), pixel(true));
        let is = |id: &str, user, dark| (id.to_string(), user, dark);
        // a built-in pair keeps the version the setting names, an imported one 0.8.0 chose follows the system
        assert_eq!(at(false, "suya#light", true), is("suya", false, false));
        assert_eq!(at(false, "user:pair#light", true), is("pair", true, true));
        assert_eq!(at(true, "user:pair#dark", false), is("pair", true, false));
        // one version: that, whatever the system's and the setting's
        assert_eq!(at(true, "user:night", false), is("night", true, true));
        assert_eq!(at(true, "cream#dark", true), is("cream", false, false));
        // gone, not here (Android's monet), damaged
        for slot in ["user:gone", "monet#dark", "", "user:"] {
            assert_eq!(at(true, slot, true), is("pixel", false, true), "{slot}");
        }
    }

    /// shown.tsv is held to Android's own rule by the app's ThemeShownTest.
    #[test]
    fn an_imported_pair_is_shown_in_the_version_chosen() {
        let versions = |id: &str, user: bool| match (id, user) {
            ("pair", true) => Some((true, true)),
            ("day", true) => Some((true, false)),
            _ => built_in(id).filter(|_| !user),
        };
        let mut rows = 0;
        for line in include_str!("../tests/shown.tsv").lines().filter(|l| !l.starts_with('#')) {
            let [follow, slot, kept, system, id, dark] = line.split('\t').collect::<Vec<_>>()[..] else {
                panic!("{line}");
            };
            let (follow, system, kept) = (follow == "on", system == "dark", kept == "kept");
            let other = Some("cream".to_string());
            let mut slots = Slots {
                follow: Some(follow),
                light: other.clone(),
                dark: other.clone(),
                normal: other,
                ..Slots::default()
            };
            let (at, mark) = match (follow, system) {
                (true, false) => (&mut slots.light, &mut slots.light_kept),
                (true, true) => (&mut slots.dark, &mut slots.dark_kept),
                (false, _) => (&mut slots.normal, &mut slots.normal_kept),
            };
            (*at, *mark) = (Some(slot.into()), kept);
            let x = shown(&slots, system, versions);
            assert_eq!((x.id.as_str(), x.dark), (id, dark == "dark"), "{line}");
            rows += 1;
        }
        assert_eq!(rows, 18);
    }

    #[test]
    fn a_choice_is_kept_where_it_names_a_version() {
        let (light, dark) = picked("a", true, (true, true));
        assert!(kept(&light) && kept(&dark));
        assert!(!kept(&picked("a", true, (false, true)).0));
    }

    #[test]
    fn a_built_in_pack_not_there_or_stopped_is_the_default() {
        let slots = Slots { follow: Some(true), light: Some("cream".into()), ..Slots::default() };
        // unpacked, then not yet (a restore before the app opened its page), then stopped
        assert_eq!(shown(&slots, false, |_, _| Some((true, false))).id, "cream");
        assert_eq!(shown(&slots, false, |_, _| None), Shown { id: "pixel".into(), user: false, dark: false });
        // a user's of the same id is not asked for the built-in's
        let users = |id: &str, user: bool| (user && id == "cream").then_some((true, false));
        assert_eq!(shown(&slots, false, users).id, "pixel");
        let mine = Slots { light: Some("user:cream".into()), ..slots };
        assert_eq!(shown(&mine, false, users), Shown { id: "cream".into(), user: true, dark: false });
    }

    #[test]
    fn a_pick_names_both_settings() {
        let two = |a: &str, b: &str| (a.to_string(), b.to_string());
        assert_eq!(picked("suya", false, (true, true)), two("suya#light", "suya#dark"));
        assert_eq!(picked("a1", true, (false, true)), two("user:a1", "user:a1"));
    }

    /// A built-in theme's file, as Android's.
    fn text_of(id: &str) -> String {
        let raw = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../app/src/main/res/raw");
        match THEMES.iter().find(|(n, _)| *n == id) {
            Some((_, t)) => t.to_string(),
            None => {
                let file = raw.join(format!("builtin_theme_{}.theme", id.replace('-', "_")));
                let mut z = ZipStream::new(File::open(file).unwrap());
                while z.next_entry().unwrap().unwrap().name != "theme.xml" {}
                let (mut out, mut buf) = (Vec::new(), vec![0; 4096]);
                while let n @ 1.. = z.read(&mut buf).unwrap() {
                    out.extend_from_slice(&buf[..n]);
                }
                String::from_utf8(out).unwrap()
            }
        }
    }

    /// Each built-in theme in each version it has, Monet with them, and its colours.
    fn built_in_colors() -> Vec<(&'static str, bool, HashMap<String, i32>)> {
        let all = BUILT_IN.iter().map(|b| (b.id, b.light, b.dark)).chain([("monet", true, true)]);
        all.flat_map(|(id, light, dark)| [(id, false, light), (id, true, dark)])
            .filter(|(.., has)| *has)
            .map(|(id, dark, _)| {
                let t = ThemeText::new(text_of(id), dark, SystemColors::default(), None);
                (id, dark, wire::theme_colors(&t).into_iter().map(|(n, c)| (n, c.0)).collect())
            })
            .collect()
    }

    /// notice_actions.tsv is held to Android's own rule by the app's NoticeActionsTest.
    #[test]
    fn a_notices_button_reads_in_every_built_in_theme() {
        let mut lines = String::new();
        for (id, dark, c) in built_in_colors() {
            for (action, ground) in [("noticeAction", "popupBackground"), ("pageAction", "background")] {
                let ratio = contrast_ratio(c[action], c[ground]);
                assert!(ratio >= 4.5, "{id} {dark} {action} {ratio}");
            }
            let t = ThemeText::new(text_of(id), dark, SystemColors::default(), None);
            let bar = match wire::theme_bar_base(&t, &Default::default()) {
                Some(Base::Solid(bar)) => over(bar, Argb(c["background"])).0,
                Some(Base::Picture { fallback, .. }) => over(fallback, Argb(c["background"])).0,
                None => c["background"],
            };
            assert!(contrast_ratio(c["barAction"], bar) >= 4.5, "{id} {dark}");
            lines += &format!("{id}\t{}\t{:08x}\n", if dark { "dark" } else { "light" }, c["noticeAction"]);
        }
        assert_eq!(include_str!("../tests/notice_actions.tsv"), lines, "{lines}");
    }

    // the colour themes' menu cell and category are the Enter key's pair, kept as they were before themes had styles
    const AS_ENTER: [&str; 4] = ["monet", "material", "pixel", "amoled-black"];

    // the words on what is chosen, on its own fill
    fn chosen_pair(c: &Cascade, theme: &Theme, widget: &str) -> f64 {
        let v = c.of(&Target { states: ["selected".into()].into(), ..Target::widget(widget) });
        let (Some(Value::OfFill(Fill::Solid(fill))), Some(Value::OfColor(text))) =
            (oget(&v, "fill"), oget(&v, "color"))
        else {
            panic!("{widget} {v:?}");
        };
        contrast_ratio(theme.color(text).0, theme.color(fill).0)
    }

    #[test]
    fn what_is_chosen_reads_in_every_built_in_theme() {
        let mut low = Vec::new();
        for (id, dark, c) in built_in_colors() {
            let t = ThemeText::new(text_of(id), dark, SystemColors::default(), None);
            let (theme, bar) = (wire::theme_of(&t).unwrap(), wire::theme_bar(&t, &Default::default()).unwrap());
            let cascade = Cascade::new(theme.clone(), &Default::default());
            let ground = over(solid_bar(&bar), Argb(c["background"]));
            let block = bar.first.fill.map_or(ground, |f| over(f, ground)).0;
            let tab = wire::theme_picker(&t, false, &Default::default()).unwrap().selected;
            let mut asks = vec![
                ("first", contrast_ratio(bar.first.color.0, block), 3.0),
                ("number", contrast_ratio(bar.plain.label_color.0, ground.0), 4.5),
                ("number of the first", contrast_ratio(bar.first.label_color.0, block), 4.5),
                (
                    "popup",
                    chosen_pair(&cascade, &theme, "popup"),
                    // 2.78 to 2.90 under Android's own blue and teal, which ⋯'s lit buttons have too: told to the
                    // user, who left them
                    if ["pixel", "amoled-black"].contains(&id) { 2.75 } else { 3.0 },
                ),
            ];
            if !AS_ENTER.contains(&id) {
                asks.push(("menu", chosen_pair(&cascade, &theme, "menu"), 3.0));
                asks.push(("category", contrast_ratio(tab.color.0, tab.fill.unwrap().0), 3.0));
            }
            low.extend(
                asks.iter().filter(|(_, r, least)| r < least).map(|(what, r, _)| format!("{id} {dark} {what} {r:.2}")),
            );
        }
        assert_eq!(Vec::<String>::new(), low);
    }

    #[test]
    fn what_is_on_shows_in_every_built_in_theme() {
        let low: Vec<String> = built_in_colors()
            .iter()
            .map(|(id, dark, c)| (id, dark, contrast_ratio(c["genericActiveForeground"], c["genericActiveBackground"])))
            .filter(|(.., ratio)| *ratio < 2.0)
            .map(|(id, dark, ratio)| format!("{id} {dark} {ratio:.2}"))
            .collect();
        assert_eq!(Vec::<String>::new(), low);
    }

    /// The user's choice: a bar button on is told by its icon alone, and keeps its colours when a theme's others move.
    #[test]
    fn a_bar_button_on_is_as_it_was() {
        let mut lines = String::new();
        for (id, dark, _) in built_in_colors() {
            let t = ThemeText::new(text_of(id), dark, SystemColors::default(), None);
            let look = wire::theme_bar(&t, &Default::default()).unwrap().toolbar;
            assert_eq!(look.on_fill, look.fill, "{id} {dark}");
            lines += &format!("{id}\t{}\t{:08x}\n", if dark { "dark" } else { "light" }, look.on_icon.0);
        }
        assert_eq!(include_str!("../tests/bar_on.tsv"), lines, "{lines}");
    }

    fn solid_bar(look: &BarLook) -> Argb {
        match &look.base {
            Some(Base::Solid(c)) => *c,
            Some(Base::Picture { fallback, .. }) => *fallback,
            None => Argb(0),
        }
    }

    #[test]
    fn the_built_in_themes_are_androids() {
        let raw = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../app/src/main/res/raw");
        let zips = fs::read_dir(&raw).unwrap().flatten().map(|f| f.file_name().to_string_lossy().into_owned());
        let mut packs: Vec<String> = zips
            .filter_map(|n| Some(n.strip_prefix("builtin_theme_")?.strip_suffix(".theme")?.replace('_', "-")))
            .collect();
        packs.sort();
        let mut here: Vec<&str> = BUILT_IN.iter().map(|b| b.id).skip(3).collect();
        here.sort();
        assert_eq!(here, packs);
        for b in &BUILT_IN {
            let text = text_of(b.id);
            let t = reader::theme(&text, &SystemColors::default(), None, usize::MAX).or_null().unwrap();
            assert_eq!(t.variants, (b.light, b.dark), "{}", b.id);
            assert!(t.name == b.name || t.name == b.id, "{}", t.name);
        }
    }
}
