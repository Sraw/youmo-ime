//! A backup written of what the phone has: its files read where they are, and what the platform hands in.

use crate::checks::{PACK_LAYOUTS, THEME_FILES, THEME_XML, theme_of};
use crate::data::{self, Favorite, InputMethods};
use crate::disk;
use crate::inspect::{Caps, Platform, Roots, SkipReason};
use crate::items::{
    AUX_CODE, Dst, How, ItemKind, QUICK_PHRASE_STATE, RootId, SCHEMES, classify, entry_fits, never_restored, replaced,
};
use crate::limits::{LEARNING, LEARNING_BYTES, item_cap};
use crate::manifest::{AppInfo, FORMAT, Item, Manifest, sha256};
use crate::paths::{ID_BYTES, Names, place, to_id, to_nfc, valid_id};
use crate::slot::committed;
use crate::zip::{Entry, Source, write};
use crate::{BackupError, KNOWN_V, Refusal};
use std::collections::{BTreeMap, HashSet};
use std::fs::{self, File};
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;
use youmo_engine::english::blocks;
use youmo_engine::learn::backup::learn_backup::FORMAT as FXLB;
use youmo_engine::pinyin::own_schemes;
use youmo_host::quickphrase_book::{BUILT_IN, USED, disable};
use youmo_settings::schema::{schema, theme_version};

/// What the platform hands in, all else read from its roots.
#[derive(Clone, Debug, Default)]
pub struct Own {
    /// the App's build number and, on Android, its package
    pub build: u64,
    pub package: Option<String>,
    /// UTC, in milliseconds
    pub created: u64,
    /// in the shape of a backup's, each theme as this phone writes it; one it has not stored is at its default
    pub settings_json: String,
    pub input_methods_json: String,
    /// the engine's copy of it; None where the App cannot reach the keyboard's
    pub learning: Option<Vec<u8>>,
    /// the clipboard's favorites alone, no recent of it
    pub favorites: Vec<Favorite>,
    /// the user's own folders of them, in their order, the empty ones too
    pub clip_folders: Vec<String>,
    /// the themes made in Android's App, each written as a pack for the other platforms
    pub custom_themes: Vec<CustomTheme>,
    /// Android's own files and empty directories, by their names under `android/`; one the backup has as an item is
    /// left out, and one gone since it was listed
    pub android: Vec<(String, PathBuf)>,
}

#[derive(Clone, Debug)]
pub struct CustomTheme {
    /// as the App's settings name it
    pub name: String,
    pub pack: PathBuf,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// not in the backup: a name no backup may have, or another's but for its case
    Name,
    /// in the backup, and past what a restore takes
    TooBig,
    /// a setting not in the backup: its value is none of it
    BadValue,
    /// a setting not in the backup: its theme is not either
    ThemeMissing,
}

/// What a restore of this backup will lack: a file's name, a theme's or a setting's key, never what is in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lacks {
    pub kind: ItemKind,
    pub why: Why,
    pub what: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Summary {
    /// how many of each the backup has, as a restore's preview counts them
    pub items: BTreeMap<ItemKind, u64>,
    pub lacks: Vec<Lacks>,
}

#[derive(Default)]
struct Writer {
    items: Vec<Item>,
    entries: Vec<Entry>,
    names: Names,
    summary: Summary,
    /// the themes' names so far
    themes: Names,
    /// the phone's files that are items of their own, and where each file goes: a restore refuses two at one place
    shared: HashSet<PathBuf>,
    places: Names,
    held: u64,
}

/// The largest file held in memory from when it is collected, and how much of them in all.
const HELD_FILE: u64 = 1 << 20;
const HELD: u64 = 32 << 20;

/// The bytes of the file at `p`, read while nobody wrote it; a file the keyboard is just writing or replacing is read
/// again a few times.
fn settled(p: &Path) -> io::Result<Vec<u8>> {
    let mut tries = 5;
    loop {
        let stat = || fs::metadata(p).and_then(|m| Ok((m.len(), m.modified()?)));
        let read = stat().and_then(|was| Ok((was, fs::read(p)?, stat()?)));
        tries -= 1;
        match read {
            Ok((was, bytes, now)) if was == now && was.0 == bytes.len() as u64 => return Ok(bytes),
            Ok(_) if tries == 0 => return Err(io::Error::other("a file written all the while")),
            Err(e) if tries == 0 || !disk::absent(&e) => return Err(e),
            _ => thread::sleep(Duration::from_millis(20)),
        }
    }
}

impl Writer {
    /// The file at `p`, in memory where it is small: the keyboard goes on writing its own while the dictionaries and
    /// themes are packed, and a file changed between its digest and its bytes fails the whole backup.
    fn hold(&mut self, p: PathBuf) -> io::Result<Source> {
        if fs::metadata(&p).is_ok_and(|m| m.len() > HELD_FILE.min(HELD - self.held)) {
            return Ok(Source::File(p));
        }
        let bytes = settled(&p)?;
        self.held = HELD.min(self.held + bytes.len() as u64);
        Ok(Source::Bytes(bytes))
    }

    fn lacks(&mut self, kind: ItemKind, why: Why, what: &str) {
        self.summary.lacks.push(Lacks { kind, why, what: what.to_owned() });
    }

    /// The item with its entries, those of a name no backup may have left out; false where none is left.
    fn add(&mut self, kind: ItemKind, item: Item, entries: Vec<(String, Source)>) -> Result<bool, BackupError> {
        let at = self.items.len();
        let (had, mut bytes, mut big) =
            (self.entries.len(), 0, kind == ItemKind::Theme && entries.len() as u64 > THEME_FILES);
        for (name, source) in entries {
            let name = to_nfc(&name);
            if let Source::File(p) = &source
                && !matches!(kind, ItemKind::Theme | ItemKind::Android)
            {
                self.places.add(&to_nfc(&place(p)));
                self.shared.insert(p.clone());
            }
            match self.names.take(&name) {
                Ok(()) => {}
                Err(Refusal::TooManyEntries) => return Err(BackupError::TooManyEntries),
                Err(Refusal::TooBig) => return Err(BackupError::TooBig),
                Err(_) => {
                    self.lacks(kind, Why::Name, &name);
                    continue;
                }
            }
            let source = match source {
                Source::File(p) if !matches!(kind, ItemKind::Theme | ItemKind::Dictionary) => match self.hold(p) {
                    Err(e) if kind == ItemKind::Android && disk::absent(&e) => continue,
                    held => held?,
                },
                s => s,
            };
            let len = match &source {
                Source::Bytes(b) => b.len() as u64,
                Source::File(p) => fs::metadata(p)?.len(),
                Source::Dir => 0,
            };
            bytes += len;
            let (file, all) = item_cap(kind, &name);
            big |= len > file || bytes > all;
            self.entries.push(Entry { name, item: at, source });
        }
        let files = self.entries[had..].iter().filter(|e| !matches!(e.source, Source::Dir)).count() as u64;
        if self.entries.len() == had {
            return Ok(false);
        }
        if big {
            self.lacks(kind, Why::TooBig, item.name.as_deref().unwrap_or(&item.path));
        }
        let n = if kind == ItemKind::Theme { 1 } else { item.count.unwrap_or(files) };
        *self.summary.items.entry(kind).or_default() += n;
        self.items.push(Item { kind: kind.name().into(), v: KNOWN_V, ..item });
        Ok(true)
    }

    fn bytes(&mut self, kind: ItemKind, path: &str, count: Option<u64>, bytes: Vec<u8>) -> Result<bool, BackupError> {
        let item = Item { path: path.into(), count, ..Item::default() };
        self.add(kind, item, vec![(path.into(), Source::Bytes(bytes))])
    }

    /// The file at `path` in a backup, where the phone has it.
    fn file(&mut self, kind: ItemKind, path: &str, at: PathBuf) -> Result<bool, BackupError> {
        if !is(&at, false)? {
            return Ok(false);
        }
        self.add(kind, Item { path: path.into(), ..Item::default() }, vec![(path.into(), Source::File(at))])
    }

    /// The theme pack in `dir`, named `here` on this phone; its id and its versions, where its theme.xml reads.
    fn theme(&mut self, here: &str, dir: &Path, custom: bool, caps: &Caps) -> Result<Option<UserTheme>, BackupError> {
        if !is(&dir.join(THEME_XML), false)? {
            return Ok(None);
        }
        let read = theme_of(&dir.join(THEME_XML), &caps.app_version)?;
        // what the next phone calls it: an App theme's pack may have its name tidied
        let name = read.as_ref().map_or(here, |t| &t.name).to_owned();
        // Android's restore has a directory of each name
        if !self.themes.add(&to_nfc(&name)) {
            self.lacks(ItemKind::Theme, Why::Name, here);
            return Ok(None);
        }
        let id = theme_id(&name);
        let path = format!("themes/{id}/");
        // one that does not read, a later app's among them, whole: the app that reads it takes what it uses
        let used = |f: &str| f == THEME_XML || read.as_ref().is_none_or(|t| t.files.contains(&to_nfc(f)));
        let mut files = Vec::new();
        for f in disk::names(dir)?.into_iter().filter(|f| !f.starts_with('.') && used(f)) {
            if is(&dir.join(&f), false)? {
                files.push((format!("{path}{f}"), Source::File(dir.join(f))));
            }
        }
        let layouts = dir.join(PACK_LAYOUTS);
        for f in disk::names(&layouts)? {
            let entry = format!("{path}{PACK_LAYOUTS}{f}");
            if !f.starts_with('.') && entry_fits(ItemKind::Theme, &entry, false) && is(&layouts.join(&f), false)? {
                files.push((entry, Source::File(layouts.join(f))));
            }
        }
        let item = Item {
            path,
            id: Some(id.clone()),
            name: Some(name),
            min_app: read.as_ref().and_then(|t| t.min_app.clone()),
            from_custom: custom.then(|| here.to_owned()),
            ..Item::default()
        };
        let versions = read.map(|t| t.versions);
        Ok(self.add(ItemKind::Theme, item, files)?.then_some(UserTheme { id, versions }))
    }
}

/// The id of a theme named `name`: the name where it can be one, else what it has of one and its hash. The same on
/// every phone and whatever else is there: a restore replaces the theme of its id.
pub fn theme_id(name: &str) -> String {
    let name = to_nfc(name);
    if valid_id(&name) {
        return name;
    }
    let mut id = to_id(&name, "theme", |_| false);
    let hash: String = sha256(name.as_bytes())[..4].iter().map(|b| format!("{b:02x}")).collect();
    id.truncate(ID_BYTES - 1 - hash.len());
    format!("{id}-{hash}")
}

struct UserTheme {
    id: String,
    versions: Option<(bool, bool)>,
}

/// Whether a directory, or a file, is at `p`; a link is neither: a restore refuses to go through one.
fn is(p: &Path, dir: bool) -> io::Result<bool> {
    match fs::symlink_metadata(p) {
        Ok(m) => Ok(if dir { m.is_dir() } else { m.is_file() }),
        Err(e) if disk::absent(&e) => Ok(false),
        Err(e) => Err(e),
    }
}

/// The value of the theme setting `key` as a backup has it, of the phone's own.
fn theme_ref(caps: &Caps, user: &BTreeMap<String, UserTheme>, key: &str, value: &str) -> Option<String> {
    let (name, asked) = theme_version(value);
    if let Some(t) = caps.themes.iter().find(|t| t.here == name) {
        return Some(format!("{}{}", t.id, data::version_for(key, asked, (t.light, t.dark))?));
    }
    let name = if caps.platform == Platform::Android { name } else { name.strip_prefix("user:")? };
    let t = user.get(name)?;
    let version = t.versions.map_or(Some(asked), |v| data::version_for(key, asked, v))?;
    Some(format!("user:{}{version}", t.id))
}

/// Where the phone keeps the item of `kind` at `path` in a backup.
fn kept_at(roots: &Roots, kind: ItemKind, path: &str) -> Option<PathBuf> {
    let item = Item { kind: kind.name().into(), path: path.into(), ..Item::default() };
    match classify(&item) {
        Ok(Some((_, Dst::Root { root, rel }))) => Some(roots.root(root).path.join(rel)),
        _ => None,
    }
}

fn collect(roots: &Roots, caps: &Caps, own: Own) -> Result<(Manifest, Writer), BackupError> {
    let mut w = Writer::default();
    if let Some(l) = own.learning {
        if !FXLB.has_header(&l) {
            return Err(BackupError::Invalid("the learning".into()));
        }
        // a reader takes no more: left out, not the whole backup refused
        if l.len() as u64 > LEARNING_BYTES {
            w.lacks(ItemKind::Learning, Why::TooBig, LEARNING);
        } else {
            w.bytes(ItemKind::Learning, LEARNING, None, l)?;
        }
        let blocked = roots.root(RootId::Engine).path.join(blocks::FILE);
        w.file(ItemKind::EnglishBlocked, &format!("words/{}", blocks::FILE), blocked)?;
    }
    for (kind, path) in replaced() {
        let Some(at) = kept_at(roots, kind, &path) else { continue };
        if kind != ItemKind::QuickPhrase {
            w.file(kind, &path, at)?;
        } else if is(&at, true)? {
            let mut files = Vec::new();
            for f in disk::names(&at)? {
                let entry = format!("{path}{f}");
                if entry_fits(kind, &entry, false) && is(&at.join(&f), false)? {
                    files.push((entry, Source::File(at.join(f))));
                }
            }
            // none is no item, not an empty directory: whether that empties the next phone's is for `owns` to say
            let mine = w.add(kind, Item { path, ..Item::default() }, files)?;
            let mut off = Vec::new();
            for t in BUILT_IN {
                if is(&at.join(disable(t)), false)? {
                    off.push(t);
                }
            }
            let used = if mine && is(&at.join(USED), false)? { Some(settled(&at.join(USED))?) } else { None };
            if mine || !off.is_empty() {
                let used = used.map(|u| String::from_utf8_lossy(&u).into_owned());
                let json = data::quick_phrase_state_json(&off, used.as_deref()).into_bytes();
                w.bytes(ItemKind::QuickPhraseState, QUICK_PHRASE_STATE, None, json)?;
            }
        }
    }
    if let Some(at) = kept_at(roots, ItemKind::AuxCode, AUX_CODE) {
        w.file(ItemKind::AuxCode, AUX_CODE, at)?;
    }
    for f in disk::names(&roots.root(RootId::Engine).path.join(own_schemes::DIR))? {
        // one not to be read is not carried: it types nothing here either
        let path = format!("{SCHEMES}{f}");
        if let Some(at) = kept_at(roots, ItemKind::Shuangpin, &path) {
            w.file(ItemKind::Shuangpin, &path, at)?;
        }
    }
    let dictionaries = "data/pinyin/dictionaries/";
    let dir = roots.root(RootId::HostData).path.join(&dictionaries["data/".len()..]);
    for f in disk::names(&dir)? {
        let path = format!("{dictionaries}{f}");
        // its sources alone: what is compiled of them is compiled anew
        if kept_at(roots, ItemKind::Dictionary, &path).is_some() {
            w.file(ItemKind::Dictionary, &path, dir.join(f))?;
        }
    }

    let mut user = BTreeMap::new();
    let dir = &roots.root(RootId::Themes).path;
    let mut packs: Vec<_> =
        disk::names(dir)?.into_iter().filter(|n| !n.starts_with('.')).map(|n| (dir.join(&n), n, false)).collect();
    // of two with one name, the one in the directory named so: the other, a copy, Android does not list
    packs.sort_by_cached_key(|(pack, n, _)| {
        theme_of(&pack.join(THEME_XML), &caps.app_version).ok().flatten().is_none_or(|t| t.name != *n)
    });
    for (pack, name, custom) in packs.into_iter().chain(own.custom_themes.into_iter().map(|c| (c.pack, c.name, true))) {
        if !is(&pack, true)? {
            continue;
        }
        let told = w.summary.lacks.len();
        if let Some(t) = w.theme(&name, &pack, custom, caps)? {
            user.insert(name, t);
        }
        // an App theme's pack is for other platforms: a restore here has its own files under `android/`
        if custom {
            w.summary.lacks.truncate(told);
        }
    }
    let dir = &roots.root(RootId::Layouts).path;
    for f in disk::names(dir)? {
        let Some(id) = f.strip_suffix(".xml").filter(|id| !id.starts_with('.')) else { continue };
        if valid_id(id) {
            let source = vec![(format!("layouts/{f}"), Source::File(dir.join(&f)))];
            if is(&dir.join(&f), false)? {
                w.add(
                    ItemKind::Layout,
                    Item { path: format!("layouts/{f}"), id: Some(id.into()), ..Item::default() },
                    source,
                )?;
            }
        } else {
            w.lacks(ItemKind::Layout, Why::Name, id);
        }
    }

    let theme = |key: &str, value: &str| theme_ref(caps, &user, key, value);
    let (mut values, left) = data::own_settings(own.settings_json.as_bytes(), &schema(), caps.platform.name(), &theme)
        .map_err(|_| BackupError::Invalid("the settings".into()))?;
    for (reason, key) in left {
        match reason {
            SkipReason::BadValue => w.lacks(ItemKind::Settings, Why::BadValue, &key),
            SkipReason::ThemeMissing => w.lacks(ItemKind::Settings, Why::ThemeMissing, &key),
            // the platform's own, or another's
            _ => {}
        }
    }
    // for an Android of 0.8.0, which reads the text alone
    if caps.platform != Platform::Android {
        data::settle_keys(&mut values, caps.platform.name(), caps.platform);
    }
    let json = data::settings_json(&values).into_bytes();
    w.bytes(ItemKind::Settings, "settings.json", Some(values.len() as u64), json)?;
    let mut ims = InputMethods::read(own.input_methods_json.as_bytes())
        .map_err(|_| BackupError::Invalid("the input methods".into()))?;
    // a restore's alone
    ims.hints_off = false;
    w.bytes(ItemKind::InputMethods, "input-methods.json", Some(ims.enabled.len() as u64), ims.json().into_bytes())?;
    let (json, n, all) = data::favorites_json(&own.clip_folders, own.favorites);
    if n > 0 || !own.clip_folders.is_empty() {
        w.bytes(ItemKind::Favorites, "clipboard/favorites.json", Some(n), json.into_bytes())?;
    }
    if n < all {
        w.lacks(ItemKind::Favorites, Why::TooBig, &(all - n).to_string());
    }

    let mut files = Vec::new();
    for (name, at) in own.android {
        let name = format!("android/{}", name.trim_end_matches('/'));
        if never_restored(&name) {
            continue;
        }
        if is(&at, true)? {
            files.push((format!("{name}/"), Source::Dir));
        } else if !w.shared.contains(&at) {
            let name = to_nfc(&name);
            let free = roots.android(&name).is_none_or(|(r, rel)| w.places.add(&place(&r.path.join(rel))));
            if free {
                files.push((name, Source::File(at)));
            } else {
                w.lacks(ItemKind::Android, Why::Name, &name);
            }
        }
    }
    w.add(ItemKind::Android, Item { path: "android/".into(), ..Item::default() }, files)?;

    // one here that is not in the backup is not empty: a restore keeps what the phone it is on has
    let lacks = |k: &ItemKind| w.summary.lacks.iter().any(|l| l.kind == *k);
    let owns = |k: &ItemKind| k.how() == How::Replace && *k != ItemKind::Android && caps.owns.contains(k) && !lacks(k);
    let manifest = Manifest {
        format: FORMAT,
        app: AppInfo {
            platform: caps.platform.name().into(),
            version: caps.app_version.clone(),
            build: own.build,
            package: own.package,
        },
        created: own.created,
        owns: crate::ALL.iter().filter(|k| owns(k)).map(|k| k.name().to_owned()).collect(),
        items: std::mem::take(&mut w.items),
    };
    Ok((manifest, w))
}

/// Refused while a restore is half done, or a volume not there: what is on it would be told as emptied, and a restore
/// would empty it.
fn whole(roots: &Roots) -> Result<(), BackupError> {
    if !roots.volumes().iter().all(|v| v.as_ref().is_some_and(|v| v.is_dir())) {
        return Err(BackupError::Unavailable);
    }
    match committed(roots)? {
        Some(_) => Err(BackupError::Busy),
        None => Ok(()),
    }
}

fn write_out(roots: &Roots, (manifest, w): (Manifest, Writer), out: &Path) -> Result<Summary, BackupError> {
    let (mut f, _) = write(BufWriter::new(File::create(out)?), manifest, w.entries)?;
    f.flush()?;
    // a volume taken out, or a restore begun in another window, while it was read
    whole(roots)?;
    Ok(w.summary)
}

/// The phone's backup written to `out`, over what is there; nothing is left there where it fails, an earlier backup
/// neither. The same content is the same bytes, but for `created`. A process killed meanwhile leaves `<out>.part`: each
/// platform's `out` is in a directory of its own it clears (Android's at start, iOS's at the next export, HarmonyOS's
/// one name written over).
pub fn export(roots: &Roots, caps: &Caps, own: Own, out: &Path) -> Result<Summary, BackupError> {
    match fs::remove_file(out) {
        Err(e) if !disk::absent(&e) => return Err(e.into()),
        _ => {}
    }
    let mut part = out.as_os_str().to_owned();
    part.push(".part");
    let part = Part(PathBuf::from(part));
    let summary = whole(roots).and_then(|()| collect(roots, caps, own)).and_then(|c| write_out(roots, c, &part.0))?;
    youmo_os_file::rename(&part.0, out)?;
    Ok(summary)
}

/// A backup being written, beside where it goes: one cut short, by an error or a panic, is never there.
struct Part(PathBuf);

impl Drop for Part {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

#[cfg(test)]
mod tests;
