//! 快速输入 and the clipboard for ArkTS: `youmo-kept` through N-API. A failure's message is the system's, with nothing of
//! the user's in it.

use crate::backup::BackupFavorite;
use crate::ohos::{Engine, KeyReply, failed};
use napi_derive_ohos::napi;
use napi_ohos::bindgen_prelude::{AsyncTask, Uint8Array, Utf16String};
use napi_ohos::{Env, Result, Task};
use std::io;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, PoisonError, RwLock};
use youmo_board::clipboard_kinds as kinds;
use youmo_board::clipboard_pages as pages;
use youmo_host::quickphrase_book::files;
use youmo_kept::clips::{
    self, Clip, ClipCard, ClipFolderSaid, ClipFolderUndo, ClipKinds, ClipPage, ClipUndo, UnfavoredClip,
};
use youmo_kept::files::Trouble;
use youmo_kept::lists::Lists;
use youmo_kept::panel::{self, ClipChip, ClipChosen, ClipTarget, GivenPhrases, PhraseMenu, page};
use youmo_kept::phrases::{self, ImportedPhrases, QuickPhrase, QuickPhraseList, RemovedPhrase};
use youmo_typist::typist::UserList;

/// A failure as the pages say it after 没能保存：.
pub(crate) fn why(e: &io::Error) -> String {
    match Trouble::of(e) {
        Some(t @ Trouble::Unread) => format!("{}（{e}）", t.said()),
        Some(t) => t.said().into(),
        None => e.to_string(),
    }
}

fn told<T>(done: io::Result<T>) -> Result<T> {
    done.map_err(|e| failed(why(&e)))
}

/// Which [Trouble] a failure here is, by its message, all that ArkTS has of it: `Busy`, `Full` or `Unread`; "" for another.
#[napi(catch_unwind)]
pub fn kept_trouble(message: String) -> String {
    let of = [Trouble::Busy, Trouble::Full, Trouble::Unread].into_iter().find(|t| message.starts_with(t.said()));
    of.map(|t| format!("{t:?}")).unwrap_or_default()
}

/// 常用词's file ([common]) or 自定义短语's under [host], written over with a page's [text]: false, nothing written, where
/// it is no longer [was], what the page read.
#[napi(catch_unwind)]
pub fn put_list(host: String, common: bool, was: String, text: String) -> Result<bool> {
    let list = if common { UserList::CommonWords } else { UserList::Phrases };
    told(Lists::new(&host).put(list, &was, &text))
}

/// The user's quick phrases under the data group's host directory; in the keyboard one for each engine.
#[napi]
pub struct QuickPhrases(pub(crate) GivenPhrases);

#[napi]
impl QuickPhrases {
    #[napi(constructor, catch_unwind)]
    pub fn new(host: String) -> Self {
        Self(GivenPhrases::new(&host))
    }

    #[napi(catch_unwind)]
    pub fn list(&self) -> Result<QuickPhraseList> {
        told(self.0.files.list())
    }

    /// Whether 快速输入 last opened with none of the user's, as they did not read.
    #[napi(catch_unwind)]
    pub fn unread(&self) -> bool {
        self.0.unread
    }

    /// False for one whose key and content are another's.
    #[napi(catch_unwind)]
    pub fn put(&self, old: Option<QuickPhrase>, phrase: QuickPhrase, now: i64) -> Result<bool> {
        told(self.0.files.put(old, phrase, now))
    }

    #[napi(catch_unwind)]
    pub fn remove(&self, phrase: QuickPhrase) -> Result<Option<RemovedPhrase>> {
        told(self.0.files.remove(phrase))
    }

    #[napi(catch_unwind)]
    pub fn restore(&self, removed: RemovedPhrase) -> Result<bool> {
        told(self.0.files.restore(removed))
    }

    #[napi(catch_unwind)]
    pub fn add_folder(&self, name: String) -> Result<bool> {
        told(self.0.files.add_folder(&name))
    }

    #[napi(catch_unwind)]
    pub fn rename_folder(&self, old: String, name: String) -> Result<bool> {
        told(self.0.files.rename_folder(&old, &name))
    }

    #[napi(catch_unwind)]
    pub fn delete_folder(&self, name: String) -> Result<bool> {
        told(self.0.files.delete_folder(&name))
    }

    #[napi(catch_unwind)]
    pub fn import_file(&self, bytes: Uint8Array) -> Result<ImportedPhrases> {
        told(self.0.files.import(&bytes))
    }

    #[napi(catch_unwind)]
    pub fn export_file(&self) -> Result<String> {
        told(self.0.files.export())
    }

    #[napi(catch_unwind)]
    pub fn set_built_in(&self, name: String, on: bool) -> Result<()> {
        told(self.0.files.set_built_in(&name, on))
    }
}

/// What of it cannot be saved: `key`, `content` or `note`.
#[napi(catch_unwind)]
pub fn wrong_phrase(phrase: QuickPhrase) -> Option<String> {
    phrases::wrong(&phrase).map(Into::into)
}

/// A note as the file keeps it: one line, no spaces around it.
#[napi(catch_unwind)]
pub fn phrase_note(text: String) -> String {
    files::note(&text)
}

/// `reserved` or `invalid` for a name a folder cannot have.
#[napi(catch_unwind)]
pub fn wrong_folder(name: String) -> Option<String> {
    let why = if files::reserved_folder(&name) { "reserved" } else { "invalid" };
    (!files::valid_folder(&name)).then(|| why.into())
}

#[napi]
impl Engine {
    /// 快速输入 opened with the files as they are now; those it was last given where they do not read.
    #[napi(catch_unwind)]
    pub fn quick_phrase(&mut self, phrases: &mut QuickPhrases, learning: bool) -> Result<KeyReply> {
        phrases.0.open(&mut self.typist, learning).map(Into::into).map_err(failed)
    }

    /// The menu of 快速输入's entry at `index` of its whole list; none for ＋添加.
    #[napi(catch_unwind)]
    pub fn phrase_menu(&self, index: i32) -> Result<Option<PhraseMenu>> {
        panel::phrase_menu(&self.typist, index).map_err(failed)
    }

    /// One of [phrases] deleted or put back from its open list: the list as it is now.
    #[napi(catch_unwind)]
    pub fn phrases_changed(&mut self, phrases: &mut QuickPhrases) -> Result<KeyReply> {
        phrases.0.changed(&self.typist).map(Into::into).map_err(failed)
    }

    /// After a pick in 快速输入 or 简繁: when its phrase was last used, and the settings file the toggle changed, written.
    #[napi(catch_unwind)]
    pub fn keep_phrases(&self, phrases: &QuickPhrases) -> Result<()> {
        told(phrases.0.keep(&self.typist))
    }

    /// 切词 of a clip: its first `most` units, at the model's words.
    #[napi(catch_unwind)]
    pub fn clip_pieces(&self, text: Utf16String, most: u32) -> ClipPieces {
        ClipPieces(panel::ClipPieces::of(&text, most as usize, Some(&self.typist)))
    }

    /// 删除前一个词: how many units of `before` go.
    #[napi(catch_unwind)]
    pub fn word_before(&self, before: Utf16String) -> u32 {
        panel::word_before(&before, Some(&self.typist)).units as u32
    }

    /// The readings a search matches by; none, and Latin letters still match.
    #[napi(catch_unwind)]
    pub fn clip_search(&self) -> ClipSearch {
        ClipSearch::of(panel::ClipSearch::of(Some(&self.typist)))
    }
}

/// [Engine::clip_pieces] with no engine: 汉字 one by one.
#[napi(catch_unwind)]
pub fn plain_clip_pieces(text: Utf16String, most: u32) -> ClipPieces {
    ClipPieces(panel::ClipPieces::of(&text, most as usize, None))
}

/// The candidate the command `name` picks of what is typed (`typing`), and not of English's words; null: none.
#[napi(catch_unwind)]
pub fn command_picks(name: String, typing: bool, english: bool) -> Option<i32> {
    use youmo_board::shortcut::{KeyCommand, picks};
    picks(KeyCommand::of_key(&name)?, typing, english)
}

/// [Engine::word_before] with no engine: a 汉字 at a time.
#[napi(catch_unwind)]
pub fn plain_word_before(before: Utf16String) -> u32 {
    panel::word_before(&before, None).units as u32
}

/// [Engine::clip_search] with no engine: by letters, no pinyin.
#[napi(catch_unwind)]
pub fn plain_clip_search() -> ClipSearch {
    ClipSearch::of(panel::ClipSearch::of(None))
}

#[napi]
pub struct ClipPieces(panel::ClipPieces);

#[napi]
impl ClipPieces {
    #[napi(catch_unwind)]
    pub fn texts(&self) -> Vec<Utf16String> {
        self.0.texts().map(Into::into).collect()
    }

    /// Whether the text goes on past the pieces.
    #[napi(catch_unwind)]
    pub fn cut(&self) -> bool {
        self.0.cut
    }

    /// The pieces picked, in their order, as one text.
    #[napi(catch_unwind)]
    pub fn join(&self, picked: Vec<u32>) -> String {
        self.0.join(&picked)
    }

    /// The pieces picked once a sweep from [anchor] is at [at], [before] picked already.
    #[napi(catch_unwind)]
    pub fn swept(&self, before: Vec<u32>, anchor: u32, at: i32) -> Vec<u32> {
        self.0.swept(&before, anchor, at)
    }
}

/// A finger moved [dx], [dy] from where it went down over the pieces: none under [slop], true sideways (a sweep that
/// picks), false a scroll.
#[napi(catch_unwind)]
pub fn sweep_starts(dx: f64, dy: f64, slop: f64) -> Option<bool> {
    youmo_board::clipboard_chunks::starts_swipe(dx as f32, dy as f32, slop as f32)
}

/// Which way a sweep at [y] scrolls the pieces, [height] high: -1 up, 1 down, 0 not; [min_y], [max_y] the farthest it was,
/// [band] an edge's height.
#[napi(catch_unwind)]
pub fn sweep_scrolls(y: f64, min_y: f64, max_y: f64, height: f64, band: f64, slop: f64) -> i32 {
    let far = (min_y as f32, max_y as f32);
    youmo_board::clipboard_chunks::scroll_direction(y as f32, far, height as i32, band as i32, slop as f32)
}

/// `shown`: the text around the match, which is from `start` to `end` of it.
#[napi(object)]
pub struct ClipHit {
    pub id: i64,
    pub shown: Utf16String,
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

// shared with the searches on libuv's threads: a begin waits for those running to end
type Shared = Arc<RwLock<panel::ClipSearch>>;

// the last find_later asked: one queued behind it is answered by none, not a scan ArkTS throws away
#[napi]
pub struct ClipSearch(Shared, Arc<AtomicU64>);

impl ClipSearch {
    fn of(search: panel::ClipSearch) -> Self {
        ClipSearch(Arc::new(RwLock::new(search)), Arc::new(AtomicU64::new(0)))
    }
}

fn found(search: &Shared, typed: &str, before: u32, chars: u32) -> Vec<ClipHit> {
    let hit = |h: panel::Hit| ClipHit {
        id: h.id,
        shown: String::from_utf16_lossy(&h.shown).into(),
        start: h.at.start as u32,
        end: h.at.end as u32,
        favorite: h.favorite,
        folder: h.folder,
        actions: names(h.actions),
    };
    let search = search.read().unwrap_or_else(PoisonError::into_inner);
    search.find(typed, before as usize, chars as usize).into_iter().map(hit).collect()
}

#[napi]
impl ClipSearch {
    /// The clips as they are now, those of the page it is opened on first; 最近 only while the history is on.
    #[napi(catch_unwind)]
    pub fn begin(&mut self, clips: &Clips, favorites: bool, listening: bool) -> Result<()> {
        // no copy is marked here: one that came marked is always dots, as in the lists
        told(self.0.write().unwrap_or_else(PoisonError::into_inner).begin(&clips.0, favorites, listening, true))
    }

    #[napi(catch_unwind)]
    pub fn find(&self, typed: String, before: u32, chars: u32) -> Vec<ClipHit> {
        found(&self.0, &typed, before, chars)
    }

    /// [find] on libuv's thread: a history with no limit is searched off the UI thread, as Android and iOS do.
    #[napi(catch_unwind)]
    pub fn find_later(&self, typed: String, before: u32, chars: u32) -> AsyncTask<ClipFinding> {
        let (last, n) = (self.1.clone(), self.1.fetch_add(1, Ordering::Relaxed) + 1);
        AsyncTask::new(ClipFinding { search: self.0.clone(), last, n, typed, before, chars })
    }
}

pub struct ClipFinding {
    search: Shared,
    last: Arc<AtomicU64>,
    n: u64,
    typed: String,
    before: u32,
    chars: u32,
}

impl Task for ClipFinding {
    type Output = Vec<ClipHit>;
    type JsValue = Vec<ClipHit>;

    fn compute(&mut self) -> Result<Vec<ClipHit>> {
        if self.last.load(Ordering::Relaxed) != self.n {
            return Ok(Vec::new());
        }
        // a panic here would end the app: on libuv's thread nothing catches it
        catch_unwind(AssertUnwindSafe(|| found(&self.search, &self.typed, self.before, self.chars)))
            .map_err(|_| failed("the clipboard search panicked".into()))
    }

    fn resolve(&mut self, _env: Env, hits: Vec<ClipHit>) -> Result<Vec<ClipHit>> {
        Ok(hits)
    }
}

/// A clip's long-press menu, Android's names for its lines (`Favorite`, `MoveFirst`, …); none of them sensitive here,
/// as HarmonyOS marks no copy so.
#[napi(catch_unwind)]
pub fn clip_actions(favorites: bool, first: bool) -> Vec<String> {
    names(pages::actions(page(favorites), false, false, first, false))
}

/// What the panel's page shows: `List`, `Empty` or `EnableListening`.
#[napi(catch_unwind)]
pub fn clip_page_shows(favorites: bool, listening: bool, empty: bool) -> String {
    format!("{:?}", pages::shows(page(favorites), listening, empty))
}

/// Whether the panel opens on 收藏: on the page `remembered` (its setting's text), unless something was copied since it was left.
#[napi(catch_unwind)]
pub fn clip_opens_favorites(remembered: String, copies_at_leave: i64, copies: i64, listening: bool) -> bool {
    pages::opening(page(remembered == "Favorites"), copies_at_leave, copies, listening, None) == page(true)
}

/// The filter's row, the user's folders of 收藏 in it; none of it where there is nothing to choose.
#[napi(catch_unwind)]
pub fn clip_chips(favorites: bool, folders: Vec<String>, offered: u32) -> Vec<ClipChip> {
    panel::clip_chips(favorites, &folders, offered)
}

/// What is still chosen once 收藏 is read again: a folder while it is there, a kind while any is of it.
#[napi(catch_unwind)]
pub fn clip_chosen_kept(chosen: ClipChosen, folders: Vec<String>, offered: u32) -> ClipChosen {
    panel::clip_chosen_kept(&chosen, &folders, offered)
}

/// The second menu's lines; `now`: 移到分类's, the folder the favourite is in ("" for none), none for 收藏到….
#[napi(catch_unwind)]
pub fn clip_targets(folders: Vec<String>, now: Option<String>) -> Vec<ClipTarget> {
    panel::clip_targets(&folders, now.as_deref())
}

/// A folder's long-press menu: `Rename`, `Left`, `Right`, `Delete`.
#[napi(catch_unwind)]
pub fn clip_folder_menu(folders: Vec<String>, name: String) -> Vec<String> {
    panel::clip_folder_menu(&folders, &name)
}

/// The kind still chosen (a bit, 0 for 全部) once a page's clips hold the kinds `offered`.
#[napi(catch_unwind)]
pub fn clip_kind_kept(chosen: u32, offered: u32) -> u32 {
    kinds::kept(chosen as u8, offered as u8).into()
}

/// The filter's row in a panel `height` vp high: its own height, how far below it a finger still means it, whether it
/// stays as the cards scroll.
#[napi(object)]
pub struct ClipFilterRow {
    pub height: f64,
    pub reach: f64,
    pub stays: bool,
}

#[napi(catch_unwind)]
pub fn clip_filter_row(height: f64) -> ClipFilterRow {
    ClipFilterRow {
        height: kinds::ROW_DP.into(),
        reach: kinds::ROW_REACH_DP.into(),
        stays: kinds::row_stays(height as f32),
    }
}

pub struct ClipTelling {
    clips: clips::Clips,
    favorites: bool,
}

impl Task for ClipTelling {
    type Output = ClipKinds;
    type JsValue = ClipKinds;

    fn compute(&mut self) -> Result<ClipKinds> {
        // a panic here would end the app: on libuv's thread nothing catches it
        catch_unwind(AssertUnwindSafe(|| told(self.clips.kinds(self.favorites, true))))
            .unwrap_or_else(|_| Err(failed("the clips' kinds panicked".into())))
    }

    fn resolve(&mut self, _env: Env, told: ClipKinds) -> Result<ClipKinds> {
        Ok(told)
    }
}

/// Whether the panel's ⏎ shows: a paste stays (`locked`, or `returns` off), in any field.
#[napi(catch_unwind)]
pub fn clip_shows_enter(locked: bool, returns: bool) -> bool {
    pages::shows_enter(locked, returns)
}

/// Whether 快速输入's list opens: the list chosen, 快速输入 just `entered`, nothing typed.
#[napi(catch_unwind)]
pub fn quick_list_opens(list: bool, entered: bool, typed_empty: bool) -> bool {
    youmo_board::quick_list::opens(list, entered, typed_empty)
}

/// Whether 快速输入's list gives the keys back: `quick` over, or letters typed.
#[napi(catch_unwind)]
pub fn quick_list_closes(quick: bool, typed_empty: bool) -> bool {
    youmo_board::quick_list::closes(quick, typed_empty)
}

/// Why there are no favourites: `LongPressARecent`, `TurnOnHistory` or `LimitIsZero`.
#[napi(catch_unwind)]
pub fn clip_favorites_empty(listening: bool, limit: i32) -> String {
    format!("{:?}", pages::favorites_empty(listening, limit))
}

#[napi(object)]
pub struct ClipsForBackup {
    pub all: Vec<BackupFavorite>,
    pub folders: Vec<String>,
}

fn backed_up(c: Clip) -> BackupFavorite {
    BackupFavorite { text: c.text, time: c.time, sensitive: c.sensitive, folder: c.folder }
}

/// The clipboard's history and favourites in the data group's clipboard directory.
#[napi]
pub struct Clips(clips::Clips);

#[napi]
impl Clips {
    #[napi(constructor, catch_unwind)]
    pub fn new(dir: String) -> Self {
        Self(clips::Clips::new(&dir))
    }

    /// A restore's favourites that wait beside the clips put among them, as any read here does.
    #[napi(catch_unwind)]
    pub fn take_in(&self) -> Result<()> {
        told(self.0.take_in())
    }

    /// Whether they wait still: a read shows the clips without those it cannot take in.
    #[napi(catch_unwind)]
    pub fn restored(&self) -> bool {
        self.0.restored()
    }

    /// Whether a restore's favourites did not read, told once.
    #[napi(catch_unwind)]
    pub fn lost(&self) -> bool {
        self.0.lost()
    }

    /// Before an undo: those that wait still outlast it, and any later restore.
    #[napi(catch_unwind)]
    pub fn keep_restored(&self) -> Result<()> {
        told(self.0.keep_restored())
    }

    /// For a backup: 收藏 alone, nothing of 最近.
    #[napi(catch_unwind)]
    pub fn favorites(&self) -> Result<Vec<BackupFavorite>> {
        told(self.0.list(true)).map(|all| all.into_iter().map(backed_up).collect())
    }

    /// [favorites](Self::favorites) and their folders, of one read.
    #[napi(catch_unwind)]
    pub fn for_backup(&self) -> Result<ClipsForBackup> {
        let (all, folders) = told(self.0.for_backup())?;
        Ok(ClipsForBackup { all: all.into_iter().map(backed_up).collect(), folders })
    }

    /// The kinds of a page's clips, told on libuv's thread.
    #[napi(catch_unwind)]
    pub fn kinds_later(&self, favorites: bool) -> AsyncTask<ClipTelling> {
        AsyncTask::new(ClipTelling { clips: self.0.clone(), favorites })
    }

    #[napi(catch_unwind)]
    pub fn list(&self, favorites: bool) -> Result<Vec<ClipCard>> {
        told(self.0.cards(favorites, true))
    }

    /// [list](Self::list) and 收藏's folders, of one read.
    #[napi(catch_unwind)]
    pub fn page(&self, favorites: bool) -> Result<ClipPage> {
        told(self.0.page(favorites, true))
    }

    #[napi(catch_unwind)]
    pub fn folders(&self) -> Result<Vec<String>> {
        told(self.0.folders())
    }

    #[napi(catch_unwind)]
    pub fn get(&self, id: i64) -> Result<Option<Clip>> {
        told(self.0.get(id))
    }

    /// Its id, the first of 最近; none for one not kept: blank, too long or no room for any.
    #[napi(catch_unwind)]
    pub fn add(&self, text: String, now: i64, limit: i32) -> Result<Option<i64>> {
        // HarmonyOS marks no copy as sensitive
        told(self.0.take(text, false, now, limit))
    }

    #[napi(catch_unwind)]
    pub fn trim(&self, limit: i32) -> Result<u32> {
        told(self.0.trim(limit))
    }

    /// `added`, `already` or `gone`.
    #[napi(catch_unwind)]
    pub fn favorite(&self, id: i64, now: i64) -> Result<String> {
        told(self.0.favorite(id, now)).map(Into::into)
    }

    /// Into a folder: `added`, `moved` (a favourite already, there now), `already`, `gone`, `full`, or `no_folder`: the clip is
    /// there, the folder is not, and nothing is changed.
    #[napi(catch_unwind)]
    pub fn favorite_to(&self, id: i64, folder: String, now: i64) -> Result<String> {
        told(self.0.favorite_to(id, &folder, now)).map(Into::into)
    }

    /// A favourite into a folder, "" for none: `moved`, `out`, `already`, `gone` or favorite_to's `no_folder`.
    #[napi(catch_unwind)]
    pub fn set_folder(&self, id: i64, folder: String) -> Result<String> {
        told(self.0.set_folder(id, &folder)).map(Into::into)
    }

    /// `keep`: the clip put into it, `said` being favorite_to's then (with `gone` and `full` the folder is made too), else
    /// `made`; `there`, `reserved` or `invalid`: none made.
    #[napi(catch_unwind)]
    pub fn new_folder(&self, name: String, keep: Option<i64>, now: i64) -> Result<ClipFolderSaid> {
        told(self.0.new_folder(&name, keep, now))
    }

    /// `renamed`, `there`, `reserved`, `invalid` or `gone`.
    #[napi(catch_unwind)]
    pub fn rename_folder(&self, old: String, name: String) -> Result<ClipFolderSaid> {
        told(self.0.rename_folder(&old, &name))
    }

    /// `by` places right, left below 0; false where it stays.
    #[napi(catch_unwind)]
    pub fn move_folder(&self, name: String, by: i32) -> Result<bool> {
        told(self.0.move_folder(&name, by))
    }

    /// Its favourites stay, in none.
    #[napi(catch_unwind)]
    pub fn delete_folder(&self, name: String) -> Result<Option<ClipFolderUndo>> {
        told(self.0.delete_folder(&name))
    }

    /// Those put into another folder meanwhile stay there; false after a clearing: nothing is put back.
    #[napi(catch_unwind)]
    pub fn undo_folder(&self, undo: ClipFolderUndo) -> Result<bool> {
        told(self.0.undo_folder(undo))
    }

    /// None where it is no favourite now; `keeps`: 最近 would keep it.
    #[napi(catch_unwind)]
    pub fn unfavorite(&self, id: i64, now: i64, keeps: bool) -> Result<Option<UnfavoredClip>> {
        told(self.0.unfavorite(id, now, keeps))
    }

    #[napi(catch_unwind)]
    pub fn move_first(&self, id: i64, now: i64) -> Result<()> {
        told(self.0.move_first(id, now))
    }

    #[napi(catch_unwind)]
    pub fn used(&self, ids: Vec<i64>, now: i64) -> Result<()> {
        told(self.0.used(&ids, now))
    }

    /// False where it is gone, or the text cannot be kept.
    #[napi(catch_unwind)]
    pub fn set_text(&self, id: i64, text: String) -> Result<bool> {
        told(self.0.set_text(id, text)).map(|done| matches!(done, "saved" | "trimmed"))
    }

    /// One of 最近, or with no id all of it.
    #[napi(catch_unwind)]
    pub fn delete_recent(&self, id: Option<i64>) -> Result<ClipUndo> {
        told(self.0.delete(id))
    }

    #[napi(catch_unwind)]
    pub fn undo(&self, undo: ClipUndo) -> Result<()> {
        told(self.0.undo(undo)).map(|_| ())
    }

    /// The favourites too, and a file that does not read.
    #[napi(catch_unwind)]
    pub fn clear(&self, now: i64) -> Result<()> {
        told(self.0.clear(now))
    }
}
