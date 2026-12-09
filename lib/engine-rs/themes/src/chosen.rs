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
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Slots {
    pub follow: Option<bool>,
    pub light: Option<String>,
    pub dark: Option<String>,
    pub normal: Option<String>,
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
    let (slot, default) = match (slots.follow.unwrap_or(true), system_dark) {
        (true, false) => (&slots.light, false),
        (true, true) => (&slots.dark, true),
        (false, _) => (&slots.normal, true),
    };
    let found = slot.as_deref().and_then(|s| {
        let (id, user, version) = named(s);
        if !user && built_in(id).is_none() {
            return None;
        }
        let (light, dark) = versions(id, user)?;
        let dark = match (light, dark) {
            // an imported pair follows the system whatever the setting says; a built-in's keeps the setting's
            (true, true) if user => system_dark,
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::fs::{self, File};
    use std::path::Path;
    use youmo_scene::built_in::THEMES;
    use youmo_scene::theme::{model::SystemColors, reader};
    use youmo_zip::ZipStream;

    fn at(follow: bool, slot: &str, system_dark: bool) -> (String, bool, bool) {
        let s = Some(slot.to_string());
        let slots = Slots { follow: Some(follow), light: s.clone(), dark: s.clone(), normal: s };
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
        // a built-in pair keeps the version the setting names, an imported one follows the system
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
            let text = match THEMES.iter().find(|(n, _)| *n == b.id) {
                Some((_, t)) => t.to_string(),
                None => {
                    let file = raw.join(format!("builtin_theme_{}.theme", b.id.replace('-', "_")));
                    let mut z = ZipStream::new(File::open(file).unwrap());
                    while z.next_entry().unwrap().unwrap().name != "theme.xml" {}
                    let (mut out, mut buf) = (Vec::new(), vec![0; 4096]);
                    while let n @ 1.. = z.read(&mut buf).unwrap() {
                        out.extend_from_slice(&buf[..n]);
                    }
                    String::from_utf8(out).unwrap()
                }
            };
            let t = reader::theme(&text, &SystemColors::default(), None, usize::MAX).or_null().unwrap();
            assert_eq!(t.variants, (b.light, b.dark), "{}", b.id);
            assert!(t.name == b.name || t.name == b.id, "{}", t.name);
        }
    }
}
