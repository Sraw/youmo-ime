//! The N-API surface ArkTS imports (`import { Engine } from 'libyoumo_ohos.so'`): [Engine] over a [Typist] and
//! [scene_build] over youmo-scene, every call on the thread that made it (the extension's ArkTS thread). Conversions
//! only; the logic is the typist's and the scene's.

use crate::clears::{FieldCleared, FieldRestored, FieldTaken, Sides};
use crate::dictionaries_door::{Merging, PackAt, merging};
use crate::editing::{self, FieldEdit};
use crate::ink;
use crate::layout_page;
use crate::layouts;
use crate::packs;
use crate::scene::{self, SceneSize};
use napi_derive_ohos::napi;
use napi_ohos::bindgen_prelude::{ArrayBuffer, AsyncTask, Function, Uint8Array, Utf16String};
use napi_ohos::threadsafe_function::{ThreadsafeFunctionCallMode, UnknownReturnValue};
use napi_ohos::{Env, Error, Result, Status, Task};
use std::collections::{BTreeMap, HashMap};
use std::ffi::{CString, c_char, c_int, c_uint};
use std::fs::File;
use std::io::Read;
use std::os::fd::BorrowedFd;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use youmo_board::finger_menu::cells;
use youmo_board::handwriting::{Stroke, Writes};
use youmo_board::ink_keys::InkAction;
use youmo_board::letter_board::marked;
use youmo_board::popup_layout::preview_left;
use youmo_board::popup_motion::Move;
use youmo_board::preview_label;
use youmo_board::shortcut::KeyCommand;
use youmo_board::theme_boards;
use youmo_engine::user::word_lists;
use youmo_kept::lists::Lists;
use youmo_scene::wire::{LayoutText, PopupAsk, Sizes, ThemeText};
use youmo_typist::common_words;
use youmo_typist::menu;
use youmo_typist::methods::{self, Named};
use youmo_typist::opener::Opener as Policy;
use youmo_typist::rare_chars::{Level as RareLevel, RarePage, Row, Search};
use youmo_typist::touch::{KeyBox, Tap};
use youmo_typist::typist::{
    self, ItemList, ItemRow, Key, Level, PhraseLine, Removed, Reply, TakenBack, Typist, WordKind, WordPut, WordRow,
};
use youmo_typist::word_files::{self, BatchRow, Order, Prepared, Refusal, Source};

#[link(name = "hilog_ndk.z")]
unsafe extern "C" {
    fn OH_LOG_Print(kind: c_int, level: c_int, domain: c_uint, tag: *const c_char, fmt: *const c_char, ...) -> c_int;
}

// the ArkTS side's domain and tag, so `hilog | grep youmo` shows both
const DOMAIN: c_uint = 0x5970;
const LOG_APP: c_int = 0;

// the class is public; the message private, since an engine's message can quote what was typed
pub(crate) fn hilog(level: Level, class: &str, message: &str) {
    crate::logged(level, class, message);
    print(level, class, message, c"%{public}s: %{private}s");
}

/// A line of numbers alone (a talk's timings, the cores it ran on): public, so a phone's log shows it, as Android's
/// `voice talk:` is in every build's.
pub(crate) fn hilog_numbers(class: &str, message: &str) {
    crate::journal::note(Level::Info, class, message);
    print(Level::Info, class, message, c"%{public}s: %{public}s");
}

fn print(level: Level, class: &str, message: &str, format: &std::ffi::CStr) {
    let level = match level {
        Level::Debug => 3,
        Level::Info => 4,
        Level::Warn => 5,
        Level::Error => 6,
    };
    let text = |s: &str| CString::new(s.replace('\0', " ")).unwrap_or_default();
    let (class, message) = (text(class), text(message));
    // SAFETY: NUL-terminated strings that outlive the call, [format]'s two `%s` for two of them
    unsafe {
        OH_LOG_Print(LOG_APP, level, DOMAIN, c"youmo".as_ptr(), format.as_ptr(), class.as_ptr(), message.as_ptr());
    }
}

fn opening() {
    typist::set_sink(hilog);
}

/// `youmo_typist::fonts::FontTexts`.
#[napi(object)]
pub struct FontTexts {
    pub emoji: Vec<String>,
    pub text: Vec<String>,
}

/// What the `index`th of a list's words says now, and the variables text it is filled in from.
#[napi(object)]
pub struct LiveWord {
    pub index: i32,
    pub text: String,
    pub template: String,
}

fn live(words: Vec<typist::LiveWord>) -> Vec<LiveWord> {
    words.into_iter().map(|w| LiveWord { index: w.index, text: w.text, template: w.template }).collect()
}

/// What one key or pick does to the field and the bar (`Reply`), with JS's names.
#[napi(object)]
pub struct KeyReply {
    pub commit: String,
    pub delete_before: i32,
    pub preedit: String,
    /// Where the cursor is in [preedit], in UTF-16 units.
    pub preedit_cursor: i32,
    /// The syllables of [preedit] a tap lists, each its first and last place one after another, and which is listed, -1
    /// for none.
    pub code_syllables: Vec<i32>,
    pub syllable_listed: i32,
    /// The places of [preedit] read as other keys than typed, as [code_syllables].
    pub corrected: Vec<i32>,
    pub candidates: Vec<String>,
    pub predicting: bool,
    pub total: i32,
    pub lead: i32,
    pub lead_in: i64,
    pub handed_back: bool,
    pub syllables: Vec<String>,
    pub syllables_id: i32,
    /// [syllables] as the screen reader says them where that is not as shown (a key's letter as 字母 A); empty: as shown.
    pub syllables_said: Vec<String>,
    pub hints: Vec<String>,
    pub readings: Vec<Vec<String>>,
    /// Those of [candidates] of variables; a pick names one by its text in [candidates].
    pub live: Vec<LiveWord>,
    pub aux: String,
    pub quick_phrase: bool,
    pub add_phrase: bool,
    /// A page's highlighted candidate, -1 for the whole list; [vertical]: the page laid out top to bottom.
    pub page_cursor: i32,
    pub vertical: bool,
    /// 展开候选's bar: lone characters only, as the engine lists them.
    pub singles_only: bool,
    /// The candidate bar's 形: shown, and lit.
    pub aux_code_offered: bool,
    pub aux_code_on: bool,
    /// [preedit] is written over the keys, not typed.
    pub inking: bool,
}

/// Where a finger pressed a typing key, in vp: [chars] what each of those keys types (`typingChars`), [boxes] four numbers apiece
/// (left, top, right, bottom), [hit] the one pressed.
#[napi(object)]
pub struct RecentCleared {
    pub from_minute: i32,
    pub said: String,
}

#[napi(object)]
pub struct KeyTap {
    pub chars: String,
    pub boxes: Vec<f64>,
    pub hit: u32,
    pub x: f64,
    pub y: f64,
}

#[napi(object)]
pub struct CandidatePage {
    pub words: Vec<String>,
    pub readings: Vec<Vec<String>>,
    /// The small text after each word, as [KeyReply]'s; none where no word has one.
    pub hints: Vec<String>,
    /// Those of variables, `index` from the page's start.
    pub live: Vec<LiveWord>,
}

/// A line of a candidate's menu ([menu::MenuLine]).
#[napi(object)]
pub struct MenuLine {
    pub id: i32,
    pub label: String,
    pub enabled: bool,
    pub then: Vec<MenuLine>,
}

impl From<menu::MenuLine> for MenuLine {
    fn from(l: menu::MenuLine) -> Self {
        MenuLine { id: l.id, label: l.label, enabled: l.enabled, then: l.then.into_iter().map(Into::into).collect() }
    }
}

/// What a tap on it did ([menu::MenuDone]).
#[napi(object)]
pub struct MenuDone {
    pub reply: KeyReply,
    pub said: String,
    pub undo: i64,
    pub copy: Option<String>,
}

impl From<menu::MenuDone> for MenuDone {
    fn from(d: menu::MenuDone) -> Self {
        MenuDone { reply: d.reply.into(), said: d.said, undo: d.undo, copy: d.copy }
    }
}

#[napi(object)]
pub struct TableBoard {
    // in order: the keyboard compares it with the last one
    pub labels: BTreeMap<String, String>,
    pub roots: BTreeMap<String, String>,
    pub keys: String,
    pub look_up_key: bool,
    pub looking_up: bool,
}

#[napi(object)]
pub struct TypedCleared {
    pub reply: KeyReply,
    /// [Engine::retype] types it again.
    pub again: bool,
}

impl From<Reply> for KeyReply {
    fn from(r: Reply) -> Self {
        KeyReply {
            commit: r.commit,
            delete_before: r.delete_before,
            preedit: r.preedit,
            preedit_cursor: r.preedit_cursor,
            code_syllables: r.code_syllables,
            syllable_listed: r.syllable_listed,
            corrected: r.corrected,
            candidates: r.candidates,
            predicting: r.predicting,
            total: r.total,
            lead: r.lead,
            lead_in: r.lead_in,
            handed_back: r.handed_back,
            syllables: r.syllables,
            syllables_id: r.syllables_id,
            syllables_said: r.syllables_said,
            hints: r.hints,
            readings: r.readings,
            live: live(r.live),
            aux: r.aux,
            quick_phrase: r.quick_phrase,
            add_phrase: r.add_phrase,
            page_cursor: r.page_cursor,
            vertical: r.vertical,
            singles_only: r.singles_only,
            aux_code_offered: r.aux_code_offered,
            aux_code_on: r.aux_code_on,
            inking: r.inking,
        }
    }
}

pub(crate) fn failed(e: String) -> Error {
    Error::new(Status::GenericFailure, e)
}

/// [typist]'s, opened for one task: what it found is found all the same, so a close that failed is the log's.
pub(crate) fn close_after(mut typist: Typist) {
    if let Err(e) = typist.close(0) {
        hilog(Level::Warn, "a task's engine", &e);
    }
}

/// A file the text pack lacks, lying in [fd] as `getRawFdSync` gives a HAP's rawfile: the app's own assets.
#[napi(object)]
pub struct LentFile {
    pub name: String,
    pub fd: i32,
    pub offset: i64,
    pub length: i64,
}

pub(crate) fn borrowed(fd: i32) -> Result<File> {
    // borrow_raw asserts -1 away: a clean error instead
    if fd < 0 {
        return Err(failed("no such file".into()));
    }
    // SAFETY: the caller holds fd open for this call; only a duplicate of it is kept
    let file = unsafe { BorrowedFd::borrow_raw(fd) }.try_clone_to_owned().map_err(|e| failed(e.to_string()))?;
    Ok(File::from(file))
}

/// Opens engines by one policy (`youmo-typist`'s): a pack that failed is not tried again until it changes; a learning
/// directory that is busy or cannot be written yet gives an engine that learns in memory ([Engine::keeps] false).
#[napi]
pub struct Opener {
    policy: Policy,
}

fn engine(opened: std::result::Result<Option<Typist>, String>, pack: PackAt) -> Result<Option<Engine>> {
    let Some(mut typist) = opened.map_err(failed)? else { return Ok(None) };
    typist.show_whole_list().map_err(failed)?;
    Ok(Some(Engine { typist, merging: merging(pack) }))
}

#[napi]
impl Opener {
    #[napi(constructor, catch_unwind)]
    pub fn new() -> Self {
        opening();
        Opener { policy: Policy::new() }
    }

    /// [data]: the text pack's `.youmopack` or a directory of its files; [userDir]: where learning is kept, none for
    /// memory alone; [offsetMs]: the time zone's offset now. Null when this same pack failed before; throws when it
    /// does not open now.
    #[napi(catch_unwind)]
    pub fn open(&self, data: String, user_dir: Option<String>, offset_ms: i32) -> Result<Option<Engine>> {
        let opened = self.policy.open(Path::new(&data), user_dir.as_deref().map(Path::new), offset_ms, Duration::ZERO);
        engine(opened, PackAt::Path(data.into()))
    }

    /// The same over a pack lying in [fd] from [offset] for [length] bytes, as `getRawFdSync` gives a HAP's rawfile,
    /// with the files it lacks [lent]; every fd is the caller's to close.
    #[napi(catch_unwind)]
    pub fn within(
        &self,
        fd: i32,
        offset: i64,
        length: i64,
        lent: Vec<LentFile>,
        user_dir: Option<String>,
        offset_ms: i32,
    ) -> Result<Option<Engine>> {
        let (pack, lent) = regions(fd, offset, length, lent)?;
        let at = PackAt::Within(borrowed(fd)?, offset as u64, length as u64);
        let opened = self.policy.open_within(
            pack,
            offset as u64,
            length as u64,
            PACK_NAME,
            lent,
            user_dir.as_deref().map(Path::new),
            offset_ms,
            Duration::ZERO,
        );
        engine(opened, at)
    }
}

pub(crate) const PACK_NAME: &str = "text.youmopack";

// files lent beside a pack, as the typist takes them
pub(crate) type Lent = Vec<(String, File, u64, u64)>;

// the pack's file and the [lent] ones of this call's own, their regions checked
pub(crate) fn regions(fd: i32, offset: i64, length: i64, lent: Vec<LentFile>) -> Result<(File, Lent)> {
    let bad = |fd: i32, offset: i64, length: i64| fd < 0 || offset < 0 || length < 0;
    if bad(fd, offset, length) || lent.iter().any(|l| bad(l.fd, l.offset, l.length)) {
        return Err(failed("no such region".to_string()));
    }
    let own = |l: LentFile| Ok((l.name, borrowed(l.fd)?, l.offset as u64, l.length as u64));
    Ok((borrowed(fd)?, lent.into_iter().map(own).collect::<Result<_>>()?))
}

#[napi]
pub struct Engine {
    pub(crate) typist: Typist,
    pub(crate) merging: Mutex<Merging>,
}

#[napi]
impl Engine {
    /// Whether what it learns is kept (false: in memory, the learning directory not writable yet).
    #[napi(catch_unwind)]
    pub fn keeps(&self) -> bool {
        self.typist.keeps()
    }

    /// Each punctuation key's first mark, as the keys and their long presses show it.
    #[napi(catch_unwind)]
    pub fn punctuation_keys(&self) -> HashMap<String, String> {
        self.typist.punctuation_keys().into_iter().collect()
    }

    /// [key]: a character as typed, or `space`, `backspace`, `enter`, `pageUp`, `pageDown`, `keypad:<digit>`; [tap]
    /// where the finger touched it.
    #[napi(catch_unwind)]
    pub fn key(&mut self, key: String, learning: bool, tap: Option<KeyTap>) -> Result<KeyReply> {
        // the key's name is not in the message: the log is public, a name is what was typed
        let k = Key::named(&key).ok_or_else(|| failed("no such key".to_string()))?;
        let Some(tap) = tap else { return self.typist.key(k, learning).map(Into::into).map_err(failed) };
        let at = |b: &[f64; 4]| b.map(|v| v as f32);
        let keys: Vec<KeyBox> = (marked(&tap.chars).into_iter().zip(tap.boxes.as_chunks::<4>().0.iter().map(at)))
            .map(|((char, stacked), [left, top, right, bottom])| KeyBox { char, left, top, right, bottom, stacked })
            .collect();
        let tap = Tap { keys: &keys, hit: tap.hit as usize, x: tap.x as f32, y: tap.y as f32 };
        self.typist.key_at(k, tap, learning).map(Into::into).map_err(failed)
    }

    /// A held candidate's menu ([Typist::menu]): [index] on the page shown if [paged], else of the whole list.
    #[napi(catch_unwind)]
    pub fn menu(&mut self, index: i32, text: Utf16String, paged: bool, learning: bool) -> Result<Vec<MenuLine>> {
        let text = lossy(Some(text)).unwrap_or_default();
        let lines = self.typist.menu(index, &text, paged, learning).map_err(failed)?;
        Ok(lines.into_iter().map(Into::into).collect())
    }

    /// A tap on the line [id] of the menu last asked for.
    #[napi(catch_unwind)]
    pub fn menu_act(&mut self, id: i32) -> Result<MenuDone> {
        self.typist.menu_act(id).map(Into::into).map_err(failed)
    }

    /// 撤销 of the act whose `undo` was [token].
    #[napi(catch_unwind)]
    pub fn undo_act(&mut self, token: i64) -> Result<MenuDone> {
        self.typist.undo_act(token).map(Into::into).map_err(failed)
    }

    /// The [index]th candidate, as [candidates] counts; nothing where it no longer is [text].
    #[napi(catch_unwind)]
    pub fn pick(&mut self, index: i32, text: String, learning: bool) -> Result<KeyReply> {
        self.typist.pick(index, &text, learning).map(Into::into).map_err(failed)
    }

    /// A tap on the code row, before its code point [at].
    #[napi(catch_unwind)]
    pub fn move_cursor(&mut self, at: i32) -> Result<KeyReply> {
        self.typist.move_cursor(at).map(Into::into).map_err(failed)
    }

    /// A tap within the code row's text: the cursor there too, and the syllable it falls in listed.
    #[napi(catch_unwind)]
    pub fn tap_code(&mut self, at: i32) -> Result<KeyReply> {
        self.typist.tap_code(at).map(Into::into).map_err(failed)
    }

    /// 联想's words put away, what the engine knows of the text kept.
    #[napi(catch_unwind)]
    pub fn drop_predictions(&mut self) -> Result<KeyReply> {
        self.typist.drop_predictions().map(Into::into).map_err(failed)
    }

    /// Whether to say now, this once, that the input method in use orders by the user's picks since the upgrade
    /// ([Typist::take_order_notice]).
    #[napi(catch_unwind)]
    pub fn take_order_notice(&mut self, learning: bool) -> Result<bool> {
        self.typist.take_order_notice(learning).map_err(failed)
    }

    #[napi(catch_unwind)]
    pub fn filters_by_strokes(&self) -> bool {
        self.typist.filters_by_strokes()
    }

    #[napi(catch_unwind)]
    pub fn glides(&self) -> bool {
        self.typist.glides()
    }

    /// [path] and [centres] as `TouchAct`'s of a glide; none where it reads as nothing.
    #[napi(catch_unwind)]
    pub fn glide(
        &mut self,
        path: Vec<f64>,
        centres: Vec<f64>,
        shift: bool,
        caps_lock: bool,
        learning: bool,
    ) -> Result<Option<KeyReply>> {
        let path = path.into_iter().map(|v| v as f32).collect();
        let centres: Vec<_> =
            centres.as_chunks::<3>().0.iter().map(|c| (c[0] as u16, (c[1] as f32, c[2] as f32))).collect();
        self.typist.glide(path, &centres, (shift, caps_lock), learning).map(|r| r.map(Into::into)).map_err(failed)
    }

    /// 清除 of what is typed.
    #[napi(catch_unwind)]
    pub fn clear_typed(&mut self, learning: bool) -> Result<TypedCleared> {
        let (reply, again) = self.typist.clear_typed(learning).map_err(failed)?;
        Ok(TypedCleared { reply: reply.into(), again })
    }

    /// It typed again; null where it cannot be.
    #[napi(catch_unwind)]
    pub fn retype(&mut self, learning: bool) -> Result<Option<KeyReply>> {
        Ok(self.typist.retype(learning).map_err(failed)?.map(Into::into))
    }

    /// The whole list's first candidate committed and the rest of what is typed dropped.
    #[napi(catch_unwind)]
    pub fn commit_first(&mut self, learning: bool) -> Result<KeyReply> {
        self.typist.commit_first(learning).map(Into::into).map_err(failed)
    }

    /// The input methods the text pack has the data for, by Android's names (`engine-pinyin`, `engine-wubi`, …,
    /// `keyboard-us`; `engine-t9` is pinyin's nine keys).
    #[napi(catch_unwind)]
    pub fn methods(&self) -> Vec<String> {
        self.typist.methods()
    }

    /// Whether the text pack has 五笔 98's tables; without them `WubiVersion` `98` types 86's.
    #[napi(catch_unwind)]
    pub fn has_wubi98(&self) -> bool {
        self.typist.has_wubi98()
    }

    /// `AuxCode`'s values whose table the text pack does not have (all but 自然码 before v5).
    #[napi(catch_unwind)]
    pub fn aux_codes_lacking(&self) -> Vec<String> {
        self.typist.aux_codes_lacking()
    }

    /// Types with [name] (one of [methods]) from now on: what is typed goes in as Return commits it. Null where it
    /// was the input method already.
    #[napi(catch_unwind)]
    pub fn set_method(&mut self, name: String, learning: bool) -> Result<Option<KeyReply>> {
        Ok(self.typist.set_method(&name, learning).map_err(failed)?.map(Into::into))
    }

    /// The input method typed with.
    #[napi(catch_unwind)]
    pub fn method(&self) -> String {
        self.typist.method().to_string()
    }

    /// The table typed with, as its keyboard shows it; null for another input method. [compact]: 紧凑 height; [shown]: the keyboard shown,
    /// [own]: of a layout's own groups.
    #[napi(catch_unwind)]
    pub fn table_board(&self, compact: bool, shown: String, own: bool) -> Result<Option<TableBoard>> {
        let each = |l: Vec<(char, String)>| l.into_iter().map(|(c, t)| (c.to_string(), t)).collect();
        let board = self.typist.table_board(compact, &shown, own).map_err(failed)?;
        Ok(board.map(|b| TableBoard {
            labels: each(b.labels),
            roots: each(b.roots),
            keys: b.keys,
            look_up_key: b.look_up_key,
            looking_up: b.looking_up,
        }))
    }

    /// The text before the cursor where the engine did not put it ([Typist::field]).
    #[napi(catch_unwind)]
    pub fn field(
        &mut self,
        before: Utf16String,
        after: Option<Utf16String>,
        selected: bool,
        started: bool,
        learning: bool,
    ) -> Result<()> {
        let (before, after) = (lossy(Some(before)).unwrap_or_default(), lossy(after));
        self.typist.field(&before, after.as_deref(), selected, started, learning).map_err(failed)
    }

    /// The cursor moved, and [field] tells at once where to ([Typist::moved]).
    #[napi(catch_unwind)]
    pub fn moved(&mut self) -> Result<KeyReply> {
        self.typist.moved().map(Into::into).map_err(failed)
    }

    /// 自定义短语 and 常用词 deleted from a held candidate are written under the data group's [host] directory.
    #[napi(catch_unwind)]
    pub fn keep_lists(&self, host: String) {
        self.typist.keep_lists(Some(Lists::new(&host).saver()));
    }

    /// Pinyin by the nine keys or by letters; what is typed is dropped.
    #[napi(catch_unwind)]
    pub fn set_nine(&mut self, nine: bool) -> Result<KeyReply> {
        self.typist.set_nine(nine).map(Into::into).map_err(failed)
    }

    /// [count] candidates of the whole list from the [from]th, fewer at its end.
    #[napi(catch_unwind)]
    pub fn candidates(&self, from: i32, count: i32) -> Result<Vec<String>> {
        self.typist.candidates(from, count).map_err(failed)
    }

    /// The folders 快速输入's open list can be viewed by ('' 未分类); none where its entries are all in one.
    #[napi(catch_unwind)]
    pub fn quick_list_folders(&self) -> Result<Vec<String>> {
        self.typist.quick_list_folders().map_err(failed)
    }

    /// The candidates of the whole list of [folder]'s entries, ＋添加 last.
    #[napi(catch_unwind)]
    pub fn quick_list_rows(&self, folder: String) -> Result<Vec<i32>> {
        self.typist.quick_list_rows(&folder).map_err(failed)
    }

    /// [candidates] with their readings and hints, as [KeyReply]'s.
    #[napi(catch_unwind)]
    pub fn candidates_read(&self, from: i32, count: i32) -> Result<CandidatePage> {
        let page = self.typist.candidates_read(from, count).map_err(failed)?;
        Ok(CandidatePage { words: page.words, readings: page.readings, hints: page.hints, live: live(page.live) })
    }

    /// What the [index]th of [candidates] says now, of variables; null for another.
    #[napi(catch_unwind)]
    pub fn candidate_now(&self, index: i32) -> Result<Option<String>> {
        self.typist.candidate_now(index).map_err(failed)
    }

    #[napi(catch_unwind)]
    pub fn reset(&mut self) -> Result<KeyReply> {
        self.typist.reset().map(Into::into).map_err(failed)
    }

    /// As [reset], but what is written on the keys goes in.
    #[napi(catch_unwind)]
    pub fn end_input(&mut self) -> Result<KeyReply> {
        self.typist.end_input().map(Into::into).map_err(failed)
    }

    #[napi(catch_unwind)]
    pub fn set_offset(&self, offset_ms: i32) {
        self.typist.set_offset(offset_ms);
    }

    /// [Typist::set_word_hints]: off in a password's, a URL's or an email's field, where English's keys type themselves.
    #[napi(catch_unwind)]
    pub fn set_word_hints(&mut self, on: bool) {
        self.typist.set_word_hints(on);
    }

    /// [Typist::set_corrects].
    #[napi(catch_unwind)]
    pub fn set_corrects(&mut self, on: bool) {
        self.typist.set_corrects(on);
    }

    /// [Typist::set_terminal].
    #[napi(catch_unwind)]
    pub fn set_terminal(&mut self, on: bool) -> Result<()> {
        self.typist.set_terminal(on).map_err(failed)
    }

    /// [level] `LOW`, `MEDIUM` or `HIGH` (which sentence models run where `ModelLevel` is `Auto`) and [options] by the
    /// settings schema's keys (`Fuzzy/Z_ZH`, `ShuangpinProfile`, `Wubi/Hint`, `EnglishSuggest`, …), a flag `True` or
    /// `False`; every other setting Android's default. Throws on a key or a value the schema does not have.
    #[napi(catch_unwind)]
    pub fn set_options(&self, level: String, options: HashMap<String, String>) -> Result<()> {
        self.typist.set_options(&level, &options.into_iter().collect::<Vec<_>>()).map_err(failed)
    }

    /// Android's 清空学到的: what was learned and the habits with it; with [all], the user's words, pins and blocks
    /// too (back to as installed). False if nothing was cleared.
    #[napi(catch_unwind)]
    pub fn clear_learned(&self, all: bool) -> Result<bool> {
        self.typist.clear_learned(all).map_err(failed)
    }

    /// 清掉最近 ([span] `TenMinutes`, `Hour`, `Today`): none where [clear_learned] answers false.
    #[napi(catch_unwind)]
    pub fn clear_recent(&self, span: String) -> Result<Option<RecentCleared>> {
        let done = self.typist.clear_recent(&span).map_err(failed)?;
        Ok(done.map(|c| RecentCleared { from_minute: c.from_minute, said: c.said }))
    }

    /// The emoji and the characters, one at a time, that candidates may hold and a font may lack.
    #[napi(catch_unwind)]
    pub fn font_asks(&self) -> FontTexts {
        let t = self.typist.fonts().asks();
        FontTexts { emoji: t.emoji, text: t.text }
    }

    /// Those of [fontAsks] the fonts lack: no candidates from now on.
    #[napi(catch_unwind)]
    pub fn fonts_lack(&self, lacking: FontTexts) -> Result<()> {
        let lacking = youmo_typist::fonts::FontTexts { emoji: lacking.emoji, text: lacking.text };
        self.typist.fonts().lack(lacking).map_err(failed)
    }

    /// The user's custom phrases as [formatPhrases] wrote them (empty: none, the built-in ones alone), 常用词 as
    /// [formatCommonWords] did, and 生僻字屏蔽 as [RareChars::updated] did (empty: off).
    #[napi(catch_unwind)]
    pub fn set_additions(&self, phrases: String, common_words: String, rare_chars: String) -> Result<()> {
        self.reload_additions(Some([phrases, common_words, rare_chars]))
    }

    /// The user's words of [kind] (`added`, `learned`, `blocked`) as the word page lists them.
    #[napi(catch_unwind)]
    pub fn user_words(&self, kind: String) -> Result<Vec<UserWord>> {
        let rows = self.typist.user_words(word_kind(&kind)?).map_err(failed)?;
        Ok(rows.into_iter().map(UserWord::from).collect())
    }

    /// The reading the dictionary gives [text], null when it has none (Android's `pinyinOf`, for the word page to fill
    /// in and the user to check).
    #[napi(catch_unwind)]
    pub fn pinyin_of(&self, text: String) -> Result<Option<String>> {
        self.typist.pinyin_of(&text).map_err(failed)
    }

    /// 添加词, or with [block] 屏蔽一个词; [pinyin] blank reads the word's own. `put` with the pinyin used, `unknown`
    /// (no reading found) or `invalid` (the pinyin does not read it).
    #[napi(catch_unwind)]
    pub fn put_word(&self, text: String, pinyin: String, block: bool) -> Result<WordPutting> {
        self.typist.put_word(&text, &pinyin, block).map(Into::into).map_err(failed)
    }

    /// Deletes [words] as listed of [kind]: added ones untypeable, learned forgotten, blocked shown again. How many
    /// were there, and the text [undo_removal] takes; none where the disk refused it, nothing deleted.
    #[napi(catch_unwind)]
    pub fn remove_words(&self, kind: String, words: Vec<UserWord>) -> Result<WordsRemoved> {
        let rows: Vec<WordRow> = words.into_iter().map(WordRow::from).collect();
        self.typist.remove_words(word_kind(&kind)?, &rows).map(Into::into).map_err(failed)
    }

    /// The words [undo] removed, back as they were: `done`, `gone` (too long ago, or cleared since), `failed` (the disk)
    /// or `full` (an import the user's words have no room for).
    #[napi(catch_unwind)]
    pub fn undo_removal(&self, undo: String) -> Result<String> {
        Ok(match self.typist.undo_removal(&undo).map_err(failed)? {
            TakenBack::Done => "done",
            TakenBack::Gone => "gone",
            TakenBack::Failed => "failed",
            TakenBack::Full => "full",
        }
        .to_string())
    }

    /// 编辑: [word], listed of [kind], made the added word [text] [pinyin]; the old one as it was unless `put`.
    #[napi(catch_unwind)]
    pub fn edit_word(&self, kind: String, word: UserWord, text: String, pinyin: String) -> Result<WordPutting> {
        self.typist.edit_word(word_kind(&kind)?, &word.into(), &text, &pinyin).map(Into::into).map_err(failed)
    }

    /// What the user set on words, of [list] (`pins`, `no_predict`, `demoted`, `table_blocks`), as Android lists it.
    #[napi(catch_unwind)]
    pub fn list_items(&self, list: String) -> Result<Vec<LearnedItem>> {
        let rows = self.typist.list_items(item_list(&list)?).map_err(failed)?;
        Ok(rows.into_iter().map(LearnedItem::from).collect())
    }

    /// Takes [items] as listed off [list]. How many were there.
    #[napi(catch_unwind)]
    pub fn remove_items(&self, list: String, items: Vec<LearnedItem>) -> Result<u32> {
        let rows: Vec<ItemRow> = items.into_iter().map(ItemRow::from).collect();
        let n = self.typist.remove_items(item_list(&list)?, &rows).map_err(failed)?;
        Ok(u32::try_from(n).unwrap_or(u32::MAX))
    }

    /// Android's 导出: the whole user library as a learning backup into the file [to].
    #[napi(catch_unwind)]
    pub fn export_words(&self, to: String) -> Result<Exported> {
        let made = self.typist.export_words(Path::new(&to)).map_err(failed)?;
        Ok(Exported { install: made.install.to_string(), empty: made.empty })
    }

    /// Android's 退回恢复前: the learning as it was before the last restore was merged in.
    #[napi(catch_unwind)]
    pub fn revert_words(&self) -> Result<()> {
        self.typist.revert_words().map_err(failed)
    }

    /// Once a restore was merged as an engine opened on [dir]: its imported words past what the keyboard's memory holds
    /// taken back, how many.
    #[napi(catch_unwind)]
    pub fn trim_restored(&self, dir: String) -> Result<u32> {
        let n = self.typist.trim_restored(Path::new(&dir), word_files::MAX_WORDS).map_err(failed)?;
        Ok(u32::try_from(n).unwrap_or(u32::MAX))
    }

    /// Imports [from], which [prepareImport] wrote of the file named [name] and said holds [words] (null: a backup).
    /// One that throws may have done part of it; importing it again does the rest.
    #[napi(catch_unwind)]
    pub fn import_prepared(&self, from: String, name: String, words: Option<u32>) -> Result<ImportDone> {
        let n = |n: u64| u32::try_from(n).unwrap_or(u32::MAX);
        let words = words.map(|w| w as usize);
        let (done, dropped) =
            self.typist.import_within(Path::new(&from), &name, words, word_files::MAX_WORDS).map_err(failed)?;
        let none = |outcome: &str| ImportDone {
            outcome: outcome.into(),
            imported: 0,
            added: 0,
            blocked: 0,
            unread: 0,
            dropped: n(dropped),
        };
        Ok(match done {
            word_files::ImportDone::Words { imported, added, blocked, unread } => ImportDone {
                outcome: "words".into(),
                imported: n(imported),
                added: n(added),
                blocked: n(blocked),
                unread: n(unread),
                dropped: 0,
            },
            word_files::ImportDone::Restored => none("restored"),
            word_files::ImportDone::Undropped => none("undropped"),
            word_files::ImportDone::Unsaved => none("unsaved"),
            word_files::ImportDone::Full => none("full"),
            word_files::ImportDone::Gone => none("gone"),
        })
    }

    /// 导入的词: the lists imported, the newest first, those with nothing left to undo left out.
    #[napi(catch_unwind)]
    pub fn import_batches(&self) -> Result<Vec<ImportBatch>> {
        let rows = self.typist.import_batches().map_err(failed)?;
        Ok(rows.into_iter().map(|b| ImportBatch { id: b.id, file: b.file, day: b.day, left: b.left }).collect())
    }

    /// 撤掉这批: [batch] as listed, the user's own words and another batch's staying. How many went.
    #[napi(catch_unwind)]
    pub fn drop_import(&self, batch: ImportBatch) -> Result<u32> {
        let ImportBatch { id, file, day, left } = batch;
        let n = self.typist.drop_import(&BatchRow { id, file, day, left }).map_err(failed)?.unwrap_or(0);
        Ok(u32::try_from(n).unwrap_or(u32::MAX))
    }

    /// 「用我的输入习惯」: off, nothing is learned and nothing learned is used, the blocks apart. An engine opens with
    /// it on.
    #[napi(catch_unwind)]
    pub fn set_use_habits(&self, on: bool) -> Result<()> {
        self.typist.set_use_habits(on).map_err(failed)
    }

    /// 九键's 按键字母, `t9_letters` as Android stores it: the nine keys type by them, quick input's keys too. Not mid-word.
    #[napi(catch_unwind)]
    pub fn set_nine_letters(&self, text: String) -> Result<()> {
        self.typist.set_nine_letters(&text).map_err(failed)
    }

    /// The letters' groups of pinyin's layout where they are its own, null for none. Not mid-word.
    #[napi(catch_unwind)]
    pub fn set_own_keys(&self, groups: Option<Vec<String>>) -> Result<()> {
        self.typist.set_own_keys(groups).map_err(failed)
    }

    /// 句首自动大写: whether a word offered at a sentence's start has a capital. Not mid-word.
    #[napi(catch_unwind)]
    pub fn set_sentence_caps(&self, on: bool) -> Result<()> {
        self.typist.set_sentence_caps(on).map_err(failed)
    }

    /// True once the learning directory this engine opened without (not writable yet: el2 before the first unlock)
    /// can be written: close it and open another, which reads the learning there.
    #[napi(catch_unwind)]
    pub fn user_dir_ready(&self) -> bool {
        self.typist.user_dir_ready()
    }

    /// The messages since the last take, oldest first; each went to hilog as it came.
    #[napi(catch_unwind)]
    pub fn take_logs(&self) -> Vec<String> {
        self.typist.take_logs()
    }

    /// Closes the engine, waiting up to [timeoutMs] for its writes; false if they outlast it.
    #[napi(catch_unwind)]
    pub fn close(&mut self, timeout_ms: u32) -> Result<bool> {
        self.typist.close(u64::from(timeout_ms)).map_err(failed)
    }
}

/// The keyboard's next step ([ink::Turn]): [kind] `reading`, `key` (the held one, by [key]) or `unloadable`.
#[napi(object)]
pub struct InkTurn {
    pub kind: String,
    pub key: u32,
}

// x and y in turn, as the canvas draws them
fn points(strokes: Vec<Stroke>) -> Vec<Vec<f64>> {
    strokes.iter().map(|s| s.iter().map(|&v| f64::from(v)).collect()).collect()
}

/// The ink's colour as 0xAARRGGBB and width, and the alpha of the texts and icons of the keys written on.
#[napi(object)]
pub struct SceneWritten {
    pub color: u32,
    pub width_dp: f64,
    pub faded: f64,
}

/// The toolbar's 手写 works with [method] and the field.
#[napi(catch_unwind)]
pub fn handwriting_offered(method: String, password: bool) -> bool {
    youmo_board::handwriting::offered(&method, password)
}

/// What is typed goes to quick input, Unicode or a lookup; the input method's label alone is none.
#[napi(catch_unwind)]
pub fn temp_mode(aux: String, code_empty: bool, quick_input: bool) -> bool {
    youmo_board::handwriting::temp_mode(&aux, code_empty, quick_input)
}

/// ... and the keys shown now are written on: [temp_mode] quick input or Unicode, [letters] shown.
#[napi(catch_unwind)]
pub fn handwriting_writable(
    method: String,
    password: bool,
    temp_mode: bool,
    letters: bool,
    touch_exploring: bool,
) -> bool {
    youmo_board::handwriting::writable(&method, password, temp_mode, letters, touch_exploring)
}

/// The test library's alone: the reading turn gave, each `<text><score>` as ink/check's golden.tsv has it.
#[cfg(feature = "replay")]
#[napi]
impl Handwriting {
    #[napi(catch_unwind)]
    pub fn given(&self) -> Vec<String> {
        let told = |r: &youmo_engine::handwriting::InkReading| {
            r.texts.iter().zip(&r.scores).map(|(t, s)| format!("{}{s:.4}", String::from_utf16_lossy(t))).collect()
        };
        self.inner.given().map(told).unwrap_or_default()
    }
}

/// Handwriting on the keys ([ink::Handwriting]), every call on the thread that made it; times in ms of one clock.
#[napi]
pub struct Handwriting {
    inner: ink::Handwriting,
}

#[napi]
impl Handwriting {
    /// [notice] is called, on this thread, when [turn] may have something.
    #[napi(constructor, catch_unwind)]
    pub fn new(notice: Function<'_, (), UnknownReturnValue>) -> Result<Self> {
        opening();
        // weak: a run going does not keep the keyboard's thread from ending
        let notice = notice.build_threadsafe_function::<()>().weak::<true>().build()?;
        let notify = move || {
            // what it throws ends here: uncaught, it would end the process
            notice.call_with_return_value((), ThreadsafeFunctionCallMode::NonBlocking, |done, _| {
                let _ = done.inspect_err(|e| hilog(Level::Error, "handwriting's notice", &e.reason));
                Ok(())
            });
        };
        Ok(Handwriting { inner: ink::Handwriting::new(ink::load, notify) })
    }

    /// [engine] was opened, null when it was closed: the models are its text pack's, and what was written is dropped.
    #[napi(catch_unwind)]
    pub fn engine(&mut self, engine: Option<&Engine>) {
        self.inner.engine(engine.map(|e| &e.typist));
    }

    #[napi(catch_unwind)]
    pub fn loadable(&self) -> bool {
        self.inner.loadable()
    }

    #[napi(catch_unwind)]
    pub fn warm_up(&mut self) {
        self.inner.warm_up();
    }

    /// Whether the letters are written on now: 手写 [open], [method] the input method typed with.
    #[napi(catch_unwind)]
    pub fn writes(&self, open: bool, method: String, password: bool, temp_mode: bool, touch_exploring: bool) -> bool {
        self.inner.writes(Writes { open, im: &method, password, temp_mode, touch_exploring, ..Default::default() })
    }

    #[napi(catch_unwind)]
    pub fn set_pause(&mut self, ms: i64) {
        self.inner.set_pause(ms);
    }

    #[napi(catch_unwind)]
    pub fn down(&mut self, engine: Option<&Engine>, x: f64, y: f64) {
        self.inner.down(engine.map(|e| &e.typist), x as f32, y as f32);
    }

    /// The pen's points since the last call, x and y in turn.
    #[napi(catch_unwind)]
    pub fn moved(&mut self, points: Vec<f64>) {
        points.as_chunks().0.iter().for_each(|&[x, y]| self.inner.moved(x as f32, y as f32));
    }

    #[napi(catch_unwind)]
    pub fn up(&mut self, now: i64) {
        self.inner.up(now);
    }

    #[napi(catch_unwind)]
    pub fn cancel(&mut self, now: i64) {
        self.inner.cancel(now);
    }

    /// When [tick] is due, -1 for never.
    #[napi(catch_unwind)]
    pub fn wake_at(&self) -> i64 {
        Some(self.inner.wake_at()).filter(|&at| at != i64::MAX).unwrap_or(-1)
    }

    #[napi(catch_unwind)]
    pub fn tick(&mut self, now: i64) -> Option<Vec<Vec<f64>>> {
        self.inner.tick(now).map(points)
    }

    #[napi(catch_unwind)]
    pub fn written(&self) -> bool {
        self.inner.written()
    }

    #[napi(catch_unwind)]
    pub fn busy(&self) -> bool {
        self.inner.busy()
    }

    #[napi(catch_unwind)]
    pub fn strokes(&self) -> Vec<Vec<f64>> {
        points(self.inner.strokes())
    }

    #[napi(catch_unwind)]
    pub fn wipe(&mut self) {
        self.inner.wipe();
    }

    #[napi(catch_unwind)]
    pub fn restart(&mut self) {
        self.inner.restart();
    }

    #[napi(catch_unwind)]
    pub fn press(&mut self, engine: Option<&Engine>, key: u32) -> bool {
        self.inner.press(engine.map(|e| &e.typist), key)
    }

    /// [action]: `backspace` or `engine` (any other key the engine gets), else a key it does not get.
    #[napi(catch_unwind)]
    pub fn took(&mut self, engine: Option<&Engine>, action: String, now: i64) -> bool {
        let action = match action.as_str() {
            "backspace" => InkAction::Backspace(None),
            "engine" => InkAction::Engine,
            _ => InkAction::Other,
        };
        self.inner.took(engine.map(|e| &e.typist), action, now)
    }

    #[napi(catch_unwind)]
    pub fn turn(&mut self) -> Option<InkTurn> {
        let (kind, key) = match self.inner.turn()? {
            ink::Turn::Reading => ("reading", 0),
            ink::Turn::Key(key) => ("key", key),
            ink::Turn::Unloadable => ("unloadable", 0),
        };
        Some(InkTurn { kind: kind.to_string(), key })
    }

    #[napi(catch_unwind)]
    pub fn deliver(&mut self, engine: &mut Engine, learning: bool) -> Option<KeyReply> {
        self.inner.deliver(&mut engine.typist, learning).map(Into::into)
    }

    #[napi(catch_unwind)]
    pub fn go_on(&mut self, engine: &mut Engine, learning: bool) -> Option<KeyReply> {
        self.inner.go_on(&mut engine.typist, learning).map(Into::into)
    }

    #[napi(catch_unwind)]
    pub fn told_again(&mut self, engine: &mut Engine, learning: bool) -> Option<KeyReply> {
        self.inner.told_again(&mut engine.typist, learning).map(Into::into)
    }

    #[napi(catch_unwind)]
    pub fn followed(&mut self, engine: &Engine) -> Option<Vec<Vec<f64>>> {
        self.inner.followed(&engine.typist).map(points)
    }

    #[napi(catch_unwind)]
    pub fn close(&mut self) {
        self.inner.close();
    }
}

/// Text read before the cursor, which may begin inside a surrogate pair: a String argument is not checked.
pub(crate) fn lossy(text: Option<Utf16String>) -> Option<String> {
    text.map(|t| String::from_utf16_lossy(&t))
}

/// The user's input methods and the one typed with ([methods::InputMethods]).
#[napi]
#[derive(Default)]
pub struct InputMethods {
    inner: methods::InputMethods,
}

#[napi]
impl InputMethods {
    #[napi(constructor, catch_unwind)]
    pub fn new() -> Self {
        Self::default()
    }

    #[napi(catch_unwind)]
    pub fn current(&self) -> String {
        self.inner.current()
    }

    #[napi(catch_unwind)]
    pub fn enabled(&self) -> Vec<String> {
        self.inner.enabled().to_vec()
    }

    #[napi(catch_unwind)]
    pub fn set_listed(&mut self, list: Vec<String>) {
        self.inner.set_listed(list);
    }

    #[napi(catch_unwind)]
    pub fn set_available(&mut self, available: Vec<String>) {
        self.inner.set_available(available);
    }

    #[napi(catch_unwind)]
    pub fn next(&mut self) -> bool {
        self.inner.switch_next()
    }

    #[napi(catch_unwind)]
    pub fn choose(&mut self, name: String) {
        self.inner.choose(&name);
    }

    /// 🌐 at `now_ms` (f64: JS's number), `quick` the setting: after a pause back to the one used before.
    #[napi(catch_unwind)]
    pub fn switch_quick(&mut self, now_ms: f64, quick: bool) -> bool {
        self.inner.switch_quick(now_ms as i64, quick)
    }

    /// 中英切换; false with nothing to go to.
    #[napi(catch_unwind)]
    pub fn switch_language(&mut self) -> bool {
        self.inner.switch_language()
    }

    /// 长按空格's 在当前输入法和第一个输入法之间切换; false with no other to go to.
    #[napi(catch_unwind)]
    pub fn switch_first(&mut self) -> bool {
        self.inner.switch_first()
    }

    /// The command `name`'s switch to an input method: whether it is in the user's list; null for another command.
    #[napi(catch_unwind)]
    pub fn switch_named(&mut self, name: String) -> Option<bool> {
        let im = KeyCommand::of_key(&name)?.method()?;
        Some(self.inner.switch_named(im) != Named::NotAdded)
    }

    /// Where 🌐 would go now, for 选输入法's finger.
    #[napi(catch_unwind)]
    pub fn quick_target(&self, now_ms: f64, quick: bool) -> Option<String> {
        self.inner.quick_target(now_ms as i64, quick)
    }

    /// The one in use before the current, to keep across restarts.
    #[napi(catch_unwind)]
    pub fn previous(&self) -> Option<String> {
        self.inner.previous()
    }

    #[napi(catch_unwind)]
    pub fn restore_previous(&mut self, previous: Option<String>) {
        self.inner.restore_previous(previous);
    }
}

/// The field's editing session ([editing::Editing]); used on the keyboard's thread alone.
#[napi]
pub struct Editing {
    inner: editing::Editing,
}

fn away(away: editing::Away) -> String {
    match away {
        editing::Away::No => "no",
        editing::Away::Aside => "aside",
        editing::Away::Unsure => "unsure",
        editing::Away::Yes => "yes",
    }
    .into()
}

/// [editing::Since].
#[napi(object)]
pub struct AsideSince {
    pub typed: String,
    pub deleted: i32,
    pub other: bool,
    pub stood: bool,
    pub thrown: Vec<String>,
    pub lacked: bool,
    pub sent: bool,
}

/// A text [Editing::turned_away] put aside, `rest` of it to be offered: `same` the field it was thrown at, `before` and `after` its text as read (1000
/// on each side), [since] what was done there, [pending] a preview or a word half typed stands in it.
#[napi(catch_unwind)]
pub fn aside_now(
    text: String,
    rest: String,
    before: Option<Utf16String>,
    after: Option<Utf16String>,
    same: bool,
    since: AsideSince,
    pending: bool,
) -> String {
    let (before, after) = (lossy(before), lossy(after));
    let field = before.as_deref().zip(after.as_deref());
    let AsideSince { typed, deleted, other, stood, thrown, lacked, sent } = since;
    let since =
        editing::Since { typed, deleted: deleted.max(0) as usize, other, stood, pending, thrown, lacked, sent, rest };
    away(editing::aside_now(&text, field, same, &since))
}

#[napi]
impl Editing {
    #[napi(constructor, catch_unwind)]
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        Editing { inner: editing::Editing::default() }
    }

    #[napi(catch_unwind)]
    pub fn start(&mut self) {
        self.inner.start();
    }

    #[napi(catch_unwind)]
    pub fn same_field(&mut self, before: Option<Utf16String>, cursor: Option<i32>) -> bool {
        self.inner.same_field(editing::Read { before: lossy(before).as_deref(), cursor })
    }

    #[napi(catch_unwind)]
    pub fn placed(&self) -> bool {
        self.inner.placed()
    }

    #[napi(catch_unwind)]
    pub fn start_code(&mut self, password: bool, plain: bool, previews: bool) {
        self.inner.start_code(password, plain, previews);
    }

    #[napi(catch_unwind)]
    pub fn place_code(&mut self, in_field: bool, code: String) -> Vec<FieldEdit> {
        self.inner.place_code(in_field, &code)
    }

    #[napi(catch_unwind)]
    pub fn code_in_field(&self) -> bool {
        self.inner.code_in_field()
    }

    #[napi(catch_unwind)]
    pub fn code_fell_back(&mut self) {
        self.inner.code_fell_back();
    }

    #[napi(catch_unwind)]
    pub fn without_code(&self, before: Utf16String) -> String {
        self.inner.without_code(lossy(Some(before)).unwrap_or_default())
    }

    #[napi(catch_unwind)]
    pub fn place_without_code(&mut self, at: i32) -> i32 {
        self.inner.place_without_code(at)
    }

    #[napi(catch_unwind)]
    pub fn place(&mut self, at: i32) {
        self.inner.place(at);
    }

    #[napi(catch_unwind)]
    pub fn deletes(&self, commit: String, delete: i32, word: String) -> i32 {
        self.inner.deletes(&commit, delete, &word)
    }

    #[napi(catch_unwind)]
    pub fn reply(
        &mut self,
        commit: String,
        delete: i32,
        word: String,
        typed: String,
        before: Option<Utf16String>,
        cursor: Option<i32>,
    ) -> Vec<FieldEdit> {
        self.inner.reply(&commit, delete, &word, &typed, editing::Read { before: lossy(before).as_deref(), cursor })
    }

    /// What the field is asked before answer, and erase.
    #[napi(catch_unwind)]
    pub fn answer_asks(&self, commit: String, delete: i32, word: String, key: String, pairing: bool) -> editing::Asks {
        self.inner.answer_asks(&commit, delete, &word, &key, pairing)
    }

    /// A word waits for a slow field: step is to be asked again, though the field tells nothing more.
    #[napi(catch_unwind)]
    pub fn owes(&self) -> bool {
        self.inner.owes()
    }

    #[napi(catch_unwind)]
    pub fn erase_asks(&self, pairing: bool) -> editing::Asks {
        self.inner.erase_asks(pairing)
    }

    #[napi(catch_unwind)]
    #[allow(clippy::too_many_arguments)]
    pub fn answer(
        &mut self,
        commit: String,
        delete: i32,
        word: String,
        key: String,
        typed: String,
        pairing: bool,
        before: Option<Utf16String>,
        cursor: Option<i32>,
        after: Option<Utf16String>,
    ) -> Vec<FieldEdit> {
        let (before, after) = (lossy(before), lossy(after));
        let read = editing::Read { before: before.as_deref(), cursor };
        self.inner.answer(&commit, delete, &word, &key, &typed, pairing, read, after.as_deref())
    }

    #[napi(catch_unwind)]
    pub fn replace(
        &mut self,
        text: String,
        replacing: String,
        pairing: bool,
        before: Option<Utf16String>,
        cursor: Option<i32>,
        after: Option<Utf16String>,
    ) -> Vec<FieldEdit> {
        let (before, after) = (lossy(before), lossy(after));
        let read = editing::Read { before: before.as_deref(), cursor };
        self.inner.replace(&text, &replacing, pairing, read, after.as_deref())
    }

    #[napi(catch_unwind)]
    pub fn erase(
        &mut self,
        pairing: bool,
        before: Option<Utf16String>,
        cursor: Option<i32>,
        after: Option<Utf16String>,
    ) -> Vec<FieldEdit> {
        let (before, after) = (lossy(before), lossy(after));
        self.inner.erase(pairing, editing::Read { before: before.as_deref(), cursor }, after.as_deref())
    }

    #[napi(catch_unwind)]
    pub fn steps(&self) -> bool {
        self.inner.steps()
    }

    #[napi(catch_unwind)]
    pub fn step(&mut self, before: Option<Utf16String>, cursor: Option<i32>, typing: bool) -> Vec<FieldEdit> {
        self.inner.step(editing::Read { before: lossy(before).as_deref(), cursor }, typing)
    }

    #[napi(catch_unwind)]
    pub fn quote_open(&self) -> bool {
        self.inner.quote_open()
    }

    #[napi(catch_unwind)]
    pub fn quote_left_open(&self) -> bool {
        self.inner.quote_left_open()
    }

    #[napi(catch_unwind)]
    pub fn sure(&mut self, before: Option<Utf16String>, cursor: Option<i32>) -> bool {
        self.inner.sure(editing::Read { before: lossy(before).as_deref(), cursor })
    }

    #[napi(catch_unwind)]
    pub fn begin_select(
        &mut self,
        at: Option<i32>,
        before: Option<Utf16String>,
        selected: Utf16String,
        after: Option<Utf16String>,
    ) {
        let (before, selected, after) = (lossy(before), lossy(Some(selected)), lossy(after));
        let selected = selected.as_deref().unwrap_or_default();
        self.inner.begin_select(at, Sides { before: before.as_deref(), selected, after: after.as_deref() });
    }

    #[napi(catch_unwind)]
    pub fn stop_swipes(&mut self) {
        self.inner.stop_swipes();
    }

    #[napi(catch_unwind)]
    pub fn swipe_told(&self) -> bool {
        self.inner.swipe_told()
    }

    #[napi(catch_unwind)]
    pub fn refused(&self) -> bool {
        self.inner.refused()
    }

    #[napi(catch_unwind)]
    pub fn reach_swipe_select(&mut self) {
        self.inner.reach_swipe_select();
    }

    #[napi(catch_unwind)]
    pub fn swipe_waits(&mut self) -> bool {
        self.inner.swipe_waits()
    }

    #[napi(catch_unwind)]
    pub fn begin_swipe_select(
        &mut self,
        at: Option<i32>,
        before: Option<Utf16String>,
        selected: Utf16String,
        after: Option<Utf16String>,
    ) -> Vec<FieldEdit> {
        let (before, selected, after) = (lossy(before), lossy(Some(selected)), lossy(after));
        let selected = selected.as_deref().unwrap_or_default();
        self.inner.begin_swipe_select(at, Sides { before: before.as_deref(), selected, after: after.as_deref() })
    }

    #[napi(catch_unwind)]
    pub fn wait_lines(&mut self, lines: i32) -> bool {
        self.inner.wait_lines(lines)
    }

    #[napi(catch_unwind)]
    pub fn waited_lines(&mut self) -> i32 {
        self.inner.waited_lines()
    }

    #[napi(catch_unwind)]
    pub fn swipe_select(&mut self, steps: i32) -> Vec<FieldEdit> {
        self.inner.swipe_select(steps)
    }

    #[napi(catch_unwind)]
    pub fn line_from(&mut self, down: bool) -> Option<Vec<FieldEdit>> {
        self.inner.line_from(down)
    }

    #[napi(catch_unwind)]
    pub fn line_to(
        &mut self,
        at: Option<i32>,
        before: Option<Utf16String>,
        after: Option<Utf16String>,
    ) -> Vec<FieldEdit> {
        let (before, after) = (lossy(before), lossy(after));
        self.inner.line_to(at, Sides { before: before.as_deref(), selected: "", after: after.as_deref() })
    }

    #[napi(catch_unwind)]
    pub fn end_swipe_select(&mut self, before: Option<Utf16String>, cursor: Option<i32>) {
        self.inner.end_swipe_select(editing::Read { before: lossy(before).as_deref(), cursor });
    }

    #[napi(catch_unwind)]
    pub fn delete_selected(&mut self, before: Option<Utf16String>, cursor: Option<i32>) -> Vec<FieldEdit> {
        self.inner.delete_selected(editing::Read { before: lossy(before).as_deref(), cursor })
    }

    #[napi(catch_unwind)]
    pub fn swipe_unchecked(&mut self) -> i32 {
        self.inner.swipe_unchecked()
    }

    #[napi(catch_unwind)]
    pub fn check_swipe(&mut self, before: Option<Utf16String>, cursor: Option<i32>) -> Vec<FieldEdit> {
        self.inner.check_swipe(editing::Read { before: lossy(before).as_deref(), cursor })
    }

    #[napi(catch_unwind)]
    pub fn selected(&self) -> Option<Vec<i32>> {
        self.inner.selected().map(|(start, end)| vec![start, end])
    }

    #[napi(catch_unwind)]
    pub fn clear(
        &mut self,
        before: Option<Utf16String>,
        selected: Utf16String,
        after: Option<Utf16String>,
    ) -> FieldCleared {
        let (before, after) = (lossy(before), lossy(after));
        let selected = lossy(Some(selected)).unwrap_or_default();
        self.inner.clear(Sides { before: before.as_deref(), selected: &selected, after: after.as_deref() })
    }

    #[napi(catch_unwind)]
    pub fn take_out(
        &mut self,
        before: Option<Utf16String>,
        after: Option<Utf16String>,
        cursor: Option<i32>,
        asked: i32,
    ) -> FieldTaken {
        let (before, after) = (lossy(before), lossy(after));
        let sides = Sides { before: before.as_deref(), selected: "", after: after.as_deref() };
        self.inner.take_out(sides, cursor, asked)
    }

    #[napi(catch_unwind)]
    pub fn takes(&mut self, near: Option<Utf16String>, cursor: Option<i32>) -> String {
        self.inner.takes(lossy(near).as_deref(), cursor).into()
    }

    #[napi(catch_unwind)]
    pub fn cut_all(&mut self, before: Utf16String, after: Utf16String) -> Vec<FieldEdit> {
        let (before, after) = (lossy(Some(before)), lossy(Some(after)));
        self.inner.cut_all(Sides { before: before.as_deref(), selected: "", after: after.as_deref() })
    }

    #[napi(catch_unwind)]
    pub fn saw(&mut self, before: Utf16String, cursor: i32) {
        self.inner.saw(&lossy(Some(before)).unwrap_or_default(), cursor);
    }

    #[napi(catch_unwind)]
    pub fn clear_unread(&mut self) -> FieldCleared {
        self.inner.clear_unread()
    }

    #[napi(catch_unwind)]
    pub fn typed_cleared(&mut self, before: Option<Utf16String>, after: Option<Utf16String>, again: bool) -> bool {
        let (before, after) = (lossy(before), lossy(after));
        self.inner.typed_cleared(Sides { before: before.as_deref(), selected: "", after: after.as_deref() }, again)
    }

    #[napi(catch_unwind)]
    pub fn restore(&mut self, before: Option<Utf16String>, after: Option<Utf16String>, typing: bool) -> FieldRestored {
        let (before, after) = (lossy(before), lossy(after));
        self.inner.restore(Sides { before: before.as_deref(), selected: "", after: after.as_deref() }, typing)
    }

    #[napi(catch_unwind)]
    pub fn deleting_reads(&self) -> bool {
        self.inner.deleting_reads()
    }

    #[napi(catch_unwind)]
    pub fn deleting(&mut self, before: Option<Utf16String>, after: Option<Utf16String>) {
        let (before, after) = (lossy(before), lossy(after));
        self.inner.deleting(Sides { before: before.as_deref(), selected: "", after: after.as_deref() });
    }

    #[napi(catch_unwind)]
    pub fn delete_word(
        &mut self,
        units: u32,
        before: Option<Utf16String>,
        after: Option<Utf16String>,
    ) -> Vec<FieldEdit> {
        let (before, after) = (lossy(before), lossy(after));
        let sides = Sides { before: before.as_deref(), selected: "", after: after.as_deref() };
        self.inner.delete_word(units as usize, sides)
    }

    #[napi(catch_unwind)]
    pub fn sliding(&mut self, way: i32) {
        self.inner.sliding(way);
    }

    #[napi(catch_unwind)]
    pub fn slid(&self) -> bool {
        self.inner.slid()
    }

    #[napi(catch_unwind)]
    pub fn select(&mut self, steps: i32) -> Vec<FieldEdit> {
        self.inner.select(steps)
    }

    #[napi(catch_unwind)]
    pub fn enter(&mut self, action: Option<i32>) -> Vec<FieldEdit> {
        self.inner.enter(action)
    }

    #[napi(catch_unwind)]
    pub fn holds(&self) -> bool {
        self.inner.holds()
    }

    #[napi(catch_unwind)]
    pub fn leave(&mut self) {
        self.inner.leave();
    }

    #[napi(catch_unwind)]
    pub fn settled(&self) -> bool {
        self.inner.settled()
    }

    #[napi(catch_unwind)]
    pub fn check_field(&mut self, on: bool, same: bool) {
        self.inner.check_field(on, same);
    }

    #[napi(catch_unwind)]
    pub fn forget_unwritten(&mut self) {
        self.inner.forget_unwritten();
    }

    #[napi(catch_unwind)]
    pub fn check_asks(&mut self) -> bool {
        self.inner.check_asks()
    }

    #[napi(catch_unwind)]
    pub fn check_read(&mut self, before: Option<Utf16String>) {
        self.inner.check_read(lossy(before).as_deref());
    }

    #[napi(catch_unwind)]
    pub fn threw(&mut self) {
        self.inner.threw();
    }

    #[napi(catch_unwind)]
    pub fn changed_past(&mut self) {
        self.inner.changed_past();
    }

    #[napi(catch_unwind)]
    pub fn turned_away(
        &mut self,
        text: String,
        before: Option<Utf16String>,
        cursor: Option<i32>,
        gone: bool,
    ) -> String {
        away(self.inner.turned_away(&text, editing::Read { before: lossy(before).as_deref(), cursor }, gone))
    }

    #[napi(catch_unwind)]
    pub fn wait_left(&mut self) -> i32 {
        self.inner.wait_left()
    }

    #[napi(catch_unwind)]
    pub fn judge(&mut self, before: Option<Utf16String>, cursor: Option<i32>) {
        self.inner.judge(editing::Read { before: lossy(before).as_deref(), cursor });
    }

    #[napi(catch_unwind)]
    pub fn may_land(&mut self, begin: i32, end: i32) -> bool {
        self.inner.may_land(begin, end)
    }

    #[napi(catch_unwind)]
    pub fn landed(&mut self, at: i32, before: Option<Utf16String>) {
        self.inner.landed(at, lossy(before).as_deref());
    }

    #[napi(catch_unwind)]
    pub fn kept(&self) -> Option<String> {
        self.inner.kept()
    }

    #[napi(catch_unwind)]
    pub fn kept_due(&self) -> bool {
        self.inner.kept_due()
    }

    #[napi(catch_unwind)]
    pub fn write_kept(&mut self, before: Option<Utf16String>) -> Vec<FieldEdit> {
        self.inner.write_kept(lossy(before).as_deref())
    }

    #[napi(catch_unwind)]
    pub fn wrote_past(&mut self, text: String, over: i32) {
        self.inner.wrote_past(&text, over);
    }

    #[napi(catch_unwind)]
    pub fn moved(&mut self, begin: i32, end: i32) -> bool {
        self.inner.moved(begin, end)
    }
}

/// A theme's picture: its cuts' files (each in `filesIn`), its blur in dp and brightness in percent.
#[napi(object)]
pub struct ScenePicture {
    pub portrait: Option<String>,
    pub landscape: Option<String>,
    pub blur_dp: f64,
    pub brightness: f64,
    /// the animated file it is cut from, where the theme has it move
    pub moving: Option<String>,
}

/// A moving picture's frames: each one's time on the screen (ms), and how many times over they play (0 for ever).
#[napi(object)]
pub struct MovingFrames {
    pub delays: Vec<u32>,
    pub plays: u32,
}

/// The frames of the animated WebP [file] by its header; null past a theme's limits, and it is drawn still.
#[napi(catch_unwind)]
pub fn moving_frames(file: String) -> Option<MovingFrames> {
    scene::moving_frames(&file).map(|h| MovingFrames { delays: h.delays, plays: h.plays })
}

/// How much (%) what shows a moving picture at [brightness] % darkens the frames under it, themselves at [board] %.
#[napi(catch_unwind)]
pub fn see_through_darken(board: f64, brightness: f64) -> f64 {
    youmo_scene::theme::animated_webp::darken(board, brightness)
}

/// The bar's ground: [color] alone, or, [picture] set, the picture's part (blur in dp, brightness in %, [over] laid on
/// it) with [color] where there is no picture.
#[napi(object)]
pub struct SceneBarBase {
    pub picture: bool,
    pub color: u32,
    pub blur_dp: f64,
    pub brightness: f64,
    pub over: Option<u32>,
}

/// A path of a theme's SVG icon: its outline, its own colour (0xAARRGGBB; none: the icon's tint), its rule, its alpha.
#[napi(object)]
pub struct SvgPath {
    pub d: String,
    pub fill: Option<u32>,
    pub rule: String,
    pub alpha: f64,
}

/// A theme's SVG icon: its view box (vx, vy, vw, vh) and paths, fitted alike in a key's box.
#[napi(object)]
pub struct SvgIcon {
    pub vw: f64,
    pub vh: f64,
    pub vx: f64,
    pub vy: f64,
    pub paths: Vec<SvgPath>,
}

/// [text] read as a theme's SVG icon; null when it is not one a theme may give, and the app's own is drawn.
#[napi(catch_unwind)]
pub fn svg_icon(text: String) -> Option<SvgIcon> {
    scene::svg(&text).map(|s| SvgIcon {
        vw: s.width,
        vh: s.height,
        vx: s.x,
        vy: s.y,
        paths: s
            .paths
            .into_iter()
            .map(|(d, fill, even_odd, alpha)| SvgPath {
                d,
                fill,
                rule: if even_odd { "evenodd" } else { "nonzero" }.to_string(),
                alpha,
            })
            .collect(),
    })
}

/// A custom phrase: [order] its place among the candidates from 1, negative while turned off.
#[napi(object)]
pub struct CustomPhrase {
    pub key: String,
    pub order: i32,
    pub value: String,
}

/// The user's phrase file read as the engine reads it, turned-off ones too.
#[napi(catch_unwind)]
pub fn custom_phrases(text: String) -> Vec<CustomPhrase> {
    typist::phrases_of(&text).into_iter().map(|p| CustomPhrase { key: p.key, order: p.order, value: p.value }).collect()
}

/// A 常用词 as its page lists it: what it is typed by, the last on full pinyin's 26 keys alone with `fullOnly`.
#[napi(object)]
pub struct CommonWord {
    pub text: String,
    pub pinyin: String,
    pub replacements: Vec<String>,
    pub keys: Vec<String>,
    pub full_only: bool,
}

impl From<common_words::CommonWord> for CommonWord {
    fn from(w: common_words::CommonWord) -> Self {
        CommonWord {
            text: w.text,
            pinyin: w.pinyin,
            replacements: w.replacements,
            keys: w.keys,
            full_only: w.full_only,
        }
    }
}

fn rows(list: Vec<CommonWord>) -> Vec<common_words::CommonWord> {
    let row = |w: CommonWord| common_words::CommonWord {
        text: w.text,
        pinyin: w.pinyin,
        replacements: w.replacements,
        keys: w.keys,
        full_only: w.full_only,
    };
    list.into_iter().map(row).collect()
}

/// A line not imported, by number from 1, with its `CommonWords.Problem`.
#[napi(object)]
pub struct SkippedLine {
    pub line: u32,
    pub text: String,
    pub problem: String,
}

/// [import_common_words]' list as it would be, and what came of the file; `full` the words without room, the first few
/// of them and of the lines `skipped`, `passed` how many in all.
#[napi(object)]
pub struct CommonImport {
    pub list: Vec<CommonWord>,
    pub added: u32,
    pub updated: u32,
    pub skipped: Vec<SkippedLine>,
    pub full: Vec<String>,
    pub passed: u32,
}

/// A dialog's fields read: the word, or the `CommonWords.Problem` with them.
#[napi(object)]
pub struct CommonChecked {
    pub word: Option<CommonWord>,
    pub problem: String,
}

/// The common words file's words; null for a later version's, which is not to be shown, nor saved over.
#[napi(catch_unwind)]
pub fn common_words(text: String) -> Option<Vec<CommonWord>> {
    Some(common_words::common_words_of(&text)?.into_iter().map(Into::into).collect())
}

#[napi(catch_unwind)]
pub fn check_common_word(text: String, pinyin: String, replacements: Vec<String>) -> CommonChecked {
    match common_words::common_word(&text, &pinyin, &replacements) {
        Ok(w) => CommonChecked { word: Some(w.into()), problem: String::new() },
        Err(problem) => CommonChecked { word: None, problem: problem.into() },
    }
}

/// [list] as the common words file, the lines [file] has that are not words kept. Throws for a later version's.
#[napi(catch_unwind)]
pub fn format_common_words(list: Vec<CommonWord>, file: String) -> Result<String> {
    common_words::common_words_text(&rows(list), &file).map_err(failed)
}

/// The text of a file the user picked, whichever charset it is in: UTF-8, GB18030 (GBK) or UTF-16. Throws for one that
/// is no text.
#[napi(catch_unwind)]
pub fn picked_text(bytes: Uint8Array) -> Result<String> {
    word_lists::picked_text(&bytes).map_err(failed)
}

/// [phrases] as the phrase file, for [custom_phrases] and `Engine.setAdditions`.
#[napi(catch_unwind)]
pub fn format_phrases(phrases: Vec<CustomPhrase>) -> String {
    let lines: Vec<PhraseLine> =
        phrases.into_iter().map(|p| PhraseLine { key: p.key, order: p.order, value: p.value }).collect();
    typist::phrases_text(&lines)
}

/// Whether [key] may be a phrase's key: letters alone.
#[napi(catch_unwind)]
pub fn is_phrase_key(key: String) -> bool {
    typist::is_phrase_key(&key)
}

/// A word as the word page lists it: lastUsed local days since the epoch and idle typing days since (-2147483648
/// when unknown), order larger for later learned, table the input method of a table's word (empty for pinyin's).
#[napi(object)]
pub struct UserWord {
    pub text: String,
    pub pinyin: String,
    pub count: f64,
    pub last_used: i32,
    pub idle: i32,
    pub order: f64,
    pub table: String,
}

impl From<WordRow> for UserWord {
    fn from(w: WordRow) -> Self {
        UserWord {
            text: w.text,
            pinyin: w.pinyin,
            count: f64::from(w.count),
            last_used: w.last_used,
            idle: w.idle,
            order: w.order as f64,
            table: w.table,
        }
    }
}

impl From<UserWord> for WordRow {
    fn from(w: UserWord) -> Self {
        WordRow {
            text: w.text,
            pinyin: w.pinyin,
            count: w.count as f32,
            last_used: w.last_used,
            idle: w.idle,
            order: w.order as i64,
            table: w.table,
        }
    }
}

impl From<WordPut> for WordPutting {
    fn from(p: WordPut) -> Self {
        let (outcome, pinyin) = match p {
            WordPut::Put(p) => ("put", Some(p)),
            WordPut::Unknown => ("unknown", None),
            WordPut::Invalid => ("invalid", None),
        };
        WordPutting { outcome: outcome.into(), pinyin }
    }
}

#[napi(object)]
pub struct WordsRemoved {
    pub count: u32,
    pub undo: Option<String>,
}

impl From<Removed> for WordsRemoved {
    fn from(r: Removed) -> Self {
        WordsRemoved { count: u32::try_from(r.count).unwrap_or(u32::MAX), undo: r.undo }
    }
}

/// A word the user pinned, put back (往后排) or blocked under keys, or a prediction off after prev (empty: a whole
/// phrase, off everywhere); form and scheme name the keyboard the keys (shown as the user reads them) are typed on, old
/// one no longer read.
#[napi(object)]
pub struct LearnedItem {
    pub text: String,
    pub reading: String,
    pub prev: String,
    pub kind: String,
    pub keys: String,
    pub shown: String,
    pub form: String,
    pub scheme: String,
    pub old: bool,
}

impl From<ItemRow> for LearnedItem {
    fn from(i: ItemRow) -> Self {
        let ItemRow { text, reading, prev, kind, keys, shown, form, scheme, old } = i;
        LearnedItem { text, reading, prev, kind, keys, shown, form, scheme, old }
    }
}

impl From<LearnedItem> for ItemRow {
    fn from(i: LearnedItem) -> Self {
        let LearnedItem { text, reading, prev, kind, keys, shown, form, scheme, old } = i;
        ItemRow { text, reading, prev, kind, keys, shown, form, scheme, old }
    }
}

/// What `Engine.putWord` did: outcome `put` (pinyin the one used), `unknown` or `invalid`.
#[napi(object)]
pub struct WordPutting {
    pub outcome: String,
    pub pinyin: Option<String>,
}

fn item_list(name: &str) -> Result<ItemList> {
    ItemList::named(name).ok_or_else(|| failed(format!("no such list: {name}")))
}

pub(crate) fn word_kind(name: &str) -> Result<WordKind> {
    WordKind::named(name).ok_or_else(|| failed(format!("no such word list: {name}")))
}

/// Whether [pinyin] reads [text], a syllable a character.
#[napi(catch_unwind)]
pub fn word_reads(text: String, pinyin: String) -> bool {
    typist::word_reads(&text, &pinyin)
}

/// The scene calls that panicked so far, caught and answered as refusals; each went to hilog with its place and trace.
#[napi(catch_unwind)]
pub fn scene_panics() -> u32 {
    scene::panics()
}

/// A list imported ([Engine::import_batches]): day days since the epoch, left words not the user's yet.
#[napi(object)]
pub struct ImportBatch {
    pub id: i32,
    pub file: String,
    pub day: i32,
    pub left: i32,
}

/// An export made: this install's id, as [prepare_import] gives a backup's; `empty` when the library had nothing in it.
#[napi(object)]
pub struct Exported {
    pub install: String,
    pub empty: bool,
}

/// What [Engine::import_prepared] did: `words` with the counts, `restored` (a backup merged in, [dropped] of its imported
/// words past the keyboard's memory), `undropped` (those past it not let go), `unsaved` (some of it in memory alone: open
/// another engine before importing it again), `full` (no room with those imported before) or `gone` (no such file).
#[napi(object)]
pub struct ImportDone {
    pub outcome: String,
    pub imported: u32,
    pub added: u32,
    pub blocked: u32,
    pub unread: u32,
    pub dropped: u32,
}

/// What [prepare_import] found: `backup` (made at that time by that install, 0 and empty for an older build's), `words`
/// with how many, or `refused` with the reason: a `DictionaryFormat.Reason`'s name, `BACKUP` (not a whole backup),
/// `WORDS` (too many) or `IO` with the message.
#[napi(object)]
pub struct PickedFile {
    pub outcome: String,
    pub reason: String,
    pub message: String,
    pub made: i64,
    pub install: String,
    pub words: u32,
    pub list: Option<PickedList>,
}

/// A word list's layout by `DictionaryFormat.Detected`'s names; charset empty for UTF-8.
#[napi(object)]
pub struct PickedList {
    pub rime: bool,
    pub charset: String,
    pub pinyin_first: bool,
    pub reading: String,
    pub weight: String,
    pub words: i32,
    pub text_only: i32,
    pub unread: i32,
}

fn picked(found: std::result::Result<Prepared, Refusal>) -> PickedFile {
    let mut p = PickedFile {
        outcome: "refused".into(),
        reason: String::new(),
        message: String::new(),
        made: 0,
        install: String::new(),
        words: 0,
        list: None,
    };
    match found {
        Ok(Prepared::Backup { made }) => {
            p.outcome = "backup".into();
            if let Some((time, install)) = made {
                p.made = time;
                p.install = install.to_string();
            }
        }
        Ok(Prepared::Words { words, detected }) => {
            p.outcome = "words".into();
            p.words = words as u32;
            p.list = detected.map(|d| PickedList {
                rime: d.source == Source::Rime,
                charset: word_files::charset_shown(d.charset).unwrap_or_default().into(),
                pinyin_first: d.order == Some(Order::PinyinFirst),
                reading: format!("{:?}", d.reading),
                weight: format!("{:?}", d.weight),
                words: d.words,
                text_only: d.text_only,
                unread: d.unread,
            });
        }
        Err(Refusal::Backup) => p.reason = "BACKUP".into(),
        Err(Refusal::Words) => p.reason = "WORDS".into(),
        Err(Refusal::Cancelled) => p.reason = "CANCELLED".into(),
        Err(Refusal::Format(r)) => p.reason = r.name().into(),
        Err(Refusal::Io(e)) => {
            p.reason = "IO".into();
            p.message = e.to_string();
        }
    }
    p
}

pub struct Preparing {
    file: File,
    name: String,
    out: String,
}

impl Task for Preparing {
    type Output = PickedFile;
    type JsValue = PickedFile;

    fn compute(&mut self) -> Result<PickedFile> {
        // a panic here would end the app: on libuv's thread nothing catches it
        let read = AssertUnwindSafe(|| word_files::prepare(&mut self.file, &self.name, Path::new(&self.out)));
        catch_unwind(read).map(picked).map_err(|_| failed("the file could not be read".to_string()))
    }

    fn resolve(&mut self, _env: Env, found: PickedFile) -> Result<PickedFile> {
        Ok(found)
    }
}

/// Reads the picked file in [fd], named [name], through off the calling thread and writes [out] for
/// [Engine::import_prepared]; refused, there is nothing at [out]. [fd] the caller's to close.
#[napi(catch_unwind)]
pub fn prepare_import(fd: i32, name: String, out: String) -> Result<AsyncTask<Preparing>> {
    Ok(AsyncTask::new(Preparing { file: borrowed(fd)?, name, out }))
}

pub struct CommonImporting {
    pack: Option<(File, Lent)>,
    offset: u64,
    length: u64,
    list: Vec<common_words::CommonWord>,
    file: File,
}

impl Task for CommonImporting {
    type Output = common_words::CommonImport;
    type JsValue = CommonImport;

    fn compute(&mut self) -> Result<Self::Output> {
        let Some((pack, lent)) = self.pack.take() else { return Err(failed("imported already".into())) };
        let import = || {
            let mut bytes = Vec::new();
            let max = word_files::MAX_TEXT;
            (&self.file).take(max as u64 + 1).read_to_end(&mut bytes).map_err(|e| e.to_string())?;
            if bytes.len() > max {
                return Err("文件太大".to_string());
            }
            let opened =
                Policy::new().open_within(pack, self.offset, self.length, PACK_NAME, lent, None, 0, Duration::ZERO)?;
            let Some(typist) = opened else { return Err("the text pack did not open".to_string()) };
            let made = typist.import_common_words(&self.list, &bytes);
            close_after(typist);
            made
        };
        catch_unwind(AssertUnwindSafe(import)).unwrap_or_else(|_| Err("the engine panicked".into())).map_err(failed)
    }

    fn resolve(&mut self, _env: Env, made: Self::Output) -> Result<Self::JsValue> {
        Ok(CommonImport {
            list: made.list.into_iter().map(Into::into).collect(),
            added: made.added as u32,
            updated: made.updated as u32,
            skipped: made
                .skipped
                .into_iter()
                .map(|(line, text, problem)| SkippedLine { line: line as u32, text, problem: problem.into() })
                .collect(),
            full: made.full,
            passed: made.passed as u32,
        })
    }
}

/// The user's common words file in [file] (8 MB at most) laid over [list] off the calling thread, its words' pinyin from
/// the pack in [fd] as [open_rare_chars] takes it. Every fd is the caller's to close once this returns.
#[napi(catch_unwind)]
pub fn import_common_words(
    fd: i32,
    offset: i64,
    length: i64,
    list: Vec<CommonWord>,
    file: i32,
) -> Result<AsyncTask<CommonImporting>> {
    let pack = Some(regions(fd, offset, length, Vec::new())?);
    let file = borrowed(file)?;
    Ok(AsyncTask::new(CommonImporting { pack, offset: offset as u64, length: length as u64, list: rows(list), file }))
}

pub struct RareOpening {
    pack: Option<(File, Lent)>,
    offset: u64,
    length: u64,
    text: String,
}

impl Task for RareOpening {
    type Output = Option<RarePage>;
    type JsValue = Option<RareChars>;

    fn compute(&mut self) -> Result<Self::Output> {
        let Some((pack, lent)) = self.pack.take() else { return Ok(None) };
        let open = || {
            let opened =
                Policy::new().open_within(pack, self.offset, self.length, PACK_NAME, lent, None, 0, Duration::ZERO)?;
            let Some(typist) = opened else { return Err("the text pack did not open".to_string()) };
            let page = typist.rare_page(&self.text);
            close_after(typist);
            page
        };
        catch_unwind(AssertUnwindSafe(open)).unwrap_or_else(|_| Err("the engine panicked".into())).map_err(failed)
    }

    fn resolve(&mut self, _env: Env, page: Self::Output) -> Result<Self::JsValue> {
        Ok(page.map(|page| RareChars { page }))
    }
}

/// 生僻字屏蔽's page over its file's [text] and the pack in [fd] with `charlevels.data` [lent], as [Opener::within] takes
/// them, off the calling thread; null where the levels do not read. Every fd is the caller's to close once this returns.
#[napi(catch_unwind)]
pub fn open_rare_chars(
    fd: i32,
    offset: i64,
    length: i64,
    lent: Vec<LentFile>,
    text: String,
) -> Result<AsyncTask<RareOpening>> {
    let pack = Some(regions(fd, offset, length, lent)?);
    Ok(AsyncTask::new(RareOpening { pack, offset: offset as u64, length: length as u64, text }))
}

#[napi(object)]
pub struct RareGroup {
    pub level: String,
    pub total: u32,
    pub held: u32,
    pub unread: u32,
    pub undrawn: u32,
}

#[napi(object)]
pub struct RareState {
    pub on: bool,
    pub newer: bool,
    pub held: u32,
    pub can_undo: bool,
    pub changes: u32,
    pub groups: Vec<RareGroup>,
}

/// A row: `cell` -1 on a letter's (`title` the letter) and a group's (`level` and how many, `title` empty).
#[napi(object)]
pub struct RareRow {
    pub cell: i32,
    pub title: String,
    pub level: String,
    pub count: u32,
}

/// `kind` `rows`, or what the character pasted (`text`) is: `common`, `notOurs`, `noCell` (held with `level`).
#[napi(object)]
pub struct RareFound {
    pub kind: String,
    pub text: String,
    pub level: String,
    pub rows: Vec<RareRow>,
}

#[napi(object)]
pub struct RareCell {
    pub text: String,
    pub readings: Vec<String>,
}

fn rare_rows(rows: Vec<Row>) -> Vec<RareRow> {
    let row = |cell: i32, title: String, level: &str, count: usize| RareRow {
        cell,
        title,
        level: level.into(),
        count: count as u32,
    };
    let of = |r| match r {
        Row::Cell(i) => row(i as i32, String::new(), "", 0),
        Row::Letter(l) => row(-1, (l as char).to_ascii_uppercase().into(), "", 0),
        Row::Head(level, n) => row(-1, String::new(), level.name(), n),
    };
    rows.into_iter().map(of).collect()
}

fn rare_level(name: &str) -> Result<RareLevel> {
    RareLevel::named(name).ok_or_else(|| failed(format!("no group {name}")))
}

fn places(cells: Vec<u32>) -> Vec<usize> {
    cells.into_iter().map(|i| i as usize).collect()
}

#[napi]
pub struct RareChars {
    page: RarePage,
}

#[napi]
impl RareChars {
    #[napi(catch_unwind)]
    pub fn state(&self) -> RareState {
        let group = |g: youmo_typist::rare_chars::Group| RareGroup {
            level: g.level.name().into(),
            total: g.total as u32,
            held: g.held as u32,
            unread: g.unread as u32,
            undrawn: g.undrawn as u32,
        };
        RareState {
            on: self.page.on(),
            newer: self.page.newer(),
            held: self.page.held_count() as u32,
            can_undo: self.page.can_undo(),
            changes: self.page.changes() as u32,
            groups: self.page.groups().into_iter().map(group).collect(),
        }
    }

    /// Every cell's character, by its number, then samples that are no cell.
    #[napi(catch_unwind)]
    pub fn chars(&self) -> Vec<String> {
        self.page.chars()
    }

    /// Those of chars the phone has no glyph for, left out from here on.
    #[napi(catch_unwind)]
    pub fn set_undrawn(&mut self, cells: Vec<u32>) {
        self.page.set_undrawn(&places(cells));
    }

    #[napi(catch_unwind)]
    pub fn samples(&self, level: String) -> Result<Vec<String>> {
        Ok(self.page.samples(rare_level(&level)?))
    }

    #[napi(catch_unwind)]
    pub fn rows(&self, level: String) -> Result<Vec<RareRow>> {
        Ok(rare_rows(self.page.rows(rare_level(&level)?)))
    }

    #[napi(catch_unwind)]
    pub fn search(&self, query: String) -> Result<RareFound> {
        let (kind, text, level, rows) = match self.page.search(&query).map_err(failed)? {
            Search::Rows(rows) => ("rows", String::new(), "", rows),
            Search::Common(text) => ("common", text, "", Vec::new()),
            Search::NotOurs(text) => ("notOurs", text, "", Vec::new()),
            Search::NoCell(text, level) => ("noCell", text, level.name(), Vec::new()),
        };
        Ok(RareFound { kind: kind.into(), text, level: level.into(), rows: rare_rows(rows) })
    }

    #[napi(catch_unwind)]
    pub fn cell(&self, i: u32) -> Option<RareCell> {
        self.page.cell(i as usize).map(|(text, readings)| RareCell { text, readings })
    }

    #[napi(catch_unwind)]
    pub fn held(&self, i: u32) -> bool {
        self.page.held(i as usize)
    }

    /// The characters of [text] held, each once.
    #[napi(catch_unwind)]
    pub fn held_in(&self, text: String) -> Result<Vec<String>> {
        self.page.held_in(&text).map_err(failed)
    }

    /// 放行 on a word page: [chars] let through.
    #[napi(catch_unwind)]
    pub fn allow(&mut self, chars: Vec<String>) -> Result<()> {
        self.page.allow(&chars).map_err(failed)
    }

    /// Not a step [undo](Self::undo) takes back; as every change, throws for a later version's file.
    #[napi(catch_unwind)]
    pub fn set_on(&mut self, on: bool) -> Result<()> {
        self.page.set_on(on).map_err(failed)
    }

    #[napi(catch_unwind)]
    pub fn set(&mut self, cells: Vec<u32>, held: bool) -> Result<()> {
        self.page.set(&places(cells), held).map_err(failed)
    }

    /// A group's box pressed: all held, or none where all were.
    #[napi(catch_unwind)]
    pub fn check_group(&mut self, level: String) -> Result<()> {
        self.page.check_group(rare_level(&level)?).map_err(failed)
    }

    /// 恢复默认.
    #[napi(catch_unwind)]
    pub fn reset(&mut self) -> Result<()> {
        self.page.reset().map_err(failed)
    }

    #[napi(catch_unwind)]
    pub fn undo(&mut self) -> bool {
        self.page.undo()
    }

    /// The changes not saved laid over [file], the file as it is now. Throws for a later version's.
    #[napi(catch_unwind)]
    pub fn updated(&mut self, file: String) -> Result<String> {
        self.page.updated(&file).map_err(failed)
    }

    /// [file] was written with the first [sent] changes; no undo past it.
    #[napi(catch_unwind)]
    pub fn saved(&mut self, file: String, sent: u32) -> Result<()> {
        self.page.saved(&file, sent as usize).map_err(failed)
    }
}

// the app's library carries this text, the test library not: harmony/hvigorfile.ts refuses a HAP without it
#[cfg(not(feature = "replay"))]
const NO_REPLAY: &str = "! replay needs the replay feature\n";

/// youmo-replay's [layer] [script] over the files under [root]: its transcript.
#[napi(catch_unwind)]
pub fn replay(layer: String, script: String, root: String) -> String {
    #[cfg(feature = "replay")]
    return youmo_replay::replay(&layer, &script, Path::new(&root));
    #[cfg(not(feature = "replay"))]
    {
        let _ = (layer, script, root);
        NO_REPLAY.into()
    }
}

/// Every replay case against its golden file under [root]; the report's last line counts those that failed.
#[napi(catch_unwind)]
pub fn replay_check(root: String) -> String {
    #[cfg(feature = "replay")]
    return youmo_replay::check(Path::new(&root), Some(&crate::replay_doors::HarmonyDoors));
    #[cfg(not(feature = "replay"))]
    {
        let _ = root;
        NO_REPLAY.into()
    }
}

/// The text pack imported, as [PackImport::run] answers; `outcome`: imported, cancelled or refused ([said]: why);
/// [newer]: the version of the newer pack it took the place of, 0 for none.
#[napi(object)]
pub struct PackImported {
    pub outcome: String,
    pub version: i32,
    pub newer: i32,
    pub said: String,
}

/// One import of a text pack, watched from the page while it runs.
#[napi]
pub struct PackImport {
    watch: Arc<packs::Watch>,
}

pub struct PackImporting {
    file: Option<File>,
    dir: String,
    free: u64,
    own: i32,
    watch: Arc<packs::Watch>,
}

impl Task for PackImporting {
    type Output = PackImported;
    type JsValue = PackImported;

    fn compute(&mut self) -> Result<PackImported> {
        let Some(file) = self.file.take() else { return Err(failed("imported already".into())) };
        let probe = |part: &Path| {
            let mut typist = Typist::open(part, None, 0, Duration::ZERO).map_err(|e| e.to_string())?;
            typist.close(1000).map(|_| ())
        };
        let checker = youmo_pack::built::checker();
        let made = catch_unwind(AssertUnwindSafe(|| {
            packs::import(&checker, file, Path::new(&self.dir), self.free, self.own, &self.watch, probe)
        }))
        .map_err(|_| failed("the engine panicked".into()))?;
        let (outcome, version, newer, said) = match made {
            Ok(m) => ("imported", m.version, m.newer.unwrap_or(0), String::new()),
            Err(packs::Stopped::Cancelled) => ("cancelled", 0, 0, String::new()),
            Err(packs::Stopped::Refused(said)) => ("refused", 0, 0, said),
        };
        Ok(PackImported { outcome: outcome.into(), version, newer, said })
    }

    fn resolve(&mut self, _env: Env, made: PackImported) -> Result<PackImported> {
        Ok(made)
    }
}

#[napi]
impl PackImport {
    #[napi(constructor, catch_unwind)]
    pub fn new() -> Self {
        PackImport { watch: Arc::default() }
    }

    /// The pack in [fd] (the caller's to close once this returns) into the data group's [dir], [free] bytes free there,
    /// off the calling thread: every byte checked, then put in the old one's place in one step. Refused where it is no newer
    /// than the app's [own], its version (0: none).
    #[napi(catch_unwind)]
    pub fn run(&self, fd: i32, dir: String, free: i64, own: i32) -> Result<AsyncTask<PackImporting>> {
        let file = Some(borrowed(fd)?);
        Ok(AsyncTask::new(PackImporting { file, dir, free: free.max(0) as u64, own, watch: self.watch.clone() }))
    }

    /// From 0 to 1.
    #[napi(catch_unwind)]
    pub fn progress(&self) -> f64 {
        self.watch.progress()
    }

    #[napi(catch_unwind)]
    pub fn cancel(&self) {
        self.watch.cancel();
    }
}

/// The newer text pack in the data group's [dir] the one in [fd] would replace, to be asked about before its import: the
/// version there, then [fd]'s; empty for nothing to ask. [own]: the version of the app's own pack, 0 for none.
#[napi(catch_unwind)]
pub fn pack_replacing(fd: i32, dir: String, own: i32) -> Result<Vec<i32>> {
    let asked = packs::replacing(&youmo_pack::built::checker(), borrowed(fd)?, Path::new(&dir), own);
    Ok(asked.map(|(there, new)| vec![there, new]).unwrap_or_default())
}

pub struct Verifying {
    dir: String,
    charging: bool,
}

#[napi]
impl Task for Verifying {
    type Output = bool;
    type JsValue = bool;

    fn compute(&mut self) -> Result<bool> {
        let dir = Path::new(&self.dir);
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis();
        let text = packs::verify(&youmo_pack::built::checker(), dir, now as i64, self.charging);
        let voice = crate::voice::pack::verify(youmo_pack::built::checker(), dir, self.charging);
        Ok(text || voice)
    }

    fn resolve(&mut self, _env: Env, damaged: bool) -> Result<bool> {
        Ok(damaged)
    }
}

/// The packs in the data group's [dir] read through off the caller's thread where they are due ([packs::verify]): whether
/// either turned out damaged, which its state says from then on.
#[napi(catch_unwind)]
pub fn verify_packs(dir: String, charging: bool) -> AsyncTask<Verifying> {
    AsyncTask::new(Verifying { dir, charging })
}

/// Whether [verify_packs] found the pack at [path] damaged: [pack_state] is asked again then.
#[napi(catch_unwind)]
pub fn pack_damaged(path: String) -> bool {
    packs::damaged(Path::new(&path))
}

/// A pack as this build takes it; `gate`: empty for one it opens, else unsigned, needsUpdate, needsNewerApp (with the
/// version the gate names), damaged, or later (the file does not read now), and [said] why. `standing`, an imported one's
/// beside the app's own: newer (used), spare (to be deleted) or kept; empty for the app's own.
#[napi(object)]
pub struct PackState {
    pub gate: String,
    pub version: i32,
    pub size: i64,
    pub said: String,
    pub standing: String,
}

fn told(
    state: std::result::Result<youmo_pack::manifest::Manifest, (packs::Gate, String)>,
    standing: &str,
) -> PackState {
    let standing = standing.to_string();
    match state {
        Ok(m) => {
            PackState { gate: String::new(), version: m.version, size: m.size() as i64, said: String::new(), standing }
        }
        Err((gate, said)) => {
            let (gate, version) = match gate {
                packs::Gate::Later => ("later", 0),
                packs::Gate::Unsigned => ("unsigned", 0),
                packs::Gate::NeedsUpdate(v) => ("needsUpdate", v),
                packs::Gate::NeedsNewerApp(v) => ("needsNewerApp", v),
                packs::Gate::Damaged => ("damaged", 0),
            };
            PackState { gate: gate.into(), version, size: 0, said, standing }
        }
    }
}

/// The imported pack at [path], its signature checked again by this build's keys, beside the app's [own] (its version, 0
/// for none that works).
#[napi(catch_unwind)]
pub fn pack_state(path: String, own: i32) -> PackState {
    let state = packs::state(&youmo_pack::built::checker(), Path::new(&path));
    let standing = match packs::standing(own, &state) {
        packs::Standing::Newer => "newer",
        packs::Standing::Spare => "spare",
        packs::Standing::Kept => "kept",
    };
    told(state, standing)
}

/// The app's own pack, lying in [fd] from [offset] for [length] bytes, checked the same.
#[napi(catch_unwind)]
pub fn pack_state_within(fd: i32, offset: i64, length: i64) -> Result<PackState> {
    let (file, _) = regions(fd, offset, length, Vec::new())?;
    Ok(told(packs::state_within(&youmo_pack::built::checker(), &file, offset as u64, length as u64), ""))
}

/// What [sweep_packs] deleted.
#[napi(object)]
pub struct PacksSwept {
    pub pack: bool,
    pub part: bool,
    /// An import holds one of them: to be asked again.
    pub held: bool,
}

pub struct Sweeping {
    dir: String,
    own: i32,
}

#[napi]
impl Task for Sweeping {
    type Output = PacksSwept;
    type JsValue = PacksSwept;

    fn compute(&mut self) -> Result<PacksSwept> {
        let sweep = || packs::sweep(&youmo_pack::built::checker(), Path::new(&self.dir), self.own);
        let swept =
            catch_unwind(AssertUnwindSafe(sweep)).map_err(|_| failed("the packs were not swept".to_string()))?;
        swept.map(|s| PacksSwept { pack: s.pack, part: s.part, held: s.held }).map_err(|e| failed(e.to_string()))
    }

    fn resolve(&mut self, _env: Env, swept: PacksSwept) -> Result<PacksSwept> {
        Ok(swept)
    }
}

/// The imported pack in the data group's [dir] deleted if it is of no use beside the app's [own] version, and what an import
/// killed left there, off the caller's thread. The keyboard's, once it has its engine.
#[napi(catch_unwind)]
pub fn sweep_packs(dir: String, own: i32) -> AsyncTask<Sweeping> {
    AsyncTask::new(Sweeping { dir, own })
}

/// Whether no engine is on the learning directory [dir]: one that opened while another still was ([Engine::keeps] false)
/// is then closed and opened again.
#[napi(catch_unwind)]
pub fn learning_free(dir: String) -> bool {
    packs::learning_free(Path::new(&dir))
}

/// Whether a restored backup's learning in [dir] did not read and is still to be told: true once.
#[napi(catch_unwind)]
pub fn restore_unread(dir: String) -> bool {
    packs::restore_unread(Path::new(&dir))
}

/// A theme as its file's text, the version drawn and the system's colours (ARGB by name); [filesIn] a pack's directory.
/// Read once, on the first scene built with it.
#[napi]
pub struct SceneTheme(pub(crate) ThemeText);

#[napi]
impl SceneTheme {
    #[napi(constructor, catch_unwind)]
    pub fn new(
        text: String,
        dark: bool,
        system_light: HashMap<String, i32>,
        system_dark: HashMap<String, i32>,
        files_in: Option<String>,
    ) -> Self {
        // the sink for the scene's caught panics, before any engine opens
        opening();
        SceneTheme(scene::theme(text, dark, system_light, system_dark, files_in))
    }

    /// The theme's fonts by name, each a file in `filesIn`: a text op names its font.
    #[napi(catch_unwind)]
    pub fn fonts(&self) -> HashMap<String, String> {
        scene::fonts(&self.0)
    }

    /// The theme's icons by name, each a file in `filesIn`: an icon op names its icon.
    #[napi(catch_unwind)]
    pub fn icons(&self) -> HashMap<String, String> {
        scene::icons(&self.0)
    }

    /// The theme's picture for this light or dark; null with none.
    #[napi(catch_unwind)]
    pub fn picture(&self) -> Option<ScenePicture> {
        scene::picture(&self.0).map(|(portrait, landscape, blur_dp, brightness)| ScenePicture {
            portrait,
            landscape,
            blur_dp,
            brightness,
            moving: scene::moving_picture(&self.0),
        })
    }

    /// The bar's own ground; null where the keyboard's shows through. [scenes]: the window's, as Android's
    /// SceneWindow.scenes (compact, landscape, floating, one-handed, split, flat); `dark` comes from the theme, so
    /// leaving them out still gives the `@dark bar` styles.
    #[napi(catch_unwind)]
    pub fn bar_base(&self, scenes: Option<Vec<String>>) -> Option<SceneBarBase> {
        scene::bar_base(&self.0, scenes.unwrap_or_default()).map(|b| match b {
            scene::BarBase::Solid(color) => {
                SceneBarBase { picture: false, color, blur_dp: 0.0, brightness: 0.0, over: None }
            }
            scene::BarBase::Picture { blur_dp, brightness, over, fallback } => {
                SceneBarBase { picture: true, color: fallback, blur_dp, brightness, over }
            }
        })
    }

    /// Handwriting on the keys; null for a theme not read. [scenes] as barBase's.
    #[napi(catch_unwind)]
    pub fn written(&self, scenes: Vec<String>) -> Option<SceneWritten> {
        scene::written(&self.0, scenes).map(|(color, width_dp, faded)| SceneWritten { color, width_dp, faded })
    }

    /// How the bar's candidates and buttons look; null where the theme does not read. [block]: 首选词加底色.
    #[napi(catch_unwind)]
    pub fn bar_look(&self, scenes: Option<Vec<String>>, block: Option<bool>) -> Option<crate::bar::SceneBarLook> {
        crate::bar::look(&self.0, scenes.unwrap_or_default(), block.unwrap_or(false))
    }

    /// The floating frame and the strip, [scenes] as the window's; null where the theme does not read.
    #[napi(catch_unwind)]
    pub fn window_look(&self, scenes: Vec<String>, top: bool) -> Option<crate::floating_moves::WindowLook> {
        crate::floating_moves::window_look(&self.0, scenes, top)
    }

    /// The system's row under the docked keyboard, whose ground is [base]; null where the theme does not read.
    #[napi(catch_unwind)]
    pub fn system_row_look(&self, scenes: Vec<String>, base: u32) -> Option<crate::floating_moves::SystemRowLook> {
        crate::floating_moves::system_row_look(&self.0, scenes, base)
    }

    /// What else the theme writes for the bar and the panels, [scenes] as barLook's; null where it does not read.
    #[napi(catch_unwind)]
    pub fn shell_look(&self, scenes: Vec<String>) -> Option<crate::bar::SceneShellLook> {
        crate::bar::shell_look(&self.0, scenes)
    }

    #[napi(catch_unwind)]
    pub fn picker_look(&self, side: bool, scenes: Option<Vec<String>>) -> Option<crate::bar::ScenePickerLook> {
        crate::bar::picker_look(&self.0, side, scenes.unwrap_or_default())
    }

    /// The theme's colours by name as 0xAARRGGBB, for this light or dark: the bar and panels drawn beside the scene.
    #[napi(catch_unwind)]
    pub fn colors(&self) -> HashMap<String, u32> {
        scene::colors(&self.0)
    }
}

/// A layout and the fragments it includes (by id), each as its file's text.
#[napi]
pub struct SceneLayout(pub(crate) LayoutText);

#[napi]
impl SceneLayout {
    #[napi(constructor, catch_unwind)]
    pub fn new(layout: String, fragments: HashMap<String, String>) -> Self {
        SceneLayout(LayoutText::new(layout, fragments))
    }

    /// A layout of the user's, its file's text, what it includes the app's: refused as it is built where it does not read.
    #[napi(factory, catch_unwind)]
    pub fn user(text: String) -> Self {
        SceneLayout(LayoutText::user(text))
    }

    /// The app's board [name] with its panel's place; null for a board with none.
    #[napi(catch_unwind)]
    pub fn panel(name: String) -> Option<SceneLayout> {
        theme_boards::panel(&name).map(SceneLayout)
    }

    /// Its named keys' built-in long-press lists, the letters' as [caps] has them; none for a layout not read.
    /// [semicolon]: 双拼's scheme types `;`.
    #[napi(catch_unwind)]
    pub fn key_lists(&self, caps: bool, semicolon: bool) -> Vec<scene::KeyList> {
        scene::key_lists(&self.0, caps, semicolon)
    }

    /// Its keys' corners as the env's `marks`, with the user's `key_swipes` at `clock` (yyyyMMddHHmmss), none for a way
    /// switched off (`up`, `down`, on where not given); null for a layout not read.
    #[napi(catch_unwind)]
    pub fn marks(
        &self,
        punctuation: HashMap<String, String>,
        swipes: Option<String>,
        clock: Option<f64>,
        up: Option<bool>,
        down: Option<bool>,
    ) -> Option<String> {
        let swipes = swipes.unwrap_or_default();
        let map = punctuation.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
        let marks = youmo_board::key_slots::marks(
            &self.0,
            punctuation,
            &swipes,
            clock.unwrap_or_default() as i64,
            (up.unwrap_or(true), down.unwrap_or(true)),
            &crate::scene::DONE,
        )?;
        Some(youmo_scene::keys::nine_one::in_preview(marks, &map))
    }

    /// What its keys are read with, as the env's `alts` (`speech::readings`).
    #[napi(catch_unwind)]
    pub fn readings(
        &self,
        punctuation: HashMap<String, String>,
        swipes: String,
        caps: bool,
        letters: bool,
        up: bool,
        down: bool,
    ) -> HashMap<String, String> {
        crate::speech::readings(
            &self.0,
            punctuation,
            &swipes,
            caps,
            letters,
            youmo_board::glide::Ways::vertical(up, down),
        )
    }
}

/// The boards a theme brings layouts of (`theme_boards`), each read as it is asked for.
#[napi]
pub struct ThemeBoards(theme_boards::ThemeBoards);

#[napi]
impl ThemeBoards {
    /// Of the theme in [dir].
    #[napi(constructor, catch_unwind)]
    pub fn new(dir: String) -> Self {
        ThemeBoards(theme_boards::ThemeBoards::of(Path::new(&dir)))
    }

    /// Its board [name] or layout of that id; null where the app's is drawn.
    #[napi(catch_unwind)]
    pub fn layout(&self, name: String) -> Option<SceneLayout> {
        self.0.layout(&name).map(SceneLayout)
    }
}

/// The app's board [id] as its file's text, null for none.
#[napi(catch_unwind)]
pub fn built_in_layout(id: String) -> Option<String> {
    youmo_scene::built_in::layout(&id).map(Into::into)
}

/// The layout of the user's file's [text], its keys' places with it; null where it does not read.
#[napi(catch_unwind)]
pub fn read_layout(text: String) -> Option<layouts::UserLayout> {
    layouts::read(&text)
}

/// `key_lists` ([lists], '' where not stored) and `key_swipes` with what 0.8.0 took from the user's layouts in [home]
/// moved in, those of [used] first; null where there is nothing to store.
#[napi(catch_unwind)]
pub fn layout_gestures(
    home: String,
    used: Vec<String>,
    lists: String,
    swipes: String,
) -> Option<layout_page::LayoutGestures> {
    layout_page::gestures(home.as_ref(), &used, &lists, &swipes)
}

pub struct LayoutChecking {
    text: String,
    theme: ThemeText,
    strict: bool,
}

impl Task for LayoutChecking {
    type Output = layouts::LayoutReport;
    type JsValue = layouts::LayoutReport;

    fn compute(&mut self) -> Result<Self::Output> {
        let check = || layouts::report(&self.text, Some(&self.theme), self.strict);
        catch_unwind(AssertUnwindSafe(check)).map_err(|_| failed("the check panicked".into()))
    }

    fn resolve(&mut self, _env: Env, report: Self::Output) -> Result<Self::JsValue> {
        Ok(report)
    }
}

/// The user's layout's [text] checked off the calling thread, every scene of it built: as an import ([strict]), or as one
/// already taken. [theme] a theme's text, told of the keys it leaves blank ([dark]: in its dark colours).
#[napi(catch_unwind)]
pub fn check_layout(text: String, theme: String, dark: bool, strict: bool) -> AsyncTask<LayoutChecking> {
    let theme = scene::theme(theme, dark, HashMap::new(), HashMap::new(), None);
    AsyncTask::new(LayoutChecking { text, theme, strict })
}

/// The platform's text sizes, told in batches: what [scene_build] answers it lacks, measured and told at once.
#[napi]
pub struct SceneMeasurer(Sizes);

#[napi]
impl SceneMeasurer {
    #[napi(constructor, catch_unwind)]
    pub fn new() -> Self {
        SceneMeasurer(Sizes::default())
    }

    #[napi(catch_unwind)]
    pub fn tell(&self, sizes: Vec<SceneSize>) {
        scene::tell(&self.0, sizes);
    }
}

/// The scene of [layout] in [theme] for [envJson] (EnvJson's) as bytes, the encoding Android's SceneBytes reads: tag
/// 0 and the scene, 1 and the problems that refused it, 2 and the texts [measurer] is to be told before asking again.
#[napi(catch_unwind)]
pub fn scene_build<'e>(
    env: &'e Env,
    theme: &SceneTheme,
    layout: &SceneLayout,
    env_json: String,
    measurer: &SceneMeasurer,
) -> Result<ArrayBuffer<'e>> {
    ArrayBuffer::from_data(env, scene::build(&theme.0, &layout.0, &env_json, &measurer.0))
}

/// The key preview bubble of [text] over a key [keyWidth] wide ([size]: the text's px, null for a symbol's), as
/// [scene_build]'s bytes with the answer's own tag first (0: a scene).
#[napi(catch_unwind)]
pub fn scene_preview<'e>(
    env: &'e Env,
    theme: &SceneTheme,
    env_json: String,
    measurer: &SceneMeasurer,
    text: String,
    key_width: f64,
    size: Option<f64>,
) -> Result<ArrayBuffer<'e>> {
    ArrayBuffer::from_data(
        env,
        scene::popup(&theme.0, &env_json, &measurer.0, PopupAsk::Preview { text, key_width, size }),
    )
}

/// [scene_preview] of what a swipe or a long press gives: words fitted (`preview_label`), a character large.
#[napi(catch_unwind)]
pub fn scene_preview_words<'e>(
    env: &'e Env,
    theme: &SceneTheme,
    env_json: String,
    measurer: &SceneMeasurer,
    text: String,
    key_width: f64,
) -> Result<ArrayBuffer<'e>> {
    ArrayBuffer::from_data(env, scene::popup(&theme.0, &env_json, &measurer.0, preview_label::ask(text, key_width)))
}

/// A popup coming (faded in, from [scale] of its size and [rise_dp] below its place) or going (faded out alone).
#[napi(object)]
pub struct PopupMove {
    pub ms: i32,
    pub scale: f64,
    pub rise_dp: f64,
    /// A cubic Bézier's two points.
    pub curve: Vec<f64>,
}

impl From<Move> for PopupMove {
    fn from(m: Move) -> Self {
        let curve = m.curve.map(f64::from).to_vec();
        PopupMove { ms: m.ms, scale: m.scale.into(), rise_dp: m.rise_dp.into(), curve }
    }
}

/// Undefined: at once.
#[napi(object)]
pub struct PopupMoves {
    pub coming: Option<PopupMove>,
    pub going: Option<PopupMove>,
}

/// How [widget] (`preview`, one [since] ms after the last; `popup`, `menu`) comes and goes (the board's `popup_motion`):
/// the theme's way where [themes] lets it play, else the app's own unless [still].
#[napi(catch_unwind)]
pub fn popup_moves(
    theme: &SceneTheme,
    env_json: String,
    widget: String,
    since: f64,
    themes: bool,
    still: bool,
) -> PopupMoves {
    let m = scene::popup_moves(&theme.0, &env_json, &widget, since as i64, themes, still);
    PopupMoves { coming: m.coming.map(Into::into), going: m.going.map(Into::into) }
}

/// A key's bubble shown [since] ms ago whose key lifts: how long it stays still, 0 for gone now.
#[napi(catch_unwind)]
pub fn bubble_stays(since: f64) -> f64 {
    preview_left(since as i64).unwrap_or(0) as f64
}

/// A menu's cells' width, height and text size (2: numbers), each cell its label and what it does (`finger_menu::cell`).
#[napi(catch_unwind)]
pub fn scene_menu_keys<'e>(
    env: &'e Env,
    theme: &SceneTheme,
    env_json: String,
    measurer: &SceneMeasurer,
    labels: Vec<String>,
    commits: Vec<String>,
) -> Result<ArrayBuffer<'e>> {
    ArrayBuffer::from_data(
        env,
        scene::popup(&theme.0, &env_json, &measurer.0, PopupAsk::MenuKeys { cells: cells(labels, &commits) }),
    )
}

/// A menu's cells in one row, as [scene_menu_keys] measured them: [order] the labels' indices, the [disabled] faded.
#[napi(catch_unwind)]
#[allow(clippy::too_many_arguments)]
pub fn scene_menu<'e>(
    env: &'e Env,
    theme: &SceneTheme,
    env_json: String,
    measurer: &SceneMeasurer,
    labels: Vec<String>,
    commits: Vec<String>,
    order: Vec<i32>,
    selected: i32,
    disabled: Vec<i32>,
) -> Result<ArrayBuffer<'e>> {
    let ask = PopupAsk::Menu { cells: cells(labels, &commits), order, selected, disabled };
    ArrayBuffer::from_data(env, scene::popup(&theme.0, &env_json, &measurer.0, ask))
}

/// A long press's keys' width, height and text size (2: numbers) for [labels] in [columns], within [room] px.
#[napi(catch_unwind)]
#[allow(clippy::too_many_arguments)]
pub fn scene_popup_keys<'e>(
    env: &'e Env,
    theme: &SceneTheme,
    env_json: String,
    measurer: &SceneMeasurer,
    labels: Vec<String>,
    columns: i32,
    room: Option<f64>,
    min_width: f64,
    height: f64,
) -> Result<ArrayBuffer<'e>> {
    let ask = PopupAsk::Keys { labels, columns, room, min_width, height };
    ArrayBuffer::from_data(env, scene::popup(&theme.0, &env_json, &measurer.0, ask))
}

/// A long press's keys: [rows] bottom first, each the labels' indices by column (-1: none), [selected] in focus.
#[napi(catch_unwind)]
#[allow(clippy::too_many_arguments)]
pub fn scene_popup<'e>(
    env: &'e Env,
    theme: &SceneTheme,
    env_json: String,
    measurer: &SceneMeasurer,
    labels: Vec<String>,
    rows: Vec<Vec<i32>>,
    width: f64,
    height: f64,
    size: f64,
    selected: i32,
) -> Result<ArrayBuffer<'e>> {
    let ask = PopupAsk::Popup { labels, rows, width, height, size, selected };
    ArrayBuffer::from_data(env, scene::popup(&theme.0, &env_json, &measurer.0, ask))
}

/// 笔画's screen key by its layout's name, as a key; null for none.
#[napi(catch_unwind)]
pub fn stroke_key(name: String) -> Option<String> {
    typist::stroke_key(&name).map(String::from)
}

/// The [index]th of the syllables a reply offered in list [id], as a key; null for none.
#[napi(catch_unwind)]
pub fn syllable_key(index: i32, id: i32) -> Option<String> {
    typist::syllable(index, id).map(String::from)
}

/// A theme's `@im=` and `@field=` scenes for the input method in use and the field (Env's `typed`), as Android's keyboard
/// has them: a table's name and every 双拼 scheme too, where `input.ime` says only the keyboard's kind.
#[napi(catch_unwind)]
pub fn scene_typed(unique_name: String, field: Option<String>) -> Vec<String> {
    let field = field.filter(|f| youmo_scene::theme::selector::FIELDS.contains(&f.as_str()));
    youmo_board::scene_typing::scenes(Some(&unique_name), field.as_deref())
}
