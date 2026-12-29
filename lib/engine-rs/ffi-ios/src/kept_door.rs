//! 快速输入 and the clipboard for Swift: `youmo-kept` through UniFFI, on the App Group's files. A failure's message is the
//! system's, with nothing of the user's in it.

use crate::panics::calm;
use crate::{KeyReply, Keyboard, TypingError, failed};
use std::io;
use std::sync::{Arc, MutexGuard};
use youmo_board::clipboard_chunks as chunks;
use youmo_board::clipboard_kinds as kinds;
use youmo_board::clipboard_pages as pages;
use youmo_board::field::{EditorTraits, newline_commits};
use youmo_board::shortcut::{self, KeyCommand};
use youmo_host::quickphrase_book::files;
use youmo_kept::clips::{
    self, Clip, ClipCard, ClipFolderSaid, ClipFolderUndo, ClipKinds, ClipPage, ClipUndo, UnfavoredClip,
};
use youmo_kept::files::Trouble;
use youmo_kept::lists::Lists;
use youmo_kept::panel::{self, ClipChip, ClipChosen, ClipTarget, GivenPhrases, PhraseMenu, page};
use youmo_kept::phrases::{self, ImportedPhrases, Phrases, QuickPhrase, QuickPhraseList, RemovedPhrase, SavedPhrase};
use youmo_kept::trackers;
use youmo_typist::typist::UserList;

// the texts' bytes at most: an opening holds the file, its texts and the search's copy at once, ~3 times it
const ROOM: usize = 2 << 20;

#[uniffi::remote(Record)]
pub struct Clip {
    pub id: i64,
    pub text: String,
    pub favorite: bool,
    pub time: i64,
    pub sensitive: bool,
    pub folder: String,
}

#[uniffi::remote(Record)]
pub struct ClipCard {
    pub id: i64,
    pub shown: String,
    pub time: i64,
    pub sensitive: bool,
    pub masked: bool,
    pub folder: String,
}

#[uniffi::remote(Record)]
pub struct ClipPage {
    pub cards: Vec<ClipCard>,
    pub folders: Vec<String>,
}

#[derive(uniffi::Record)]
pub struct ClipsForBackup {
    pub all: Vec<Clip>,
    pub folders: Vec<String>,
}

#[uniffi::remote(Record)]
pub struct ClipFolderSaid {
    pub said: String,
    pub name: String,
}

#[uniffi::remote(Record)]
pub struct ClipFolderUndo {
    pub name: String,
    pub at: u32,
    pub ids: Vec<i64>,
    pub cleared: i64,
}

#[uniffi::remote(Record)]
pub struct ClipChip {
    pub what: String,
    pub folder: String,
    pub kind: u32,
}

#[uniffi::remote(Record)]
pub struct ClipChosen {
    pub folder: String,
    pub kind: u32,
}

#[uniffi::remote(Record)]
pub struct ClipTarget {
    pub what: String,
    pub folder: String,
    pub on: bool,
}

#[uniffi::remote(Record)]
pub struct ClipKinds {
    pub ids: Vec<i64>,
    pub kinds: Vec<u32>,
    pub offered: u32,
}

#[uniffi::remote(Record)]
pub struct ClipUndo {
    pub clips: Vec<Clip>,
    pub moved_at: Option<i64>,
}

#[uniffi::remote(Record)]
pub struct UnfavoredClip {
    pub said: String,
    pub undo: ClipUndo,
}

#[uniffi::remote(Record)]
pub struct QuickPhrase {
    pub key: String,
    pub content: String,
    pub note: String,
    pub folder: String,
    pub variables: bool,
}

#[uniffi::remote(Record)]
pub struct QuickPhraseList {
    pub entries: Vec<QuickPhrase>,
    pub folders: Vec<String>,
    pub off: Vec<String>,
}

#[uniffi::remote(Record)]
pub struct RemovedPhrase {
    pub entry: QuickPhrase,
    pub index: u32,
    pub used_at: Option<i64>,
}

#[uniffi::remote(Record)]
pub struct SavedPhrase {
    pub said: String,
    pub phrase: Option<QuickPhrase>,
}

#[uniffi::remote(Record)]
pub struct PhraseMenu {
    pub phrase: QuickPhrase,
    pub acts: Vec<String>,
}

#[uniffi::remote(Record)]
pub struct ImportedPhrases {
    pub added: u32,
    pub duplicates: u32,
    pub too_long: u32,
    pub bad_key: u32,
    pub keyless: u32,
    pub over_limit: u32,
}

#[uniffi::remote(Enum)]
pub enum Trouble {
    Busy,
    Full,
    Unread,
}

pub(crate) fn told<T>(done: io::Result<T>) -> Result<T, TypingError> {
    done.map_err(|e| match Trouble::of(&e) {
        Some(trouble) => TypingError::Kept { trouble },
        None => failed(e.to_string()),
    })
}

/// [trouble] as the pages say it after 没能保存：.
#[uniffi::export]
pub fn trouble_said(trouble: Trouble) -> String {
    trouble.said().into()
}

/// 常用词's file ([common]) or 自定义短语's under [host], written over with a page's [text]: false, nothing written, where
/// it is no longer [was], what the page read.
#[uniffi::export]
pub fn put_list(host: String, common: bool, was: String, text: String) -> Result<bool, TypingError> {
    let list = if common { UserList::CommonWords } else { UserList::Phrases };
    told(Lists::new(&host).put(list, &was, &text))
}

/// The user's quick phrases in Android's files under [host]/data/quickphrase.d, for the app's page.
#[derive(uniffi::Object)]
pub struct QuickPhrases(Phrases);

#[uniffi::export]
impl QuickPhrases {
    #[uniffi::constructor]
    pub fn new(host: String) -> Arc<Self> {
        Arc::new(Self(Phrases::new(&host)))
    }

    pub fn list(&self) -> Result<QuickPhraseList, TypingError> {
        told(self.0.list())
    }

    /// False for one whose key and content are another's.
    pub fn put(&self, old: Option<QuickPhrase>, phrase: QuickPhrase, now: i64) -> Result<bool, TypingError> {
        told(self.0.put(old, phrase, now))
    }

    /// [Phrases::save_text].
    pub fn save_text(
        &self,
        text: String,
        sensitive: bool,
        note: String,
        folder: String,
        now: i64,
    ) -> Result<SavedPhrase, TypingError> {
        told(self.0.save_text(&text, sensitive, &note, &folder, now))
    }

    pub fn remove(&self, phrase: QuickPhrase) -> Result<Option<RemovedPhrase>, TypingError> {
        told(self.0.remove(phrase))
    }

    /// False where one the same was added meanwhile.
    pub fn restore(&self, removed: RemovedPhrase) -> Result<bool, TypingError> {
        told(self.0.restore(removed))
    }

    pub fn add_folder(&self, name: String) -> Result<bool, TypingError> {
        told(self.0.add_folder(&name))
    }

    pub fn rename_folder(&self, old: String, name: String) -> Result<bool, TypingError> {
        told(self.0.rename_folder(&old, &name))
    }

    /// Its phrases stay, out of any folder.
    pub fn delete_folder(&self, name: String) -> Result<bool, TypingError> {
        told(self.0.delete_folder(&name))
    }

    pub fn import_file(&self, bytes: Vec<u8>) -> Result<ImportedPhrases, TypingError> {
        told(self.0.import(&bytes))
    }

    pub fn export_file(&self) -> Result<String, TypingError> {
        told(self.0.export())
    }

    pub fn set_built_in(&self, name: String, on: bool) -> Result<(), TypingError> {
        told(self.0.set_built_in(&name, on))
    }
}

/// What of it cannot be saved: `key`, `content` or `note`.
#[uniffi::export]
pub fn wrong_phrase(phrase: QuickPhrase) -> Option<String> {
    phrases::wrong(&phrase).map(Into::into)
}

/// A note or a folder's name as the file keeps it: one line, no spaces around it.
#[uniffi::export]
pub fn phrase_note(text: String) -> String {
    files::note(&text)
}

/// `reserved` or `invalid` for a name a folder cannot have.
#[uniffi::export]
pub fn wrong_folder(name: String) -> Option<String> {
    let why = if files::reserved_folder(&name) { "reserved" } else { "invalid" };
    (!files::valid_folder(&name)).then(|| why.into())
}

#[uniffi::export]
impl Keyboard {
    /// 快速输入 opened with the files under [host] as they are now; those it was last given where they do not read.
    pub fn quick_phrase(&self, host: String, learning: bool) -> Result<KeyReply, TypingError> {
        let mut phrases = self.phrases();
        let phrases = phrases.get_or_insert_with(|| GivenPhrases::new(&host));
        phrases.open(&mut self.typist(), learning).map(Into::into).map_err(failed)
    }

    /// The menu of 快速输入's entry at [index] of its whole list, where it still is [text]; none for ＋添加.
    pub fn phrase_menu(&self, index: i32, text: String) -> Result<Option<PhraseMenu>, TypingError> {
        let typist = self.typist();
        if !typist.shown_now().quick_phrase || typist.candidates(index, 1).map_err(failed)? != [text] {
            return Ok(None);
        }
        panel::phrase_menu(&typist, index).map_err(failed)
    }

    /// One under [host] added, deleted or put back while 快速输入 is open: its list as it is now.
    pub fn phrases_changed(&self, host: String) -> Result<KeyReply, TypingError> {
        let mut phrases = self.phrases();
        let phrases = phrases.get_or_insert_with(|| GivenPhrases::new(&host));
        phrases.changed(&self.typist()).map(Into::into).map_err(failed)
    }

    /// Whether 快速输入 last opened with none of the user's, as they did not read.
    pub fn phrases_unread(&self) -> bool {
        calm(|| false, || self.phrases().as_ref().is_some_and(|p| p.unread))
    }

    /// After a key in 快速输入: when the phrase picked was last used, to be written; nil with none picked.
    pub fn used_phrases(&self) -> Option<Arc<UsedPhrases>> {
        calm(
            || None,
            || {
                let used = self.phrases().as_ref().and_then(|p| p.used(&self.typist()));
                used.map(|u| Arc::new(UsedPhrases(u)))
            },
        )
    }
}

/// Written off the main thread: the engine is not held.
#[derive(uniffi::Object)]
pub struct UsedPhrases(panel::UsedPhrases);

#[uniffi::export]
impl UsedPhrases {
    pub fn write(&self) -> Result<(), TypingError> {
        told(self.0.write())
    }
}

impl Keyboard {
    pub(crate) fn phrases(&self) -> MutexGuard<'_, Option<GivenPhrases>> {
        self.phrases.lock().unwrap_or_else(|p| p.into_inner())
    }
}

/// 删除前一个词: how many characters of [before] ⌫'s swipe takes; a 汉字 at a time with no [engine].
#[uniffi::export]
pub fn word_before(before: String, engine: Option<Arc<Keyboard>>) -> u32 {
    let before: Vec<u16> = before.encode_utf16().collect();
    let of = |e: Option<&Keyboard>| {
        let typist = e.map(|e| e.typist());
        panel::word_before(&before, typist.as_deref()).characters as u32
    };
    calm(|| 1, || of(engine.as_deref()))
}

/// Whether 换行 types a line break here: where Return is one ([plain_return]: the field's key says nothing else) or
/// [sends], in a field of text ([plain_text]: no password, address or number). One that searches or goes on to the next is
/// of one line, as a rule.
#[uniffi::export]
pub fn takes_new_line(plain_return: bool, sends: bool, plain_text: bool) -> bool {
    let traits = EditorTraits {
        is_multi_line: plain_return && plain_text,
        sends,
        is_plain_text: plain_text,
        ..Default::default()
    };
    calm(|| false, || newline_commits(&traits))
}

/// The candidate the command [name] picks of what is typed ([typing]), and not of English's words; nil: none.
#[uniffi::export]
pub fn command_picks(name: String, typing: bool, english: bool) -> Option<i32> {
    calm(|| None, || KeyCommand::of_key(&name).and_then(|c| shortcut::picks(c, typing, english)))
}

/// 切词 of a clip.
#[derive(uniffi::Object)]
pub struct ClipPieces(panel::ClipPieces);

#[uniffi::export]
impl ClipPieces {
    /// The first [most] units of [text], at the model's words; 汉字 one by one with no [engine].
    #[uniffi::constructor]
    pub fn new(text: String, most: u32, engine: Option<Arc<Keyboard>>) -> Arc<Self> {
        calm(
            || Arc::new(Self(panel::ClipPieces::of(&[], 0, None))),
            || {
                let text: Vec<u16> = text.encode_utf16().collect();
                let typist = engine.as_ref().map(|e| e.typist());
                Arc::new(Self(panel::ClipPieces::of(&text, most as usize, typist.as_deref())))
            },
        )
    }

    pub fn texts(&self) -> Vec<String> {
        calm(Vec::new, || self.0.texts().collect())
    }

    /// Whether the text goes on past the pieces.
    pub fn cut(&self) -> bool {
        calm(|| false, || self.0.cut)
    }

    /// The pieces picked, in their order, as one text.
    pub fn join(&self, picked: Vec<u32>) -> String {
        calm(String::new, || self.0.join(&picked))
    }

    /// The pieces picked once a sweep from [anchor] is at [at], [before] picked already.
    pub fn swept(&self, before: Vec<u32>, anchor: u32, at: i32) -> Vec<u32> {
        calm(|| before.clone(), || self.0.swept(&before, anchor, at))
    }
}

/// nil under [slop]; true sideways (a sweep over the pieces), false up or down (a scroll).
#[uniffi::export]
pub fn starts_sweep(dx: f32, dy: f32, slop: f32) -> Option<bool> {
    calm(|| None, || chunks::starts_swipe(dx, dy, slop))
}

/// Which way a sweep at [y] of [height] scrolls the pieces: -1, 1 or 0; [min_y], [max_y]: as far as it went.
#[uniffi::export]
pub fn sweep_scrolls(y: f32, min_y: f32, max_y: f32, height: i32, band: i32, slop: f32) -> i32 {
    calm(|| 0, || chunks::scroll_direction(y, (min_y, max_y), height, band, slop))
}

/// `shown`: the text around the match, which is from `start` to `end` of it in UTF-16 units.
#[derive(uniffi::Record)]
pub struct ClipHit {
    pub id: i64,
    pub shown: String,
    pub start: u32,
    pub end: u32,
    /// The id of its text's favourite.
    pub favorite: Option<i64>,
    /// The folder its favourite is in, "" for none.
    pub folder: String,
    /// Its long-press menu, as clip_actions gives a card's.
    pub actions: Vec<String>,
}

fn names(actions: Vec<pages::ClipboardAction>) -> Vec<String> {
    actions.into_iter().map(|a| format!("{a:?}")).collect()
}

/// The clips as they were when it was made, searched by letters.
#[derive(uniffi::Object)]
pub struct ClipSearch(panel::ClipSearch);

#[uniffi::export]
impl ClipSearch {
    /// Those of the page it is opened on first; 最近 only while the history is on; none that [mask] (隐藏敏感信息) draws as
    /// dots. Latin letters alone with no [engine].
    #[uniffi::constructor]
    pub fn new(
        clips: Arc<Clips>,
        favorites: bool,
        listening: bool,
        mask: bool,
        engine: Option<Arc<Keyboard>>,
    ) -> Result<Arc<Self>, TypingError> {
        let mut search = panel::ClipSearch::of(engine.as_ref().map(|e| e.typist()).as_deref());
        told(search.begin(&clips.0, favorites, listening, mask))?;
        Ok(Arc::new(Self(search)))
    }

    pub fn find(&self, typed: String, before: u32, chars: u32) -> Vec<ClipHit> {
        calm(Vec::new, || {
            let hit = |h: panel::Hit| ClipHit {
                id: h.id,
                shown: String::from_utf16_lossy(&h.shown),
                start: h.at.start as u32,
                end: h.at.end as u32,
                favorite: h.favorite,
                folder: h.folder,
                actions: names(h.actions),
            };
            self.0.find(&typed, before as usize, chars as usize).into_iter().map(hit).collect()
        })
    }
}

/// A card's long-press menu, Android's names for its lines (`Favorite`, `MoveFirst`, …).
#[uniffi::export]
pub fn clip_actions(favorites: bool, card: ClipCard, first: bool) -> Vec<String> {
    calm(Vec::new, || names(pages::actions(page(favorites), card.sensitive, card.masked, first, false)))
}

/// What the panel's page shows: `List`, `Empty` or `EnableListening`.
#[uniffi::export]
pub fn clip_page_shows(favorites: bool, listening: bool, empty: bool) -> String {
    calm(String::new, || format!("{:?}", pages::shows(page(favorites), listening, empty)))
}

/// The filter's row, the user's folders of 收藏 in it; none of it where there is nothing to choose. `what`: `All`, `Folder`,
/// `Kind` (its bit in `kind`) or `New`.
#[uniffi::export]
pub fn clip_chips(favorites: bool, folders: Vec<String>, offered: u32) -> Vec<ClipChip> {
    calm(Vec::new, || panel::clip_chips(favorites, &folders, offered))
}

/// What is still chosen once 收藏 is read again: a folder while it is there, a kind while any is of it.
#[uniffi::export]
pub fn clip_chosen_kept(chosen: ClipChosen, folders: Vec<String>, offered: u32) -> ClipChosen {
    let all = || ClipChosen { folder: String::new(), kind: 0 };
    calm(all, || panel::clip_chosen_kept(&chosen, &folders, offered))
}

/// The second menu's lines, `what`: `Out` (未分类), `Folder` or `New`; [now]: 移到分类's, the folder the favourite is in (""
/// for none), nil for 收藏到….
#[uniffi::export]
pub fn clip_targets(folders: Vec<String>, now: Option<String>) -> Vec<ClipTarget> {
    calm(Vec::new, || panel::clip_targets(&folders, now.as_deref()))
}

/// A folder's long-press menu: `Rename`, `Left`, `Right`, `Delete`.
#[uniffi::export]
pub fn clip_folder_menu(folders: Vec<String>, name: String) -> Vec<String> {
    calm(Vec::new, || panel::clip_folder_menu(&folders, &name))
}

/// The filter's row in a panel `height` points high: its own height, how far below it a finger still means it, whether it
/// stays as the cards scroll.
#[derive(uniffi::Record)]
pub struct ClipFilterRow {
    pub height: f32,
    pub reach: f32,
    pub stays: bool,
}

#[uniffi::export]
pub fn clip_filter_row(height: f32) -> ClipFilterRow {
    let row = |stays| ClipFilterRow { height: kinds::ROW_DP, reach: kinds::ROW_REACH_DP, stays };
    calm(|| row(true), || row(kinds::row_stays(height)))
}

/// Whether the panel's ⏎ shows: a paste stays (`locked`, or `returns` off), in any field.
#[uniffi::export]
pub fn clip_shows_enter(locked: bool, returns: bool) -> bool {
    calm(|| false, || pages::shows_enter(locked, returns))
}

/// Whether 快速输入's list opens: the list chosen, 快速输入 just `entered`, nothing typed.
#[uniffi::export]
pub fn quick_list_opens(list: bool, entered: bool, typed_empty: bool) -> bool {
    calm(|| false, || youmo_board::quick_list::opens(list, entered, typed_empty))
}

/// Whether 快速输入's list gives the keys back: `quick` over, or letters typed.
#[uniffi::export]
pub fn quick_list_closes(quick: bool, typed_empty: bool) -> bool {
    calm(|| false, || youmo_board::quick_list::closes(quick, typed_empty))
}

/// Why there are no favourites: `LongPressARecent`, `TurnOnHistory` or `LimitIsZero`.
#[uniffi::export]
pub fn clip_favorites_empty(listening: bool, limit: i32) -> String {
    calm(String::new, || format!("{:?}", pages::favorites_empty(listening, limit)))
}

/// 去除链接中的跟踪参数: [text] with its link's trackers off, else as it is. Off the main thread: a process's first link
/// compiles the table.
#[uniffi::export]
pub fn clean_link(text: String) -> String {
    calm(|| text.clone(), || trackers::clean(text.clone()))
}

/// The clipboard's history and favourites in the App Group's [dir].
#[derive(uniffi::Object)]
pub struct Clips(clips::Clips);

#[uniffi::export]
impl Clips {
    #[uniffi::constructor]
    pub fn new(dir: String) -> Arc<Self> {
        Arc::new(Self(clips::Clips::within(&dir, ROOM)))
    }

    /// Whether a restore's favourites wait: to be taken in with the process kept from suspension, as a read never takes
    /// them in.
    pub fn restored(&self) -> bool {
        calm(|| false, || self.0.restored())
    }

    pub fn take_in(&self) -> Result<(), TypingError> {
        told(self.0.take_in())
    }

    /// Whether a restore's favourites did not read, told once; no lock is taken.
    pub fn lost(&self) -> bool {
        calm(|| false, || self.0.lost())
    }

    /// Before an undo: those that wait still outlast it, and any later restore.
    pub fn keep_restored(&self) -> Result<(), TypingError> {
        told(self.0.keep_restored())
    }

    /// How many of a restore's favourites did not go in, told once; it writes.
    pub fn left_out(&self) -> Result<u32, TypingError> {
        told(self.0.left_out())
    }

    /// [mask]: 隐藏敏感信息, the sensitive drawn as dots.
    pub fn list(&self, favorites: bool, mask: bool) -> Result<Vec<ClipCard>, TypingError> {
        told(self.0.cards(favorites, mask))
    }

    /// [list](Self::list) and 收藏's folders, of one read.
    pub fn page(&self, favorites: bool, mask: bool) -> Result<ClipPage, TypingError> {
        told(self.0.page(favorites, mask))
    }

    pub fn folders(&self) -> Result<Vec<String>, TypingError> {
        told(self.0.folders())
    }

    /// The kinds of a page's clips; off the main thread.
    pub fn kinds(&self, favorites: bool, mask: bool) -> Result<ClipKinds, TypingError> {
        told(self.0.kinds(favorites, mask))
    }

    /// The favourites whole, for a backup: 最近 never goes in one.
    pub fn favorites(&self) -> Result<Vec<Clip>, TypingError> {
        told(self.0.list(true))
    }

    /// [favorites](Self::favorites) and their folders, of one read.
    pub fn for_backup(&self) -> Result<ClipsForBackup, TypingError> {
        told(self.0.for_backup()).map(|(all, folders)| ClipsForBackup { all, folders })
    }

    pub fn get(&self, id: i64) -> Result<Option<Clip>, TypingError> {
        told(self.0.get(id))
    }

    /// False for one not kept: blank, too long or no room for any.
    pub fn add(&self, text: String, now: i64, limit: i32) -> Result<bool, TypingError> {
        told(self.0.add(text, now, limit))
    }

    /// A copy, [sensitive] as it was marked; the answer as [add](Self::add)'s.
    pub fn take(&self, text: String, sensitive: bool, now: i64, limit: i32) -> Result<bool, TypingError> {
        told(self.0.take(text, sensitive, now, limit)).map(|id| id.is_some())
    }

    /// How many of 最近 a limit takes, now gone.
    pub fn trim(&self, limit: i32) -> Result<u32, TypingError> {
        told(self.0.trim(limit))
    }

    /// `added`, `sensitive` (added, and in no backup), `already`, `gone` or `full`.
    pub fn favorite(&self, id: i64, now: i64) -> Result<String, TypingError> {
        told(self.0.favorite(id, now)).map(Into::into)
    }

    /// [favorite](Self::favorite) into [folder]; one that is a favourite already moves there: `moved`. `no_folder`: the clip
    /// is there, the folder is not, and nothing is changed.
    pub fn favorite_to(&self, id: i64, folder: String, now: i64) -> Result<String, TypingError> {
        told(self.0.favorite_to(id, &folder, now)).map(Into::into)
    }

    /// A favourite into [folder], "" for none: `moved`, `out`, `already`, `gone` or favorite_to's `no_folder`.
    pub fn set_folder(&self, id: i64, folder: String) -> Result<String, TypingError> {
        told(self.0.set_folder(id, &folder)).map(Into::into)
    }

    /// [keep]: the clip put into it, `said` being favorite_to's then (with `gone` and `full` the folder is made too), else
    /// `made`; `there`, `reserved` or `invalid`: none made.
    pub fn new_folder(&self, name: String, keep: Option<i64>, now: i64) -> Result<ClipFolderSaid, TypingError> {
        told(self.0.new_folder(&name, keep, now))
    }

    /// `renamed`, `there`, `reserved`, `invalid` or `gone`.
    pub fn rename_folder(&self, old: String, name: String) -> Result<ClipFolderSaid, TypingError> {
        told(self.0.rename_folder(&old, &name))
    }

    /// [by] places right, left below 0; false where it stays.
    pub fn move_folder(&self, name: String, by: i32) -> Result<bool, TypingError> {
        told(self.0.move_folder(&name, by))
    }

    /// Its favourites stay, in none; nil where there is no such folder.
    pub fn delete_folder(&self, name: String) -> Result<Option<ClipFolderUndo>, TypingError> {
        told(self.0.delete_folder(&name))
    }

    /// Those put into another folder meanwhile stay there; false after a clearing: nothing is put back.
    pub fn undo_folder(&self, undo: ClipFolderUndo) -> Result<bool, TypingError> {
        told(self.0.undo_folder(undo))
    }

    /// nil where it is no favourite now; [keeps]: 最近 would keep it.
    pub fn unfavorite(&self, id: i64, now: i64, keeps: bool) -> Result<Option<UnfavoredClip>, TypingError> {
        told(self.0.unfavorite(id, now, keeps))
    }

    pub fn move_first(&self, id: i64, now: i64) -> Result<(), TypingError> {
        told(self.0.move_first(id, now))
    }

    /// Pasted: each of 最近 moves first, the last the first.
    pub fn used(&self, ids: Vec<i64>, now: i64) -> Result<(), TypingError> {
        told(self.0.used(&ids, now))
    }

    /// `saved`, `trimmed` (saved, older ones of 最近 gone for its room), `blank`, `long`, `gone` or `full`.
    pub fn set_text(&self, id: i64, text: String) -> Result<String, TypingError> {
        told(self.0.set_text(id, text)).map(Into::into)
    }

    /// One of 最近, or with no id all of it.
    pub fn delete_recent(&self, id: Option<i64>) -> Result<ClipUndo, TypingError> {
        told(self.0.delete(id))
    }

    /// False where the favourites have no room for one.
    pub fn undo(&self, undo: ClipUndo) -> Result<bool, TypingError> {
        told(self.0.undo(undo))
    }

    /// The favourites too, and a file that does not read.
    pub fn clear(&self, now: i64) -> Result<(), TypingError> {
        told(self.0.clear(now))
    }
}
