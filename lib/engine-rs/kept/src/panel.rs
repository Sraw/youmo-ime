//! 快速输入 opened with the files as they are, and the clipboard's 切词 and search by the engine's words and readings; with
//! no engine 汉字 are cut one by one and Latin letters alone match.

use crate::clips::{Clip, Clips};
use crate::confs::Confs;
use crate::phrases::{Files, Phrases, QuickPhrase};
use std::collections::HashMap;
use std::io;
use std::ops::Range;
use std::sync::Arc;
use youmo_board::candidate_menu::{self, Act, Line, Phrase};
use youmo_board::clip_folders::{self, Chip, Target};
use youmo_board::clipboard_chunks::{self as chunks, Chunk, SwipePick};
use youmo_board::clipboard_pages::{self as pages, ClipboardAction, ClipboardPage};
use youmo_board::clipboard_search::{self as search, ClipboardSearch};
use youmo_board::word_before::{self, WordBefore};
use youmo_typist::typist::{Reply, Typist};

/// The quick phrases as one engine was given them.
pub struct GivenPhrases {
    pub files: Phrases,
    given: Option<Files>,
    /// 快速输入 last opened with none of the user's, as they did not read.
    pub unread: bool,
    // given with them each time, the host taking what it is not given for its defaults
    confs: Option<Confs>,
}

impl GivenPhrases {
    pub fn new(host: &str) -> Self {
        Self { files: Phrases::new(host), given: None, unread: false, confs: None }
    }

    /// With the host's settings files of [Confs] in [config].
    pub fn with_confs(self, config: &str) -> Self {
        Self { confs: Some(Confs::new(config)), ..self }
    }

    /// As the engine opens: the settings files, the phrases left for 快速输入's first opening.
    pub fn start(&mut self, typist: &Typist) -> Result<(), String> {
        self.given = None;
        self.confs.as_ref().map_or(Ok(()), |c| typist.set_files(&c.files()))
    }

    /// 快速输入 opened with the files as they are now; those last given where they do not read.
    pub fn open(&mut self, typist: &mut Typist, learning: bool) -> Result<Reply, String> {
        self.give(typist)?;
        typist.quick_phrase(learning)
    }

    /// One changed from its open list: the list as it is now.
    pub fn changed(&mut self, typist: &Typist) -> Result<Reply, String> {
        self.give(typist)?;
        Ok(typist.shown_now())
    }

    fn give(&mut self, typist: &Typist) -> Result<(), String> {
        let had = self.confs.as_ref().and_then(Confs::marks);
        let now = self.files.files().map(|mut now| {
            now.extend(self.confs.iter().flat_map(Confs::files));
            now
        });
        self.unread = now.is_err() && self.given.is_none();
        // the host turned them since they were given, and another process since that
        let marks = self.confs.as_ref().and_then(Confs::marks) != had;
        if let Ok(now) = now
            && (marks || self.given.as_ref() != Some(&now))
        {
            typist.set_files(&now)?;
            self.given = Some(now);
        }
        Ok(())
    }

    /// After a pick or a toggle: when its phrase was last used, and the settings files it changed, written.
    pub fn keep(&self, typist: &Typist) -> io::Result<()> {
        let changed = typist.take_files();
        // taken from the engine: one refused does not keep the other from the disk
        let phrases = self.files.keep(&changed);
        phrases.and(self.confs.as_ref().map_or(Ok(()), |c| c.keep(&changed)))
    }

    /// The same, to be written without the engine.
    pub fn used(&self, typist: &Typist) -> Option<UsedPhrases> {
        let changed = typist.take_files();
        (!changed.is_empty()).then(|| UsedPhrases { files: self.files.clone(), changed })
    }
}

/// When the phrases picked were last used.
pub struct UsedPhrases {
    files: Phrases,
    changed: Vec<(String, String)>,
}

impl UsedPhrases {
    pub fn write(&self) -> io::Result<()> {
        self.files.keep(&self.changed)
    }
}

object! {
    /// `acts`: its lines, `commit`, `copy`, `edit` and `delete`.
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct PhraseMenu {
        pub phrase: QuickPhrase,
        pub acts: Vec<String>,
    }
}

/// The menu of 快速输入's entry at [index] of its whole list; none for ＋添加.
pub fn phrase_menu(typist: &Typist, index: i32) -> Result<Option<PhraseMenu>, String> {
    let act = |l: Line| match l.act {
        Some(Act::Phrase(Phrase::Commit)) => Some("commit"),
        Some(Act::Phrase(Phrase::Copy)) => Some("copy"),
        Some(Act::Phrase(Phrase::Edit)) => Some("edit"),
        Some(Act::Phrase(Phrase::Delete)) => Some("delete"),
        _ => None,
    };
    Ok(typist.quick_phrase_at(index)?.map(|f| PhraseMenu {
        acts: candidate_menu::phrase_lines(f.mine).into_iter().filter_map(act).map(Into::into).collect(),
        phrase: QuickPhrase { key: f.key, content: f.content, note: f.note, folder: f.folder, variables: f.variables },
    }))
}

/// 删除前一个词's, by the engine's words; with none a 汉字.
pub fn word_before(before: &[u16], engine: Option<&Typist>) -> WordBefore {
    let runs = word_before::asks(before).into_iter().collect::<Vec<_>>();
    let words = engine.filter(|_| !runs.is_empty()).and_then(|e| e.word_boundaries(runs).ok()).unwrap_or_default();
    word_before::word_before(before, &words)
}

pub struct ClipPieces {
    text: Vec<u16>,
    pieces: Vec<Chunk>,
    /// The text goes on past the pieces.
    pub cut: bool,
}

impl ClipPieces {
    /// The first [most] units of [text], at the model's words.
    pub fn of(text: &[u16], most: usize, engine: Option<&Typist>) -> Self {
        let shown = chunks::cut(text, most).to_vec();
        let runs = chunks::han_runs(&shown);
        let words = engine.filter(|_| !runs.is_empty()).and_then(|e| e.word_boundaries(runs).ok()).unwrap_or_default();
        Self { pieces: chunks::chunks(&shown, &words), cut: shown.len() < text.len(), text: shown }
    }

    pub fn texts(&self) -> impl Iterator<Item = String> {
        self.pieces.iter().map(|p| String::from_utf16_lossy(&self.text[p.clone()]))
    }

    /// The pieces picked, in their order, as one text.
    pub fn join(&self, picked: &[u32]) -> String {
        let picked: Vec<usize> = picked.iter().map(|&i| i as usize).filter(|&i| i < self.pieces.len()).collect();
        String::from_utf16_lossy(&chunks::join(&self.text, &self.pieces, &picked))
    }

    /// The pieces picked once a sweep from [anchor] is at [at], [before] picked already.
    pub fn swept(&self, before: &[u32], anchor: u32, at: i32) -> Vec<u32> {
        if self.pieces.is_empty() {
            return Vec::new();
        }
        let before = before.iter().map(|&i| i as usize).collect();
        SwipePick::new(self.pieces.len(), before, anchor as usize).to(at).into_iter().map(|i| i as u32).collect()
    }
}

/// [shown]: the text around the match, which is at [at] of it.
#[derive(Debug, PartialEq, Eq)]
pub struct Hit {
    pub id: i64,
    pub shown: Vec<u16>,
    pub at: Range<usize>,
    /// The id of its text's favourite, which 取消收藏 is for: one of 最近 may be gone by then.
    pub favorite: Option<i64>,
    /// Its favourite's, "" for none.
    pub folder: String,
    /// Its card's menu, on the page it is of.
    pub actions: Vec<ClipboardAction>,
}

struct Among {
    id: i64,
    text: Vec<u16>,
    favorite: Option<i64>,
    folder: String,
    // the page it is of, and whether it is its favourites' first
    page: ClipboardPage,
    sensitive: bool,
    first: bool,
}

pub struct ClipSearch {
    matcher: Arc<ClipboardSearch>,
    among: Vec<Among>,
}

impl ClipSearch {
    pub fn of(engine: Option<&Typist>) -> Self {
        Self { matcher: engine.map(Typist::clip_matcher).unwrap_or_default(), among: Vec::new() }
    }

    /// The clips as they are now, those of the page it is opened on first; 最近 only while the history is on; none that
    /// [mask] draws as dots.
    pub fn begin(&mut self, clips: &Clips, favorites: bool, listening: bool, mask: bool) -> io::Result<()> {
        let (recent, kept) = clips.pages()?;
        let found = pages::searched(page(favorites), listening, &recent, &kept, |c| mask && c.sensitive, |c| &c.text);
        let starred: HashMap<(&str, bool), &Clip> = kept.iter().map(|k| ((k.text.as_str(), k.sensitive), k)).collect();
        let first = kept.first().map(|k| k.id);
        let among = |c: &Clip| {
            let favorite = starred.get(&(c.text.as_str(), c.sensitive));
            Among {
                id: c.id,
                text: c.text.encode_utf16().collect(),
                favorite: favorite.map(|f| f.id),
                folder: favorite.map(|f| f.folder.clone()).unwrap_or_default(),
                page: page(c.favorite),
                sensitive: c.sensitive,
                first: first == Some(c.id),
            }
        };
        self.among = found.into_iter().map(among).collect();
        Ok(())
    }

    pub fn find(&self, typed: &str, before: usize, chars: usize) -> Vec<Hit> {
        let hits = self.matcher.search(self.among.iter().map(|a| a.text.as_slice()), typed, search::LIMIT, || true);
        let hit = |(i, at): (usize, Range<usize>)| {
            let a = &self.among[i];
            let (shown, at) = search::excerpt(&a.text, &at, before, chars);
            let actions = pages::actions(a.page, a.sensitive, false, a.first, a.favorite.is_some());
            Hit { id: a.id, shown, at, favorite: a.favorite, folder: a.folder.clone(), actions }
        };
        hits.into_iter().map(hit).collect()
    }
}

pub fn page(favorites: bool) -> ClipboardPage {
    if favorites { ClipboardPage::Favorites } else { ClipboardPage::Recent }
}

object! {
    /// A button of the filter's row. `what`: `All`, `Folder` (its name in `folder`), `Kind` (its bit in `kind`) or `New`.
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct ClipChip {
        pub what: String,
        pub folder: String,
        pub kind: u32,
    }
}

object! {
    /// What the filter shows: a folder, a kind by its bit, or with neither all.
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct ClipChosen {
        pub folder: String,
        pub kind: u32,
    }
}

object! {
    /// A line of 收藏到… or 移到分类. `what`: `Out` (未分类), `Folder` (its name in `folder`) or `New`.
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct ClipTarget {
        pub what: String,
        pub folder: String,
        /// Ticked: where the favourite is.
        pub on: bool,
    }
}

/// [clip_folders::chips].
pub fn clip_chips(favorites: bool, folders: &[String], offered: u32) -> Vec<ClipChip> {
    let of = |chip| {
        let (what, folder, kind) = match chip {
            Chip::All => ("All", String::new(), 0),
            Chip::Folder(name) => ("Folder", name, 0),
            Chip::Kind(bit) => ("Kind", String::new(), bit),
            Chip::New => ("New", String::new(), 0),
        };
        ClipChip { what: what.into(), folder, kind: kind.into() }
    };
    clip_folders::chips(page(favorites), folders, offered as u8).into_iter().map(of).collect()
}

/// [clip_folders::kept].
pub fn clip_chosen_kept(chosen: &ClipChosen, folders: &[String], offered: u32) -> ClipChosen {
    let (folder, kind) = clip_folders::kept(&chosen.folder, chosen.kind as u8, folders, offered as u8);
    ClipChosen { folder: folder.into(), kind: kind.into() }
}

/// [clip_folders::targets].
pub fn clip_targets(folders: &[String], now: Option<&str>) -> Vec<ClipTarget> {
    let of = |(target, on)| {
        let (what, folder) = match target {
            Target::Out => ("Out", String::new()),
            Target::Folder(name) => ("Folder", name),
            Target::New => ("New", String::new()),
        };
        ClipTarget { what: what.into(), folder, on }
    };
    clip_folders::targets(folders, now).into_iter().map(of).collect()
}

/// A folder's long-press menu: `Rename`, `Left`, `Right`, `Delete`.
pub fn clip_folder_menu(folders: &[String], name: &str) -> Vec<String> {
    clip_folders::folder_menu(folders, name).into_iter().map(|a| format!("{a:?}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clips::UNLIMITED;
    use crate::phrases::QuickPhrase;
    use std::path::Path;
    use youmo_board::toolbar::Button;

    fn typist(dir: &Path) -> Typist {
        let fixture = concat!(env!("CARGO_MANIFEST_DIR"), "/../parity/fixture.data");
        let data = std::fs::read(fixture).unwrap();
        let zip = youmo_pack::testing::stored_zip(&[("manifest.json", b"{}"), ("engine/pinyin.data", &data)]);
        std::fs::write(dir.join("text.youmopack"), zip).unwrap();
        let open = Typist::open(&dir.join("text.youmopack"), Some(&dir.join("user")), 0, std::time::Duration::ZERO);
        open.ok().unwrap()
    }

    #[test]
    fn with_no_engine_pieces_are_clusters_and_a_sweep_picks_in_text_order() {
        let text: Vec<u16> = "我在👨‍👩‍👧 abc 12".encode_utf16().collect();
        let p = ClipPieces::of(&text, 5000, None);
        let all: Vec<String> = p.texts().collect();
        assert_eq!(all[..4], ["我", "在", "👨‍👩‍👧", "abc"]);
        assert!(!p.cut && ClipPieces::of(&text, 2, None).cut);
        assert_eq!(p.join(&[1, 0, 99]), "在我");
        assert_eq!(p.swept(&[3], 2, 0), [3, 0, 1, 2]);
        assert_eq!(p.swept(&[3, 0, 1], 0, 1), [3]);
    }

    #[test]
    fn an_entry_deleted_from_the_open_list_goes_from_it_and_restored_is_back_in_its_place() {
        let dir = tempfile::tempdir().unwrap();
        let at = |name: &str| dir.path().join(name);
        let mut typist = typist(dir.path());
        let host = at("host").to_str().unwrap().to_string();
        let (phrases, mut given) = (Phrases::new(&host), GivenPhrases::new(&host));
        let phrase = |content: &str| QuickPhrase { key: "a".into(), content: content.into(), ..Default::default() };
        for (i, content) in ["第一条", "第二条", "第三条"].into_iter().enumerate() {
            assert!(phrases.put(None, phrase(content), i as i64).unwrap());
        }
        let mine = |r: Reply| -> Vec<String> { r.candidates.into_iter().filter(|c| c.ends_with('条')).collect() };
        let all = mine(given.open(&mut typist, true).unwrap());
        assert_eq!(all.len(), 3, "{all:?}");
        let removed = phrases.remove(phrase("第二条")).unwrap().unwrap();
        let left: Vec<String> = all.iter().filter(|c| *c != "第二条").cloned().collect();
        assert_eq!(mine(given.changed(&typist).unwrap()), left);
        assert!(phrases.restore(removed).unwrap());
        assert_eq!(mine(given.changed(&typist).unwrap()), all);
    }

    #[test]
    fn a_held_entry_of_the_users_can_be_deleted_and_add_has_no_menu() {
        let dir = tempfile::tempdir().unwrap();
        let mut typist = typist(dir.path());
        let host = dir.path().join("host").to_str().unwrap().to_string();
        let (phrases, mut given) = (Phrases::new(&host), GivenPhrases::new(&host));
        let mine =
            QuickPhrase { key: "a".into(), content: "第一条".into(), note: "注".into(), ..Default::default() };
        assert!(phrases.put(None, mine.clone(), 0).unwrap());
        let shown = given.open(&mut typist, true).unwrap().candidates;
        let at = |text: &str| shown.iter().position(|c| c == text).unwrap() as i32;
        let menu = phrase_menu(&typist, at("第一条")).unwrap().unwrap();
        assert_eq!((menu.phrase, menu.acts.join(" ")), (mine, "commit copy edit delete".into()));
        assert!(phrase_menu(&typist, at("＋添加")).unwrap().is_none());
        assert!(phrase_menu(&typist, 9999).unwrap().is_none());
    }

    #[test]
    fn marks_turned_back_by_another_process_are_so_here_once_quick_input_opens() {
        let (dir, other) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let config = dir.path().join("config").to_str().unwrap().to_string();
        let keyboard = |of: &Path| {
            let typist = typist(of);
            let mut given = GivenPhrases::new(of.join("host").to_str().unwrap()).with_confs(&config);
            given.start(&typist).unwrap();
            (typist, given)
        };
        let marks = |t: &Typist| t.bar_toggles().unwrap().into_iter().find(|b| b.0 == Button::Punctuation).unwrap().1;
        let (mut here, mut given) = keyboard(dir.path());
        given.open(&mut here, true).unwrap();
        here.reset().unwrap();
        here.flip(Button::Punctuation).unwrap();
        given.keep(&here).unwrap();
        let (mut there, theirs) = keyboard(other.path());
        assert!(!marks(&there));
        there.flip(Button::Punctuation).unwrap();
        theirs.keep(&there).unwrap();
        assert!(!marks(&here));
        given.open(&mut here, true).unwrap();
        assert!(marks(&here), "the file reads as when it was last given, the host does not have it so");
    }

    #[test]
    fn a_search_has_each_text_once_and_stars_the_favorites() {
        let dir = tempfile::tempdir().unwrap();
        let clips = Clips::new(dir.path().to_str().unwrap());
        for (i, t) in ["Hello there", "say hello"].into_iter().enumerate() {
            clips.add(t.into(), i as i64, UNLIMITED).unwrap();
        }
        let there = clips.list(false).unwrap()[1].id;
        clips.new_folder("工作", Some(there), 1).unwrap();
        let mut s = ClipSearch::of(None);
        s.begin(&clips, false, true, true).unwrap();
        let hits = s.find("hel", 8, 40);
        assert_eq!(
            hits.iter().map(|h| (h.at.clone(), h.favorite.is_some(), h.folder.as_str())).collect::<Vec<_>>(),
            [(4..7, false, ""), (0..3, true, "工作")]
        );
        s.begin(&clips, false, false, true).unwrap();
        assert_eq!(s.find("hel", 8, 40).len(), 1);
    }

    // @Uat("TB-83")
    #[test]
    fn one_drawn_as_dots_is_not_found_and_shown_it_is_no_quick_phrase() {
        let dir = tempfile::tempdir().unwrap();
        let clips = Clips::new(dir.path().to_str().unwrap());
        clips.take("hello".into(), true, 1, UNLIMITED).unwrap();
        clips.take("help".into(), false, 2, UNLIMITED).unwrap();
        clips.favorite(clips.list(false).unwrap()[1].id, 3).unwrap();
        let mut s = ClipSearch::of(None);
        s.begin(&clips, false, true, true).unwrap();
        let hits = s.find("hel", 8, 40);
        assert_eq!(hits.len(), 1);
        assert!(hits[0].favorite.is_none() && hits[0].actions.contains(&ClipboardAction::SaveQuickPhrase));
        s.begin(&clips, false, true, false).unwrap();
        let hits = s.find("hel", 8, 40);
        assert_eq!(hits.len(), 2);
        let secret = hits.iter().find(|h| h.favorite.is_some()).unwrap();
        assert!(!secret.actions.contains(&ClipboardAction::SaveQuickPhrase));
    }

    // once the listed copy of 最近 is deleted the favourite is found, with its own page's menu
    #[test]
    fn a_hits_menu_is_its_pages_a_starred_one_not_favourited_again() {
        use ClipboardAction::{Delete, Favorite, MoveFirst, Unfavorite};
        let dir = tempfile::tempdir().unwrap();
        let clips = Clips::new(dir.path().to_str().unwrap());
        for (i, t) in ["one", "two", "three"].into_iter().enumerate() {
            clips.add(t.into(), i as i64, UNLIMITED).unwrap();
            if t != "three" {
                clips.favorite(clips.list(false).unwrap()[0].id, i as i64).unwrap();
            }
        }
        let mut s = ClipSearch::of(None);
        let mut menu = |typed: &str| {
            s.begin(&clips, false, true, true).unwrap();
            let hit = s.find(typed, 8, 40).remove(0);
            let told =
                [Favorite, Unfavorite, MoveFirst, Delete].into_iter().filter(|a| hit.actions.contains(a)).collect();
            (hit.id, hit.favorite.is_some(), told)
        };
        assert_eq!(menu("three").2, [Favorite, Delete]);
        let (one, starred, told): (i64, bool, Vec<ClipboardAction>) = menu("one");
        assert_eq!((starred, told), (true, vec![Unfavorite, Delete]));
        clips.delete(Some(one)).unwrap();
        assert_eq!(menu("one").2, [Unfavorite, MoveFirst]);
        let two = menu("two").0;
        clips.delete(Some(two)).unwrap();
        assert_eq!(menu("two").2, [Unfavorite]);
        assert!(clips.unfavorite(two, 9, true).unwrap().is_none());
    }

    #[test]
    fn unfavoriting_one_of_最近_takes_the_star_off_its_text() {
        let dir = tempfile::tempdir().unwrap();
        let clips = Clips::new(dir.path().to_str().unwrap());
        clips.add("one".into(), 1, UNLIMITED).unwrap();
        let recent = clips.list(false).unwrap()[0].id;
        clips.favorite(recent, 2).unwrap();
        let done = clips.unfavorite(recent, 3, true).unwrap().unwrap();
        assert_eq!(done.said, "merged");
        assert_eq!((clips.list(false).unwrap().len(), clips.list(true).unwrap().len()), (1, 0));
        clips.undo(done.undo).unwrap();
        assert_eq!(clips.list(true).unwrap().len(), 1);
    }

    #[test]
    fn a_starred_hit_the_limit_cleaned_up_is_unfavourited_by_its_favourite() {
        let dir = tempfile::tempdir().unwrap();
        let clips = Clips::new(dir.path().to_str().unwrap());
        clips.add("one".into(), 1, 1).unwrap();
        clips.favorite(clips.list(false).unwrap()[0].id, 2).unwrap();
        let mut s = ClipSearch::of(None);
        s.begin(&clips, false, true, true).unwrap();
        let hit = s.find("one", 8, 40).remove(0);
        clips.add("two".into(), 3, 1).unwrap();
        assert!(clips.unfavorite(hit.id, 4, true).unwrap().is_none());
        assert!(clips.unfavorite(hit.favorite.unwrap(), 4, true).unwrap().is_some());
        assert!(clips.list(true).unwrap().is_empty());
    }
}
