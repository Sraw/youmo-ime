//! A restore's first part: the backup read into a staging on each volume, every item checked, nothing of the
//! phone's touched; what it would restore, clear and skip told back.

use crate::checks::{self, Checked, Checks, Fault, PACK_LAYOUTS, PACKS, THEME_FILES};
use crate::data::{self, InputMethods, Left, QuickPhraseState, version_for};
use crate::disk::{self, lock, refusal};
use crate::export::theme_id;
use crate::items::{
    Dst, How, ItemKind, KNOWN_V, QUICK_PHRASES, RootId, SCHEMES, classify, entry_fits, never_restored, on_phone,
    replaced,
};
use crate::journal::{INPUT_METHODS, KEYBOARD_WAIT, SETTINGS, Step};
use crate::limits::{BLOCK, LEARNING, fits, item_cap};
use crate::manifest::Manifest;
use crate::paths::{Names, ignorable, place, valid_id};
use crate::slot::{self, Place, token_dir, way};
use crate::zip::{Sink, read};
use crate::{BackupError, Refusal};
use serde_json::{Map, Value, json};
use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::{BufReader, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;
use youmo_engine::learn::backup::learn_backup::FORMAT as FXLB;
use youmo_engine::pinyin::own_schemes::{Known, MOST_SCHEMES, OwnSchemes, id_of, numbered};
use youmo_engine::pinyin::scheme_file::{self, SchemeKeys};
use youmo_engine::runtime::settings::XIAOHE;
use youmo_engine::store::RecordFormat;
use youmo_host::engine_options::SHUANGPIN_PROFILE;
use youmo_host::quickphrase_book::{BUILT_IN, USED, disable};
use youmo_os_file::{fits_here, windows_keeps};
use youmo_scene::theme::reader;
use youmo_settings::schema::{schema, theme_version};

/// Each volume's directory of restores in progress.
pub const RESTORE_DIR: &str = ".youmo-restore";
/// Under a restore's `<token>/`: the backup's entries at their paths in it.
pub const STAGING: &str = "staging";
/// Under the primary `<token>/`: each staged item's entries and their sizes, held against the staging later.
pub const INSPECTED: &str = "inspected.json";

#[cfg(test)]
pub(crate) mod tests;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Platform {
    Android,
    Ios,
    Ohos,
    Windows,
    Mac,
    Linux,
}

impl Platform {
    /// With keys of its own and no keyboard on a screen.
    pub fn computer(self) -> bool {
        matches!(self, Platform::Windows | Platform::Mac | Platform::Linux)
    }

    pub fn name(self) -> &'static str {
        match self {
            Platform::Android => "android",
            Platform::Ios => "ios",
            Platform::Ohos => "ohos",
            Platform::Windows => "windows",
            Platform::Mac => "macos",
            Platform::Linux => "linux",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Root {
    pub path: PathBuf,
    /// the place in `Roots::volumes` of the directory it renames within, as the platform says: a mount is not told
    /// by `st_dev`
    pub volume: u8,
}

#[derive(Clone, Debug)]
pub struct Roots {
    engine: Root,
    host_data: Root,
    host_config: Root,
    themes: Root,
    layouts: Root,
    /// Android's old entries' first directories (shared_prefs, databases, external) and theirs
    extra: Vec<(String, Root)>,
    /// None: a volume not there now (Android's external storage unmounted)
    volumes: Vec<Option<PathBuf>>,
    /// how long a call waits for another process's; None: until it is done
    pub(crate) wait: Option<Duration>,
}

impl Roots {
    /// Refused where a root's volume is past `volumes` or the first volume, the primary, is None: wired wrong.
    pub fn new(
        engine: Root,
        host_data: Root,
        host_config: Root,
        themes: Root,
        layouts: Root,
        extra: Vec<(String, Root)>,
        volumes: Vec<Option<PathBuf>>,
    ) -> Result<Roots, BackupError> {
        let r = Roots { engine, host_data, host_config, themes, layouts, extra, volumes, wait: None };
        let roots = [&r.engine, &r.host_data, &r.host_config, &r.themes, &r.layouts].into_iter();
        if r.volumes.first().is_none_or(Option::is_none)
            || roots.chain(r.extra.iter().map(|(_, x)| x)).any(|x| x.volume as usize >= r.volumes.len())
        {
            return Err(BackupError::Invalid("a root's volume".into()));
        }
        Ok(r)
    }

    /// The keyboard's: no call of its waits longer than it may to open, then `Busy`.
    pub fn keyboard(self) -> Roots {
        Roots { wait: Some(KEYBOARD_WAIT), ..self }
    }

    pub fn primary(&self) -> &Path {
        self.volumes[0].as_deref().unwrap_or(Path::new(""))
    }

    pub(crate) fn extra(&self) -> &[(String, Root)] {
        &self.extra
    }

    pub fn volumes(&self) -> &[Option<PathBuf>] {
        &self.volumes
    }

    pub fn root(&self, id: RootId) -> &Root {
        match id {
            RootId::Engine => &self.engine,
            RootId::HostData => &self.host_data,
            RootId::HostConfig => &self.host_config,
            RootId::Themes => &self.themes,
            RootId::Layouts => &self.layouts,
        }
    }

    /// Where an `android/<prefix>/…` entry goes: its root and the path under it, for a prefix this reader knows, the
    /// longest (Android's `external/config` is in the App's files, not on the external storage).
    pub fn android<'a>(&'a self, entry: &'a str) -> Option<(&'a Root, &'a str)> {
        let rest = entry.strip_prefix("android/")?;
        let own = [("engine", &self.engine), ("layouts", &self.layouts)];
        let all = own.into_iter().chain(self.extra.iter().map(|(p, r)| (p.as_str(), r)));
        all.filter_map(|(p, r)| Some((p, r, rest.strip_prefix(p)?.strip_prefix('/')?)))
            .max_by_key(|(p, ..)| p.len())
            .map(|(_, r, under)| (r, under))
    }
}

/// What a platform restores and what its writer owns (has an editor for).
#[derive(Clone, Debug)]
pub struct Caps {
    pub platform: Platform,
    pub app_version: String,
    pub restores: Vec<ItemKind>,
    /// for the export's manifest: a restore goes by the backup's own `owns`
    pub owns: Vec<ItemKind>,
    /// the built-in themes it offers, Android's built-in packs among them
    pub themes: Vec<BuiltIn>,
    /// every input method it has, in use or not
    pub input_methods: Vec<String>,
    pub free: Vec<Room>,
}

/// A built-in theme: `id` as a backup names it (`amoled-black`, a pack's `suya`), `here` as this phone's settings do
/// (`素雅`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BuiltIn {
    pub id: String,
    pub here: String,
    pub light: bool,
    pub dark: bool,
}

/// The bytes left on a volume, by its directory.
#[derive(Clone, Debug)]
pub struct Room {
    pub volume: PathBuf,
    pub free: u64,
    /// one number for the volumes on one partition (Android's emulated external storage is on `/data`, as
    /// `Environment.isExternalStorageEmulated` says and `st_dev` does not): what one is given the others lack
    pub disk: u8,
}

/// Who a staging belongs to: the App's restore, by a random name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Token(String);

impl Token {
    /// A directory's name: `[a-z0-9_-]{1,64}`.
    pub fn new(s: &str) -> Option<Token> {
        valid_id(s).then(|| Token(s.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rules {
    /// any platform's backup, each item by its kind
    Portable,
    /// Android's own on Android, its `android/` read: the old restore's rules
    AndroidSame,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SkipReason {
    NotOnThisPlatform,
    NewerItem,
    /// whole, and not what an import would take: a theme lacking a file, a layout that does not read
    BadItem,
    /// a theme or a layout past the [PACKS] a phone holds
    TooMany,
    /// a setting this platform does not show
    SettingHidden,
    UnknownSetting,
    BadValue,
    /// a setting's theme, not restored with it nor built in here
    ThemeMissing,
    /// the learning, where the App cannot reach the keyboard's
    NoLearningAccess,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Origin {
    pub platform: String,
    pub version: String,
    pub created: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Restore {
    pub kind: ItemKind,
    pub count: u64,
    pub how: How,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Skip {
    /// None: the kinds this reader does not know, together
    pub kind: Option<ItemKind>,
    pub reason: SkipReason,
    pub count: u64,
    /// at most three names of themes or layouts, settings' keys or input methods' ids: never a setting's value, a word,
    /// a phrase or a favorite
    pub examples: Vec<String>,
}

/// What types Chinese on a desktop that has none of the backup's input methods that do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StandIn {
    /// 全拼, for the nine keys.
    Pinyin,
    /// The desktop's own, as before.
    Own,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Preview {
    pub from: Origin,
    pub rules: Rules,
    pub restore: Vec<Restore>,
    pub skip: Vec<Skip>,
    pub stand_in: Option<StandIn>,
}

/// An entry's bytes between two looks at whether the staging is still wanted.
const LOOK: u64 = 4 << 20;
const EXAMPLES: usize = 3;
const SHOWN: usize = 64;

/// `EngineOptions`' file in Android's own part of a backup.
const ANDROID_OPTIONS: &str = "android/external/config/conf/androidengine.conf";

// the options' line of 双拼's scheme, before their sections, and its value
fn scheme_line(options: &str) -> Option<(&str, &str)> {
    let mut top = options.lines().take_while(|l| !l.starts_with('['));
    top.find_map(|l| Some((l, l.strip_prefix(SHUANGPIN_PROFILE)?.strip_prefix('=')?.trim())))
}

enum Fate {
    Staged(ItemKind, Dst),
    Skipped(SkipReason),
}

fn newer_item(item: &crate::Item, caps: &Caps) -> bool {
    item.v > KNOWN_V || item.min_app.as_deref().is_some_and(|m| reader::newer(m, &caps.app_version))
}

/// Whether a file of this name can be put here. A phone's backup may hold one it cannot, sound as it is.
fn keeps(name: &str, caps: &Caps) -> bool {
    fits_here(name) && (caps.platform != Platform::Windows || windows_keeps(name))
}

/// Each item's fate: staged, or skipped and why.
fn fates(m: &Manifest, caps: &Caps) -> Result<Vec<Fate>, Refusal> {
    let same = rules(m, caps) == Rules::AndroidSame;
    // Android's own restore passes over a pack made from an App theme: not counted among the phone's
    let mut counts: BTreeMap<(ItemKind, bool), usize> = BTreeMap::new();
    m.items
        .iter()
        .map(|i| {
            // before its path is looked at: a later `v` may have moved it
            if newer_item(i, caps) {
                return Ok(Fate::Skipped(SkipReason::NewerItem));
            }
            Ok(match classify(i)? {
                None => Fate::Skipped(SkipReason::NewerItem),
                Some((ItemKind::Learning, _)) if !caps.restores.contains(&ItemKind::Learning) => {
                    Fate::Skipped(SkipReason::NoLearningAccess)
                }
                Some((k, _)) if !caps.restores.contains(&k) => Fate::Skipped(SkipReason::NotOnThisPlatform),
                // another platform's: no rules of the old restore's would be run on it
                Some((ItemKind::Android, _)) if !same => Fate::Skipped(SkipReason::NotOnThisPlatform),
                Some(_) if !keeps(&i.path, caps) => Fate::Skipped(SkipReason::BadItem),
                Some((k @ (ItemKind::Theme | ItemKind::Layout), d)) => {
                    let n = counts.entry((k, same && i.from_custom.is_some())).or_default();
                    *n += 1;
                    if *n > PACKS { Fate::Skipped(SkipReason::TooMany) } else { Fate::Staged(k, d) }
                }
                Some((k, d)) => Fate::Staged(k, d),
            })
        })
        .collect()
}

/// The replaced items a writer that has an editor for them left out: emptied there, cleared here.
fn clears(m: &Manifest, caps: &Caps) -> Vec<(ItemKind, String)> {
    let mut out = replaced();
    out.retain(|(k, path)| {
        // a newer one, wherever it is, is there and only not read
        let there = m.items.iter().any(|i| i.path == *path || (i.kind == k.name() && newer_item(i, caps)));
        m.owns.iter().any(|o| o == k.name()) && caps.restores.contains(k) && !there
    });
    out
}

/// The places on the phone of what a skipped item would have replaced: no step takes them away, though the staging
/// lacks them as it does an emptied one.
fn kept(m: &Manifest, fates: &[Fate], caps: &Caps) -> Vec<Place> {
    let mut paths = Vec::new();
    for (i, _) in m.items.iter().zip(fates).filter(|(_, f)| matches!(f, Fate::Skipped(_))) {
        paths.push(i.path.clone());
        // moved by a later app
        if newer_item(i, caps) {
            let there = |p: &String| m.items.iter().any(|i| i.path == *p);
            paths.extend(replaced().into_iter().filter(|(k, p)| k.name() == i.kind && !there(p)).map(|(_, p)| p));
        }
    }
    paths.iter().filter(|p| keeps(p, caps)).filter_map(|p| on_phone(p)).collect()
}

/// Where a cleared item is on the phone.
fn cleared((kind, path): &(ItemKind, String)) -> Option<Dst> {
    let item = crate::Item { kind: kind.name().into(), path: path.clone(), ..Default::default() };
    classify(&item).ok().flatten().map(|(_, d)| d)
}

/// Without its `android/` (a later app's) the old rules would restore no setting, and take the phone's configs for
/// emptied ones.
fn rules(m: &Manifest, caps: &Caps) -> Rules {
    let layer = || m.items.iter().any(|i| i.kind == ItemKind::Android.name() && !newer_item(i, caps));
    if caps.platform == Platform::Android && m.app.platform == Platform::Android.name() && layer() {
        Rules::AndroidSame
    } else {
        Rules::Portable
    }
}

/// A name from the backup as the confirm dialog may show it: one short line.
fn shown(name: &str) -> String {
    let seen = |c: &char| !c.is_control() && !ignorable(*c) && !matches!(c, '\u{2028}' | '\u{2029}');
    name.chars().filter(seen).take(SHOWN).collect()
}

/// A setting's key or an input method's id as the dialog may show it; None for what could be anything else.
fn shown_key(key: &str) -> Option<String> {
    let fits = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.' | b'/');
    (!key.is_empty() && key.len() <= SHOWN && key.bytes().all(fits)).then(|| key.to_owned())
}

fn last(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// The files of each item this system cannot name.
type Odd = BTreeMap<usize, Vec<String>>;

/// `android`: the `android/` files staged, and those of a prefix this reader does not know. `parts`: what is restored
/// of an item looked into, and what is left. `odd`: the files of an item left out by name.
fn preview(
    m: &Manifest,
    fates: &[Fate],
    caps: &Caps,
    android: (u64, u64),
    (parts, odd): (&BTreeMap<usize, (u64, Left)>, &Odd),
    stand_in: Option<StandIn>,
) -> Preview {
    let mut restore: BTreeMap<ItemKind, u64> = BTreeMap::new();
    let mut skip: Vec<Skip> = Vec::new();
    let mut skipped = |kind: Option<ItemKind>, reason: SkipReason, n: u64, example: Option<String>| {
        let at = skip.iter().position(|s| s.kind == kind && s.reason == reason).unwrap_or_else(|| {
            skip.push(Skip { kind, reason, count: 0, examples: Vec::new() });
            skip.len() - 1
        });
        skip[at].count += n;
        if skip[at].examples.len() < EXAMPLES {
            skip[at].examples.extend(example);
        }
    };
    for (at, (i, f)) in m.items.iter().zip(fates).enumerate() {
        let part = parts.get(&at);
        let out = odd.get(&at).map_or(&[][..], |names| names);
        for name in out {
            skipped(ItemKind::of(&i.kind), SkipReason::BadItem, 1, Some(shown(name)));
        }
        match f {
            Fate::Staged(k, _) => {
                let n = match k {
                    // a theme is one, whatever it holds
                    ItemKind::Theme => 1,
                    ItemKind::Android => android.0,
                    _ => part.map(|p| p.0).or(i.count).or(i.files).unwrap_or(1).saturating_sub(out.len() as u64),
                };
                if *k == ItemKind::Android && android.1 > 0 {
                    skipped(Some(*k), SkipReason::NewerItem, android.1, None);
                }
                for (reason, key) in part.iter().flat_map(|p| &p.1) {
                    skipped(Some(*k), *reason, 1, shown_key(key));
                }
                if n > 0
                    || !matches!(k, ItemKind::Android | ItemKind::Settings | ItemKind::Favorites | ItemKind::Shuangpin)
                {
                    let sum = restore.entry(*k).or_default();
                    *sum = sum.saturating_add(n);
                }
            }
            // said above, by name
            Fate::Skipped(_) if !out.is_empty() => {}
            Fate::Skipped(reason) => {
                let kind = ItemKind::of(&i.kind);
                let named = matches!(kind, Some(ItemKind::Theme | ItemKind::Layout));
                let own = (*reason == SkipReason::BadItem && !keeps(&i.path, caps)).then(|| last(&i.path));
                let name = if named { i.name.as_deref().or(i.id.as_deref()) } else { own };
                skipped(kind, *reason, 1, name.map(shown));
            }
        }
    }
    let mut cleared: BTreeMap<ItemKind, u64> = BTreeMap::new();
    // some of a kind (标点等配置) in the backup: the kind is made the backup's, and is not told as cleared too
    for (k, _) in clears(m, caps).into_iter().filter(|(k, _)| !restore.contains_key(k)) {
        *cleared.entry(k).or_default() += 1;
    }
    let mut out: Vec<Restore> =
        restore.into_iter().map(|(kind, count)| Restore { kind, count, how: kind.how() }).collect();
    out.extend(cleared.into_iter().map(|(kind, count)| Restore { kind, count, how: How::Clear }));
    Preview {
        from: Origin { platform: m.app.platform.clone(), version: m.app.version.clone(), created: m.created },
        rules: rules(m, caps),
        restore: out,
        skip,
        stand_in,
    }
}

#[derive(Default)]
struct Taken {
    files: u64,
    bytes: u64,
    /// volume → bytes: an `android/` item's entries go to more than one
    room: BTreeMap<usize, u64>,
}

struct Open {
    item: usize,
    volume: usize,
    name: String,
    file: Option<File>,
    len: u64,
    head: Vec<u8>,
}

/// The sink a restore reads into: each staged item's entries under its volume's `<token>/staging/`.
struct Staging<'a> {
    caps: &'a Caps,
    roots: &'a Roots,
    token: &'a Token,
    fates: Vec<Fate>,
    paths: Vec<String>,
    /// the packs Android's own restore passes over, each made from an App theme
    derived: Vec<bool>,
    /// the replaced items the writer owned and had none of
    clears: Vec<(ItemKind, String)>,
    rules: Rules,
    used: Vec<u64>,
    /// what each item has taken
    taken: BTreeMap<usize, Taken>,
    /// every staged file by its place on the phone: two of them on one is a backup no phone wrote
    places: Names,
    /// `android/` files staged, and those of a prefix not known
    android: (u64, u64),
    open: Option<Open>,
    /// what is restored of each item looked into, and what is left
    parts: BTreeMap<usize, (u64, Left)>,
    /// quick input's tables of a name this system has not, each left out by itself
    odd: Odd,
    stand_in: Option<StandIn>,
    /// the staged themes' versions (has light, has dark)
    versions: BTreeMap<usize, (bool, bool)>,
    /// item → entry → bytes
    listed: BTreeMap<usize, BTreeMap<String, u64>>,
    /// the files made here in the staged quick phrases' directory
    made: BTreeMap<String, u64>,
    /// the built-in tables' switches put on or taken from the phone's own directory
    switches: Vec<Step>,
    /// why the scheme the backup's 双拼 types with is not here after it: its setting is left out too
    no_scheme: Option<SkipReason>,
}

impl Staging<'_> {
    fn token_dir(&self, volume: usize) -> PathBuf {
        let v = self.roots.volumes[volume].as_deref().unwrap_or(Path::new(""));
        token_dir(v, self.token)
    }

    fn staged(&self, volume: usize, name: &str) -> PathBuf {
        self.token_dir(volume).join(STAGING).join(name)
    }

    fn room(&self, volume: usize) -> Option<&Room> {
        let dir = self.roots.volumes[volume].as_deref();
        self.caps.free.iter().find(|r| Some(r.volume.as_path()) == dir)
    }

    /// `bytes` more put on a volume; refused where its partition would not keep its margin.
    fn charge(&mut self, item: usize, volume: usize, bytes: u64) -> Result<(), Refusal> {
        self.used[volume] += bytes;
        *self.taken.entry(item).or_default().room.entry(volume).or_default() += bytes;
        let Some(disk) = self.room(volume).map(|r| r.disk) else { return Err(Refusal::NoRoom) };
        let shared =
            || (0..self.used.len()).filter_map(|v| Some((self.used[v], self.room(v).filter(|r| r.disk == disk)?)));
        let used = shared().map(|(u, _)| u).sum();
        let free = shared().map(|(_, r)| r.free).min().unwrap_or(0);
        if fits(used, free) { Ok(()) } else { Err(Refusal::NoRoom) }
    }

    /// Whether the App has not let go of this staging: written on, it would be made again with no one to delete it.
    fn still_owned(&self) -> Result<(), Refusal> {
        if slot::owned(self.roots, self.token).map_err(refusal)? { Ok(()) } else { Err(Refusal::ReadAgain) }
    }

    fn mkdirs(&mut self, item: usize, volume: usize, dir: &Path) -> Result<(), Refusal> {
        if dir.is_dir() {
            return Ok(());
        }
        if let Some(up) = dir.parent() {
            self.mkdirs(item, volume, up)?;
        }
        self.charge(item, volume, BLOCK)?;
        disk::mkdirs(dir).map_err(refusal)
    }

    /// The volume an entry is staged on, refused where it is not there now, its way on the phone is a symlink, or
    /// another entry goes where it does.
    fn place(&mut self, item: usize, name: &str) -> Result<usize, Refusal> {
        let Fate::Staged(_, dst) = &self.fates[item] else { unreachable!("a skipped item is not staged") };
        let under = name.strip_prefix(self.paths[item].as_str()).unwrap_or("");
        let at = match dst {
            Dst::Platform | Dst::Stash | Dst::QuickPhrases => None,
            Dst::Root { root, rel } => Some((self.roots.root(*root), format!("{rel}{under}"))),
            Dst::Android => self.roots.android(name).map(|(r, under)| (r, under.to_owned())),
        };
        let volume = at.as_ref().map_or_else(|| self.volume(dst), |(r, _)| r.volume as usize);
        if !slot::opened(self.roots, self.token, volume) {
            return Err(Refusal::Unavailable { item: self.paths[item].clone() });
        }
        let Some((r, rel)) = at else { return Ok(volume) };
        let to = r.path.join(&rel);
        // in an item replaced whole, what its files are over goes with it
        let whole = matches!(dst, Dst::Root { rel, .. } if rel.ends_with('/'));
        let file = !name.ends_with('/');
        if way(&r.path, &rel).is_none() || (file && ((!whole && to.is_dir()) || !self.places.add(&place(&to)))) {
            return Err(Refusal::BadPath);
        }
        Ok(volume)
    }

    /// The volume an item is staged on; an `android/` one's entries each on their own.
    fn volume(&self, dst: &Dst) -> usize {
        match dst {
            Dst::Platform | Dst::Android => 0,
            Dst::Stash => self.roots.engine.volume as usize,
            Dst::QuickPhrases => self.roots.host_data.volume as usize,
            Dst::Root { root, .. } => self.roots.root(*root).volume as usize,
        }
    }

    /// An item staged so far dropped, the rest of the backup read on: its bytes are still held to its digest.
    fn skip(&mut self, item: usize, reason: SkipReason) -> Result<(), Refusal> {
        let Fate::Staged(_, dst) = std::mem::replace(&mut self.fates[item], Fate::Skipped(reason)) else {
            return Ok(());
        };
        self.open = None;
        self.listed.remove(&item);
        self.odd.remove(&item);
        let mut room = self.taken.remove(&item).unwrap_or_default().room;
        room.entry(self.volume(&dst)).or_default();
        for (volume, bytes) in room {
            self.used[volume] -= bytes;
            let at = self.staged(volume, &self.paths[item]);
            let gone = if self.paths[item].ends_with('/') { fs::remove_dir_all(&at) } else { fs::remove_file(&at) };
            gone.or_else(|e| if disk::absent(&e) { Ok(()) } else { Err(e) }).map_err(refusal)?;
            // the last in it; a words/ left would be a stash
            let _ = at.parent().map(fs::remove_dir);
        }
        Ok(())
    }

    /// Quick input of which no table can be put here stays as it is on this phone.
    fn check_odd(&mut self) -> Result<(), Refusal> {
        for item in self.odd.keys().copied().collect::<Vec<_>>() {
            if !self.listed.get(&item).is_some_and(|l| l.keys().any(|n| !n.ends_with('/'))) {
                let names = self.odd.remove(&item).unwrap_or_default();
                self.skip(item, SkipReason::BadItem)?;
                self.odd.insert(item, names);
            }
        }
        Ok(())
    }

    /// The staged themes and layouts held to what an import takes, and to how many the phone holds with its own.
    fn check_items(&mut self) -> Result<(), Refusal> {
        let caps = self.caps;
        let checks = Checks::new(&caps.app_version);
        let mut phone: BTreeMap<RootId, BTreeSet<String>> = BTreeMap::new();
        let mut themes = Names::default();
        for item in 0..self.fates.len() {
            let Fate::Staged(kind @ (ItemKind::Theme | ItemKind::Layout), Dst::Root { root, rel }) = &self.fates[item]
            else {
                continue;
            };
            let (kind, root, mut rel) = (*kind, *root, rel.trim_end_matches('/').to_owned());
            let at = self.staged(self.roots.root(root).volume as usize, &self.paths[item]);
            let checked = if kind == ItemKind::Theme {
                let path = self.paths[item].as_str();
                let listed = self.listed.entry(item).or_default();
                let mut files: BTreeMap<String, u64> =
                    listed.iter().filter_map(|(n, l)| Some((n.strip_prefix(path)?.to_owned(), *l))).collect();
                checks.theme(&at, &mut files).map_err(Fault::from).and_then(|Checked { theme, .. }| {
                    let name = theme.name.clone();
                    self.versions.insert(item, theme.variants);
                    let kept = |n: &String| format!("{n}/") == PACK_LAYOUTS || files.contains_key(n);
                    for n in disk::names(&at)?.iter().filter(|n| !kept(n)) {
                        let p = at.join(n);
                        if p.is_dir() { fs::remove_dir_all(p)? } else { fs::remove_file(p)? }
                    }
                    *listed = files.iter().map(|(n, l)| (format!("{path}{n}"), *l)).collect();
                    if self.derived[item] {
                        return Ok(());
                    }
                    // a theme is its name, whatever id the file has it under: Android's directory is the name itself,
                    // the others' its id, as at an import and in the next backup. By the file's, it could be there
                    // twice
                    let android = caps.platform == Platform::Android;
                    let here = if android { name } else { theme_id(&name) };
                    // nor, on Android, a built-in pack's: its list would show the built-in in its place
                    let built_in = || caps.themes.iter().any(|t| t.here == here);
                    if (android && (!checks::listed(&here) || built_in())) || !themes.add(&here) {
                        return Err(Fault::Skip(SkipReason::BadItem));
                    }
                    self.fates[item] = Fate::Staged(kind, Dst::Root { root, rel: format!("{here}/") });
                    rel = here;
                    Ok(())
                })
            } else {
                checks.layout(rel.trim_end_matches(".xml"), &at)
            };
            match checked {
                Ok(()) => {}
                Err(Fault::Skip(reason)) => {
                    self.skip(item, reason)?;
                    continue;
                }
                Err(Fault::Refuse(r)) => return Err(r),
            }
            if self.derived[item] {
                // Android's own has the theme it was made from: not staged for its rules to take for a pack
                if at.is_dir() {
                    fs::remove_dir_all(&at).map_err(refusal)?;
                }
                self.listed.remove(&item);
                continue;
            }
            let held = match phone.entry(root) {
                Entry::Occupied(o) => o.into_mut(),
                Entry::Vacant(v) => {
                    let dir = &self.roots.root(root).path;
                    // a dot one is no pack: a restore's or an import's left over
                    let one = |n: &String| {
                        !n.starts_with('.')
                            && if kind == ItemKind::Theme { dir.join(n).is_dir() } else { n.ends_with(".xml") }
                    };
                    v.insert(disk::names(dir).map_err(refusal)?.into_iter().filter(one).collect())
                }
            };
            if held.len() >= PACKS && !held.contains(&rel) {
                self.skip(item, SkipReason::TooMany)?;
            } else {
                held.insert(rel);
            }
        }
        Ok(())
    }

    /// The staged settings and input methods made what this phone takes of them, its themes staged by now; they and the
    /// favorites that do not read skipped.
    fn check_data(&mut self, m: &Manifest) -> Result<(), Refusal> {
        for item in 0..self.fates.len() {
            let Fate::Staged(kind, Dst::Platform) = self.fates[item] else { continue };
            // Android's own has them in its prefs
            if self.rules == Rules::AndroidSame && kind != ItemKind::Favorites {
                continue;
            }
            let at = self.staged(0, &self.paths[item]);
            let bytes = fs::read(&at).map_err(refusal)?;
            let took = match kind {
                ItemKind::Settings => {
                    let from = (m.app.platform.as_str(), m.app.build);
                    data::settings(&bytes, &schema(), self.caps.platform.name(), from, &|k, t| self.theme(m, k, t)).map(
                        |(mut v, mut left)| {
                            if let Some(why) = self.no_scheme
                                && v.remove(SHUANGPIN_PROFILE).is_some()
                            {
                                left.push((why, SHUANGPIN_PROFILE.into()));
                            }
                            // Android's own start copies what an old Android's backup has
                            let android = Platform::Android.name();
                            if self.caps.platform != Platform::Android || m.app.platform != android {
                                data::settle_keys(&mut v, &m.app.platform, self.caps.platform);
                            }
                            let taken = v.len() as u64;
                            data::settle_tables(&mut v);
                            data::settle_themes(&mut v);
                            (taken, left, Some(data::settings_json(&v)))
                        },
                    )
                }
                ItemKind::InputMethods => InputMethods::read(&bytes).map(|mut i| {
                    let left = i.only(&self.caps.input_methods, self.caps.platform.computer());
                    self.stand_in = i.stand_in();
                    (i.enabled.len() as u64, left, Some(i.json()))
                }),
                _ => data::favorites(&bytes).map(|n| (n, Left::new(), None)),
            };
            match took {
                Err(reason) => self.skip(item, reason)?,
                Ok((n, left, json)) => {
                    self.parts.insert(item, (n, left));
                    if let Some(json) = json {
                        fs::write(&at, &json).map_err(refusal)?;
                        self.listed.entry(item).or_default().insert(self.paths[item].clone(), json.len() as u64);
                    }
                }
            }
        }
        Ok(())
    }

    /// The staged 双拼 schemes that do not read skipped, and those past how many the phone holds with its own, the one
    /// the backup types with first among them; a name another scheme has here numbered, as at an import; the table of
    /// ids made the phone's with the backup's put in.
    fn check_schemes(&mut self) -> Result<(), Refusal> {
        let phone = OwnSchemes::at(&self.roots.root(RootId::Engine).path);
        let mut held: BTreeMap<String, String> = phone.list().into_iter().map(|s| (s.id, s.name)).collect();
        let typed = self.scheme_typed()?;
        let id = |s: &Self, item: usize| {
            s.paths[item].strip_prefix(SCHEMES).and_then(id_of).map(str::to_owned).unwrap_or_default()
        };
        let mut items: Vec<usize> =
            (0..self.fates.len()).filter(|i| matches!(self.fates[*i], Fate::Staged(ItemKind::Shuangpin, _))).collect();
        // the table last: it says the names as they are here
        items.sort_by_key(|i| match id(self, *i) {
            of if of.is_empty() => 2,
            of => i32::from(typed.as_ref() != Some(&of)),
        });
        for item in items {
            let Fate::Staged(_, dst) = &self.fates[item] else { continue };
            let at = self.staged(self.volume(dst), &self.paths[item]);
            let bytes = fs::read(&at).map_err(refusal)?;
            let id = id(self, item);
            let text = if id.is_empty() {
                self.parts.insert(item, (0, Left::new()));
                let mut known = phone.known().merged(&Known::parse(&bytes));
                held.iter().for_each(|(id, name)| known.named(id, name));
                known.text()
            } else {
                let Ok(read) = scheme_file::read(&bytes) else {
                    self.skip(item, SkipReason::BadItem)?;
                    continue;
                };
                if held.len() >= MOST_SCHEMES && !held.contains_key(&id) {
                    self.skip(item, SkipReason::TooMany)?;
                    continue;
                }
                let others: BTreeSet<String> = held.iter().filter(|(i, _)| **i != id).map(|(_, n)| n.clone()).collect();
                let name = numbered(read.name.as_deref(), &others);
                let same = read.name.as_ref() == Some(&name);
                held.insert(id.clone(), name.clone());
                if same {
                    continue;
                }
                read.keys.write(&name, &id)
            };
            fs::write(&at, &text).map_err(refusal)?;
            self.listed.entry(item).or_default().insert(self.paths[item].clone(), text.len() as u64);
        }
        if let Some(typed) = typed.filter(|t| !held.contains_key(t)) {
            let file = format!("{SCHEMES}{typed}.youmosp");
            self.no_scheme = match self.paths.iter().position(|p| *p == file).map(|i| &self.fates[i]) {
                Some(Fate::Skipped(why)) => Some(*why),
                // one the app has ready needs no file
                _ => SchemeKeys::ready(&typed).is_none().then_some(SkipReason::BadItem),
            };
            if self.no_scheme.is_some() && self.rules == Rules::AndroidSame {
                self.keep_phones_scheme()?;
            }
        }
        Ok(())
    }

    /// The backup's 双拼 scheme by its setting, where it is one of the user's.
    fn scheme_typed(&self) -> Result<Option<String>, Refusal> {
        let set = if self.rules == Rules::AndroidSame {
            self.staged_options()?.and_then(|(_, text)| scheme_line(&text).map(|(_, v)| v.to_owned()))
        } else {
            let at = self.fates.iter().position(|f| matches!(f, Fate::Staged(ItemKind::Settings, _)));
            let bytes = at.map(|i| fs::read(self.staged(0, &self.paths[i]))).transpose().map_err(refusal)?;
            bytes.and_then(|b| data::text_of(&b, SHUANGPIN_PROFILE))
        };
        Ok(set.filter(|s| scheme_file::is_id(s)))
    }

    // the engine's options as Android's own restore puts them on the phone
    fn staged_options(&self) -> Result<Option<(PathBuf, String)>, Refusal> {
        let Some((root, _)) = self.roots.android(ANDROID_OPTIONS) else { return Ok(None) };
        let at = self.staged(root.volume as usize, ANDROID_OPTIONS);
        match fs::read(&at) {
            Ok(b) => Ok(String::from_utf8(b).ok().map(|t| (at, t))),
            Err(e) if disk::absent(&e) => Ok(None),
            Err(e) => Err(refusal(e)),
        }
    }

    fn keep_phones_scheme(&mut self) -> Result<(), Refusal> {
        let Some((at, text)) = self.staged_options()? else { return Ok(()) };
        let Some((line, _)) = scheme_line(&text) else { return Ok(()) };
        let phone = self.roots.android(ANDROID_OPTIONS).map(|(root, rel)| root.path.join(rel));
        let phone = phone.and_then(|p| fs::read_to_string(p).ok()).unwrap_or_default();
        let own = scheme_line(&phone).map_or(XIAOHE, |(_, v)| v);
        let text = text.replacen(line, &format!("{SHUANGPIN_PROFILE}={own}"), 1);
        fs::write(&at, &text).map_err(refusal)?;
        let item = self.fates.iter().position(|f| matches!(f, Fate::Staged(ItemKind::Android, _)));
        if let Some(listed) = item.and_then(|i| self.listed.get_mut(&i)) {
            listed.insert(ANDROID_OPTIONS.into(), text.len() as u64);
        }
        Ok(())
    }

    /// The backup's switches and times of use put into its quick phrases' directory, which takes the place of the
    /// phone's whole; the phone's own switches where the backup has none. Without phrases the switches alone.
    fn check_quick_phrases(&mut self, m: &Manifest) -> Result<(), Refusal> {
        // Android's own has the files under `android/`
        if self.rules == Rules::AndroidSame {
            return Ok(());
        }
        let at = |fates: &[Fate], kind| fates.iter().position(|f| matches!(f, Fate::Staged(k, _) if *k == kind));
        let mut state = None;
        if let Some(item) = at(&self.fates, ItemKind::QuickPhraseState) {
            let left = m.items.iter().zip(&self.fates).find_map(|(i, f)| match f {
                Fate::Skipped(reason) if i.kind == ItemKind::QuickPhrase.name() => Some(*reason),
                _ => None,
            });
            let file = self.staged(self.volume(&Dst::QuickPhrases), &self.paths[item]);
            let read = match left {
                Some(reason) => Err(reason),
                None => QuickPhraseState::read(&fs::read(file).map_err(refusal)?),
            };
            match read {
                Ok(s) => state = Some(s),
                Err(reason) => self.skip(item, reason)?,
            }
        }
        let phrases = at(&self.fates, ItemKind::QuickPhrase).is_some();
        let whole = phrases || self.clears.iter().any(|(k, _)| *k == ItemKind::QuickPhrase);
        let phone = self.roots.host_data.path.join(QUICK_PHRASES);
        let mut files = Vec::new();
        for table in BUILT_IN {
            let name = disable(table);
            let off = match &state {
                Some(s) => s.is_off(table),
                None => whole && disk::there(&phone.join(&name)).map_err(refusal)?,
            };
            if off {
                files.push((name, String::new()));
            } else if state.is_some() && !whole {
                self.switches
                    .push(Step { src: None, dst: Place::of(RootId::HostData, &format!("{QUICK_PHRASES}{name}")) });
            }
        }
        if phrases {
            files.extend(state.and_then(|s| s.used).map(|used| (USED.to_owned(), used)));
        }
        for (name, text) in files {
            let path = format!("{QUICK_PHRASES}{name}");
            let to = self.staged(self.roots.host_data.volume as usize, &path);
            disk::mkdirs(to.parent().unwrap_or(&to)).map_err(refusal)?;
            fs::write(&to, &text).map_err(refusal)?;
            if !whole {
                let src = Some(format!("{STAGING}/{path}"));
                self.switches.push(Step { src, dst: Place::of(RootId::HostData, &path) });
            }
            self.made.insert(path, text.len() as u64);
        }
        Ok(())
    }

    /// The value of the theme setting `key` as this phone writes it: the theme's directory, `user:` before it but on
    /// Android.
    fn theme(&self, m: &Manifest, key: &str, value: &str) -> Option<String> {
        let (name, asked) = theme_version(value);
        let Some(id) = name.strip_prefix("user:") else {
            let t = self.caps.themes.iter().find(|t| t.id == name)?;
            return Some(format!("{}{}", t.here, version_for(key, asked, (t.light, t.dark))?));
        };
        let path = format!("themes/{id}/");
        let item = m.items.iter().position(|i| i.path == path)?;
        let Fate::Staged(ItemKind::Theme, Dst::Root { rel, .. }) = &self.fates[item] else { return None };
        let version = version_for(key, asked, *self.versions.get(&item)?)?;
        let user = if self.caps.platform == Platform::Android { "" } else { "user:" };
        Some(format!("{user}{}{version}", rel.trim_end_matches('/')))
    }

    fn write_inspected(&self, m: &Manifest) -> Result<(), Refusal> {
        let mut items = Map::new();
        for (item, entries) in &self.listed {
            let e: Map<String, Value> = entries.iter().map(|(n, l)| (n.clone(), Value::from(*l))).collect();
            items.insert(self.paths[*item].clone(), Value::Object(e));
        }
        if !self.made.is_empty() {
            let e = items.entry(QUICK_PHRASES).or_insert_with(|| json!({}));
            e.as_object_mut()
                .expect("an item's entries")
                .extend(self.made.iter().map(|(n, l)| (n.clone(), (*l).into())));
        }
        let mut o = Map::new();
        o.insert("items".into(), Value::Object(items));
        o.insert("kept".into(), kept(m, &self.fates, self.caps).iter().map(Place::json).collect());
        // Android's own is restored by its old rules: the platform's steps
        if self.rules == Rules::Portable {
            o.insert("steps".into(), self.steps().iter().map(Step::json).collect());
            let staged = |k| self.fates.iter().any(|f| matches!(f, Fate::Staged(s, _) if *s == k));
            let platform = [(ItemKind::Settings, SETTINGS), (ItemKind::InputMethods, INPUT_METHODS)];
            let platform: Vec<&str> = platform.into_iter().filter(|(k, _)| staged(*k)).map(|(_, n)| n).collect();
            o.insert("platform".into(), json!(platform));
        }
        disk::put(&self.token_dir(0).join(INSPECTED), Value::Object(o).to_string().as_bytes()).map_err(refusal)
    }

    /// Each staged item put in its place and each cleared one taken away, themes first.
    fn steps(&self) -> Vec<Step> {
        let mut out: Vec<(RootId, Step)> = Vec::new();
        for (f, path) in self.fates.iter().zip(&self.paths) {
            if let Fate::Staged(_, Dst::Root { root, rel }) = f {
                let src = format!("{STAGING}/{}", path.trim_end_matches('/'));
                out.push((*root, Step { src: Some(src), dst: Place::of(*root, rel) }));
            }
        }
        for c in &self.clears {
            if let Some(Dst::Root { root, rel }) = cleared(c) {
                // but for the switches of the built-in tables
                let src = c.0 == ItemKind::QuickPhrase && !self.made.is_empty();
                let src = src.then(|| format!("{STAGING}/{}", c.1.trim_end_matches('/')));
                out.push((root, Step { src, dst: Place::of(root, &rel) }));
            }
        }
        out.extend(self.switches.iter().map(|s| (RootId::HostData, s.clone())));
        out.sort_by_key(|(r, _)| RootId::ALL.iter().position(|x| x == r));
        out.into_iter().map(|(_, s)| s).collect()
    }
}

impl Sink for Staging<'_> {
    fn begin(&mut self, m: &Manifest) -> Result<(), Refusal> {
        self.fates = fates(m, self.caps)?;
        self.paths = m.items.iter().map(|i| i.path.clone()).collect();
        for (i, f) in self.fates.iter().enumerate() {
            if let Fate::Staged(_, dst) = f
                && !slot::opened(self.roots, self.token, self.volume(dst))
            {
                return Err(Refusal::Unavailable { item: self.paths[i].clone() });
            }
        }
        self.rules = rules(m, self.caps);
        self.derived = m.items.iter().map(|i| self.rules == Rules::AndroidSame && i.from_custom.is_some()).collect();
        self.clears = clears(m, self.caps);
        for c in &self.clears {
            if let Some(Dst::Root { root, .. }) = cleared(c)
                && !slot::opened(self.roots, self.token, self.roots.root(root).volume as usize)
            {
                return Err(Refusal::Unavailable { item: c.1.clone() });
            }
        }
        Ok(())
    }

    fn open(&mut self, name: &str, item: usize, dir: bool) -> Result<(), Refusal> {
        self.still_owned()?;
        let Fate::Staged(kind, _) = self.fates[item] else {
            self.open = None;
            return Ok(());
        };
        let files = &mut self.taken.entry(item).or_default().files;
        *files += 1;
        if !entry_fits(kind, name, dir) || (kind == ItemKind::Theme && *files > THEME_FILES) {
            return self.skip(item, SkipReason::BadItem);
        }
        if !keeps(name, self.caps) {
            if kind != ItemKind::QuickPhrase {
                return self.skip(item, SkipReason::BadItem);
            }
            self.odd.entry(item).or_default().push(last(name).to_owned());
            return Ok(());
        }
        if kind == ItemKind::Android {
            let known = self.roots.android(name).is_some();
            if !known || never_restored(name) {
                self.android.1 += u64::from(!known && !dir);
                return Ok(());
            }
            self.android.0 += u64::from(!dir);
        }
        let volume = self.place(item, name)?;
        let at = self.staged(volume, name);
        let file = if dir {
            self.mkdirs(item, volume, &at)?;
            None
        } else {
            self.mkdirs(item, volume, at.parent().unwrap_or(Path::new("")))?;
            self.charge(item, volume, BLOCK)?;
            Some(File::options().write(true).create_new(true).open(&at).map_err(refusal)?)
        };
        self.open = Some(Open { item, volume, name: name.to_owned(), file, len: 0, head: Vec::new() });
        Ok(())
    }

    fn write(&mut self, bytes: &[u8]) -> Result<(), Refusal> {
        let Some(o) = &self.open else { return Ok(()) };
        let (item, volume, len) = (o.item, o.volume, o.len + bytes.len() as u64);
        let Fate::Staged(kind, _) = self.fates[item] else { return Ok(()) };
        let (file, all) = item_cap(kind, &o.name);
        let taken = &mut self.taken.entry(item).or_default().bytes;
        *taken += bytes.len() as u64;
        if len > file || *taken > all {
            return self.skip(item, SkipReason::BadItem);
        }
        self.charge(item, volume, bytes.len() as u64)?;
        if len / LOOK != (len - bytes.len() as u64) / LOOK {
            self.still_owned()?;
        }
        let o = self.open.as_mut().expect("open");
        if o.name == LEARNING && o.head.len() < RecordFormat::HEADER_SIZE {
            let take = (RecordFormat::HEADER_SIZE - o.head.len()).min(bytes.len());
            o.head.extend_from_slice(&bytes[..take]);
        }
        o.len += bytes.len() as u64;
        o.file.as_mut().map_or(Ok(()), |f| f.write_all(bytes)).map_err(refusal)
    }

    fn close(&mut self) -> Result<(), Refusal> {
        let Some(o) = self.open.take() else { return Ok(()) };
        if o.name == LEARNING && !FXLB.has_header(&o.head) {
            return self.skip(o.item, SkipReason::BadItem);
        }
        self.listed.entry(o.item).or_default().insert(o.name, o.len);
        Ok(())
    }
}

/// The backup at `file` read into a staging of `owner`'s on each volume and every item checked; what restoring it
/// would do. Refused, nothing of the phone's is touched and the staging is gone. `owner`: a random name, this
/// restore's alone; `launch`: the App process's own, another each time it starts.
pub fn inspect(file: &Path, caps: &Caps, roots: &Roots, owner: &Token, launch: &Token) -> Result<Preview, Refusal> {
    let mut s = Staging {
        caps,
        roots,
        token: owner,
        fates: Vec::new(),
        paths: Vec::new(),
        derived: Vec::new(),
        clears: Vec::new(),
        rules: Rules::Portable,
        used: vec![0; roots.volumes.len()],
        taken: BTreeMap::new(),
        places: Names::default(),
        android: (0, 0),
        open: None,
        parts: BTreeMap::new(),
        odd: BTreeMap::new(),
        stand_in: None,
        versions: BTreeMap::new(),
        listed: BTreeMap::new(),
        made: BTreeMap::new(),
        switches: Vec::new(),
        no_scheme: None,
    };
    let held = lock(roots, None).map_err(refusal)?;
    slot::open(roots, owner, launch, &held)?;
    // here too, though only the commit's counts: refused before the user is asked
    let names = RootId::ALL.iter().map(|r| r.name()).chain(roots.extra.iter().map(|(p, _)| p.as_str()));
    let of_dirs = [RootId::Themes.name(), RootId::Engine.name()];
    let place = |n: &str| (Place { root: n.to_owned(), rel: String::new() }, of_dirs.contains(&n));
    let places: Vec<(Place, bool)> = names.map(place).collect();
    let probed = slot::probe(roots, owner, &places, &held);
    drop(held);
    let done = probed
        .and_then(|()| File::open(file).map_err(|_| Refusal::Io))
        .and_then(|f| read(BufReader::new(f), &mut s))
        .and_then(|m| {
            s.check_odd()?;
            s.check_items()?;
            s.check_schemes()?;
            s.check_data(&m)?;
            s.check_quick_phrases(&m)?;
            s.still_owned()?;
            s.write_inspected(&m)?;
            s.still_owned()?;
            Ok(preview(&m, &s.fates, caps, s.android, (&s.parts, &s.odd), s.stand_in))
        });
    if done.is_err() {
        drop(s.open.take());
        slot::discard(roots, owner);
    } else {
        disk::sweep(roots);
    }
    done
}
