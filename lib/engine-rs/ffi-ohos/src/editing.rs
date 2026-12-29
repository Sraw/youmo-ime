//! The HarmonyOS field edited through youmo-board's session: each call gives the writes for ArkTS to make with IME Kit,
//! which applies them after the call returns, so where they leave the cursor is the session's to reckon. Plain Rust, so
//! the host's tests run it (`ohos` exports it).
//!
//! A write may be refused, whole or in part (a field full, one of digits), and nothing says so: the field only does not
//! tell it. Till it is confirmed, told or read there, what is before and after the cursor may be the user's own. So:
//! - nothing is deleted but what is confirmed and read to be what is meant; ⌫ takes the one character its user asks for,
//!   清除 and ⌫'s swipe what their user asks for, read at once (`clears.rs`), and 恢复 puts back nothing while a write is
//!   not told;
//! - the cursor steps over nothing but a closer confirmed to follow it, and back into a pair only once the pair is. A key
//!   sooner than that goes into the pair by its place, only where nothing follows it: refused, that place is past the
//!   field's end, its cursor already there. Elsewhere it goes after the pair;
//! - where this leaves a key nothing else to do, it is typed as it is; a word that changes waits for the field first
//!   (`owed.rs`), and what ⌫ takes of such a word is no deletion 恢复 puts back.
use crate::clears::units16;
use youmo_board::cleared_text::ClearedText;
use youmo_board::commit_check::CommitCheck;
use youmo_board::editor::Editor;
use youmo_board::field::{EditorTraits, ReturnAction, on_return};
use youmo_board::session::{CursorUpdate, EditingSession};

#[path = "owed.rs"]
mod owed;
#[path = "pairs.rs"]
mod pairs;
#[path = "unwritten.rs"]
mod unwritten;
pub use pairs::Asks;
pub use unwritten::{Away, Since, aside_now};

/// A field may tell several moves as one, so a place passed twice can stay predicted; moves are told at once, so after
/// this only where the cursor stays is still the edits', not a user's move back to a place passed.
const TOLD_WITHIN_MS: i64 = 1000;

/// An app that selects in a field as it is focused has the cursor told first, the selection 18 to 55 ms after
/// (measured): so long it is no user's.
const BEGINS_WITHIN_MS: i64 = 300;

/// For edits the field has told nothing of yet: HarmonyOS ends an app held up for 6 s (THREAD_BLOCK_6S).
const HELD_UP_MS: i64 = 6000;

/// A field read answers from before the writes it has not made yet, if it answers: long after, for any that does.
const READ_LATE_MS: i64 = 500;

/// More of its own text than any deletion of the engine's takes (a word, its space, a sequence).
const KEPT_CHARS: usize = 128;

/// A correction and its space, what the engine may take back.
const SURE_CHARS: usize = 12;

/// In UTF-16 units, as a long text is cut: on the emulator insertTextSync took 100 000 汉字 and threw at 131 072.
const INSERT_MAX: usize = 50_000;

/// One write, in order: `insert` [text] at the cursor or over the selection, `delete` [count] as deleteForwardSync
/// counts (the selection, when there is one), `delete-after` [count] after the cursor, `move` it [count] on, `select`
/// from [count] to [to], `action` the field's Return action [count], `preview` [text] as the field's preview text,
/// `preview-end` none left.
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(object))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FieldEdit {
    pub kind: String,
    pub text: String,
    pub count: i32,
    /// A selection's end, `count` its start.
    pub to: i32,
}

fn edit(kind: &str, text: String, count: i32) -> FieldEdit {
    FieldEdit { kind: kind.into(), text, count, to: 0 }
}

/// The session's writes, kept for ArkTS. The field's text is not read through it: what a deletion takes is measured
/// before the session is told ([deletion]).
#[derive(Default)]
pub(crate) struct Writes {
    made: Vec<FieldEdit>,
    /// What deleteForwardSync takes for the deletion being made.
    pub(crate) count: i32,
    /// While a pair is typed: the text before the cursor and after it, None where not known.
    around: Option<(Vec<u16>, Option<Vec<u16>>)>,
    /// The text before the cursor as read for [CommitCheck], whose reads are told by their length.
    pub(crate) read: Option<Vec<u16>>,
}

impl Editor for Writes {
    fn is_available(&self) -> bool {
        true
    }

    fn commit_text(&mut self, text: &[u16], _: i32) -> bool {
        // nothing typed over the selection: deleteForwardSync takes it whole
        self.made.push(if text.is_empty() {
            edit("delete", String::new(), 1)
        } else {
            edit("insert", String::from_utf16_lossy(text), 0)
        });
        true
    }

    fn delete_surrounding_text(&mut self, before: i32, _: i32, _: bool) {
        self.made.push(edit(if before > 0 { "delete" } else { "delete-after" }, String::new(), self.count));
    }

    fn text_before_cursor(&mut self, n: i32) -> Option<Vec<u16>> {
        if n == CommitCheck::READ {
            return self.read.as_ref().map(|t| t[t.len().saturating_sub(n as usize)..].to_vec());
        }
        let (before, _) = self.around.as_ref()?;
        Some(before[before.len().saturating_sub(n as usize)..].to_vec())
    }

    fn text_after_cursor(&mut self, n: i32) -> Option<Vec<u16>> {
        let (_, after) = self.around.as_ref()?;
        after.as_ref().map(|a| a[..a.len().min(n as usize)].to_vec())
    }

    // nothing here composes: an app is not told preview text (onChange's value lacks it), so its 发送 would lose the word
    fn set_composing_text(&mut self, _: &[u16], _: i32) {}

    fn set_selection(&mut self, start: i32, end: i32) {
        if self.around.is_some() {
            // over a closer; one into the pair just put in is not made ([Editing::opened])
            return self.made.push(edit("move", String::new(), 1));
        }
        self.made.push(FieldEdit { to: end, ..edit("select", String::new(), start) });
    }

    fn finish_composing_text(&mut self) {}

    fn set_composing_region(&mut self, _: i32, _: i32) {}

    fn begin_batch(&mut self) {}

    fn end_batch(&mut self) {}
}

/// What the field says of itself, as it is read: not yet what was just written.
#[derive(Clone, Copy, Debug, Default)]
pub struct Read<'a> {
    pub before: Option<&'a str>,
    pub cursor: Option<i32>,
}

pub struct Editing {
    pub(crate) session: EditingSession<Writes>,
    /// Whether the field's cursor was read, or an edit made without it.
    placed: bool,
    /// Where the cursor was read as the field began: an end of what it began with selected, which is told yet and is no
    /// move that ends the code begun meanwhile.
    begun_at: Option<i32>,
    /// When the field first told its cursor.
    first_told: Option<i64>,
    /// The last edit, or the last the field told after it ([Editing::told]).
    since: i64,
    told: bool,
    /// Where the field last told its cursor.
    told_at: i32,
    /// It told again the place it had told, where every write leaves it: as ArkUI's text area does (measured) for
    /// a deletion and an insertion as long, which are then made, though the places passed stay predicted.
    back_there: bool,
    /// An edit was given up as never told: the field may have refused it (a field full), till it tells its cursor.
    pub(crate) unheard: bool,
    let_go: bool,
    /// When something was last deleted, and the furthest the cursor was before that since the field last told every
    /// write: past it, a place read is no place passed on the way.
    deleted: i64,
    peak: i32,
    /// What was written here just before the cursor, nothing between: the field read right after a write gives the
    /// text from before it.
    pub(crate) own: String,
    /// The text before the cursor as last read, with what was written and deleted since, and the place it ends at.
    near: Option<(i32, String)>,
    /// English's word being typed, the text just before the cursor.
    word: String,
    /// [Editing::word] is still what the field has, this to take its place.
    owed: Option<owed::Owed>,
    /// ⌫'s swipe selects: the cursor was sure as it began.
    pub(crate) selects: bool,
    pub(crate) selecting: crate::swipe_selects::Selecting,
    /// The space's slide: when, from where and which way.
    slide: Option<(i64, i32, i32)>,
    slid: bool,
    /// What 恢复 puts back.
    pub(crate) cleared: ClearedText<()>,
    /// The field as the swipe over it began.
    pub(crate) began: Option<crate::swipe_selects::Began>,
    pub(crate) refused: bool,
    /// The innermost pair, the cursor still past it.
    put: Option<pairs::Put>,
    /// Where the step into the innermost pair left the cursor, not told yet; told, its closer is sure to follow the
    /// cursor, whatever becomes of what is typed in it.
    stepped: Option<i32>,
    inside: bool,
    pub(crate) code: crate::field_code::FieldCode,
    unwritten: unwritten::Unwritten,
}

impl Default for Editing {
    fn default() -> Self {
        // ArkTS makes the writes, so nothing is gained by a pause between them here
        let mut session = EditingSession::with(Writes::default(), INSERT_MAX, Box::new(|_| {}));
        session.clock = Box::new(crate::clock_door::now_ms);
        Editing {
            // a field just begun is within its windows, as when each field timed from its own start
            since: (session.clock)(),
            session,
            placed: false,
            begun_at: None,
            first_told: None,
            told: false,
            told_at: -1,
            back_there: false,
            unheard: false,
            let_go: false,
            deleted: i64::MIN / 2,
            peak: -1,
            own: String::new(),
            near: None,
            word: String::new(),
            owed: None,
            selects: false,
            selecting: <_>::default(),
            slide: None,
            slid: false,
            cleared: ClearedText::default(),
            began: None,
            refused: false,
            put: None,
            stepped: None,
            inside: false,
            code: <_>::default(),
            unwritten: <_>::default(),
        }
    }
}

impl Editing {
    #[cfg(test)]
    pub fn with_clock(now: std::rc::Rc<std::cell::Cell<i64>>) -> Self {
        let mut e = Editing::default();
        e.session.clock = Box::new(move || now.get());
        e
    }

    /// Where the writes made here leave the cursor.
    #[cfg(test)]
    pub fn reckoned(&self) -> i32 {
        self.session.selection.latest().end
    }

    /// Text read before the cursor, by which `same_field` tells the field.
    pub fn saw(&mut self, before: &str, cursor: i32) {
        if self.settled() {
            self.near = Some((cursor, before.into()));
        }
    }

    /// Another field, the cursor not known: the first it tells is no edit's, at 0 too.
    pub fn start(&mut self) {
        self.stop_swipes();
        self.near = None;
        self.session.selection.reset_to(-1, -1);
        self.unheard = false;
        self.lost_place();
        self.unwritten.started();
    }

    /// The app started input again in a field that says it is the one before: true where its cursor and the text before
    /// it, as read, are where the writes made here left them, which another field like it (a form's) rarely has. An
    /// empty field, or one held up, is another: in doubt nothing goes on. Its clears are never put back after it, as
    /// Android's.
    pub fn same_field(&mut self, read: Read) -> bool {
        self.expire();
        let at = self.session.selection.latest();
        let Some(before) = read.before.filter(|b| !b.is_empty()) else { return false };
        // where nothing is known to be there, a cursor in the same place tells nothing
        let read_there = self.near.as_ref().filter(|n| n.0 == at.start).map(|n| &n.1);
        let known = read_there.filter(|n| !n.is_empty()).unwrap_or(&self.own);
        let ours = !known.is_empty() && known.chars().rev().zip(before.chars().rev()).all(|(a, b)| a == b);
        let same = at.is_empty() && at.start > 0 && read.cursor == Some(at.start) && ours;
        if same {
            self.cleared.forget();
            self.forget_pairs();
        }
        same
    }

    fn lost_place(&mut self) {
        self.session.reset_composing_state();
        self.placed = false;
        self.begun_at = None;
        self.first_told = None;
        self.own.clear();
        self.word.clear();
        self.slide = None;
        self.cleared.forget();
        self.owed = None;
        self.forget_pairs();
        self.forget_code();
    }

    /// False before the first edit, for which the cursor is read whatever was told: that may be the last field's, late.
    pub fn placed(&self) -> bool {
        self.placed
    }

    /// The cursor as read, one end of a selection.
    pub fn place(&mut self, at: i32) {
        let told = self.session.selection.latest();
        if at != told.start && at != told.end {
            self.session.selection.reset_to(at, at);
            self.own.clear();
        }
        let now = (self.session.clock)();
        let begins = self.beginning(now) && (self.first_told.is_some() || told.start < 0);
        self.begun_at = begins.then_some(at);
        self.placed = true;
    }

    fn beginning(&self, now: i64) -> bool {
        self.first_told.is_none_or(|t| now - t <= BEGINS_WITHIN_MS)
    }

    /// Whether a code was begun with the cursor read and nothing told: there may be a selection.
    pub(crate) fn blind(&self) -> bool {
        self.begun_at.is_some() && self.first_told.is_none()
    }

    /// What the engine's reply deletes, as [reply](Self::reply) makes it: the field is then read first.
    pub fn deletes(&self, commit: &str, delete: i32, word: &str) -> i32 {
        self.change(&format!("{commit}{word}"), delete).1
    }

    // how much of the word being typed stays before [text], and the code points that go
    fn change(&self, text: &str, delete: i32) -> (usize, i32) {
        let word = self.word.chars().count();
        // a word changed goes whole: one the user just selected, not told yet, goes whatever is asked to, and what both
        // begin with would be lost with it. Measured: the text is read up to a selection's start and the cursor at its
        // end, so a word alone in its field reads, selected, as in a field that gives no text; and an app held up
        // answers a read before a selection it makes ahead of the deletion. With the word's end alone selected the read
        // lacks the word and nothing is changed, but then: the new word comes after the start left
        let kept = match () {
            _ if delete <= 0 && text.starts_with(&self.word) => word,
            _ if delete <= 0 && self.word.starts_with(text) => text.chars().count(),
            _ => 0,
        };
        (kept, delete.max(0) + (word - kept) as i32)
    }

    /// The engine's reply to the key [typed] (`backspace`; empty for none, a candidate): [delete] code points before the
    /// word being typed go, and [commit] and the next [word] go in its place. [read]: the field's text before the
    /// cursor and its cursor, none where not read. Nothing is deleted where what would go is not known, as a wrong
    /// count takes the user's own text: the key then types itself, or ⌫ deletes one, and the engine is to forget what
    /// it thinks is there ([holds](Self::holds) says no).
    pub fn reply(&mut self, commit: &str, delete: i32, word: &str, typed: &str, read: Read) -> Vec<FieldEdit> {
        self.let_go = false;
        if self.owed.is_some() || delete > 0 || format!("{commit}{word}") != self.word {
            let owed = self.owed.take();
            self.begin();
            self.cleared.edited();
            self.owed = owed;
        }
        self.change_to(commit, delete, word, typed, read);
        self.made()
    }

    fn change_to(&mut self, commit: &str, delete: i32, word: &str, typed: &str, read: Read) {
        self.let_go = false;
        if let Some(owed) = self.owed.take() {
            return self.owe_more(owed, commit, delete, word, read);
        }
        let text = format!("{commit}{word}");
        if delete <= 0 && text == self.word {
            self.word = word.to_string();
            return;
        }
        let (kept, gone) = self.change(&text, delete);
        let last = std::mem::replace(&mut self.word, word.to_string());
        let there = if gone > 0 { self.known(gone, read).filter(|b| self.ends(b, &last, gone)) } else { None };
        if gone == 0 || there.is_some() {
            let new = &text[text.char_indices().nth(kept).map_or(text.len(), |(i, _)| i)..];
            let mut word = 0;
            if let Some(before) = there {
                self.delete(gone, &before);
                // the space or mark after the new word by itself: a field may refuse that alone
                let end = new.trim_end_matches(' ');
                word = end.strip_suffix(typed).unwrap_or(end).len();
            }
            self.insert(&new[..word]);
            self.insert(&new[word..]);
        } else if typed == "backspace" {
            // a field only slow to tell still has the word, one letter less
            let waiting = !self.settled() && !self.unheard && delete <= 0;
            self.let_go = !waiting || last.strip_suffix(|_: char| true) != Some(&text);
            self.delete_one(read.before);
        } else if delete <= 0 && commit.is_empty() && !last.is_empty() && self.waits() {
            self.word = last;
            self.owe(commit, word);
        } else {
            self.let_go = true;
            self.insert(typed);
        }
        if self.let_go {
            self.word.clear();
        }
    }

    /// Before a key that may have the engine change what it put in: whether that is known to be there. Else it is not
    /// given the key, as it would learn from a change not made.
    pub fn sure(&mut self, read: Read) -> bool {
        self.expire();
        if self.owed.is_some() && self.waits() {
            return true;
        }
        let word = self.word.chars().count();
        let n = if word == 0 { SURE_CHARS.min(self.own.chars().count()) } else { word } as i32;
        let told = self.settled() && !self.unheard;
        (told && n == 0) || self.known(n, read).is_some_and(|b| self.ends(&b, &self.word, n))
    }

    // [before] ends in [word] and in what was written here of its last [n]; a field may write in capitals what is typed
    pub(crate) fn ends(&self, before: &str, word: &str, n: i32) -> bool {
        let before = before.to_lowercase();
        let from = self.own.char_indices().rev().take(n as usize).last().map_or(self.own.len(), |(i, _)| i);
        before.ends_with(&word.to_lowercase()) && before.ends_with(&self.own[from..].to_lowercase())
    }

    /// False where the last reply was not made as the engine thinks.
    pub fn holds(&self) -> bool {
        !self.let_go
    }

    /// The word being typed left in the field as it is, its typing over.
    pub fn leave(&mut self) {
        if !self.owed_stays() {
            self.word.clear();
        }
    }

    pub(crate) fn insert(&mut self, text: &str) {
        if !text.is_empty() {
            if !self.session.selection.latest().is_empty() {
                self.going();
            }
            let units: Vec<u16> = text.encode_utf16().collect();
            self.session.commit_text(&units, -1);
            self.own.push_str(text);
            if let Some((cut, _)) = self.own.char_indices().rev().nth(KEPT_CHARS) {
                self.own.drain(..cut);
            }
        }
    }

    /// Text past the engine, at the cursor.
    pub fn write(&mut self, text: &str) -> Vec<FieldEdit> {
        self.reply(text, 0, "", text, Read::default())
    }

    /// Whether the field has told every write made here: till then its text read is from before one.
    pub fn settled(&self) -> bool {
        self.session.selection.settled()
    }

    /// The selection, or the one character before the cursor.
    pub fn backspace(&mut self, before: Option<&str>) -> Vec<FieldEdit> {
        let at = self.session.selection.latest();
        if let Some(before) = before.filter(|b| !b.is_empty() && at.is_empty()) {
            self.saw(before, at.start);
        }
        self.begin();
        if self.session.selection.latest().is_empty() {
            self.delete_one(before);
        } else {
            self.going();
            self.session.delete_selection();
            self.own.clear();
        }
        self.made()
    }

    /// Whether the places reckoned here are the field's, its cursor read as [at]; one the user moved untold is taken over.
    pub(crate) fn cursor_sure(&mut self, at: Option<i32>) -> bool {
        self.expire();
        let last = self.session.selection.latest();
        let Some(at) = at.filter(|&at| at >= 0) else { return false };
        let agrees = at == last.start || at == last.end;
        let late = last.start > self.peak || (self.session.clock)() - self.deleted > READ_LATE_MS;
        let sure = if self.settled() && !self.unheard { true } else { agrees && late };
        if sure && !agrees {
            self.session.selection.reset_to(at, at);
            self.own.clear();
        }
        sure
    }

    /// The keyboard itself moves the cursor, [way] left or up negative.
    pub fn sliding(&mut self, way: i32) {
        self.stop_swipes();
        self.changed_past();
        let now = (self.session.clock)();
        let from = match self.slide {
            Some((at, from, was)) if now - at <= TOLD_WITHIN_MS && (was < 0) == (way < 0) => from,
            _ => self.session.selection.latest().start,
        };
        self.slide = Some((now, from, way));
        // the next write reads where that left it
        self.placed = false;
    }

    /// The last [moved](Self::moved) was the keyboard's own slide: what is typed since stays.
    pub fn slid(&self) -> bool {
        self.slid
    }

    /// Return: the field's [action], a new line where it has none (as Android's Enter gives a multi-line field).
    pub fn enter(&mut self, action: Option<i32>) -> Vec<FieldEdit> {
        match on_return(&EditorTraits { ime_action: action, ..Default::default() }) {
            // a chat may send on it: neither what is gone from the box nor the line itself is to be missed
            ReturnAction::SendEnter => {
                self.changed_past();
                let made = self.write("\n");
                self.changed_past();
                made
            }
            ReturnAction::PerformEditorAction(id) => {
                self.changed_past();
                self.stop_swipes();
                self.own.clear();
                vec![edit("action", String::new(), id)]
            }
        }
    }

    /// The field tells its selection: true where the user or the app moved it, not an edit made here.
    pub fn moved(&mut self, begin: i32, end: i32) -> bool {
        // first, as code_told goes by the edits still waited for
        self.expire();
        let (begin, end) = match (begin == end).then(|| self.code_told(begin)).flatten() {
            Some(Some(before)) => (before, before),
            Some(None) => return false,
            None => (begin, end),
        };
        let now = (self.session.clock)();
        if !self.beginning(now) || self.begun_at.is_some_and(|at| at != begin && at != end) {
            self.begun_at = None;
        }
        if begin != end && self.begun_at.take().is_some() && self.settled() && !self.code_in_field() {
            self.session.selection.reset_to(begin.min(end), begin.max(end));
        }
        self.first_told.get_or_insert(now);
        self.since = (self.session.clock)();
        self.told = true;
        self.told_at = begin;
        let selection = &self.session.selection;
        self.back_there = selection.current.range_equals(begin, end) && selection.latest().range_equals(begin, end);
        self.unheard = false;
        self.unwritten.told();
        self.session.editor.made.clear();
        // a place it told already too: a field may tell one twice
        let waited = selection.predicts(begin, end) || selection.current.range_equals(begin, end);
        self.slid = begin == end
            && !waited
            && self.slide.is_some_and(|(at, from, way)| {
                self.since - at <= TOLD_WITHIN_MS && from >= 0 && begin != from && (begin < from) == (way < 0)
            });
        if self.slid {
            if self.settled() {
                self.session.selection.reset_to(begin, begin);
                self.own.clear();
            }
            self.forget_pairs();
            return false;
        }
        // nothing selects while a word is typed: that is then the field's own
        let selected = begin != end && !self.word.is_empty();
        let moved =
            self.session.on_cursor_update(begin.min(end), begin.max(end), -1, -1) != CursorUpdate::None || selected;
        self.step_told(begin);
        if moved {
            self.stop_swipes();
            self.owed = None;
            self.own.clear();
            self.word.clear();
            self.cleared.moved();
            self.unwritten.moved();
        }
        moved
    }

    pub(crate) fn begin(&mut self) {
        self.stop_swipes();
        self.go_on();
    }

    /// As [begin](Self::begin), a swipe over the field going on.
    pub(crate) fn go_on(&mut self) {
        self.expire();
        let now = (self.session.clock)();
        self.since = now;
        self.told = false;
        self.placed = true;
        self.begun_at = None;
        if self.put.is_some() {
            self.forget_pairs();
        }
        // a panic's, half made
        self.session.editor.made.clear();
        if self.session.selection.latest().start < 0 {
            self.session.selection.reset_to(0, 0);
        }
        self.pay_unsure();
    }

    pub(crate) fn expire(&mut self) {
        let s = &mut self.session;
        let within = if self.told { TOLD_WITHIN_MS } else { HELD_UP_MS };
        if !s.selection.settled() && (s.clock)() - self.since > within {
            let stays = s.selection.latest();
            s.selection.reset_to(stays.start, stays.end);
            self.unheard = !self.told || self.told_at != stays.start;
            self.own.clear();
        }
    }

    /// The text before the cursor now, [code_points] of it at least: the field's, or what was written here where it
    /// gives none but its cursor. None where the cursor is elsewhere (a tap not told yet), or till the field told every
    /// edit or its cursor is where they leave it: one it refused is not there, and the user's own text is. A tap not told
    /// yet, to the same word of the user's, passes where the cursor cannot be asked or is at the place reckoned (a full
    /// field's): nothing tells the two apart, and what goes is what was typed.
    fn known(&mut self, code_points: i32, read: Read) -> Option<String> {
        let at = self.session.selection.latest();
        let there = read.cursor.map(|c| c == at.start && at.is_empty());
        // the place alone says nothing of a write given up, whose text is not known any more, nor right after a deletion,
        // which a read may be from before, where the place was passed on the way
        let late = at.start > self.peak || (self.session.clock)() - self.deleted > READ_LATE_MS;
        let asked = there.is_some() && !self.own.is_empty() && late;
        // and more than the word is to be there
        let asked = asked && read.before.is_none_or(|b| b.is_empty() || self.ends(b, "", SURE_CHARS as i32));
        let told = ((self.settled() || self.back_there) && !self.unheard) || asked;
        if !told || there == Some(false) {
            return None;
        }
        let gives = read.before.filter(|b| !b.is_empty() || there != Some(true));
        Some(gives.unwrap_or(&self.own))
            .filter(|t| t.chars().count() as i64 >= i64::from(code_points))
            .map(str::to_string)
    }

    // the user's ⌫, whatever is there: what it is only tells where the cursor goes
    fn delete_one(&mut self, read: Option<&str>) {
        let untold = !self.session.selection.settled() && !self.own.is_empty();
        let before = self.known(1, Read { before: read, cursor: None }).or(untold.then(|| self.own.clone()));
        self.delete(1, &before.unwrap_or_else(|| read.unwrap_or_default().to_string()));
    }

    // something before where the cursor is, or selected, is about to go
    pub(crate) fn going(&mut self) {
        self.deleted = (self.session.clock)();
        let at = self.session.selection.latest().end;
        self.peak = if self.settled() && !self.unheard { at } else { self.peak.max(at) };
    }

    pub(crate) fn delete(&mut self, code_points: i32, before: &str) {
        let (count, units) = deletion(before, code_points);
        self.session.editor.count = count;
        self.check_shorter(if self.session.selection.latest().is_empty() { units as usize } else { 0 });
        self.going();
        // ArkWeb deletes a character at a time and tells each place: the places on the way are predicted too, else the
        // first is a user's move and the word typed is dropped (a field telling only the last skips them)
        let at = self.session.selection.latest();
        let steps = if at.is_empty() { (units - 1).min(at.start).max(0) } else { 0 };
        for k in 1..=steps {
            self.session.selection.predict(at.start - k, at.start - k);
        }
        self.session.delete_surrounding(units - steps, 0, false);
        let mut left = units as usize;
        while left > 0
            && let Some(c) = self.own.pop()
        {
            left = left.saturating_sub(c.len_utf16());
        }
    }

    pub(crate) fn made(&mut self) -> Vec<FieldEdit> {
        self.back_there = false;
        let mut made = std::mem::take(&mut self.session.editor.made);
        self.code_ends(&mut made);
        if let Some((at, near)) = &mut self.near {
            for e in &made {
                match e.kind.as_str() {
                    "insert" => {
                        near.push_str(&e.text);
                        *at += units16(&e.text);
                    }
                    "delete" => (0..e.count).for_each(|_| *at -= near.pop().map_or(1, |c| c.len_utf16() as i32)),
                    _ => {}
                }
            }
        }
        made
    }
}

/// [code_points] before the cursor, as the engine counts, for deleteForwardSync, which counts code points too but an
/// emoji sequence (ZWJ, skin tone, flag, keycap, variation selector) as one: measured on the emulator, e + U+0301 goes
/// in two. A count ending inside a sequence takes it whole. Gives deleteForwardSync's count and the UTF-16 units gone.
pub(crate) fn deletion(before: &str, code_points: i32) -> (i32, i32) {
    let cps: Vec<char> = before.chars().collect();
    // each sequence's start, from the text's: only the tail counts, so one cut short at the start does no harm, but
    // for a flag, which would pair all after it wrong
    let mut starts = Vec::new();
    let mut i = usize::from(cps.first() == Some(&'\u{fffd}'));
    starts.extend(0..i);
    if cps[i..].iter().take_while(|c| regional(**c)).count() % 2 == 1 {
        starts.push(i);
        i += 1;
    }
    while i < cps.len() {
        starts.push(i);
        let mut j = i + 1;
        if regional(cps[i]) && cps.get(j).is_some_and(|c| regional(*c)) {
            j += 1;
        } else {
            loop {
                match cps.get(j) {
                    Some(c) if extends(*c) => j += 1,
                    Some('\u{200d}') if j + 1 < cps.len() => j += 2,
                    _ => break,
                }
            }
        }
        i = j;
    }
    let (mut count, mut from) = (0, cps.len());
    while ((cps.len() - from) as i32) < code_points {
        let Some(start) = starts.pop() else { break };
        from = start;
        count += 1;
    }
    let units: usize = cps[from..].iter().map(|c| c.len_utf16()).sum();
    // fewer before the cursor than the engine thinks: the rest as the engine counts
    let rest = (code_points - (cps.len() - from) as i32).max(0);
    (count + rest, units as i32 + rest)
}

fn regional(c: char) -> bool {
    ('\u{1f1e6}'..='\u{1f1ff}').contains(&c)
}

// variation selectors, skin tones, the keycap mark, tags
fn extends(c: char) -> bool {
    matches!(c, '\u{fe0e}' | '\u{fe0f}' | '\u{1f3fb}'..='\u{1f3ff}' | '\u{20e3}' | '\u{e0020}'..='\u{e007f}')
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::rc::Rc;

    fn at(cursor: i32) -> Editing {
        let mut e = Editing::default();
        e.place(cursor);
        e
    }

    fn read(before: Option<&str>) -> Read<'_> {
        Read { before, cursor: None }
    }

    #[test]
    fn a_long_text_goes_in_pieces_the_field_takes_none_ending_inside_a_character() {
        let mut e = at(0);
        let text = format!("测{}", "👨‍👩‍👧".repeat(20_000));
        let made = e.write(&text);
        assert!(made.iter().all(|w| w.kind == "insert" && w.text.encode_utf16().count() <= 100_000));
        assert!(made[1..].iter().all(|w| w.text.starts_with("👨")), "{}", made.len());
        assert_eq!(made.iter().map(|w| w.text.as_str()).collect::<String>(), text);
        assert_eq!(e.reckoned(), text.encode_utf16().count() as i32);
    }

    // a reply with no word being typed after it, to a key typing how it ends
    fn wr(e: &mut Editing, text: &str, delete: i32, before: Option<&str>) -> Vec<FieldEdit> {
        let typed = if e.word.is_empty() { text.trim_end() } else { &text[text.trim_end_matches([' ', ',']).len()..] };
        e.reply(text, delete, "", typed, read(before))
    }

    // a letter typed, or ⌫ in the word
    fn co(e: &mut Editing, word: &str, before: Option<&str>) -> Vec<FieldEdit> {
        let typed = if word.len() < e.word.len() { "backspace" } else { "" };
        e.reply("", 0, word, typed, read(before))
    }

    fn said(edits: Vec<FieldEdit>) -> String {
        edits.iter().map(|e| format!("{} {}{}", e.kind, e.text, e.count)).collect::<Vec<_>>().join(", ")
    }

    // @Uat("LC-54")
    #[test]
    fn a_field_started_again_is_the_same_only_where_its_text_and_cursor_are_as_left() {
        let typed = || {
            let mut e = at(2);
            e.write("你好");
            assert!(!e.moved(4, 4));
            e
        };
        let goes = |mut e: Editing, before: Option<&str>, cursor: Option<i32>| e.same_field(Read { before, cursor });
        assert!(goes(typed(), Some("ab你好"), Some(4)));
        // told nothing yet of the last write
        let mut e = at(2);
        e.write("你好");
        assert!(goes(e, Some("ab你好"), Some(4)));
        // another box: empty, its cursor elsewhere, other text as long, one that tells nothing
        assert!(!goes(typed(), Some(""), Some(0)));
        assert!(!goes(typed(), Some("ab你"), Some(3)));
        assert!(!goes(typed(), Some("张三李四"), Some(4)));
        assert!(!goes(typed(), None, Some(4)));
        assert!(!goes(typed(), Some("ab你好"), None));
        // nothing of its cursor known, or something selected
        assert!(!goes(Editing::default(), Some("你"), Some(1)));
        let mut e = typed();
        e.moved(0, 4);
        assert!(!goes(e, Some("ab你好"), Some(4)));
        // more was written than is read
        let mut e = at(0);
        e.write("一二三四五六七八");
        assert!(goes(e, Some("七八"), Some(8)));
        // nothing written here: told by what was read, at the place it was read
        let read = |places: &[(i32, &str)]| {
            let mut e = at(4);
            places.iter().for_each(|(at, text)| e.saw(text, *at));
            e
        };
        assert!(goes(read(&[(4, "今天开会")]), Some("今天开会"), Some(4)));
        assert!(!goes(read(&[(4, "今天开会")]), Some("张三李四"), Some(4)));
        assert!(!goes(read(&[]), Some("今天开会"), Some(4)));
        assert!(!goes(read(&[(3, "天开会")]), Some("今天开会"), Some(4)));
        // ⌫, which reads before it
        let erased = || {
            let mut e = at(4);
            e.backspace(Some("今天开会"));
            e
        };
        assert!(goes(erased(), Some("今天开"), Some(3)));
        assert!(!goes(erased(), Some("张三李"), Some(3)));
        // it tells its cursor at the start: no move of the user's
        let mut e = typed();
        assert!(e.same_field(Read { before: Some("ab你好"), cursor: Some(4) }) && !e.moved(4, 4));
    }

    #[test]
    fn a_delete_then_insert_moves_the_cursor_twice_both_its_own() {
        let mut e = at(2);
        assert_eq!(said(wr(&mut e, "😀", 2, Some("你好"))), "delete 2, insert 😀0");
        assert!(!e.moved(0, 0) && !e.moved(2, 2));
        // told again where it stays: still its own; back to where it passed: the user's
        assert!(!e.moved(2, 2) && e.moved(0, 0));
        // the field told only where it ended
        let mut e = at(3);
        wr(&mut e, "好好好", 2, Some("你好吗"));
        assert!(!e.moved(4, 4) && e.moved(1, 1));
    }

    #[test]
    fn text_read_before_the_field_told_the_last_write_is_not_measured_by() {
        // ❤️ goes in, then the engine takes it back at once: read, the field still ends in the user's own text
        let mut e = at(2);
        wr(&mut e, "❤\u{fe0f}", 0, None);
        assert_eq!(said(wr(&mut e, "", 2, Some("你好"))), "");
        assert!(!e.moved(4, 4));
        // told: the field's own
        assert_eq!(said(wr(&mut e, "", 2, Some("你❤\u{fe0f}"))), "delete 1");
        // ⌫ right after an emoji: where it leaves the cursor
        let mut e = at(2);
        wr(&mut e, "😀", 0, None);
        assert_eq!(said(e.backspace(Some("你好"))), "delete 1");
        assert!(!e.moved(4, 4) && !e.moved(2, 2));
    }

    #[test]
    fn nothing_is_deleted_where_what_would_go_is_not_known() {
        // the user moved: what was written is no longer what is before the cursor
        let mut e = at(2);
        wr(&mut e, "a ", 0, None);
        assert!(e.moved(1, 1));
        assert_eq!(said(wr(&mut e, ",", 1, None)), "insert ,0");
        assert_eq!(said(wr(&mut e, "x", 2, Some("你"))), "insert x0");
        // only as much as was written here, less what was deleted
        assert!(!e.moved(3, 3));
        assert_eq!(said(wr(&mut e, "", 2, None)), "delete 2");
        assert_eq!(said(wr(&mut e, "", 1, Some("你"))), "");
        // another field, a selection deleted, an action
        wr(&mut e, "ab", 0, None);
        assert!(!e.moved(3, 3));
        e.enter(Some(4));
        assert_eq!(said(wr(&mut e, "", 1, None)), "");
        wr(&mut e, "ab", 0, None);
        e.start();
        assert_eq!(said(wr(&mut e, "", 1, None)), "");
        // long text keeps its end
        wr(&mut e, &"好".repeat(500), 0, None);
        assert!(!e.moved(500, 500));
        assert_eq!(said(wr(&mut e, "", 100, None)), "delete 100");
        assert_eq!(e.own.chars().count(), KEPT_CHARS - 99);
    }

    #[test]
    fn a_place_passed_twice_and_told_once_is_not_kept_past_a_moment() {
        let t = Rc::new(Cell::new(0));
        let mut e = at(5);
        let clock = t.clone();
        e.session.clock = Box::new(move || clock.get());
        // 你 in (6), deleted (5), 你 in again (6); the field tells the last 6 alone
        wr(&mut e, "你", 0, None);
        e.backspace(Some("你"));
        wr(&mut e, "你", 0, None);
        assert!(!e.moved(6, 6));
        t.set(1500);
        assert!(!e.moved(6, 6) && e.moved(5, 5));
    }

    #[test]
    fn a_field_held_up_tells_its_edits_late_and_they_are_still_its_own() {
        let t = Rc::new(Cell::new(0));
        let mut e = at(5);
        let clock = t.clone();
        e.session.clock = Box::new(move || clock.get());
        wr(&mut e, "你", 0, None);
        t.set(500);
        wr(&mut e, "好", 0, None);
        t.set(2100);
        assert!(!e.moved(6, 6) && !e.moved(7, 7));
        // in and out again, never told: not kept for good
        wr(&mut e, "你", 0, None);
        e.backspace(Some("你"));
        t.set(9000);
        assert!(e.moved(8, 8));
    }

    #[test]
    fn a_write_the_field_refused_is_not_measured_for_a_deletion() {
        let t = Rc::new(Cell::new(0));
        let mut e = at(3);
        let clock = t.clone();
        e.session.clock = Box::new(move || clock.get());
        // a full field takes nothing of 「hello 」 and tells nothing: the engine's space to take back is not there
        wr(&mut e, "hello ", 0, None);
        // nor once the write is given up
        for ms in [100, 800, 9000] {
            t.set(ms);
            assert_eq!(said(wr(&mut e, "", 1, Some("abc"))), "", "{ms}");
        }
        // told where the cursor is, the field's text is what is there
        assert!(e.moved(2, 2));
        assert_eq!(said(wr(&mut e, "", 1, Some("ab"))), "delete 1");
    }

    #[test]
    fn in_a_field_that_gives_no_text_what_was_written_here_is_still_measured() {
        let mut e = at(0);
        wr(&mut e, "hello ", 0, None);
        assert!(!e.moved(6, 6));
        let at = |cursor| Read { before: Some(""), cursor };
        // its cursor not known, or at the start: nothing is before it
        for cursor in [None, Some(0)] {
            assert_eq!(e.known(1, at(cursor)), None);
        }
        assert_eq!(said(e.reply(", ", 1, "", ",", at(Some(6)))), "delete 1, insert , 0");
        assert!(!e.moved(7, 7) && e.moved(2, 2));
        assert_eq!(said(e.reply(", ", 1, "", ",", at(Some(2)))), "insert ,0");
    }

    #[test]
    fn a_new_fields_first_cursor_is_the_users_even_at_its_start() {
        let mut e = at(3);
        e.start();
        assert!(e.moved(0, 0));
        assert!(!e.moved(0, 0));
        // one not read is written to as if empty
        e.start();
        wr(&mut e, "你", 0, None);
        assert!(!e.moved(1, 1));
    }

    // @Uat("PR-149")
    #[test]
    fn what_a_new_field_has_selected_told_after_a_code_was_begun_is_no_move() {
        let mut e = at(3);
        // read at either end of it, and told twice
        for end in [0, 4] {
            e.start();
            e.place(end);
            assert!(!e.moved(0, 4) && !e.moved(0, 4));
            // one made after is the user's
            assert!(e.moved(0, 2));
        }
        // a tap before the field told any
        e.start();
        e.place(4);
        assert!(e.moved(1, 1) && e.moved(1, 4));
        // something was written there since
        e.start();
        e.place(4);
        wr(&mut e, "你", 0, None);
        assert!(e.moved(0, 4));
    }

    // @Uat("PR-149")
    #[test]
    fn what_an_app_selects_as_its_field_is_focused_is_no_move() {
        for before in [true, false] {
            let now = Rc::new(Cell::new(0));
            let mut e = Editing::with_clock(now.clone());
            // told where the cursor is, then what the app selected; the key before either or between
            let began = |e: &mut Editing| {
                e.start();
                if before {
                    e.moved(4, 4);
                }
                e.place(4);
                assert!(!e.moved(4, 4));
            };
            began(&mut e);
            now.set(now.get() + 50);
            assert!(!e.moved(0, 4) && e.moved(0, 2), "{before}");
            // later it is the user's
            began(&mut e);
            now.set(now.get() + BEGINS_WITHIN_MS + 1);
            assert!(e.moved(0, 4), "{before}");
        }
    }

    #[test]
    fn the_last_fields_cursor_told_late_is_not_where_the_first_edit_is() {
        let mut e = at(3);
        e.start();
        e.moved(7, 7);
        assert!(!e.placed());
        e.place(0);
        wr(&mut e, "你", 0, None);
        assert!(e.placed() && !e.moved(1, 1));
        // a selection told is kept, whichever end is read
        for end in [2, 5] {
            e.start();
            e.moved(2, 5);
            e.place(end);
            wr(&mut e, "你", 0, None);
            assert!(!e.moved(3, 3));
        }
    }

    #[test]
    fn a_write_that_broke_off_leaves_nothing_for_the_next() {
        let mut e = at(3);
        e.session.editor.made.push(edit("delete", String::new(), 2));
        assert_eq!(said(wr(&mut e, "a", 0, None)), "insert a0");
    }

    #[test]
    fn flags_cut_at_the_start_pair_from_the_cursor() {
        // five flags' last 18 units, and cut inside a pair
        for cut in ["🇳🇯🇵🇯🇵🇯🇵🇯🇵", "\u{fffd}🇳🇯🇵🇯🇵"] {
            assert_eq!([deletion(cut, 1), deletion(cut, 2), deletion(cut, 4)], [(1, 4), (1, 4), (2, 8)], "{cut}");
        }
    }

    #[test]
    fn edits_quicker_than_the_field_chain_on_the_last() {
        let mut e = at(5);
        wr(&mut e, "a", 0, None);
        wr(&mut e, "b", 0, None);
        e.backspace(Some("ab"));
        assert!(!e.moved(6, 6) && !e.moved(7, 7) && !e.moved(6, 6));
    }

    #[test]
    fn a_move_elsewhere_or_a_selection_is_the_users() {
        let mut e = at(2);
        wr(&mut e, "a", 0, None);
        assert!(e.moved(1, 1));
        assert!(e.moved(3, 3));
        wr(&mut e, "a", 0, None);
        assert!(e.moved(4, 6));
    }

    #[test]
    fn what_is_typed_over_a_selection_or_deleted_with_it_is_its_own() {
        let mut e = at(0);
        // told end first
        assert!(e.moved(5, 2));
        assert_eq!(said(wr(&mut e, "好", 0, None)), "insert 好0");
        assert!(!e.moved(3, 3));
        assert!(e.moved(1, 3));
        assert_eq!(said(e.backspace(Some("x"))), "delete 1");
        assert!(!e.moved(1, 1));
        // an emoji sequence goes as one
        assert!(e.moved(5, 5));
        assert_eq!(said(e.backspace(Some("a👍🏽"))), "delete 1");
        assert!(!e.moved(1, 1));
    }

    #[test]
    fn another_fields_cursor_is_to_be_read() {
        let mut e = Editing::default();
        assert!(!e.placed());
        e.place(4);
        assert!(e.placed());
        e.start();
        assert!(!e.placed());
        // one that does not tell it is written to all the same
        assert_eq!(said(wr(&mut e, "a", 0, None)), "insert a0");
        assert_eq!(said(e.backspace(None)), "delete 1");
    }

    #[test]
    fn return_is_the_fields_action_or_a_new_line() {
        let mut e = at(1);
        assert_eq!(e.enter(Some(4)), [edit("action", String::new(), 4)]);
        assert_eq!(e.enter(None), [edit("insert", "\n".into(), 0)]);
        assert!(!e.moved(2, 2));
    }

    #[test]
    fn a_deletion_counts_code_points_but_an_emoji_sequence_as_one() {
        assert_eq!([deletion("a😀", 1), deletion("a😀", 2), deletion("你好", 2)], [(1, 2), (2, 3), (2, 2)]);
        assert_eq!([deletion("😀😀", 2), deletion("😀😀", 1)], [(2, 4), (1, 2)]);
        assert_eq!([deletion("e\u{301}", 1), deletion("e\u{301}", 2)], [(1, 1), (2, 2)]);
        let family = "a👨\u{200d}👩\u{200d}👧";
        // ending inside it: the whole of it
        assert_eq!([deletion(family, 5), deletion(family, 2), deletion(family, 6)], [(1, 8), (1, 8), (2, 9)]);
        for one in ["x👍🏽", "x🇨🇳", "x❤\u{fe0f}", "🇨🇳🇯🇵"] {
            assert_eq!(deletion(one, 2).0, 1, "{one}");
        }
        assert_eq!(deletion("x1\u{fe0f}\u{20e3}", 3), (1, 3));
        // what is read may begin inside a pair, its half replaced
        assert_eq!(deletion("\u{fffd}a", 1), (1, 1));
        // fewer before the cursor than asked: the engine's count
        assert_eq!([deletion("a", 3), deletion("", 2)], [(3, 3), (2, 2)]);
    }

    // EN-02: English's word is in the field as it is typed, its correction in its place
    #[test]
    fn a_word_is_typed_in_the_field_and_committed_over() {
        let mut e = at(2);
        assert_eq!(said(co(&mut e, "t", None)), "insert t0");
        assert_eq!(said(co(&mut e, "te", None)), "insert e0");
        assert!(!e.moved(3, 3) && !e.moved(4, 4));
        co(&mut e, "teh", None);
        assert!(!e.moved(5, 5));
        assert_eq!(said(wr(&mut e, "the ", 0, Some("a teh"))), "delete 3, insert the0, insert  0");
        assert!(!e.settled() && !e.moved(6, 6) && e.settled());
        // the space taken back for the mark, with the word gone
        assert_eq!(said(wr(&mut e, ", ", 1, Some("a the "))), "delete 1, insert , 0");
    }

    #[test]
    fn a_word_taken_as_typed_is_not_written_again() {
        let mut e = at(0);
        co(&mut e, "ok", None);
        assert_eq!(said(wr(&mut e, "ok", 0, None)), "");
        assert_eq!(said(co(&mut e, "a", None)), "insert a0");
        assert!(!e.moved(3, 3));
        assert_eq!(said(co(&mut e, "", None)), "delete 1");
        assert_eq!(said(co(&mut e, "", None)), "");
        assert!(!e.moved(2, 2));
    }

    #[test]
    fn a_word_being_typed_stays_when_the_cursor_moves_off_it_or_selects() {
        for to in [(0, 0), (3, 5)] {
            let mut e = at(3);
            co(&mut e, "hi", None);
            assert!(!e.moved(5, 5) && e.moved(to.0, to.1));
            assert_eq!(said(wr(&mut e, "x", 0, None)), "insert x0");
        }
        // or its typing ends
        let mut e = at(3);
        co(&mut e, "hi", None);
        e.leave();
        assert_eq!(said(co(&mut e, "x", None)), "insert x0");
    }

    // what goes is before the word, and the word with it
    #[test]
    fn a_deletion_with_a_word_being_typed_takes_the_text_before_it() {
        let mut e = at(4);
        co(&mut e, "ab", None);
        e.moved(6, 6);
        assert_eq!(said(wr(&mut e, "ax", 1, Some("the ab"))), "delete 3, insert ax0");
        assert!(!e.moved(5, 5));
    }

    // i typed in a full field, corrected to I: what is before the cursor is the user's y, or an i of the user's own
    #[test]
    fn a_word_a_full_field_refused_is_not_deleted_however_quick_the_typing() {
        for (ms, full) in [(170, "xy"), (170, "bi"), (800, "bi"), (9000, "bi")] {
            let t = Rc::new(Cell::new(0));
            let mut e = at(2);
            let clock = t.clone();
            e.session.clock = Box::new(move || clock.get());
            co(&mut e, "i", Some(full));
            t.set(ms);
            assert_eq!(said(wr(&mut e, "I ", 0, Some(full))), "insert  0", "{full} {ms}");
        }
        // full after its first letter, told late
        let t = Rc::new(Cell::new(0));
        let mut e = at(2);
        let clock = t.clone();
        e.session.clock = Box::new(move || clock.get());
        for w in ["t", "te", "tet"] {
            co(&mut e, w, None);
        }
        assert!(!e.moved(3, 3));
        for ms in [100, 2000] {
            t.set(ms);
            assert_eq!(e.known(1, read(Some("xtet"))), None, "{ms}");
            e.begin();
        }
    }

    #[test]
    fn a_word_the_app_wrote_over_is_not_deleted() {
        let mut e = at(0);
        co(&mut e, "teh", None);
        assert!(!e.moved(3, 3));
        assert_eq!(said(wr(&mut e, "the ", 0, Some("***"))), "insert  0");
        // in capitals it is still the word
        let mut e = at(0);
        co(&mut e, "teh", None);
        assert!(!e.moved(3, 3));
        assert_eq!(said(wr(&mut e, "the ", 0, Some("TEH"))), "delete 3, insert the0, insert  0");
    }

    // ⌫ deletes one whatever is there, and the word is let go of
    #[test]
    fn backspace_in_a_word_not_known_to_be_there_deletes_one() {
        let mut e = at(0);
        co(&mut e, "teh", None);
        assert!(!e.moved(3, 3) && e.holds());
        assert_eq!(said(co(&mut e, "te", Some("***"))), "delete 1");
        assert!(!e.holds());
        // a field that never tells its cursor, nor its text
        for text in [None, Some("")] {
            let mut e = at(0);
            co(&mut e, "a", text);
            assert_eq!(said(co(&mut e, "", text)), "delete 1");
            co(&mut e, "hello", text);
            assert_eq!(said(co(&mut e, "hell", text)), "delete 1");
            assert!(e.holds());
            assert_eq!(said(e.backspace(text)), "delete 1");
        }
        // another change of it deletes nothing, and waits for the field
        co(&mut e, "teh", None);
        assert_eq!(said(co(&mut e, "ten", Some("***"))), "");
        assert!(e.holds() && e.owes());
    }

    #[test]
    fn another_field_has_no_word_of_the_last_one() {
        let mut e = at(0);
        co(&mut e, "ab", None);
        e.start();
        assert_eq!(said(wr(&mut e, "x", 0, None)), "insert x0");
    }

    // three letters written from [cursor] after [before], none told
    fn teh(cursor: i32, before: &str) -> (Editing, Rc<Cell<i64>>) {
        let t = Rc::new(Cell::new(0));
        let mut e = Editing::with_clock(t.clone());
        e.place(cursor);
        e.write(before);
        for word in ["t", "te", "teh"] {
            co(&mut e, word, None);
        }
        (e, t)
    }

    fn asked(before: &str, cursor: i32) -> Read<'_> {
        Read { before: Some(before), cursor: Some(cursor) }
    }

    #[test]
    fn the_users_same_word_elsewhere_is_not_taken_for_the_one_typed() {
        // a tap not told yet
        let (mut e, _) = teh(6, "");
        assert!(!e.moved(9, 9));
        assert!(!e.sure(asked("teh", 3)) && e.sure(asked("teh x teh", 9)));
        assert_eq!(said(e.reply("the ", 0, "", " ", asked("teh", 3))), "insert  0");
        // at the place reckoned, but not after the rest typed here
        let (mut e, _) = teh(0, "a ");
        assert!(!e.sure(asked("xbteh", 5)) && e.sure(asked("a teh", 5)));
        assert_eq!(said(e.reply("the ", 0, "", " ", asked("xbteh", 5))), "insert  0");
    }

    #[test]
    fn a_place_passed_before_a_deletion_is_not_proof_till_later() {
        let (mut e, t) = teh(0, "");
        assert!(!e.moved(3, 3));
        co(&mut e, "te", Some("teh"));
        co(&mut e, "teh", None);
        assert!(!e.sure(asked("teh", 3)));
        // past it, the read is from after
        co(&mut e, "tehs", None);
        assert!(e.sure(asked("tehs", 4)));
        // further back once, told nothing since
        for word in ["teh", "te", "tex", "texy"] {
            co(&mut e, word, Some("tehs"));
        }
        assert!(!e.sure(asked("texy", 4)));
        t.set(501);
        assert!(e.sure(asked("texy", 4)));
    }

    #[test]
    fn typing_over_a_selection_is_a_deletion_too() {
        let t = Rc::new(Cell::new(0));
        let mut e = Editing::with_clock(t.clone());
        e.place(4);
        assert!(e.moved(0, 1));
        co(&mut e, "i", None);
        // read from before it, the field giving no text
        assert!(!e.sure(asked("", 1)));
        t.set(501);
        assert!(e.sure(asked("", 1)));
        // and one deleted
        assert!(!e.moved(1, 1) && e.moved(0, 1));
        e.backspace(None);
        co(&mut e, "i", None);
        assert!(!e.sure(asked("", 1)));
    }

    #[test]
    fn a_write_given_up_leaves_nothing_to_go_by() {
        // refused, and the user's own cursor at the place reckoned, the text given or not
        for before in ["xxxteh", ""] {
            let (mut e, t) = teh(3, "");
            t.set(9000);
            assert!(!e.sure(asked(before, 6)), "{before:?}");
            assert_eq!(said(e.reply("the ", 0, "", " ", asked(before, 6))), "insert  0", "{before:?}");
        }
    }

    #[test]
    fn backspace_after_a_write_given_up_lets_go_of_the_word() {
        let (mut e, t) = teh(3, "");
        t.set(9000);
        co(&mut e, "tehs", None);
        assert_eq!(said(co(&mut e, "teh", Some("xxx"))), "delete 1");
        assert!(!e.holds());
    }

    #[test]
    fn a_replacement_as_long_told_as_one_move_is_taken_back_at_once() {
        for told in [true, false] {
            let mut e = Editing::default();
            e.start();
            e.place(0);
            assert_eq!(said(e.reply("，", 0, "", "，", asked("", 0))), "insert ，0");
            assert!(!e.moved(1, 1));
            assert_eq!(said(e.reply(",", 1, "", ",", asked("，", 1))), "delete 1, insert ,0");
            if told {
                assert!(!e.moved(1, 1));
            }
            let undone = said(e.reply("，", 1, "", "x", asked(",", 1)));
            assert_eq!(undone, if told { "delete 1, insert ，0" } else { "insert x0" });
            // that one is not told yet
            assert_eq!(said(e.reply(",", 1, "", "x", asked("，", 1))), "insert x0");
        }
    }

    #[test]
    fn a_word_given_up_is_still_looked_for() {
        // a place passed twice and told once: what was written is let go of, the word is not
        let (mut e, t) = teh(0, "");
        assert!(!e.moved(2, 2));
        co(&mut e, "te", None);
        co(&mut e, "teh", None);
        assert!(!e.moved(3, 3));
        t.set(1500);
        assert!(!e.sure(asked("***", 3)) && e.sure(asked("TEH", 3)));
        assert!(e.own.is_empty() && e.word == "teh");
    }
}
