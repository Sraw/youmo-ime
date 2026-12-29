//! The clipboard's history and favourites where the app and the keyboard both have them, by `ClipboardManager.kt`'s
//! rules. Neither HarmonyOS nor iOS tells a keyboard what was copied: a copy is what the user had it read.

use crate::files::{Kept, Trouble};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;
use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use youmo_board::clip_folders;
use youmo_board::clipboard_kinds;
use youmo_board::clipboard_pages::{EXCERPT_CHARS, EXCERPT_LINES, Unfavorited, excerpt, unfavorited};
use youmo_host::quickphrase_book::files::clip_folder;

const FILE: &str = "clips.json";
/// A restored backup's `favorites.json`, put here by the restore: the next change takes them in (`mergeKeptFavorites`), and
/// on HarmonyOS the next read too.
pub const TO_MERGE: &str = "favorites-to-merge.json";
/// Those of a restore undone before they were taken in: no restore's own, so that none, nor its undo, takes them away.
const UNDONE: &str = "favorites-undone.json";
/// Those that did not read, till it is told: the last alone.
const UNREAD: &str = "favorites-unread.json";
const VERSION: u32 = 1;
/// In UTF-16 units: each change writes the whole file.
pub const MAX_TEXT: usize = 100_000;
/// 无上限, as Android's.
pub const UNLIMITED: i32 = i32::MAX;
/// The folder to put a clip in is not there, though the clip is: that is `gone`.
const NO_FOLDER: &str = "no_folder";

object! {
    #[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
    pub struct Clip {
        pub id: i64,
        pub text: String,
        pub favorite: bool,
        /// Its page's order, the latest first.
        pub time: i64,
        /// Marked so by what it was copied in (a password manager): the same text not marked is another clip.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        pub sensitive: bool,
        /// A favourite's, "" for none.
        #[serde(default, skip_serializing_if = "String::is_empty")]
        pub folder: String,
    }
}

object! {
    /// A clip as its card shows it: the text itself is read ([Clips::get]) when it is used.
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct ClipCard {
        pub id: i64,
        pub shown: String,
        pub time: i64,
        pub sensitive: bool,
        /// Drawn as dots.
        pub masked: bool,
        /// A favourite's, "" for none.
        pub folder: String,
    }
}

object! {
    /// A page and 收藏's folders, of one read.
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct ClipPage {
        pub cards: Vec<ClipCard>,
        pub folders: Vec<String>,
    }
}

object! {
    /// `said`: what came of it; `name`: the folder's as it is kept, no spaces around it.
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct ClipFolderSaid {
        pub said: String,
        pub name: String,
    }
}

object! {
    /// What the undo of a folder's deletion puts back: its name, its place and the favourites that were in it.
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct ClipFolderUndo {
        pub name: String,
        pub at: u32,
        pub ids: Vec<i64>,
        /// Of which clearing it is: names cleared since stay so.
        pub cleared: i64,
    }
}

object! {
    /// The kinds of a page's clips by the panel's bits ([youmo_board::clipboard_kinds]), and all there are.
    #[derive(Clone, Debug, Default, PartialEq, Eq)]
    pub struct ClipKinds {
        pub ids: Vec<i64>,
        pub kinds: Vec<u32>,
        pub offered: u32,
    }
}

object! {
    /// What an undo puts back, as they were; `moved_at`: an unfavourited one's time in 最近, where it was moved.
    #[derive(Clone, Debug, Default, PartialEq, Eq)]
    pub struct ClipUndo {
        pub clips: Vec<Clip>,
        pub moved_at: Option<i64>,
    }
}

object! {
    /// `said`: `dropped`, `moved` or `merged`.
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct UnfavoredClip {
        pub said: String,
        pub undo: ClipUndo,
    }
}

#[derive(Serialize, Deserialize)]
struct All {
    v: u32,
    next: i64,
    /// What `next` was at the last clearing: an undo brings back none from before it.
    #[serde(default)]
    cleared: i64,
    /// Of the restores' favourites, how many did not go in, till the app's page is told.
    #[serde(default)]
    left_out: u32,
    /// 收藏's, in the order shown.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    folders: Vec<String>,
    clips: Vec<Clip>,
}

#[derive(Deserialize)]
struct Restored {
    v: u32,
    #[serde(default, deserialize_with = "names")]
    folders: Vec<String>,
    items: Vec<RestoredItem>,
}

#[derive(Deserialize)]
struct RestoredItem {
    text: String,
    time: i64,
    #[serde(default, deserialize_with = "name")]
    folder: String,
}

/// [Restored] as 0.8.0 reads it, and as the preview counts it.
#[derive(Deserialize)]
struct Unsorted {
    v: u32,
    items: Vec<UnsortedItem>,
}

#[derive(Deserialize)]
struct UnsortedItem {
    text: String,
    time: i64,
}

impl Restored {
    /// Folders that are no JSON serde takes (half a surrogate, a doubled key, too deep) are none.
    fn read(bytes: &[u8]) -> serde_json::Result<Restored> {
        serde_json::from_slice(bytes).or_else(|_| {
            let Unsorted { v, items } = serde_json::from_slice(bytes)?;
            let of = |UnsortedItem { text, time }| RestoredItem { text, time, folder: String::new() };
            Ok(Restored { v, folders: Vec::new(), items: items.into_iter().map(of).collect() })
        })
    }
}

fn valid(name: &Value) -> Option<String> {
    clip_folder(name.as_str()?).ok()
}

// a name no folder may have is none: a favourite is not lost for its folder
fn name<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    Ok(valid(&Value::deserialize(d)?).unwrap_or_default())
}

fn names<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<String>, D::Error> {
    Ok(Value::deserialize(d)?.as_array().into_iter().flatten().filter_map(valid).collect())
}

impl Default for All {
    fn default() -> Self {
        All { v: VERSION, next: 1, cleared: 0, left_out: 0, folders: Vec::new(), clips: Vec::new() }
    }
}

impl Clip {
    fn same(&self, other: &Clip) -> bool {
        self.sensitive == other.sensitive && self.text == other.text
    }
}

impl All {
    fn find(&mut self, favorite: bool, text: &str, sensitive: bool) -> Option<&mut Clip> {
        self.clips.iter_mut().find(|c| c.favorite == favorite && c.sensitive == sensitive && c.text == text)
    }

    // above the newest even when the clock went back
    fn first(&self, favorite: bool, now: i64) -> i64 {
        self.sorted(favorite).first().map_or(now, |c| now.max(c.time + 1))
    }

    fn sorted(&self, favorite: bool) -> Vec<&Clip> {
        let mut out: Vec<&Clip> = self.clips.iter().filter(|c| c.favorite == favorite).collect();
        out.sort_by_key(|c| Reverse(c.time));
        out
    }

    /// Told its id.
    fn insert(&mut self, clip: Clip) -> i64 {
        let id = self.next;
        self.clips.push(Clip { id, ..clip });
        self.next += 1;
        id
    }

    /// Where the favourite of [id] is: itself, or that of the same text.
    fn favorite_of(&self, id: i64) -> Option<usize> {
        let of = self.clips.iter().find(|c| c.id == id)?;
        self.clips.iter().position(|c| c.favorite && c.same(of))
    }

    /// The favourite at [at] into [folder], "" for none; false where it is in it.
    fn put_in(&mut self, at: usize, folder: &str) -> bool {
        std::mem::replace(&mut self.clips[at].folder, folder.into()) != folder
    }

    /// [name], "" for none, as the folder it is; None where there is no such one.
    fn folder(&self, name: &str) -> Option<String> {
        if name.is_empty() { Some(String::new()) } else { clip_folder(name).ok().filter(|f| self.folders.contains(f)) }
    }

    /// [Clips::favorite_to].
    fn favorite_to(&mut self, id: i64, folder: &str, now: i64, room: usize) -> (&'static str, bool) {
        let Some(clip) = self.clips.iter().find(|c| c.id == id).cloned() else { return ("gone", false) };
        let Some(folder) = self.folder(folder) else { return (NO_FOLDER, false) };
        if let Some(at) = self.favorite_of(id) {
            return if !folder.is_empty() && self.put_in(at, &folder) { ("moved", true) } else { ("already", false) };
        }
        if !self.fits(clip.text.len(), None, room) {
            return ("full", false);
        }
        let (time, said) = (self.first(true, now), if clip.sensitive { "sensitive" } else { "added" });
        self.insert(Clip { favorite: true, time, folder, ..clip });
        (said, true)
    }

    /// The newest stay: [limit] of them, and no more than [room] bytes with the favourites, though always the first.
    fn trim(&mut self, limit: i32, room: usize) -> usize {
        let mut bytes = self.bytes(true);
        let mut over = HashSet::new();
        for (i, c) in self.sorted(false).into_iter().enumerate() {
            bytes = bytes.saturating_add(c.text.len());
            if i >= limit.max(0) as usize || (i > 0 && bytes > room) {
                over.insert(c.id);
            }
        }
        self.clips.retain(|c| !over.contains(&c.id));
        over.len()
    }

    /// The phone's stay as they are, the restored above them in their own order: the newest first while there is [room],
    /// those too large for what is left of it, or too long for here, left out. The backup's folders follow the phone's, and
    /// one of the phone's in none goes into the backup's of its text.
    fn merge(&mut self, Restored { folders, mut items, .. }: Restored, room: usize) {
        items.sort_by_key(|i| Reverse(i.time));
        let used = items.iter().map(|i| &i.folder).filter(|f| !f.is_empty());
        let backups: Vec<String> = folders.iter().chain(used).cloned().collect();
        self.folders = clip_folders::merged(&self.folders, &backups);
        let there: HashSet<&str> = self.folders.iter().map(String::as_str).collect();
        items.iter_mut().filter(|i| !there.contains(i.folder.as_str())).for_each(|i| i.folder.clear());
        let mut kept: HashMap<&str, &str> = HashMap::new();
        for i in items.iter().filter(|i| !i.folder.is_empty()) {
            kept.entry(&i.text).or_insert(&i.folder);
        }
        for c in self.clips.iter_mut().filter(|c| c.favorite && !c.sensitive && c.folder.is_empty()) {
            c.folder = kept.get(c.text.as_str()).copied().unwrap_or_default().into();
        }
        // a backup has none marked, and a marked one of the same text is another clip
        let mut there: HashSet<String> =
            self.clips.iter().filter(|c| c.favorite && !c.sensitive).map(|c| c.text.clone()).collect();
        let mut bytes = self.bytes(true);
        let mut left_out = 0;
        items.retain(|i| {
            if i.text.is_empty() || there.contains(&i.text) {
                return false;
            }
            let fits = i.text.encode_utf16().count() <= MAX_TEXT && bytes.saturating_add(i.text.len()) <= room;
            if fits {
                bytes += i.text.len();
                there.insert(i.text.clone());
            } else {
                left_out += 1;
            }
            fits
        });
        self.left_out = self.left_out.saturating_add(left_out);
        let first = self.first(true, 0);
        for (i, item) in items.into_iter().rev().enumerate() {
            let (text, time, folder) = (item.text, first + i as i64, item.folder);
            self.insert(Clip { id: 0, text, favorite: true, time, sensitive: false, folder });
        }
    }

    /// Whether [more] bytes can be added to the favourites but [but].
    fn fits(&self, more: usize, but: Option<i64>, room: usize) -> bool {
        let there: usize = self.clips.iter().filter(|c| c.favorite && Some(c.id) != but).map(|c| c.text.len()).sum();
        there.saturating_add(more) <= room
    }

    fn bytes(&self, favorite: bool) -> usize {
        self.clips.iter().filter(|c| c.favorite == favorite).map(|c| c.text.len()).sum()
    }
}

/// Whether there was one, a file or a directory in its place.
fn gone(path: &Path) -> io::Result<bool> {
    let removed = if path.is_dir() { fs::remove_dir_all(path) } else { fs::remove_file(path) };
    match removed {
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(false),
        done => done.map(|()| true),
    }
}

#[derive(Clone, Debug)]
pub struct Clips {
    kept: Kept,
    room: usize,
}

impl Clips {
    pub fn new(dir: &str) -> Self {
        Self::within(dir, usize::MAX)
    }

    /// Of [room] bytes of text at most: the whole file is read at each use, and an iOS keyboard is killed for its memory.
    pub fn within(dir: &str, room: usize) -> Self {
        Self { kept: Kept::new(PathBuf::from(dir)), room }
    }

    fn all(kept: &Kept) -> io::Result<All> {
        let Some(bytes) = kept.read(FILE)? else { return Ok(All::default()) };
        // no text of it in the message
        let all: All = serde_json::from_slice(&bytes).map_err(|_| io::Error::from(ErrorKind::InvalidData))?;
        if all.v > VERSION { Err(ErrorKind::Unsupported.into()) } else { Ok(all) }
    }

    /// What is there, a restore's favourites taken in. It writes: under the lock alone. Cut short, it runs again and adds
    /// none twice.
    fn merged(&self, kept: &Kept) -> io::Result<All> {
        let mut all = Self::all(kept)?;
        let mut taken = Vec::new();
        for name in [UNDONE, TO_MERGE] {
            if let Some(restored) = Self::waiting(kept, name)? {
                all.merge(restored, self.room);
                taken.push(name);
            }
        }
        if !taken.is_empty() {
            all.trim(UNLIMITED, self.room);
            kept.replace(FILE, &serde_json::to_vec(&all)?)?;
            taken.into_iter().try_for_each(|name| fs::remove_file(kept.path(name)))?;
        }
        Ok(all)
    }

    /// The favourites in [name]; those that do not read are put aside, else the clips there are would not read for them.
    fn waiting(kept: &Kept, name: &str) -> io::Result<Option<Restored>> {
        match kept.read(name) {
            Ok(None) => return Ok(None),
            Ok(Some(bytes)) => {
                if let Some(restored) = Restored::read(&bytes).ok().filter(|r| r.v == 1) {
                    return Ok(Some(restored));
                }
            }
            Err(e) if Trouble::of(&e) == Some(Trouble::Unread) => {}
            Err(e) => return Err(e),
        }
        gone(&kept.path(UNREAD))?;
        fs::rename(kept.path(name), kept.path(UNREAD)).map(|()| None)
    }

    /// Whether a restore's favourites wait to be taken in, which the next change does, with the lock.
    pub fn restored(&self) -> bool {
        [UNDONE, TO_MERGE].iter().any(|name| self.kept.path(name).exists())
    }

    /// Whether a restore's favourites did not read, told once.
    pub fn lost(&self) -> bool {
        gone(&self.kept.path(UNREAD)).unwrap_or(false)
    }

    /// Before an undo, which takes back the restore's own file: those nothing took in yet wait on beside it, whether or not
    /// the clips read now.
    pub fn keep_restored(&self) -> io::Result<()> {
        self.kept.locked(|kept| {
            if !kept.path(TO_MERGE).exists() {
                return Ok(());
            }
            // two at once: room for the later is made as a read makes it
            if kept.path(UNDONE).exists() {
                return self.merged(kept).map(|_| ());
            }
            fs::rename(kept.path(TO_MERGE), kept.path(UNDONE))
        })
    }

    pub fn take_in(&self) -> io::Result<()> {
        self.kept.locked(|kept| self.merged(kept)).map(|_| ())
    }

    /// How many of a restore's favourites did not go in, told once.
    pub fn left_out(&self) -> io::Result<u32> {
        // the lock only where there is something to tell
        if self.now()?.left_out == 0 {
            return Ok(0);
        }
        self.change(|all| (std::mem::take(&mut all.left_out), true))
    }

    /// To be read only. Where reads take no lock it takes no restore's favourites in: an iOS process holding the App
    /// Group's lock must be kept from suspension, which a read is not. Those that cannot be written wait on, and the clips
    /// there are shown without them.
    fn now(&self) -> io::Result<All> {
        self.reading()
            .or_else(|e| if Trouble::of(&e) == Some(Trouble::Busy) { Err(e) } else { self.kept.reading(Self::all) })
    }

    fn reading(&self) -> io::Result<All> {
        self.kept.reading(|kept| if kept.locks_reads() { self.merged(kept) } else { Self::all(kept) })
    }

    /// [change]: whether something is to be written.
    fn change<T>(&self, change: impl FnOnce(&mut All) -> (T, bool)) -> io::Result<T> {
        self.kept.locked(|kept| {
            let mut all = self.merged(kept)?;
            let (out, changed) = change(&mut all);
            if changed {
                kept.replace(FILE, &serde_json::to_vec(&all)?)?;
            }
            Ok(out)
        })
    }

    pub fn list(&self, favorite: bool) -> io::Result<Vec<Clip>> {
        let (recent, kept) = self.pages()?;
        Ok(if favorite { kept } else { recent })
    }

    /// 最近 and 收藏 of one read: one moved between two would be in neither.
    pub fn pages(&self) -> io::Result<(Vec<Clip>, Vec<Clip>)> {
        let mut all = self.now()?.clips;
        all.sort_by_key(|c| Reverse(c.time));
        Ok(all.into_iter().partition(|c| !c.favorite))
    }

    pub fn folders(&self) -> io::Result<Vec<String>> {
        Ok(self.now()?.folders)
    }

    /// 收藏 and its folders of one read: a folder made or renamed between two would be missing for its clips. Never without
    /// a restore's that could not be taken in.
    pub fn for_backup(&self) -> io::Result<(Vec<Clip>, Vec<String>)> {
        let mut all = self.reading()?;
        all.clips.retain(|c| c.favorite);
        all.clips.sort_by_key(|c| Reverse(c.time));
        Ok((all.clips, all.folders))
    }

    pub fn cards(&self, favorite: bool, mask: bool) -> io::Result<Vec<ClipCard>> {
        self.page(favorite, mask).map(|p| p.cards)
    }

    /// [mask]: 隐藏敏感信息, the sensitive drawn as dots.
    pub fn page(&self, favorite: bool, mask: bool) -> io::Result<ClipPage> {
        let card = |c: &Clip| {
            let masked = mask && c.sensitive;
            // as much as an excerpt looks at
            let text: Vec<u16> = c.text.encode_utf16().take(EXCERPT_LINES * (EXCERPT_CHARS + 1)).collect();
            let shown = String::from_utf16_lossy(&excerpt(&text, masked, EXCERPT_LINES, EXCERPT_CHARS));
            ClipCard { id: c.id, shown, time: c.time, sensitive: c.sensitive, masked, folder: c.folder.clone() }
        };
        let all = self.now()?;
        let cards = all.sorted(favorite).into_iter().map(card).collect();
        Ok(ClipPage { cards, folders: all.folders })
    }

    /// Told off the UI thread: a full clipboard is some 700,000 characters. A masked one is of no kind: the filter would
    /// tell what the dots hide.
    pub fn kinds(&self, favorite: bool, mask: bool) -> io::Result<ClipKinds> {
        let mut told = ClipKinds::default();
        for c in self.now()?.sorted(favorite) {
            let text: Vec<u16> = c.text.encode_utf16().take(clipboard_kinds::LOOKED_AT).collect();
            let kinds = if mask && c.sensitive { 0 } else { clipboard_kinds::kinds(&text).bits().into() };
            told.ids.push(c.id);
            told.kinds.push(kinds);
            told.offered |= kinds;
        }
        Ok(told)
    }

    pub fn get(&self, id: i64) -> io::Result<Option<Clip>> {
        Ok(self.now()?.clips.into_iter().find(|c| c.id == id))
    }

    /// A copy taken: the first of 最近, once each text. False for one not kept: blank, too long or no room for any.
    pub fn add(&self, text: String, now: i64, limit: i32) -> io::Result<bool> {
        self.take(text, false, now, limit).map(|id| id.is_some())
    }

    /// [add], telling the clip's id: to look for it after is to read the whole file again.
    pub fn take(&self, text: String, sensitive: bool, now: i64, limit: i32) -> io::Result<Option<i64>> {
        if text.trim().is_empty() || text.encode_utf16().count() > MAX_TEXT || limit <= 0 {
            return Ok(None);
        }
        self.change(|all| {
            let time = all.first(false, now);
            let id = match all.find(false, &text, sensitive) {
                Some(there) => {
                    there.time = time;
                    there.id
                }
                None => all.insert(Clip { id: 0, text, favorite: false, time, sensitive, folder: String::new() }),
            };
            all.trim(limit, self.room);
            (Some(id), true)
        })
    }

    /// How many of 最近 a limit takes, now gone.
    pub fn trim(&self, limit: i32) -> io::Result<u32> {
        self.change(|all| {
            let gone = all.trim(limit, self.room);
            (gone as u32, gone > 0)
        })
    }

    /// A copy of it, first among the favourites: `added`, `sensitive` (added, and in no backup), `already`, `gone` or
    /// `full`.
    pub fn favorite(&self, id: i64, now: i64) -> io::Result<&'static str> {
        self.favorite_to(id, "", now)
    }

    /// [favorite](Self::favorite) into [folder]; one that is a favourite already moves there: `moved`. `no_folder`: the
    /// clip is there and the folder is not, as when it was renamed or deleted with the menu open; nothing is changed.
    pub fn favorite_to(&self, id: i64, folder: &str, now: i64) -> io::Result<&'static str> {
        self.change(|all| all.favorite_to(id, folder, now, self.room))
    }

    /// The favourite of [id] into [folder], "" for none, its place among the favourites as it was: `moved`, `out`,
    /// `already`, `gone` or `no_folder` as [favorite_to](Self::favorite_to).
    pub fn set_folder(&self, id: i64, folder: &str) -> io::Result<&'static str> {
        self.change(|all| {
            let Some(at) = all.favorite_of(id) else { return ("gone", false) };
            let Some(folder) = all.folder(folder) else { return (NO_FOLDER, false) };
            if !all.put_in(at, &folder) {
                return ("already", false);
            }
            (if folder.is_empty() { "out" } else { "moved" }, true)
        })
    }

    /// A folder made, the last, and [keep] put into it as [favorite_to](Self::favorite_to) does, whose word it is then; else
    /// `made`: with `gone` or `full` the folder is made too. `there`, `reserved` or `invalid`: none made, nothing kept.
    pub fn new_folder(&self, name: &str, keep: Option<i64>, now: i64) -> io::Result<ClipFolderSaid> {
        self.named(name, |all, name| {
            if all.folders.iter().any(|f| f == name) {
                return ("there", false);
            }
            all.folders.push(name.into());
            (keep.map_or("made", |id| all.favorite_to(id, name, now, self.room).0), true)
        })
    }

    /// `renamed`, `there`, `reserved`, `invalid` or `gone`.
    pub fn rename_folder(&self, old: &str, name: &str) -> io::Result<ClipFolderSaid> {
        self.named(name, |all, name| {
            let Some(at) = all.folders.iter().position(|f| f == old) else { return ("gone", false) };
            if name == old {
                return ("renamed", false);
            }
            if all.folders.iter().any(|f| f == name) {
                return ("there", false);
            }
            all.folders[at] = name.into();
            all.clips.iter_mut().filter(|c| c.folder == old).for_each(|c| c.folder = name.into());
            ("renamed", true)
        })
    }

    fn named(
        &self,
        raw: &str,
        change: impl FnOnce(&mut All, &str) -> (&'static str, bool),
    ) -> io::Result<ClipFolderSaid> {
        let (said, name) = match clip_folder(raw) {
            Ok(name) => (self.change(|all| change(all, &name))?, name),
            Err(why) => (why, raw.into()),
        };
        Ok(ClipFolderSaid { said: said.into(), name })
    }

    /// [by] places right, or left where it is below 0; false where it stays.
    pub fn move_folder(&self, name: &str, by: i32) -> io::Result<bool> {
        self.change(|all| {
            let Some(moved) = clip_folders::moved(&all.folders, name, by) else { return (false, false) };
            all.folders = moved;
            (true, true)
        })
    }

    /// The favourites in it stay, in none. None where there is no such folder.
    pub fn delete_folder(&self, name: &str) -> io::Result<Option<ClipFolderUndo>> {
        self.change(|all| {
            let Some(at) = all.folders.iter().position(|f| f == name) else { return (None, false) };
            let name = all.folders.remove(at);
            let mut ids = Vec::new();
            for c in all.clips.iter_mut().filter(|c| c.folder == name) {
                c.folder.clear();
                ids.push(c.id);
            }
            (Some(ClipFolderUndo { name, at: at as u32, ids, cleared: all.cleared }), true)
        })
    }

    /// Those put into another folder meanwhile stay there. False after a clearing: nothing is put back.
    pub fn undo_folder(&self, undo: ClipFolderUndo) -> io::Result<bool> {
        self.change(|all| {
            if undo.cleared != all.cleared {
                return (false, false);
            }
            if !all.folders.contains(&undo.name) {
                all.folders.insert(all.folders.len().min(undo.at as usize), undo.name.clone());
            }
            let of = |c: &&mut Clip| c.favorite && c.folder.is_empty() && undo.ids.contains(&c.id);
            all.clips.iter_mut().filter(of).for_each(|c| c.folder = undo.name.clone());
            (true, true)
        })
    }

    /// Moved to 最近, where its id is another, unless it is there: a menu open on the favourite must not make it one again.
    /// [keeps] false: 最近 would not keep it, so it is dropped. Not trimmed till the
    /// next copy: that would take what the undo puts back.
    pub fn unfavorite(&self, id: i64, now: i64, keeps: bool) -> io::Result<Option<UnfavoredClip>> {
        self.change(|all| {
            let Some(at) = all.favorite_of(id) else { return (None, false) };
            let was = all.clips.remove(at);
            let there = all.find(false, &was.text, was.sensitive).is_some();
            let moved_at = (keeps && !there).then(|| all.first(false, now));
            if let Some(time) = moved_at {
                all.insert(Clip { favorite: false, time, folder: String::new(), ..was.clone() });
            }
            let said = match unfavorited(!keeps && !there, moved_at.is_some()) {
                Unfavorited::Dropped => "dropped",
                Unfavorited::Moved => "moved",
                Unfavorited::Merged => "merged",
            };
            (Some(UnfavoredClip { said: said.into(), undo: ClipUndo { clips: vec![was], moved_at } }), true)
        })
    }

    pub fn move_first(&self, id: i64, now: i64) -> io::Result<()> {
        self.change(|all| {
            let time = all.first(true, now);
            let found = all.clips.iter_mut().find(|c| c.id == id && c.favorite);
            ((), found.map(|c| c.time = time).is_some())
        })
    }

    /// Pasted: each of 最近 as a copy would be, the last the first; a favourite keeps its place.
    pub fn used(&self, ids: &[i64], now: i64) -> io::Result<()> {
        self.change(|all| {
            let mut any = false;
            for id in ids {
                let time = all.first(false, now);
                for c in all.clips.iter_mut().filter(|c| c.id == *id && !c.favorite) {
                    c.time = time;
                    any = true;
                }
            }
            ((), any)
        })
    }

    /// `saved`, `trimmed` (saved, older ones of 最近 gone for its room), `blank`, `long`, `gone` or `full`. Another on its
    /// page with the same text goes, once each text, and its folder is this one's where it had none.
    pub fn set_text(&self, id: i64, text: String) -> io::Result<&'static str> {
        if text.trim().is_empty() {
            return Ok("blank");
        }
        if text.encode_utf16().count() > MAX_TEXT {
            return Ok("long");
        }
        self.change(|all| {
            let Some(at) = all.clips.iter().position(|c| c.id == id) else { return ("gone", false) };
            let favorite = all.clips[at].favorite;
            if favorite && !all.fits(text.len(), Some(id), self.room) {
                return ("full", false);
            }
            all.clips[at].text = text;
            let edited = all.clips[at].clone();
            let other = |c: &Clip| c.id != id && c.favorite == favorite && c.same(&edited);
            if edited.folder.is_empty() {
                all.clips[at].folder =
                    all.clips.iter().find(|c| other(c)).map_or_else(String::new, |c| c.folder.clone());
            }
            all.clips.retain(|c| !other(c));
            let trimmed = all.trim(UNLIMITED, self.room) > 0;
            // older than those that fill the room, the one edited would be what goes
            match (all.clips.iter().any(|c| c.id == id), trimmed) {
                (false, _) => ("full", false),
                (true, false) => ("saved", true),
                (true, true) => ("trimmed", true),
            }
        })
    }

    /// One of 最近, or with no id all of it.
    pub fn delete(&self, id: Option<i64>) -> io::Result<ClipUndo> {
        self.change(|all| {
            let goes = |c: &Clip| !c.favorite && id.is_none_or(|id| c.id == id);
            let (gone, left): (Vec<Clip>, _) = std::mem::take(&mut all.clips).into_iter().partition(goes);
            all.clips = left;
            let any = !gone.is_empty();
            (ClipUndo { clips: gone, moved_at: None }, any)
        })
    }

    /// Those copied or made favourites again meanwhile stay as they are; one whose folder is gone is in none. False where the
    /// favourites have no room for one.
    pub fn undo(&self, undo: ClipUndo) -> io::Result<bool> {
        self.change(|all| {
            let (mut any, mut room) = (false, true);
            for mut was in undo.clips {
                if was.id < all.cleared || all.find(was.favorite, &was.text, was.sensitive).is_some() {
                    continue;
                }
                if was.favorite && !all.fits(was.text.len(), None, self.room) {
                    room = false;
                    continue;
                }
                // copied since, it stays in 最近 and the favourite comes back beside it
                all.clips.retain(|c| c.favorite || Some(c.time) != undo.moved_at || !c.same(&was));
                if !all.folders.contains(&was.folder) {
                    was.folder.clear();
                }
                let taken = all.clips.iter().any(|c| c.id == was.id);
                if taken {
                    all.insert(was);
                } else {
                    all.clips.push(was);
                }
                any = true;
            }
            (room, any)
        })
    }

    /// The favourites and their folders too; a file that does not read as well, which nothing else writes over. No id is given twice, as
    /// an editor may still be open on one that is gone: those of a file that does not read are below the time.
    pub fn clear(&self, now: i64) -> io::Result<()> {
        self.kept.locked(|kept| {
            // one on: each clearing is told from the last (ClipFolderUndo)
            let next = Self::all(kept).map_or(now, |all| all.next + 1);
            // no file is renamed over a directory
            if kept.path(FILE).is_dir() {
                gone(&kept.path(FILE))?;
            }
            kept.replace(FILE, &serde_json::to_vec(&All { next, cleared: next, ..All::default() })?)?;
            // else a restore's would come back at the next read, as they do where the process dies here; not before, for a
            // clear that fails to have cleared nothing
            [UNDONE, TO_MERGE, UNREAD].iter().try_for_each(|name| gone(&kept.path(name)).map(|_| ()))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(c: &Clips, favorite: bool) -> Vec<String> {
        c.list(favorite).unwrap().into_iter().map(|c| c.text).collect()
    }

    fn of(dir: &tempfile::TempDir, recent: &[&str]) -> Clips {
        let c = Clips::new(dir.path().to_str().unwrap());
        for (i, t) in recent.iter().enumerate() {
            assert!(c.add(t.to_string(), i as i64, UNLIMITED).unwrap());
        }
        c
    }

    fn id(c: &Clips, favorite: bool, text: &str) -> i64 {
        c.list(favorite).unwrap().into_iter().find(|c| c.text == text).unwrap().id
    }

    #[test]
    fn a_copy_taken_tells_the_id_it_is_first_with() {
        let dir = tempfile::tempdir().unwrap();
        let c = of(&dir, &["a", "b"]);
        let first = || c.list(false).unwrap()[0].id;
        let new = c.take("c".into(), false, 9, 2).unwrap();
        assert_eq!(new, Some(first()));
        let again = c.take("b".into(), false, 10, 2).unwrap();
        assert_eq!(again, Some(first()));
        assert_ne!(new, again);
        assert_eq!(None, c.take(" ".into(), false, 11, 2).unwrap());
    }

    #[test]
    fn a_copy_is_first_once_and_the_oldest_go_past_the_limit() {
        let dir = tempfile::tempdir().unwrap();
        let c = of(&dir, &["a", "b", "c"]);
        // the clock went back
        assert!(c.add("a".into(), -5, 2).unwrap());
        assert_eq!(texts(&c, false), ["a", "c"]);
        for (text, limit) in [("  \n", 9), ("x", 0), (&"x".repeat(MAX_TEXT + 1), 9)] {
            assert!(!c.add(text.into(), 9, limit).unwrap());
        }
        assert_eq!((c.trim(1).unwrap(), texts(&c, false)), (1, vec!["a".to_string()]));
    }

    #[test]
    fn favorites_are_copies_past_the_limit_and_the_clearing_of_recent() {
        let dir = tempfile::tempdir().unwrap();
        let c = of(&dir, &["a", "b"]);
        let (a, b) = (id(&c, false, "a"), id(&c, false, "b"));
        assert_eq!(
            [c.favorite(a, 1), c.favorite(b, 1), c.favorite(a, 1)].map(Result::unwrap),
            ["added", "added", "already"]
        );
        assert_eq!(c.favorite(99, 1).unwrap(), "gone");
        c.move_first(id(&c, true, "a"), 0).unwrap();
        assert_eq!(texts(&c, true), ["a", "b"]);
        let undo = c.delete(None).unwrap();
        c.trim(0).unwrap();
        assert_eq!((texts(&c, false).len(), texts(&c, true).len()), (0, 2));
        c.add("b".into(), 50, 9).unwrap();
        c.undo(undo).unwrap();
        assert_eq!(texts(&c, false), ["b", "a"]);
    }

    #[test]
    fn a_favorite_given_up_goes_where_android_puts_it_and_comes_back() {
        let dir = tempfile::tempdir().unwrap();
        let c = of(&dir, &["a"]);
        c.favorite(id(&c, false, "a"), 1).unwrap();
        let fav = id(&c, true, "a");
        let merged = c.unfavorite(fav, 5, true).unwrap().unwrap();
        assert_eq!((merged.said.as_str(), texts(&c, true).len()), ("merged", 0));
        c.undo(merged.undo).unwrap();
        c.delete(None).unwrap();
        let moved = c.unfavorite(fav, 5, true).unwrap().unwrap();
        assert_eq!((moved.said.as_str(), texts(&c, false)), ("moved", vec!["a".to_string()]));
        c.undo(moved.undo).unwrap();
        assert_eq!((texts(&c, false).len(), texts(&c, true)), (0, vec!["a".to_string()]));
        // copied again before the undo: kept in both
        let moved = c.unfavorite(fav, 6, true).unwrap().unwrap();
        c.add("a".into(), 70, 9).unwrap();
        c.undo(moved.undo).unwrap();
        assert_eq!((texts(&c, false).len(), texts(&c, true).len()), (1, 1));
        c.delete(None).unwrap();
        let dropped = c.unfavorite(id(&c, true, "a"), 8, false).unwrap().unwrap();
        assert_eq!((dropped.said.as_str(), texts(&c, false).len()), ("dropped", 0));
        assert_eq!(c.unfavorite(fav, 8, true).unwrap(), None);
    }

    #[test]
    fn an_id_cleared_is_never_anothers() {
        let dir = tempfile::tempdir().unwrap();
        let c = of(&dir, &["a", "b"]);
        let gone = [id(&c, false, "a"), id(&c, false, "b")];
        c.clear(0).unwrap();
        c.add("c".into(), 1, 9).unwrap();
        assert!(!gone.contains(&id(&c, false, "c")));
        assert!(gone.iter().all(|&id| c.set_text(id, "a".into()).unwrap() == "gone"));
        assert_eq!(texts(&c, false), ["c"]);
    }

    // @Uat("TB-448")
    #[test]
    fn one_edited_into_another_is_once_on_its_page() {
        let dir = tempfile::tempdir().unwrap();
        let c = of(&dir, &["a", "b"]);
        c.favorite(id(&c, false, "a"), 1).unwrap();
        assert_eq!(c.set_text(id(&c, false, "b"), "a".into()).unwrap(), "saved");
        assert_eq!((texts(&c, false), texts(&c, true)), (vec!["a".to_string()], vec!["a".to_string()]));
    }

    #[test]
    fn an_undo_leaves_what_was_edited_since() {
        let dir = tempfile::tempdir().unwrap();
        let c = of(&dir, &["a"]);
        c.favorite(id(&c, false, "a"), 1).unwrap();
        c.delete(None).unwrap();
        let moved = c.unfavorite(id(&c, true, "a"), 5, true).unwrap().unwrap();
        c.set_text(id(&c, false, "a"), "改".into()).unwrap();
        c.undo(moved.undo).unwrap();
        assert_eq!((texts(&c, false), texts(&c, true)), (vec!["改".to_string()], vec!["a".to_string()]));
    }

    #[test]
    fn the_oldest_go_past_the_room_and_favorites_never() {
        let dir = tempfile::tempdir().unwrap();
        let c = Clips::within(dir.path().to_str().unwrap(), 10);
        for (i, t) in ["aaaa", "bbbb", "cccc"].into_iter().enumerate() {
            c.add(t.into(), i as i64, UNLIMITED).unwrap();
        }
        assert_eq!(texts(&c, false), ["cccc", "bbbb"]);
        assert_eq!(c.favorite(id(&c, false, "bbbb"), 1).unwrap(), "added");
        c.add("a text past the room".into(), 9, UNLIMITED).unwrap();
        assert_eq!((texts(&c, false).len(), texts(&c, true)), (1, vec!["bbbb".to_string()]));
        assert_eq!(c.favorite(id(&c, false, "a text past the room"), 1).unwrap(), "full");
    }

    #[test]
    fn the_kinds_are_the_pages_own() {
        let dir = tempfile::tempdir().unwrap();
        let c = of(&dir, &["https://example.com", "张三 13800000001 小熊路18号"]);
        let told = c.kinds(false, true).unwrap();
        assert_eq!((told.ids.len(), told.offered), (2, 7));
        let by = |text: &str| told.kinds[told.ids.iter().position(|i| *i == id(&c, false, text)).unwrap()];
        assert_eq!((by("https://example.com"), by("张三 13800000001 小熊路18号")), (2, 5));
        assert_eq!(c.kinds(true, true).unwrap(), ClipKinds::default());
    }

    #[test]
    fn a_card_is_the_excerpt_not_the_text() {
        let dir = tempfile::tempdir().unwrap();
        let long = "长".repeat(MAX_TEXT);
        let c = of(&dir, &["a", &long]);
        let cards = c.cards(false, true).unwrap();
        assert!(cards[0].shown.chars().count() <= EXCERPT_CHARS + 1, "{}", cards[0].shown.len());
        assert_eq!((cards[0].id, cards[1].shown.as_str()), (id(&c, false, &long), "a"));
        assert_eq!(c.get(cards[0].id).unwrap().unwrap().text, long);
    }

    // the other process adds while this one does: without the lock over both the reading and the writing one is lost
    #[test]
    fn two_at_once_lose_none() {
        let dir = tempfile::tempdir().unwrap();
        std::thread::scope(|s| {
            for who in ["a", "b"] {
                let c = of(&dir, &[]);
                s.spawn(move || {
                    for i in 0..100 {
                        // a busy machine may hold the lock past the wait
                        while c
                            .add(format!("{who}{i}"), i, UNLIMITED)
                            .map_err(|e| assert_eq!(e.kind(), ErrorKind::WouldBlock))
                            .is_err()
                        {}
                    }
                });
            }
        });
        let all = of(&dir, &[]).list(false).unwrap();
        let ids: std::collections::HashSet<i64> = all.iter().map(|c| c.id).collect();
        assert_eq!((all.len(), ids.len()), (200, 200));
    }

    #[test]
    fn nothing_is_written_while_the_lock_is_anothers() {
        let dir = tempfile::tempdir().unwrap();
        let c = of(&dir, &["a"]);
        let busy = Kept::new(dir.path().into()).locked(|_| Ok(c.add("b".into(), 1, 9).is_err() && c.clear(1).is_err()));
        assert!(busy.unwrap());
        assert_eq!(texts(&c, false), ["a"]);
    }

    #[test]
    fn a_write_that_fails_leaves_the_file() {
        let dir = tempfile::tempdir().unwrap();
        let c = of(&dir, &["a"]);
        // in the new file's place, so it cannot be made
        fs::create_dir(dir.path().join(format!("{FILE}.new"))).unwrap();
        assert!(c.add("b".into(), 1, 9).is_err());
        assert_eq!(texts(&c, false), ["a"]);
    }

    #[test]
    fn pasted_ones_move_first_in_their_order() {
        let dir = tempfile::tempdir().unwrap();
        let c = of(&dir, &["a", "b", "c"]);
        c.used(&[id(&c, false, "a"), id(&c, false, "b")], 9).unwrap();
        assert_eq!(texts(&c, false), ["b", "a", "c"]);
        assert_eq!(c.set_text(id(&c, false, "c"), "改".into()).unwrap(), "saved");
        assert_eq!(c.set_text(99, "x".into()).unwrap(), "gone");
        assert_eq!(c.get(id(&c, false, "改")).unwrap().unwrap().text, "改");
    }

    #[test]
    fn a_file_that_does_not_read_is_left_till_the_user_clears_it() {
        let dir = tempfile::tempdir().unwrap();
        let c = of(&dir, &["a"]);
        for bad in ["{\"v\":1,\"clips\":[", "{\"v\":2,\"next\":1,\"clips\":[]}"] {
            fs::write(dir.path().join(FILE), bad).unwrap();
            assert!(c.add("b".into(), 1, 9).is_err() && c.delete(None).is_err() && c.list(false).is_err());
            assert_eq!(fs::read_to_string(dir.path().join(FILE)).unwrap(), bad);
        }
        c.clear(5000).unwrap();
        assert!(texts(&c, false).is_empty());
        c.add("b".into(), 1, 9).unwrap();
        assert_eq!(id(&c, false, "b"), 5000);
    }

    #[test]
    fn no_way_in_takes_the_favourites_past_the_room() {
        let dir = tempfile::tempdir().unwrap();
        let c = Clips::within(dir.path().to_str().unwrap(), 10);
        for t in ["aaaa", "bbbb"] {
            c.add(t.into(), 1, UNLIMITED).unwrap();
            c.favorite(id(&c, false, t), 1).unwrap();
        }
        c.delete(None).unwrap();
        let (a, b) = (id(&c, true, "aaaa"), id(&c, true, "bbbb"));
        assert_eq!((c.set_text(a, "a".repeat(7)).unwrap(), texts(&c, true).len()), ("full", 2));
        assert_eq!(c.set_text(a, "a".repeat(6)).unwrap(), "saved");
        let gone = c.unfavorite(b, 2, false).unwrap().unwrap();
        c.set_text(a, "a".repeat(10)).unwrap();
        assert!(!c.undo(gone.undo).unwrap());
        assert_eq!(texts(&c, true), ["a".repeat(10)]);
    }

    #[test]
    fn a_recent_one_edited_takes_the_oldest_ones_room_never_its_own() {
        let dir = tempfile::tempdir().unwrap();
        let c = Clips::within(dir.path().to_str().unwrap(), 10);
        for t in ["old", "mid", "new"] {
            c.add(t.into(), 1, UNLIMITED).unwrap();
        }
        assert_eq!(c.set_text(id(&c, false, "new"), "newer".into()).unwrap(), "trimmed");
        assert_eq!(texts(&c, false), ["newer", "mid"]);
        assert_eq!(c.set_text(id(&c, false, "mid"), "middle".into()).unwrap(), "full");
        assert_eq!(texts(&c, false), ["newer", "mid"]);
        let mid = id(&c, false, "mid");
        assert_eq!([" ", &"x".repeat(MAX_TEXT + 1)].map(|t| c.set_text(mid, t.into()).unwrap()), ["blank", "long"]);
    }

    #[test]
    fn an_undo_brings_back_nothing_from_before_a_clearing() {
        let dir = tempfile::tempdir().unwrap();
        let c = of(&dir, &["a", "b"]);
        let undo = c.delete(Some(id(&c, false, "a"))).unwrap();
        c.clear(9).unwrap();
        c.undo(undo).unwrap();
        assert!(texts(&c, false).is_empty());
        c.add("c".into(), 10, 9).unwrap();
        let undo = c.delete(None).unwrap();
        c.undo(undo).unwrap();
        assert_eq!(texts(&c, false), ["c"]);
    }

    #[test]
    fn a_restores_favourites_join_the_phones_once_and_not_after_a_clear() {
        let dir = tempfile::TempDir::new().unwrap();
        let mut c = of(&dir, &["recent", "here"]);
        // as HarmonyOS reads
        c.kept = c.kept.with_locked_reads(true);
        c.favorite(id(&c, false, "here"), 5).unwrap();
        let long = "长".repeat(MAX_TEXT + 1);
        let restored = format!(
            r#"{{"v":1,"items":[{{"text":"new","time":9}},{{"text":"old","time":1}},{{"text":"here","time":3}},{{"text":"{long}","time":4}}]}}"#
        );
        let put = |text: &str| fs::write(dir.path().join(TO_MERGE), text).unwrap();
        put(&restored);
        // as the panel reads them
        let cards: Vec<String> = c.cards(true, true).unwrap().into_iter().map(|c| c.shown).collect();
        assert_eq!(cards, ["new", "old", "here"]);
        assert_eq!(texts(&c, false), ["here", "recent"]);
        put(&restored);
        assert_eq!(texts(&c, true), ["new", "old", "here"]);
        // told of both restores together
        assert_eq!((c.left_out().unwrap(), c.left_out().unwrap()), (2, 0));
        put(&restored);
        c.clear(9).unwrap();
        assert!(texts(&c, true).is_empty());
        // the phone's do not read: both stay
        put(&restored);
        fs::write(dir.path().join(FILE), "{").unwrap();
        assert!(c.list(true).is_err() && dir.path().join(TO_MERGE).exists());
    }

    // @Uat("PR-152")
    #[test]
    fn a_restores_favourites_that_do_not_read_are_told_once_and_the_clips_stay_shown() {
        let dir = tempfile::TempDir::new().unwrap();
        let mut c = of(&dir, &["here"]);
        c.kept = c.kept.with_locked_reads(true);
        c.favorite(id(&c, false, "here"), 5).unwrap();
        let waits = dir.path().join(TO_MERGE);
        for broken in ["{", r#"{"v":2,"items":[]}"#, ""] {
            if broken.is_empty() { fs::create_dir_all(waits.join("in")) } else { fs::write(&waits, broken) }.unwrap();
            assert_eq!(texts(&c, true), ["here"], "{broken}");
            c.take_in().unwrap();
            assert!(c.for_backup().is_ok() && !c.restored());
            assert_eq!((c.lost(), c.lost()), (true, false), "{broken}");
        }
    }

    // @Uat("PR-152")
    #[test]
    fn an_undos_favourites_wait_for_the_clips_to_read_and_no_later_restore_takes_them() {
        let dir = tempfile::TempDir::new().unwrap();
        let mut c = of(&dir, &["here"]);
        c.kept = c.kept.with_locked_reads(true);
        let whole = fs::read(dir.path().join(FILE)).unwrap();
        let put = |text: &str| {
            fs::write(dir.path().join(TO_MERGE), format!(r#"{{"v":1,"items":[{{"text":"{text}","time":1}}]}}"#))
                .unwrap();
        };
        c.keep_restored().unwrap();
        assert!(!c.restored());
        fs::write(dir.path().join(FILE), "{").unwrap();
        put("one");
        c.keep_restored().unwrap();
        // the undo of the restore's own file
        assert!(c.restored() && !dir.path().join(TO_MERGE).exists());
        // a second while they wait would take the place of the first
        put("two");
        assert_eq!(c.keep_restored().map_err(|e| Trouble::of(&e)), Err(Some(Trouble::Unread)));
        fs::write(dir.path().join(FILE), whole).unwrap();
        c.keep_restored().unwrap();
        assert_eq!((texts(&c, true), c.restored()), (vec!["two".to_string(), "one".into()], false));
        put("three");
        c.keep_restored().unwrap();
        c.clear(9).unwrap();
        assert!(texts(&c, true).is_empty() && !c.restored());
    }

    // @Uat("PR-152")
    #[test]
    fn a_full_disk_keeps_a_restores_favourites_waiting_and_the_clips_shown() {
        use crate::files::FULL;
        let dir = tempfile::TempDir::new().unwrap();
        let mut c = of(&dir, &["here"]);
        c.kept = c.kept.with_locked_reads(true);
        c.favorite(id(&c, false, "here"), 5).unwrap();
        fs::write(dir.path().join(TO_MERGE), r#"{"v":1,"items":[{"text":"back","time":9}]}"#).unwrap();
        let why = |e: io::Error| Trouble::of(&e);
        FULL.set(true);
        assert_eq!(texts(&c, true), ["here"]);
        assert_eq!(c.take_in().map_err(why), Err(Some(Trouble::Full)));
        assert_eq!(c.for_backup().map_err(why), Err(Some(Trouble::Full)), "a backup would lack them, unsaid");
        assert!(c.clear(9).is_err() && c.restored(), "a clear that fails has cleared nothing");
        FULL.set(false);
        assert_eq!(texts(&c, true), ["back", "here"]);
        // only what does not read is told so
        for broken in ["{", r#"{"v":9,"next":1,"clips":[]}"#] {
            fs::write(dir.path().join(FILE), broken).unwrap();
            assert_eq!(c.take_in().map_err(why), Err(Some(Trouble::Unread)));
        }
        fs::remove_file(dir.path().join(FILE)).unwrap();
        fs::create_dir(dir.path().join(FILE)).unwrap();
        assert_eq!(c.page(true, true).map_err(why), Err(Some(Trouble::Unread)));
        c.clear(1).unwrap();
        assert!(texts(&c, true).is_empty(), "the clear it is told to try is a way out");
        // one the system does not give may be whole: a name that leads round to itself
        #[cfg(unix)]
        {
            fs::remove_file(dir.path().join(FILE)).unwrap();
            std::os::unix::fs::symlink(FILE, dir.path().join(FILE)).unwrap();
            assert_eq!(c.page(true, true).map_err(why), Err(None));
        }
    }

    // @Uat("PR-99", "TB-401")
    #[test]
    fn a_restored_favourite_is_another_than_a_marked_one_of_its_text() {
        let dir = tempfile::TempDir::new().unwrap();
        let mut c = of(&dir, &[]);
        c.kept = c.kept.with_locked_reads(true);
        c.take("same".into(), true, 1, UNLIMITED).unwrap();
        c.favorite(id(&c, false, "same"), 2).unwrap();
        fs::write(dir.path().join(TO_MERGE), r#"{"v":1,"items":[{"text":"same","time":1}]}"#).unwrap();
        let marks: Vec<bool> = c.cards(true, false).unwrap().iter().map(|c| c.sensitive).collect();
        assert_eq!(marks, [false, true]);
        assert_eq!(c.left_out().unwrap(), 0);
    }

    #[test]
    fn restored_favourites_past_the_room_are_left_out_the_oldest_first() {
        let dir = tempfile::tempdir().unwrap();
        let c = Clips::within(dir.path().to_str().unwrap(), 10);
        c.add("zz".into(), 0, UNLIMITED).unwrap();
        c.add("mine".into(), 1, UNLIMITED).unwrap();
        c.favorite(id(&c, false, "mine"), 1).unwrap();
        let items = r#"{"v":1,"items":[{"text":"aaa","time":1},{"text":"b","time":2},{"text":"cccc","time":3},{"text":"d","time":4}]}"#;
        fs::write(dir.path().join(TO_MERGE), items).unwrap();
        c.take_in().unwrap();
        assert_eq!(texts(&c, true), ["d", "cccc", "b", "mine"]);
        // the older of 最近 make room, as a copy's would
        assert_eq!(texts(&c, false), ["mine"]);
        assert_eq!((c.left_out().unwrap(), c.left_out().unwrap()), (1, 0));
    }

    #[test]
    fn a_read_takes_a_restores_favourites_in_only_where_it_takes_the_lock() {
        for locked_reads in [false, true] {
            let dir = tempfile::tempdir().unwrap();
            let mut c = of(&dir, &["a"]);
            c.kept = c.kept.with_locked_reads(locked_reads);
            fs::write(dir.path().join(TO_MERGE), r#"{"v":1,"items":[{"text":"back","time":1}]}"#).unwrap();
            // the other process is writing
            let read =
                c.kept.locked(|_| Ok(c.cards(true, true).map(|cards| cards.len()).map_err(|e| e.kind()))).unwrap();
            assert_eq!(read, if locked_reads { Err(ErrorKind::WouldBlock) } else { Ok(0) });
            assert!(dir.path().join(TO_MERGE).exists());
            if !locked_reads {
                // iOS: a change alone takes them in, the process kept from suspension
                assert!(texts(&c, true).is_empty() && dir.path().join(TO_MERGE).exists());
                c.take_in().unwrap();
            }
            let other = c.clone();
            let writer = std::thread::spawn(move || {
                for i in 0..20 {
                    other.add(format!("b{i}"), i, UNLIMITED).unwrap();
                }
            });
            assert_eq!(texts(&c, true), ["back"]);
            writer.join().unwrap();
            assert_eq!((texts(&c, true).len(), texts(&c, false).len()), (1, 21), "both processes' stay");
        }
    }

    // @Uat("TB-83")
    #[test]
    fn a_marked_copy_is_dots_of_no_kind_and_another_than_the_same_unmarked() {
        let dir = tempfile::tempdir().unwrap();
        let c = of(&dir, &["13800138000"]);
        let secret = c.take("13800138000".into(), true, 5, UNLIMITED).unwrap().unwrap();
        let again = c.take("13800138000".into(), true, 6, UNLIMITED).unwrap().unwrap();
        assert_eq!(secret, again, "once each");
        let cards = c.cards(false, true).unwrap();
        let shown: Vec<_> = cards.iter().map(|c| (c.shown.as_str(), c.sensitive, c.masked)).collect();
        assert_eq!(shown, [("•".repeat(11).as_str(), true, true), ("13800138000", false, false)]);
        assert_eq!(c.cards(false, false).unwrap()[0].shown, "13800138000", "隐藏敏感信息 off");
        assert!(!c.cards(false, false).unwrap()[0].masked);
        assert_eq!(c.kinds(false, true).unwrap().kinds, [0, 1]);
        assert_eq!(c.kinds(false, false).unwrap().kinds, [1, 1]);
        // the mark is in the file, and an unmarked clip's record is as it was
        let kept = Clips::new(dir.path().to_str().unwrap());
        assert!(kept.get(secret).unwrap().unwrap().sensitive);
        assert_eq!(std::fs::read_to_string(dir.path().join(FILE)).unwrap().matches("sensitive").count(), 1);
    }

    // @Uat("TB-401")
    #[test]
    fn a_marked_ones_favourite_and_its_undo_stay_marked() {
        let dir = tempfile::tempdir().unwrap();
        let c = of(&dir, &["a"]);
        let plain = id(&c, false, "a");
        let secret = c.take("a".into(), true, 5, UNLIMITED).unwrap().unwrap();
        assert_eq!((c.favorite(secret, 6).unwrap(), c.favorite(secret, 6).unwrap()), ("sensitive", "already"));
        assert_eq!(c.favorite(plain, 7).unwrap(), "added");
        let marks = |favorite| c.list(favorite).unwrap().iter().map(|c| c.sensitive).collect::<Vec<_>>();
        assert_eq!((marks(true), marks(false)), (vec![false, true], vec![true, false]));
        let starred = c.list(true).unwrap()[1].id;
        let undo = c.unfavorite(starred, 8, true).unwrap().unwrap().undo;
        assert_eq!(marks(true), [false], "the unmarked one's star is its own");
        assert!(c.undo(undo).unwrap());
        assert_eq!(marks(true), [false, true]);
        let gone = c.delete(None).unwrap();
        c.undo(gone).unwrap();
        assert_eq!(marks(false), [true, false]);
        assert_eq!(c.set_text(secret, "b".into()).unwrap(), "saved");
        assert!(c.get(secret).unwrap().unwrap().sensitive);
    }

    fn in_folder(c: &Clips, folder: &str) -> Vec<String> {
        c.list(true).unwrap().into_iter().filter(|c| c.folder == folder).map(|c| c.text).collect()
    }

    fn said(done: io::Result<ClipFolderSaid>) -> String {
        done.unwrap().said
    }

    // @Uat("TB-435", "TB-436", "TB-437")
    #[test]
    fn one_is_kept_into_a_folder_and_moves_to_another() {
        let dir = tempfile::tempdir().unwrap();
        let c = of(&dir, &["a", "b", "c"]);
        let [a, b, third] = ["a", "b", "c"].map(|t| id(&c, false, t));
        assert_eq!(
            c.new_folder(" 工作\n", Some(a), 1).unwrap(),
            ClipFolderSaid { said: "added".into(), name: "工作".into() }
        );
        assert_eq!((said(c.new_folder("家", None, 1)), c.favorite_to(b, "工作", 2).unwrap()), ("made".into(), "added"));
        assert_eq!(
            (c.folders().unwrap(), in_folder(&c, "工作")),
            (vec!["工作".into(), "家".into()], vec!["b".into(), "a".into()])
        );
        // one of 最近 that is a favourite, as a search's menu has it
        assert_eq!(["家", "家", "", ""].map(|f| c.set_folder(a, f).unwrap()), ["moved", "already", "out", "already"]);
        assert_eq!((c.favorite_to(a, "家", 3).unwrap(), c.favorite_to(a, "家", 3).unwrap()), ("moved", "already"));
        assert_eq!((texts(&c, true), in_folder(&c, "家")), (vec!["b".to_string(), "a".into()], vec!["a".to_string()]));
        // 收藏 alone leaves it where it is, and is in none
        assert_eq!((c.favorite(a, 4).unwrap(), c.favorite(third, 4).unwrap()), ("already", "added"));
        assert_eq!((in_folder(&c, "家").len(), in_folder(&c, "")), (1, vec!["c".to_string()]));
        // the folder is made though the clip went as its name was typed
        assert_eq!((said(c.new_folder("书", Some(99), 5)), c.set_folder(99, "家").unwrap()), ("gone".into(), "gone"));
        assert_eq!((c.set_folder(third, " 书\u{200b}").unwrap(), c.folders().unwrap().len()), ("moved", 3));
        let page = c.page(true, true).unwrap();
        let (all, folders) = c.for_backup().unwrap();
        assert_eq!((all, folders), (c.list(true).unwrap(), c.folders().unwrap()));
        assert_eq!((page.cards[0].folder.as_str(), page.folders), ("书", c.folders().unwrap()));
        assert!(c.page(false, true).unwrap().cards.iter().all(|c| c.folder.is_empty()));
    }

    // renamed or deleted by the other process with the menu open
    #[test]
    fn a_folder_that_is_not_there_is_not_made_again() {
        let dir = tempfile::tempdir().unwrap();
        let c = of(&dir, &["a", "b"]);
        let [a, b] = ["a", "b"].map(|t| id(&c, false, t));
        c.new_folder("书", Some(a), 1).unwrap();
        c.new_folder("旧", None, 1).unwrap();
        c.rename_folder("旧", "新").unwrap();
        for name in ["旧", "未分类", "全部", " x\n", "\u{200b}"] {
            let did = (
                c.set_folder(a, name).unwrap(),
                c.favorite_to(a, name, 2).unwrap(),
                c.favorite_to(b, name, 2).unwrap(),
            );
            assert_eq!(did, ("no_folder", "no_folder", "no_folder"), "{name:?}");
        }
        assert_eq!((c.set_folder(99, "旧").unwrap(), c.favorite_to(99, "旧", 2).unwrap()), ("gone", "gone"));
        assert_eq!(
            (c.folders().unwrap(), in_folder(&c, "书")),
            (vec!["书".into(), "新".into()], vec!["a".to_string()])
        );
        assert_eq!(texts(&c, true).len(), 1);
    }

    #[test]
    fn a_menu_open_on_one_given_up_meanwhile_makes_it_no_favourite_again() {
        let dir = tempfile::tempdir().unwrap();
        let c = of(&dir, &["a"]);
        c.new_folder("x", Some(id(&c, false, "a")), 1).unwrap();
        c.delete(None).unwrap();
        let was = id(&c, true, "a");
        let undo = c.unfavorite(was, 2, true).unwrap().unwrap().undo;
        assert_eq!((c.set_folder(was, "x").unwrap(), c.favorite_to(was, "x", 3).unwrap()), ("gone", "gone"));
        assert_eq!(said(c.new_folder("y", Some(was), 3)), "gone");
        assert_eq!((texts(&c, true).len(), texts(&c, false).len()), (0, 1));
        assert!(c.undo(undo).unwrap());
        assert_eq!((id(&c, true, "a"), in_folder(&c, "x").len(), texts(&c, false).len()), (was, 1, 0));
    }

    // @Uat("TB-436", "TB-438")
    #[test]
    fn a_folder_has_a_name_of_its_own() {
        let dir = tempfile::tempdir().unwrap();
        let c = of(&dir, &["a"]);
        let a = id(&c, false, "a");
        for (name, why) in
            [("链接", "reserved"), ("ALL", "reserved"), (" \n", "invalid"), (&"字".repeat(21), "invalid")]
        {
            assert_eq!(said(c.new_folder(name, Some(a), 1)), why, "{name}");
        }
        assert!(c.folders().unwrap().is_empty() && texts(&c, true).is_empty());
        assert_eq!(said(c.new_folder("Work", None, 1)), "made");
        assert_eq!([said(c.new_folder("Work", Some(a), 1)), said(c.new_folder("work", None, 1))], ["there", "made"]);
        assert!(texts(&c, true).is_empty());
        c.favorite_to(a, "Work", 1).unwrap();
        assert_eq!(
            ["work", "Work", "未分类", " 活 "].map(|n| said(c.rename_folder("Work", n))),
            ["there", "renamed", "reserved", "renamed"]
        );
        assert_eq!(
            (c.folders().unwrap(), in_folder(&c, "活")),
            (vec!["活".into(), "work".into()], vec!["a".to_string()])
        );
        assert_eq!(said(c.rename_folder("Work", "x")), "gone");
        assert_eq!((c.move_folder("活", 1).unwrap(), c.move_folder("活", 1).unwrap()), (true, false));
        assert_eq!(c.folders().unwrap(), ["work", "活"]);
    }

    // @Uat("TB-438")
    #[test]
    fn a_deleted_folders_favourites_stay_and_go_back_with_it() {
        let dir = tempfile::tempdir().unwrap();
        let c = of(&dir, &["a", "b"]);
        for name in ["x", "y", "z"] {
            c.new_folder(name, None, 1).unwrap();
        }
        let ids = ["a", "b"].map(|t| {
            c.favorite_to(id(&c, false, t), "y", 1).unwrap();
            id(&c, true, t)
        });
        let undo = c.delete_folder("y").unwrap().unwrap();
        assert_eq!((c.folders().unwrap(), in_folder(&c, "").len()), (vec!["x".to_string(), "z".into()], 2));
        assert_eq!(c.delete_folder("y").unwrap(), None);
        c.set_folder(ids[0], "x").unwrap();
        assert!(c.undo_folder(undo).unwrap());
        assert_eq!(c.folders().unwrap(), ["x", "y", "z"]);
        assert_eq!((in_folder(&c, "x"), in_folder(&c, "y")), (vec!["a".to_string()], vec!["b".to_string()]));
        // a clearing takes the names, and no undo from before it brings one back
        let undo = c.delete_folder("y").unwrap().unwrap();
        c.clear(9).unwrap();
        assert!(!c.undo_folder(undo).unwrap());
        assert!(c.folders().unwrap().is_empty());
        c.new_folder("own", None, 1).unwrap();
        let undo = c.delete_folder("own").unwrap().unwrap();
        c.clear(9).unwrap();
        c.undo_folder(undo).unwrap();
        assert!(c.folders().unwrap().is_empty(), "nothing copied between the two clearings");
    }

    // @Uat("TB-437")
    #[test]
    fn a_favourite_given_up_leaves_its_folder_and_its_undo_goes_back_to_it() {
        let dir = tempfile::tempdir().unwrap();
        let c = of(&dir, &["a"]);
        c.new_folder("x", Some(id(&c, false, "a")), 1).unwrap();
        c.delete(None).unwrap();
        let undo = c.unfavorite(id(&c, true, "a"), 2, true).unwrap().unwrap().undo;
        assert_eq!(c.list(false).unwrap()[0].folder, "");
        c.undo(undo.clone()).unwrap();
        assert_eq!(in_folder(&c, "x"), ["a"]);
        c.unfavorite(id(&c, true, "a"), 2, true).unwrap();
        c.delete_folder("x").unwrap();
        c.undo(undo).unwrap();
        assert_eq!(in_folder(&c, ""), ["a"]);
    }

    // @Uat("TB-437")
    #[test]
    fn two_edited_into_one_are_in_the_folder_either_had() {
        let dir = tempfile::tempdir().unwrap();
        let c = of(&dir, &["a", "b", "c"]);
        c.favorite(id(&c, false, "a"), 1).unwrap();
        for (t, folder) in [("b", "x"), ("c", "y")] {
            c.new_folder(folder, Some(id(&c, false, t)), 1).unwrap();
        }
        c.set_text(id(&c, true, "a"), "b".into()).unwrap();
        assert_eq!(in_folder(&c, "x"), ["b"]);
        c.set_text(id(&c, true, "b"), "c".into()).unwrap();
        assert_eq!((texts(&c, true), in_folder(&c, "x")), (vec!["c".to_string()], vec!["c".to_string()]));
    }

    // @Uat("PR-150", "PR-151")
    #[test]
    fn a_restores_folders_join_the_phones() {
        let dir = tempfile::tempdir().unwrap();
        let mut c = of(&dir, &["mine", "loose", "secret"]);
        c.kept = c.kept.with_locked_reads(true);
        c.new_folder("工作", Some(id(&c, false, "mine")), 1).unwrap();
        c.favorite(id(&c, false, "loose"), 2).unwrap();
        let secret = c.take("loose".into(), true, 3, UNLIMITED).unwrap().unwrap();
        c.favorite(secret, 3).unwrap();
        let put = |text: &str| fs::write(dir.path().join(TO_MERGE), text).unwrap();
        put(r#"{"v":1,"folders":["空","工作","全部",7],"items":[{"text":"mine","time":1,"folder":"空"},
            {"text":"loose","time":2,"folder":"家"},{"text":"new","time":3,"folder":"工作"},
            {"text":"bad","time":4,"folder":"a very long name past twenty"},{"text":"odd","time":5,"folder":["x"]}]}"#);
        assert_eq!(c.folders().unwrap(), ["工作", "空", "家"]);
        assert_eq!(
            (in_folder(&c, "工作"), in_folder(&c, "家")),
            (vec!["new".to_string(), "mine".into()], vec!["loose".to_string()])
        );
        assert_eq!(in_folder(&c, ""), ["odd", "bad", "loose"], "the marked one of the same text is another");
        // 0.8.0's, and one of folders alone
        put(r#"{"v":1,"items":[{"text":"mine","time":1},{"text":"old","time":2}]}"#);
        assert_eq!((in_folder(&c, "工作").len(), texts(&c, true)[0].as_str()), (2, "old"));
        put(r#"{"v":1,"folders":["书"],"items":[]}"#);
        assert_eq!((c.folders().unwrap().len(), texts(&c, true).len()), (4, 7));
        put(r#"{"v":1,"folders":{"a":1},"items":[{"text":"last","time":1}]}"#);
        assert_eq!((texts(&c, true).len(), c.folders().unwrap().len()), (8, 4));
    }

    // @Uat("PR-150")
    #[test]
    fn a_backups_folders_that_do_not_read_cost_no_favourite() {
        let deep = "[".repeat(200) + &"]".repeat(200);
        let one = r#"{"text":"a","time":1"#;
        for body in [
            format!(r#"{{"v":1,"folders":["\ud83d"],"items":[{one}}}]}}"#),
            format!(r#"{{"v":1,"folders":["x"],"items":[{one},"folder":"\ud83d"}}]}}"#),
            format!(r#"{{"v":1,"folders":["x"],"folders":["y"],"items":[{one}}}]}}"#),
            format!(r#"{{"v":1,"items":[{one},"folder":"x","folder":"y"}}]}}"#),
            format!(r#"{{"v":1,"folders":{deep},"items":[{one}}}]}}"#),
            format!(r#"{{"v":1,"items":[{one},"folder":{deep}}}]}}"#),
        ] {
            let dir = tempfile::tempdir().unwrap();
            let c = of(&dir, &["b"]);
            c.new_folder("mine", Some(id(&c, false, "b")), 1).unwrap();
            fs::write(dir.path().join(TO_MERGE), &body).unwrap();
            c.take_in().unwrap();
            assert_eq!(
                (texts(&c, true), in_folder(&c, "mine")),
                (vec!["a".into(), "b".into()], vec!["b".to_string()]),
                "{body}"
            );
            assert_eq!(c.folders().unwrap(), ["mine"], "{body}");
        }
    }

    #[test]
    fn a_restore_brings_a_thousand_folders_at_most() {
        let dir = tempfile::tempdir().unwrap();
        let c = of(&dir, &["mine"]);
        c.new_folder("own", None, 1).unwrap();
        c.favorite(id(&c, false, "mine"), 1).unwrap();
        let names: Vec<String> = (0..1500).map(|i| format!("f{i}")).collect();
        let item = |text: &str, folder: &str| serde_json::json!({"text": text, "time": 1, "folder": folder});
        let items = [item("in", "f0"), item("out", "f1400"), item("mine", "f1401")];
        let body = serde_json::json!({"v": 1, "folders": names, "items": items});
        fs::write(dir.path().join(TO_MERGE), body.to_string()).unwrap();
        c.take_in().unwrap();
        let folders = c.folders().unwrap();
        assert_eq!((folders.len(), folders[0].as_str(), folders[999].as_str()), (1000, "own", "f998"));
        assert_eq!((in_folder(&c, "f0"), in_folder(&c, "").len()), (vec!["in".to_string()], 2));
    }

    /// `clips.json` and a restore's favourites as 0.8.0 reads them.
    mod v080 {
        #[derive(serde::Serialize, serde::Deserialize)]
        pub struct Clip {
            pub id: i64,
            pub text: String,
            pub favorite: bool,
            pub time: i64,
            #[serde(default, skip_serializing_if = "std::ops::Not::not")]
            pub sensitive: bool,
        }

        #[derive(serde::Serialize, serde::Deserialize)]
        pub struct All {
            pub v: u32,
            pub next: i64,
            #[serde(default)]
            pub cleared: i64,
            #[serde(default)]
            pub left_out: u32,
            pub clips: Vec<Clip>,
        }
    }

    // @Uat("PR-151")
    #[test]
    fn put_back_to_080_and_up_again_no_clip_is_lost() {
        let dir = tempfile::tempdir().unwrap();
        let c = of(&dir, &["a", "b"]);
        let old = fs::read(dir.path().join(FILE)).unwrap();
        let told: v080::All = serde_json::from_slice(&old).unwrap();
        assert_eq!(serde_json::to_vec(&told).unwrap(), old, "with no folders the file is 0.8.0's own");
        c.new_folder("x", Some(id(&c, false, "a")), 1).unwrap();
        let there: v080::All = serde_json::from_slice(&fs::read(dir.path().join(FILE)).unwrap()).unwrap();
        assert_eq!((there.v, there.clips.len()), (1, 3));
        fs::write(dir.path().join(FILE), serde_json::to_vec(&there).unwrap()).unwrap();
        assert_eq!((in_folder(&c, ""), texts(&c, false).len()), (vec!["a".to_string()], 2));
        assert!(c.folders().unwrap().is_empty());
    }

    // one process keeps while the other makes folders and moves into them
    #[test]
    fn two_at_once_lose_no_folder() {
        let dir = tempfile::tempdir().unwrap();
        let c = of(&dir, &["a"]);
        let a = id(&c, false, "a");
        c.favorite(a, 1).unwrap();
        fn done<T>(mut f: impl FnMut() -> io::Result<T>) {
            // a busy machine may hold the lock past the wait
            while f().map_err(|e| assert_eq!(e.kind(), ErrorKind::WouldBlock)).is_err() {}
        }
        std::thread::scope(|s| {
            for who in ["x", "y"] {
                let c = c.clone();
                s.spawn(move || {
                    for i in 0..40 {
                        let name = format!("{who}{i}");
                        done(|| c.add(name.clone(), i, UNLIMITED));
                        done(|| c.new_folder(&name, None, i));
                        done(|| c.set_folder(a, &name));
                    }
                });
            }
        });
        assert_eq!((c.folders().unwrap().len(), texts(&c, false).len()), (80, 81));
        assert!(["x39", "y39"].contains(&c.list(true).unwrap()[0].folder.as_str()));
    }
}
