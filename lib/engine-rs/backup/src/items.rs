//! Each kind of item a backup carries: its paths in the zip, where on the phone it goes, how it is
//! restored and what its entries may be. One table every platform reads alike.

use crate::Refusal;
use crate::manifest::Item;
use crate::paths::{fold, valid_id};
use crate::slot::Place;
use youmo_engine::pinyin::own_schemes::{KNOWN, id_of};

/// The newest `v` of every kind this reader knows; a higher one is skipped (`NewerItem`).
pub const KNOWN_V: u64 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ItemKind {
    Settings,
    InputMethods,
    Learning,
    EnglishBlocked,
    CustomPhrase,
    CommonWords,
    RareChars,
    VoiceWriting,
    AuxCode,
    /// one of the user's 双拼 schemes, or the table of the ids they had
    Shuangpin,
    QuickPhrase,
    /// which of the built-in tables are off, and when each of the user's was used: apart, as an earlier app refuses
    /// the phrases beside any file but a `.mb`
    QuickPhraseState,
    Dictionary,
    FcitxConfig,
    Theme,
    Layout,
    Favorites,
    Android,
}

/// How a kind's items meet what the phone has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    /// the phone's taken away, the backup's put in its place
    Replace,
    /// the backup's put in, the phone's others kept
    Merge,
    /// the writer owns it and the backup has none: the phone's cleared
    Clear,
}

/// The data roots a platform gives (`Roots`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum RootId {
    Engine,
    HostData,
    HostConfig,
    Themes,
    Layouts,
}

impl RootId {
    pub const ALL: [RootId; 5] =
        [RootId::Themes, RootId::Layouts, RootId::HostData, RootId::HostConfig, RootId::Engine];

    /// What a journal calls it.
    pub fn name(self) -> &'static str {
        match self {
            RootId::Engine => "engine",
            RootId::HostData => "data",
            RootId::HostConfig => "config",
            RootId::Themes => "themes",
            RootId::Layouts => "layouts",
        }
    }
}

/// Where an item goes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Dst {
    /// written by the platform from the staging (settings, input methods, favorites)
    Platform,
    /// written into the quick phrases' directory, the staged one where the backup has one
    QuickPhrases,
    /// a stash under the engine's root, merged when the engine next opens
    Stash,
    /// `rel` under the root; a directory's ending in `/`
    Root { root: RootId, rel: String },
    /// `android/<prefix>/…`, each entry where its prefix says (`Roots::android`)
    Android,
}

pub const ALL: [ItemKind; 18] = [
    ItemKind::Settings,
    ItemKind::InputMethods,
    ItemKind::Learning,
    ItemKind::EnglishBlocked,
    ItemKind::CustomPhrase,
    ItemKind::CommonWords,
    ItemKind::RareChars,
    ItemKind::VoiceWriting,
    ItemKind::AuxCode,
    ItemKind::Shuangpin,
    ItemKind::QuickPhrase,
    ItemKind::QuickPhraseState,
    ItemKind::Dictionary,
    ItemKind::FcitxConfig,
    ItemKind::Theme,
    ItemKind::Layout,
    ItemKind::Favorites,
    ItemKind::Android,
];

/// The imported 辅助码 table in a backup.
pub const AUX_CODE: &str = "engine/auxcode.txt";

/// The user's 双拼 schemes' directory in a backup.
pub const SCHEMES: &str = "engine/shuangpin/";

/// The quick phrases' directory in a backup, and what goes with them.
pub(crate) const QUICK_PHRASES: &str = "data/quickphrase.d/";
pub const QUICK_PHRASE_STATE: &str = "quickphrase/state.json";

/// The fcitx modules' configs a backup carries, each its own item.
pub const FCITX_CONFIGS: [&str; 2] = ["punctuation.conf", "chttrans.conf"];

/// The replaced items and the path each has in a backup: what a writer's `owns` clears when the backup lacks it. Not
/// the 辅助码 table: a backup without one is from before it was carried, so the phone keeps its own.
pub fn replaced() -> Vec<(ItemKind, String)> {
    let mut out: Vec<(ItemKind, String)> = [
        ItemKind::CustomPhrase,
        ItemKind::CommonWords,
        ItemKind::RareChars,
        ItemKind::VoiceWriting,
        ItemKind::QuickPhrase,
    ]
    .into_iter()
    .map(|k| (k, k.fixed_path().unwrap_or_default().to_owned()))
    .collect();
    out.extend(FCITX_CONFIGS.iter().map(|c| (ItemKind::FcitxConfig, format!("config/conf/{c}"))));
    out
}

impl ItemKind {
    pub fn name(self) -> &'static str {
        match self {
            ItemKind::Settings => "settings",
            ItemKind::InputMethods => "input-methods",
            ItemKind::Learning => "learning",
            ItemKind::EnglishBlocked => "english-blocked",
            ItemKind::CustomPhrase => "customphrase",
            ItemKind::CommonWords => "commonwords",
            ItemKind::RareChars => "rarechars",
            ItemKind::VoiceWriting => "voice-writing",
            ItemKind::AuxCode => "auxcode",
            ItemKind::Shuangpin => "shuangpin",
            ItemKind::QuickPhrase => "quickphrase",
            ItemKind::QuickPhraseState => "quickphrase-state",
            ItemKind::Dictionary => "dictionary",
            ItemKind::FcitxConfig => "fcitx-config",
            ItemKind::Theme => "theme",
            ItemKind::Layout => "layout",
            ItemKind::Favorites => "favorites",
            ItemKind::Android => "android",
        }
    }

    pub fn of(name: &str) -> Option<ItemKind> {
        ALL.into_iter().find(|k| k.name() == name)
    }

    pub fn how(self) -> How {
        match self {
            ItemKind::CustomPhrase
            | ItemKind::CommonWords
            | ItemKind::RareChars
            | ItemKind::VoiceWriting
            | ItemKind::AuxCode
            | ItemKind::QuickPhrase
            | ItemKind::QuickPhraseState
            | ItemKind::FcitxConfig
            | ItemKind::Android => How::Replace,
            _ => How::Merge,
        }
    }

    /// The one path a kind always has, where it has one.
    fn fixed_path(self) -> Option<&'static str> {
        Some(match self {
            ItemKind::Settings => "settings.json",
            ItemKind::InputMethods => "input-methods.json",
            ItemKind::Learning => crate::limits::LEARNING,
            ItemKind::EnglishBlocked => "words/words.en.blocked",
            ItemKind::CustomPhrase => "data/pinyin/customphrase",
            ItemKind::CommonWords => "data/pinyin/commonwords.txt",
            ItemKind::RareChars => "data/pinyin/rarechars.txt",
            ItemKind::VoiceWriting => "data/voice/writing.txt",
            ItemKind::AuxCode => AUX_CODE,
            ItemKind::QuickPhrase => QUICK_PHRASES,
            ItemKind::QuickPhraseState => QUICK_PHRASE_STATE,
            ItemKind::Favorites => "clipboard/favorites.json",
            ItemKind::Android => "android/",
            ItemKind::Shuangpin | ItemKind::Dictionary | ItemKind::FcitxConfig | ItemKind::Theme | ItemKind::Layout => {
                return None;
            }
        })
    }
}

/// The item's kind and where it goes; None for one this reader does not know (a newer writer's, skipped): its kind, a
/// dictionary's type, another module's config. A known kind at a path not its own is the backup damaged.
pub fn classify(item: &Item) -> Result<Option<(ItemKind, Dst)>, Refusal> {
    let Some(kind) = ItemKind::of(&item.kind) else { return Ok(None) };
    let corrupt = || Refusal::Corrupt { item: Some(item.path.clone()) };
    let p = item.path.as_str();
    let root = |root: RootId, rel: &str| Dst::Root { root, rel: rel.to_owned() };
    if kind.fixed_path().is_some_and(|f| f != p) {
        return Err(corrupt());
    }
    let dst = match kind {
        ItemKind::Settings | ItemKind::InputMethods | ItemKind::Favorites => Dst::Platform,
        ItemKind::Learning | ItemKind::EnglishBlocked => Dst::Stash,
        ItemKind::Android => Dst::Android,
        ItemKind::QuickPhraseState => Dst::QuickPhrases,
        ItemKind::AuxCode => root(RootId::Engine, &p["engine/".len()..]),
        ItemKind::Shuangpin => {
            let name = p.strip_prefix(SCHEMES).ok_or_else(corrupt)?;
            // a later app's file beside them is not this one's to put there
            if name != KNOWN && id_of(name).is_none() {
                return if name.contains('/') { Err(corrupt()) } else { Ok(None) };
            }
            root(RootId::Engine, &p["engine/".len()..])
        }
        // fcitx keeps quick phrases under data/ of its data directory, the rest at its top
        ItemKind::QuickPhrase => root(RootId::HostData, p),
        ItemKind::CustomPhrase | ItemKind::CommonWords | ItemKind::RareChars | ItemKind::VoiceWriting => {
            root(RootId::HostData, &p["data/".len()..])
        }
        ItemKind::Dictionary => {
            let name = p.strip_prefix("data/pinyin/dictionaries/").filter(|n| !n.contains('/')).ok_or_else(corrupt)?;
            // one turned off keeps its name with `.disable` after it, and stays off
            let on = name.strip_suffix(".disable").unwrap_or(name);
            match on.strip_suffix(".txt.gz").or_else(|| on.strip_suffix(".txt")) {
                None => return Ok(None),
                Some("") => return Err(corrupt()),
                Some(_) => {}
            }
            root(RootId::HostData, &p["data/".len()..])
        }
        ItemKind::FcitxConfig => {
            let name = p.strip_prefix("config/conf/").filter(|n| !n.contains('/')).ok_or_else(corrupt)?;
            if !FCITX_CONFIGS.contains(&name) {
                return Ok(None);
            }
            root(RootId::HostConfig, &format!("conf/{name}"))
        }
        ItemKind::Theme => {
            let id = p.strip_prefix("themes/").and_then(|r| r.strip_suffix('/')).ok_or_else(corrupt)?;
            if !valid_id(id) || item.id.as_deref().is_some_and(|i| i != id) {
                return Err(corrupt());
            }
            root(RootId::Themes, &format!("{id}/"))
        }
        ItemKind::Layout => {
            let id = p.strip_prefix("layouts/").and_then(|r| r.strip_suffix(".xml")).ok_or_else(corrupt)?;
            if !valid_id(id) || item.id.as_deref().is_some_and(|i| i != id) {
                return Err(corrupt());
            }
            root(RootId::Layouts, &format!("{id}.xml"))
        }
    };
    Ok(Some((kind, dst)))
}

/// Where on the phone an item at `path` is, of a kind this reader knows or not, where a restore of Android's own may
/// take away what the backup lacks.
pub(crate) fn on_phone(path: &str) -> Option<Place> {
    let (root, rel) = match path.strip_prefix("config/") {
        Some(r) => (RootId::HostConfig, r),
        // fcitx keeps quick phrases under data/ of its data directory
        None if path.starts_with("data/quickphrase.d/") => (RootId::HostData, path),
        None => (RootId::HostData, path.strip_prefix("data/")?),
    };
    Some(Place::of(root, rel))
}

/// An `android/` entry a restore never puts on the phone, whoever wrote it there: its clipboard, the learning waiting
/// to be merged, the engine's own backups and the theme packs, which a writer puts where each is checked.
pub(crate) fn never_restored(name: &str) -> bool {
    let Some((dir, under)) = name.strip_prefix("android/").and_then(|r| r.split_once('/')) else { return false };
    let under = under.split('/').map(fold).collect::<Vec<_>>().join("/");
    let within = |dir: &str| under.strip_prefix(dir).is_some_and(|r| r.is_empty() || r.starts_with('/'));
    match dir {
        "external" => within("theme/v4"),
        "databases" => under.starts_with("clbdb") || under.starts_with("favorites-to-merge"),
        "engine" => under.starts_with("learn.restore") || within("backups") || under.ends_with(".compacting"),
        _ => false,
    }
}

/// Whether the entry `name` may be in an item of `kind`: a quick phrase file, a theme's layouts, an Android file
/// under a prefix. The rest of a directory item's entries are its own.
pub fn entry_fits(kind: ItemKind, name: &str, dir: bool) -> bool {
    match kind {
        ItemKind::QuickPhrase => {
            let rest = &name["data/quickphrase.d/".len()..];
            rest.is_empty() || (!dir && !rest.contains('/') && rest.len() > ".mb".len() && rest.ends_with(".mb"))
        }
        ItemKind::Theme => {
            // themes/<id>/layouts/…: plain .xml files only, as an import takes them
            let rest = name.splitn(3, '/').nth(2).unwrap_or("");
            match rest.strip_prefix("layouts/") {
                Some(l) => l.is_empty() || (!dir && !l.contains('/') && l.ends_with(".xml")),
                None => rest != "layouts" || dir,
            }
        }
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(kind: &str, path: &str) -> Item {
        Item { kind: kind.into(), path: path.into(), v: 1, ..Item::default() }
    }

    fn dst(kind: &str, path: &str) -> Result<Option<(ItemKind, Dst)>, Refusal> {
        classify(&item(kind, path))
    }

    #[test]
    fn names_round_trip() {
        for k in ALL {
            assert_eq!(ItemKind::of(k.name()), Some(k));
        }
        assert_eq!(ItemKind::of("sticker-pack"), None);
    }

    #[test]
    fn every_kind_goes_where_it_belongs() {
        let at = |root, rel: &str| Some(Dst::Root { root, rel: rel.into() });
        let d = |k, p| dst(k, p).unwrap().map(|(_, d)| d);
        assert_eq!(d("settings", "settings.json"), Some(Dst::Platform));
        assert_eq!(d("learning", "words/learning.fxlb"), Some(Dst::Stash));
        assert_eq!(d("english-blocked", "words/words.en.blocked"), Some(Dst::Stash));
        assert_eq!(d("customphrase", "data/pinyin/customphrase"), at(RootId::HostData, "pinyin/customphrase"));
        assert_eq!(d("quickphrase", "data/quickphrase.d/"), at(RootId::HostData, "data/quickphrase.d/"));
        assert_eq!(d("voice-writing", "data/voice/writing.txt"), at(RootId::HostData, "voice/writing.txt"));
        assert_eq!(
            d("shuangpin", "engine/shuangpin/own-3f9a1c07.youmosp"),
            at(RootId::Engine, "shuangpin/own-3f9a1c07.youmosp")
        );
        assert_eq!(d("shuangpin", "engine/shuangpin/known.tsv"), at(RootId::Engine, "shuangpin/known.tsv"));
        assert_eq!(d("shuangpin", "engine/shuangpin/later.bin"), None);
        for bad in ["engine/shuangpin/../learn.log", "engine/shuangpin/a/b", "engine/own-3f9a1c07.youmosp"] {
            assert!(dst("shuangpin", bad).is_err(), "{bad}");
        }
        assert_eq!(d("auxcode", "engine/auxcode.txt"), at(RootId::Engine, youmo_engine::stroke::aux_code::IMPORTED));
        assert_eq!(
            d("dictionary", "data/pinyin/dictionaries/a.txt.gz"),
            at(RootId::HostData, "pinyin/dictionaries/a.txt.gz")
        );
        assert_eq!(d("fcitx-config", "config/conf/chttrans.conf"), at(RootId::HostConfig, "conf/chttrans.conf"));
        assert_eq!(d("theme", "themes/mine/"), at(RootId::Themes, "mine/"));
        assert_eq!(d("layout", "layouts/tide-18.xml"), at(RootId::Layouts, "tide-18.xml"));
        assert_eq!(d("android", "android/"), Some(Dst::Android));
        assert_eq!(d("sticker-pack", "stickers/"), None, "a newer writer's kind");
        assert_eq!(d("fcitx-config", "config/conf/pinyin.conf"), None, "and what it adds to a known one");
        assert_eq!(d("dictionary", "data/pinyin/dictionaries/a.scel"), None);
        assert_eq!(d("dictionary", "data/pinyin/dictionaries/a.dict.disable"), None);
        assert_eq!(
            d("dictionary", "data/pinyin/dictionaries/a.txt.disable"),
            at(RootId::HostData, "pinyin/dictionaries/a.txt.disable")
        );
    }

    #[test]
    fn a_known_kind_elsewhere_is_damaged() {
        for (k, p) in [
            ("settings", "settings2.json"),
            ("customphrase", "设置"),
            ("customphrase", "data/pinyin/commonwords.txt"),
            ("auxcode", "engine/auxcode.data"),
            ("dictionary", "data/pinyin/dictionaries/.txt"),
            ("dictionary", "data/pinyin/dictionaries/.txt.disable"),
            ("dictionary", "data/pinyin/dictionaries/x/a.txt"),
            ("fcitx-config", "config/conf/x/punctuation.conf"),
            ("theme", "themes/Mine/"),
            ("theme", "themes/mine"),
            ("layout", "layouts/a b.xml"),
            ("android", "android/shared_prefs/"),
        ] {
            assert_eq!(dst(k, p), Err(Refusal::Corrupt { item: Some(p.into()) }), "{k} {p}");
        }
        let other_id = Item { id: Some("theirs".into()), ..item("theme", "themes/mine/") };
        assert!(classify(&other_id).is_err(), "an id not its path's");
    }

    #[test]
    fn entries_held_to_their_kind() {
        assert!(entry_fits(ItemKind::QuickPhrase, "data/quickphrase.d/x.mb", false));
        assert!(!entry_fits(ItemKind::QuickPhrase, "data/quickphrase.d/x.txt", false));
        assert!(!entry_fits(ItemKind::QuickPhrase, "data/quickphrase.d/a/x.mb", false));
        assert!(entry_fits(ItemKind::Theme, "themes/mine/layouts/qwerty.xml", false));
        assert!(entry_fits(ItemKind::Theme, "themes/mine/fonts/a.ttf", false));
        assert!(!entry_fits(ItemKind::Theme, "themes/mine/layouts/a.png", false));
        assert!(!entry_fits(ItemKind::Theme, "themes/mine/layouts/x/a.xml", false));
        assert!(!entry_fits(ItemKind::Theme, "themes/mine/layouts", false));
    }

    #[test]
    fn replaced_lists_each_once() {
        let r = replaced();
        assert_eq!(r.len(), 7);
        assert!(r.iter().all(|(k, _)| k.how() == How::Replace));
        assert!(r.contains(&(ItemKind::FcitxConfig, "config/conf/punctuation.conf".into())));
        assert!(r.iter().all(|(k, _)| *k != ItemKind::AuxCode), "a backup without the table leaves the phone's");
    }
}
