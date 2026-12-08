//! The HarmonyOS field edited through youmo-board's session: each call gives the writes for ArkTS to make with IME Kit,
//! which applies them after the call returns, so where they leave the cursor is the session's to reckon. Plain Rust, so
//! the host's tests run it (`ohos` exports it).
use youmo_board::editor::Editor;
use youmo_board::field::{EditorTraits, ReturnAction, on_return};
use youmo_board::session::{CursorUpdate, EditingSession};

/// A field may tell several moves as one, so a place passed twice can stay predicted; moves are told at once, so after
/// this only where the cursor stays is still the edits', not a user's move back to a place passed.
const TOLD_WITHIN_MS: i64 = 1000;

/// For edits the field has told nothing of yet: HarmonyOS ends an app held up for 6 s (THREAD_BLOCK_6S).
const HELD_UP_MS: i64 = 6000;

/// A field read answers from before the writes it has not made yet, if it answers: long after, for any that does.
const READ_LATE_MS: i64 = 500;

/// More of its own text than any deletion of the engine's takes (a word, its space, a sequence).
const KEPT_CHARS: usize = 128;

/// A correction and its space, what the engine may take back.
const SURE_CHARS: usize = 12;

/// One write, in order: `insert` [text] at the cursor or over the selection, `delete` [count] as deleteForwardSync
/// counts (the selection, when there is one), `action` the field's Return action [count].
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(object))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FieldEdit {
    pub kind: String,
    pub text: String,
    pub count: i32,
}

fn edit(kind: &str, text: String, count: i32) -> FieldEdit {
    FieldEdit { kind: kind.into(), text, count }
}

/// The session's writes, kept for ArkTS. The field's text is not read through it: what a deletion takes is measured
/// before the session is told ([deletion]).
#[derive(Default)]
struct Writes {
    made: Vec<FieldEdit>,
    /// What deleteForwardSync takes for the deletion being made.
    count: i32,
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

    fn delete_surrounding_text(&mut self, _: i32, _: i32, _: bool) {
        self.made.push(edit("delete", String::new(), self.count));
    }

    fn text_before_cursor(&mut self, _: i32) -> Option<Vec<u16>> {
        None
    }

    fn text_after_cursor(&mut self, _: i32) -> Option<Vec<u16>> {
        None
    }

    // nothing here composes: an app is not told preview text (onChange's value lacks it), so its 发送 would lose the word
    fn set_composing_text(&mut self, _: &[u16], _: i32) {}

    // nothing here selects yet
    fn set_selection(&mut self, _: i32, _: i32) {}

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
    session: EditingSession<Writes>,
    /// Whether the field's cursor was read, or an edit made without it.
    placed: bool,
    /// The last edit, or the last the field told after it ([Editing::told]).
    since: i64,
    told: bool,
    /// Where the field last told its cursor.
    told_at: i32,
    /// An edit was given up as never told: the field may have refused it (a field full), till it tells its cursor.
    unheard: bool,
    let_go: bool,
    /// When something was last deleted, and the furthest the cursor was before that since the field last told every
    /// write: past it, a place read is no place passed on the way.
    deleted: i64,
    peak: i32,
    /// What was written here just before the cursor, nothing between: the field read right after a write gives the
    /// text from before it.
    own: String,
    /// English's word being typed, the text just before the cursor.
    word: String,
}

impl Default for Editing {
    fn default() -> Self {
        Editing {
            session: EditingSession::new(Writes::default()),
            placed: false,
            since: 0,
            told: false,
            told_at: -1,
            unheard: false,
            let_go: false,
            deleted: i64::MIN / 2,
            peak: -1,
            own: String::new(),
            word: String::new(),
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

    /// Another field, or a write that threw, the cursor not known: the first it tells is no edit's, at 0 too.
    pub fn start(&mut self) {
        self.session.selection.reset_to(-1, -1);
        self.session.reset_composing_state();
        self.placed = false;
        self.unheard = false;
        self.own.clear();
        self.word.clear();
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
        self.placed = true;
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
        let text = format!("{commit}{word}");
        if delete <= 0 && text == self.word {
            self.word = word.to_string();
            return Vec::new();
        }
        self.begin();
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
        } else {
            self.let_go = true;
            self.insert(typed);
        }
        if self.let_go {
            self.word.clear();
        }
        self.made()
    }

    /// Before a key that may have the engine change what it put in: whether that is known to be there. Else it is not
    /// given the key, as it would learn from a change not made.
    pub fn sure(&mut self, read: Read) -> bool {
        self.expire();
        let word = self.word.chars().count();
        let n = if word == 0 { SURE_CHARS.min(self.own.chars().count()) } else { word } as i32;
        let told = self.settled() && !self.unheard;
        (told && n == 0) || self.known(n, read).is_some_and(|b| self.ends(&b, &self.word, n))
    }

    // [before] ends in [word] and in what was written here of its last [n]; a field may write in capitals what is typed
    fn ends(&self, before: &str, word: &str, n: i32) -> bool {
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
        self.word.clear();
    }

    fn insert(&mut self, text: &str) {
        if !text.is_empty() {
            if !self.session.selection.latest().is_empty() {
                self.going();
            }
            self.session.commit_text(&text.encode_utf16().collect::<Vec<_>>(), -1);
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

    /// Return: the field's [action], a new line where it has none (as Android's Enter gives a multi-line field).
    pub fn enter(&mut self, action: Option<i32>) -> Vec<FieldEdit> {
        match on_return(&EditorTraits { ime_action: action, ..Default::default() }) {
            ReturnAction::SendEnter => self.write("\n"),
            ReturnAction::PerformEditorAction(id) => {
                self.own.clear();
                vec![edit("action", String::new(), id)]
            }
        }
    }

    /// The field tells its selection: true where the user or the app moved it, not an edit made here.
    pub fn moved(&mut self, begin: i32, end: i32) -> bool {
        self.expire();
        self.since = (self.session.clock)();
        self.told = true;
        self.told_at = begin;
        self.unheard = false;
        self.session.editor.made.clear();
        // no write of these selects: the word being typed is then the field's own
        let selected = begin != end && !self.word.is_empty();
        let moved =
            self.session.on_cursor_update(begin.min(end), begin.max(end), -1, -1) != CursorUpdate::None || selected;
        if moved {
            self.own.clear();
            self.word.clear();
        }
        moved
    }

    fn begin(&mut self) {
        self.expire();
        let now = (self.session.clock)();
        self.since = now;
        self.told = false;
        self.placed = true;
        // a panic's, half made
        self.session.editor.made.clear();
        if self.session.selection.latest().start < 0 {
            self.session.selection.reset_to(0, 0);
        }
    }

    fn expire(&mut self) {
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
        let told = (self.settled() && !self.unheard) || asked;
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
    fn going(&mut self) {
        self.deleted = (self.session.clock)();
        let at = self.session.selection.latest().end;
        self.peak = if self.settled() && !self.unheard { at } else { self.peak.max(at) };
    }

    fn delete(&mut self, code_points: i32, before: &str) {
        let (count, units) = deletion(before, code_points);
        self.session.editor.count = count;
        self.going();
        self.session.delete_surrounding(units, 0, false);
        let mut left = units as usize;
        while left > 0
            && let Some(c) = self.own.pop()
        {
            left = left.saturating_sub(c.len_utf16());
        }
    }

    fn made(&mut self) -> Vec<FieldEdit> {
        std::mem::take(&mut self.session.editor.made)
    }
}

/// [code_points] before the cursor, as the engine counts, for deleteForwardSync, which counts code points too but an
/// emoji sequence (ZWJ, skin tone, flag, keycap, variation selector) as one: measured on the emulator, e + U+0301 goes
/// in two. A count ending inside a sequence takes it whole. Gives deleteForwardSync's count and the UTF-16 units gone.
fn deletion(before: &str, code_points: i32) -> (i32, i32) {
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
        // another change of it deletes nothing
        co(&mut e, "teh", None);
        assert_eq!(said(co(&mut e, "ten", Some("***"))), "");
        assert!(!e.holds());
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
