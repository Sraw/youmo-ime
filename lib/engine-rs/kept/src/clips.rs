//! The clipboard's history and favourites where the app and the keyboard both have them, by `ClipboardManager.kt`'s
//! rules. Neither HarmonyOS nor iOS tells a keyboard what was copied: a copy is what the user had it read.

use crate::files::Kept;
use serde::{Deserialize, Serialize};
use std::cmp::Reverse;
use std::collections::HashSet;
use std::fs;
use std::io::{self, ErrorKind};
use std::path::PathBuf;
use youmo_board::clipboard_kinds;
use youmo_board::clipboard_pages::{EXCERPT_CHARS, EXCERPT_LINES, Unfavorited, excerpt, unfavorited};

const FILE: &str = "clips.json";
/// A restored backup's `favorites.json`, put here by the restore: the next change takes them in (`mergeKeptFavorites`), and
/// on HarmonyOS the next read too.
pub const TO_MERGE: &str = "favorites-to-merge.json";
const VERSION: u32 = 1;
/// In UTF-16 units: each change writes the whole file.
pub const MAX_TEXT: usize = 100_000;
/// 无上限, as Android's.
pub const UNLIMITED: i32 = i32::MAX;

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
    /// Of the last restore's favourites, how many did not go in, till the app's page is told.
    #[serde(default)]
    left_out: u32,
    clips: Vec<Clip>,
}

#[derive(Deserialize)]
struct Restored {
    v: u32,
    items: Vec<RestoredItem>,
}

#[derive(Deserialize)]
struct RestoredItem {
    text: String,
    time: i64,
}

impl Default for All {
    fn default() -> Self {
        All { v: VERSION, next: 1, cleared: 0, left_out: 0, clips: Vec::new() }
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

    fn insert(&mut self, text: String, favorite: bool, time: i64, sensitive: bool) {
        self.clips.push(Clip { id: self.next, text, favorite, time, sensitive });
        self.next += 1;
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
    /// those too large for what is left of it, or too long for here, left out.
    fn merge(&mut self, restored: &[u8], room: usize) {
        let Ok(Restored { v: 1, mut items }) = serde_json::from_slice(restored) else { return };
        items.sort_by_key(|i| Reverse(i.time));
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
        self.left_out = left_out;
        let first = self.first(true, 0);
        for (i, item) in items.into_iter().rev().enumerate() {
            self.insert(item.text, true, first + i as i64, false);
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
        if let Some(restored) = kept.read(TO_MERGE)? {
            all.merge(&restored, self.room);
            all.trim(UNLIMITED, self.room);
            kept.replace(FILE, &serde_json::to_vec(&all)?)?;
            fs::remove_file(kept.path(TO_MERGE))?;
        }
        Ok(all)
    }

    /// Whether a restore's favourites wait to be taken in, which the next change does, with the lock.
    pub fn restored(&self) -> bool {
        self.kept.path(TO_MERGE).exists()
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
    /// Group's lock must be kept from suspension, which a read is not.
    fn now(&self) -> io::Result<All> {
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

    /// [mask]: 隐藏敏感信息, the sensitive drawn as dots.
    pub fn cards(&self, favorite: bool, mask: bool) -> io::Result<Vec<ClipCard>> {
        let card = |c: &Clip| {
            let masked = mask && c.sensitive;
            // as much as an excerpt looks at
            let text: Vec<u16> = c.text.encode_utf16().take(EXCERPT_LINES * (EXCERPT_CHARS + 1)).collect();
            let shown = String::from_utf16_lossy(&excerpt(&text, masked, EXCERPT_LINES, EXCERPT_CHARS));
            ClipCard { id: c.id, shown, time: c.time, sensitive: c.sensitive, masked }
        };
        Ok(self.now()?.sorted(favorite).into_iter().map(card).collect())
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
                None => {
                    all.insert(text, false, time, sensitive);
                    all.next - 1
                }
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
        self.change(|all| {
            let Some(Clip { text, sensitive, .. }) = all.clips.iter().find(|c| c.id == id).cloned() else {
                return ("gone", false);
            };
            if all.find(true, &text, sensitive).is_some() {
                return ("already", false);
            }
            if !all.fits(text.len(), None, self.room) {
                return ("full", false);
            }
            let time = all.first(true, now);
            all.insert(text, true, time, sensitive);
            (if sensitive { "sensitive" } else { "added" }, true)
        })
    }

    /// Moved to 最近 unless it is there; [keeps] false: 最近 would not keep it, so it is dropped. Not trimmed till the
    /// next copy: that would take what the undo puts back.
    pub fn unfavorite(&self, id: i64, now: i64, keeps: bool) -> io::Result<Option<UnfavoredClip>> {
        self.change(|all| {
            let of = all.clips.iter().find(|c| c.id == id);
            let Some(at) = of.and_then(|o| all.clips.iter().position(|c| c.favorite && c.same(o))) else {
                return (None, false);
            };
            let was = all.clips.remove(at);
            let there = all.find(false, &was.text, was.sensitive).is_some();
            let moved_at = (keeps && !there).then(|| all.first(false, now));
            if let Some(time) = moved_at {
                all.clips.push(Clip { favorite: false, time, ..was.clone() });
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
    /// page with the same text goes: once each text.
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
            all.clips.retain(|c| c.id == id || c.favorite != favorite || !c.same(&edited));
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

    /// Those copied or made favourites again meanwhile stay as they are. False where the favourites have no room for one.
    pub fn undo(&self, undo: ClipUndo) -> io::Result<bool> {
        self.change(|all| {
            let (mut any, mut room) = (false, true);
            for was in undo.clips {
                if was.id < all.cleared || all.find(was.favorite, &was.text, was.sensitive).is_some() {
                    continue;
                }
                if was.favorite && !all.fits(was.text.len(), None, self.room) {
                    room = false;
                    continue;
                }
                // copied since, it stays in 最近 and the favourite comes back beside it
                all.clips.retain(|c| c.id != was.id || Some(c.time) != undo.moved_at || c.text != was.text);
                let taken = all.clips.iter().any(|c| c.id == was.id);
                if taken {
                    all.insert(was.text, was.favorite, was.time, was.sensitive);
                } else {
                    all.clips.push(was);
                }
                any = true;
            }
            (room, any)
        })
    }

    /// The favourites too; a file that does not read as well, which nothing else writes over. No id is given twice, as
    /// an editor may still be open on one that is gone: those of a file that does not read are below the time.
    pub fn clear(&self, now: i64) -> io::Result<()> {
        self.kept.locked(|kept| {
            // else a restore's would come back at the next read
            match fs::remove_file(kept.path(TO_MERGE)) {
                Err(e) if e.kind() != ErrorKind::NotFound => return Err(e),
                _ => {}
            }
            let next = Self::all(kept).map_or(now, |all| all.next);
            kept.replace(FILE, &serde_json::to_vec(&All { next, cleared: next, ..All::default() })?)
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
        assert_eq!((c.left_out().unwrap(), c.left_out().unwrap()), (1, 0));
        // of none that reads, none
        put("{");
        assert_eq!(texts(&c, true).len(), 3);
        assert!(!dir.path().join(TO_MERGE).exists());
        put(&restored);
        c.clear(9).unwrap();
        assert!(texts(&c, true).is_empty());
        // the phone's do not read: both stay
        put(&restored);
        fs::write(dir.path().join(FILE), "{").unwrap();
        assert!(c.list(true).is_err() && dir.path().join(TO_MERGE).exists());
    }

    // @Uat("PR-99")
    // @Uat("TB-401")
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
}
