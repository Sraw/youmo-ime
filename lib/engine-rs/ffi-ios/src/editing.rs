//! A field seen only as the text around its cursor and written to through a proxy, edited by youmo-board's session: each
//! call gives the writes for the platform to make. A write changes what the proxy shows at once, as if the app had taken
//! it; the app's own state comes later, at times after one from before the write, cut at a length of its choosing, with
//! no text at all, or not at all, whether it took the write or refused it (a full `<input maxlength>`). So for a while
//! after an edit the app has not told of, whatever it shows is its answer to that edit, not a move; and nothing is
//! deleted for the engine but after a look ([Editing::look]):
//! - A move of the cursor is the one thing every app answers with the text it really has. The cursor goes back over the
//!   last character, the app tells, and it goes on again with the correction, if the text told is all the keyboard wrote.
//! - A web page tells twice, first what the proxy showed before the move: that is waited through, never taken for its answer.
//! - Text the app did not tell of, or told otherwise, stays: the word as typed, the engine reset on what is there.
//!
//! English's word is typed into the field ([Editing::word]):
//! - Its letters are the user's from the key on: they go in at once and stay, whatever becomes of the engine.
//! - The engine goes on with the word only while the field has it before the cursor, and, where the app never told of
//!   it, no longer than [UNHEARD_MS] after its last letter: the next letter or ⌫ starts anew, the letters before it not its own.
//!   A tap, a message sent, a letter the app refused or changed: the word is dropped, which resets the engine and
//!   writes nothing. A letter or ⌫ does not wait for an app that only just showed something else; a key or pick that
//!   acts on the word does not trust it.
//! - A letter goes after the word, and ⌫ takes its last one, as on a keyboard without an engine: neither needs to be
//!   certain, and the engine keeps the rest.
//! - Space, a mark, Return or a candidate may put another word in its place. The letters both start with stay; the
//!   others go only once a look has found them, else a key leaves the word as typed and a candidate is
//!   not taken, the bar emptied after a look in vain or where the letters are no longer surely the engine's. A candidate
//!   that only goes on, like a prediction, always goes in.
//! - ⌫ after a correction takes it back by the rule for any text of the engine's, the shared start again left alone.
//! - The engine is asked only for what the field will take, as it learns before it answers. A word typed on to letters it
//!   does not know (the end of a dropped one) is not a word to learn or to correct.
//! - A field that never shows its text cannot be held to this: there only what goes on the word is written.

use std::collections::VecDeque;
use unicode_segmentation::UnicodeSegmentation;
use youmo_board::auto_pairs::mark_of;
use youmo_board::context::Context;
use youmo_board::editor::Editor;
use youmo_board::field_model::FieldModel;
use youmo_board::session::EditingSession;
use youmo_board::text::length_of_last;

#[cfg(test)]
mod fake_field;
#[cfg(test)]
mod pairs;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod typed_fields;
#[cfg(test)]
mod typed_words;

/// For this long after an edit, or a field's start, what the app tells may still be from before it.
pub const TOLD_WITHIN_MS: i64 = 500;
/// And for so much longer by each Backspace of a run: an app takes them one at a time, a millisecond or two each on the
/// simulator, and tells of them after the last.
pub const PRESS_MS: i64 = 4;
/// An app that has not spoken against a write for this long took it: ordinary fields never tell of one they take.
pub const SILENT_MS: i64 = 60;
/// A look waits this long for an answer, the keys behind it: the app that gives none deletes nothing. 7 to 38 ms measured.
pub const LOOK_MS: i64 = 400;
/// The same once the app told the cursor at the start of its text: it cannot go back there, and there may be no more to tell.
pub const START_LOOK_MS: i64 = 100;
/// A word the app never told of since its last letter is dropped at a letter or ⌫ this much later: a web page that clears
/// its field (a chat's send) tells nothing, the proxy still shows the word, and the next message's letters would go on
/// from it. A message begun sooner after the last letter may still go on from it, a risk taken (the user's choice, to be
/// measured on a real device) so that a word with shorter pauses is still corrected and learned where the app never tells.
pub const UNHEARD_MS: i64 = 1500;
/// The states passed kept for that, besides those of the last write's deletions.
const PASSED: usize = 16;

/// One write, in order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Write {
    /// At the cursor or over the selection.
    Insert(String),
    /// The selection, or the one character before the cursor (an emoji sequence whole; in some scripts perhaps only its
    /// last mark, which the app then tells).
    Delete,
    /// The cursor on by so many UTF-16 units, back where less than 0: into a pair, or over its closer.
    Move(i32),
}

/// How the keyboard comes to look at the field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum News {
    /// The app told its text: alone in saying that a write went in.
    Text,
    /// The app told of the cursor.
    Selection,
    /// Nothing was told: the wait after [Told::Later] is over, or a key was pressed.
    Again,
}

/// Whose doing is what the field shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Told {
    Own,
    /// Perhaps from before an edit: to be asked again after so many ms.
    Later(i64),
    /// The user's or the app's: what is being typed belonged where the cursor was.
    Moved,
}

/// Whether to ask the engine.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ready {
    Go,
    /// Only after a look ([Editing::look]): the answer may delete what the app never told of. Asked again after it, never
    /// this.
    Look,
    /// Only once it is reset: what it knows of the text before the cursor is not there, or not surely.
    Reset,
    /// Not now, and nothing changes: the app may yet show, or tell of, what the pick would delete.
    Not,
    /// The app shows no text: the engine goes on with [Typist::unseen_field] over what it wrote, here, in place of a
    /// reset, which would lose the predictions too.
    Unseen(String),
}

/// Whether what an input method may delete is its own: to be looked for first.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Held {
    Yes,
    Look,
    No,
}

/// What an input method may delete to answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Deletes {
    Nothing,
    /// Its last text, whole, by Backspace: a correction.
    Undo,
    /// The end of its last text: the space it added.
    Last,
    /// Any of its texts: a word remembered from several.
    Any,
}

impl Deletes {
    /// For [key] (None: a pick of the text [picked], or nothing asked of what is written) by the input method [im]; one
    /// not known here may delete.
    pub fn of(im: &str, key: Option<&str>, picked: Option<&str>, composing: bool) -> Deletes {
        use youmo_engine::runtime::im::{ENGLISH, PINYIN, SHUANGPIN};
        let letter = |k: &str| k.len() == 1 && k.as_bytes()[0].is_ascii_alphabetic();
        match key {
            _ if composing || [PINYIN, SHUANGPIN, "engine-t9"].contains(&im) => Deletes::Nothing,
            Some(k) if letter(k) || ["pageUp", "pageDown"].contains(&k) => Deletes::Nothing,
            Some("backspace") => Deletes::Undo,
            Some(_) => Deletes::Last,
            // a table's emoji may take the place of the word it is for; a predicted word goes after
            None if im != ENGLISH && picked.is_some_and(|t| t.contains(pictured)) => Deletes::Any,
            None => Deletes::Nothing,
        }
    }
}

/// Of an emoji, also one drawn over a digit or letter (1️⃣, 🅰️); no mark that is predicted.
fn pictured(c: char) -> bool {
    matches!(c, '©' | '®' | '\u{20E3}' | '\u{2122}'..='\u{2BFF}' | '〰' | '〽' | '㊗' | '㊙' | '\u{FE0F}' | '\u{1F000}'..='\u{1FFFF}')
}

/// How many characters of [word] are not the start of [text].
fn beyond(word: &str, text: &str) -> usize {
    word.chars().count() - word.chars().zip(text.chars()).take_while(|(a, b)| a == b).count()
}

/// Whether more letters after [before] go on a word: not after Chinese, a digit or a hyphen.
fn mid_word(before: &str) -> bool {
    let latin = |c: char| c < '\u{250}' && c.is_alphabetic();
    before.trim_end_matches(['\'', '’']).ends_with(latin)
}

fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

/// The session's writes, kept for the platform as they were made, and the field as they leave it: the least change of the
/// text would beside a run of the same character start with a move of the cursor, and where the platform leaves it is
/// not known in time for a deletion.
struct Writes {
    field: FieldModel,
    made: Vec<Write>,
}

impl Editor for Writes {
    fn is_available(&self) -> bool {
        true
    }

    fn commit_text(&mut self, text: &[u16], new_cursor_position: i32) -> bool {
        // nothing typed over the selection: deleteBackward takes it whole
        self.made.push(if text.is_empty() { Write::Delete } else { Write::Insert(String::from_utf16_lossy(text)) });
        self.field.put(text, new_cursor_position, false);
        true
    }

    /// One character before the cursor ([Editing::delete] gives them one by one), or an empty pair's closer after it,
    /// which the proxy, having no deletion forward, takes by a step over it and a deletion.
    fn delete_surrounding_text(&mut self, before: i32, after: i32, in_code_points: bool) {
        if after > 0 {
            let n = youmo_board::text::code_points(self.field.after_cursor(2))
                .next()
                .map_or(0, |c| if c > 0xffff { 2 } else { 1 });
            if n == 0 {
                return;
            }
            self.made.extend([Write::Move(n as i32), Write::Delete]);
            self.field.delete_around(0, after, in_code_points);
        } else {
            self.made.push(Write::Delete);
            self.field.delete_around(before, 0, false);
        }
        // deleteBackward leaves no selection
        let (_, focus) = self.field.selection();
        self.field.select(focus, focus);
    }

    fn text_before_cursor(&mut self, length: i32) -> Option<Vec<u16>> {
        Some(self.field.before_cursor(length).to_vec())
    }

    fn text_after_cursor(&mut self, length: i32) -> Option<Vec<u16>> {
        Some(self.field.after_cursor(length).to_vec())
    }

    // what is typed is shown on the bar, never composed in the field
    fn set_composing_text(&mut self, _: &[u16], _: i32) {}

    /// Only a cursor's move, as pairs make: nothing here selects.
    fn set_selection(&mut self, start: i32, end: i32) {
        let at = self.field.before_cursor(i32::MAX).len() as i32;
        if start != end || start == at {
            return;
        }
        self.made.push(Write::Move(start - at));
        self.field.set_selection(start, end);
    }

    fn finish_composing_text(&mut self) {}

    fn set_composing_region(&mut self, _: i32, _: i32) {}

    fn begin_batch(&mut self) {}

    fn end_batch(&mut self) {}
}

/// Whether [seen] can be [field], either showing more of the text around the same cursor than the other.
fn shows(field: &Context, seen: &Context) -> bool {
    field.selected == seen.selected && meet(&field.before, &seen.before, true) && meet(&field.after, &seen.after, false)
}

/// Whether a field in the state [field] can show [seen] without showing more of it than was seen then.
fn cut(field: &Context, seen: &Context) -> bool {
    field.before.ends_with(&seen.before) && shows(field, seen)
}

/// Whether [a] and [b] can be the same text shown cut at another length: [end], of the text before the cursor.
fn meet(a: &[u16], b: &[u16], end: bool) -> bool {
    let holds = |a: &[u16], b: &[u16]| if end { a.ends_with(b) } else { a.starts_with(b) };
    a == b || (!a.is_empty() && !b.is_empty() && (holds(a, b) || holds(b, a)))
}

/// A look under way.
struct Look {
    /// What the proxy showed before it.
    from: Context,
    /// [Editing::written]: how much of the text before the cursor may not be there.
    ours: usize,
    /// It told the cursor elsewhere than the move puts it: perhaps its late answer to an edit before.
    other: Option<Context>,
    /// Till when to wait for more.
    until: i64,
}

impl Look {
    /// The length of the character the cursor went back over, the app telling [seen] after: the one sent over, or
    /// whatever stands there before the same text; None where it shows the cursor anywhere else.
    fn over(&self, seen: &Context) -> Option<usize> {
        let sent = &self.from.before[self.from.before.len() - 1..];
        let after = &seen.after;
        let first = String::from_utf16_lossy(after).graphemes(true).next().map_or(0, |g| g.encode_utf16().count());
        let on = |n: &usize| *n > 0 && after.get(*n..).is_some_and(|rest| meet(rest, &self.from.after, false));
        let same = after.starts_with(sent).then_some(sent.len());
        let n = same.or_else(|| [sent.len(), first].into_iter().find(on))?;
        (seen.selected.is_empty() && *after != self.from.after).then_some(n)
    }

    /// Whether [there], the text before the cursor, has all that was written: cut at another length, not what it would be
    /// with an end of it refused, nor, where nothing was known before it, a text longer than it.
    fn found(&self, there: &[u16]) -> bool {
        let all = &self.from.before;
        let refused = || (1..=all.len()).any(|k| meet(&all[..all.len() - k], there, true));
        *there == **all
            || (meet(all, there, true) && !(there.len() > all.len() && all.len() <= self.ours) && !refused())
    }
}

/// What the last write makes of the text before the cursor if the app takes all of it.
struct Claim {
    expected: Vec<u16>,
    /// What it makes of it if the app does not.
    others: Vec<Vec<u16>>,
    /// The text after the cursor, which the write leaves.
    after: Vec<u16>,
    /// The length of the text written.
    new: usize,
}

impl Claim {
    /// Shown less of it than expected, the whole write and something before it are to be there.
    fn holds(&self, seen: &Context) -> bool {
        let before = &seen.before;
        seen.selected.is_empty()
            && seen.after == self.after
            && (*before == self.expected || (before.len() > self.new && self.expected.ends_with(before)))
            && !self.others.iter().any(|o| o.ends_with(before))
    }
}

/// Whether the app's silence after a write means that it took it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Silence {
    Taken,
    /// The app told a state from before the last edits: late, if it tells them after all, or it did not take one.
    Late,
    /// It spoke against the last edit.
    Doubted,
    /// It did not take an edit in this field: the next refusal may come too late.
    Unknown,
}

/// What the user's last edit was, for what an app does about it a little later.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Last {
    Text,
    Backspace,
    Return,
}

pub struct Editing {
    session: EditingSession<Writes>,
    /// The selection in the session's field.
    selected: Vec<u16>,
    /// The field as it was before each of the last edits.
    passed: VecDeque<Context>,
    /// How many of them are kept.
    keep: usize,
    edited_at: i64,
    last: Last,
    /// The app told something since the last edit.
    answered: bool,
    silence: Silence,
    /// What the field showed when last looked at in the while after the last edit.
    answer: Option<Context>,
    /// The last edit was made before the app told of the one before: what it made of that may look like both.
    chained: bool,
    /// It was made before the app had the time to refuse the one before.
    joined: bool,
    /// The app showed [Editing::shown] after the last edit, surely not from before it.
    heard: bool,
    /// What the app showed when that was said.
    shown: Context,
    /// No edit yet: the field may be told only now.
    starting: bool,
    /// Till then an edit the app has not told of may still change the field under a new one.
    unsure_until: i64,
    /// The Backspaces of the last run, sent at once.
    pressed: u32,
    /// How many code units before the cursor are the engine's, once the app tells [Editing::claim].
    own: usize,
    claim: Option<Claim>,
    /// How many the engine believes to have written there since it was last reset.
    believed: usize,
    /// Its last text's length, what the user deleted of it taken off.
    newest: usize,
    /// It wrote something since it was reset.
    wrote: bool,
    /// [Editing::own] is all that is left of that.
    complete: bool,
    /// It believes in text that is not there, or other text came after it.
    astray: bool,
    /// The length of its last reply's text, with what of that was there already: what an undo deletes.
    whole: usize,
    /// English's word being typed, in the field.
    word: String,
    /// English was asked last.
    english: bool,
    /// How many of its letters a key that ends it may put others for.
    corrected: usize,
    /// The app has shown text in this field, or left text the engine wrote there.
    showed: bool,
    /// When the app told that the field with [Editing::word] is empty.
    gone_at: Option<i64>,
    /// 括号成对输入 here.
    pairing: bool,
    /// The end of the next [Editing::write]'s text that may open or close a pair, in bytes.
    pair_tail: usize,
    look: Option<Look>,
    /// Whether the last look found what was written, nothing written since.
    found: Option<bool>,
    /// How many looks on end the app only answered with the text as before, or none: with two it puts the cursor back, or
    /// shows no text, and each more would hold the keys for [LOOK_MS] to find nothing.
    unanswered: u32,
    /// How many code units before the cursor were written since a look, or the field's start, last showed what is there.
    written: usize,
    /// Backspace takes the last text back whole: a correction, or a glide.
    undoes: bool,
    /// It was a glide, whose other words a pick puts in its place.
    glided: bool,
    /// Such a pick was asked for.
    repicks: bool,
}

impl Default for Editing {
    fn default() -> Self {
        // the keyboard's clock, a test's when it moves it: kept past field_end, which makes this anew
        Editing::clocked(Box::new(crate::clock_door::now_ms))
    }
}

impl Editing {
    /// On [clock]'s time: a replay's or a test's never reads the keyboard's, which another test may be moving.
    pub(crate) fn clocked(clock: Box<dyn FnMut() -> i64>) -> Self {
        let writes = Writes { field: FieldModel::new(&[], 0, true), made: Vec::new() };
        // whole: the proxy takes any length
        let mut session = EditingSession::with(writes, usize::MAX, Box::new(|_| {}));
        session.clock = clock;
        // the clock's now: the windows timed from it not passed already
        let edited_at = (session.clock)();
        Editing {
            session,
            selected: Vec::new(),
            passed: VecDeque::new(),
            keep: PASSED,
            edited_at,
            last: Last::Text,
            answered: false,
            silence: Silence::Taken,
            answer: None,
            chained: false,
            joined: false,
            heard: true,
            shown: Context::default(),
            starting: true,
            unsure_until: i64::MIN,
            pressed: 0,
            own: 0,
            claim: None,
            believed: 0,
            newest: 0,
            wrote: false,
            complete: true,
            astray: false,
            whole: 0,
            word: String::new(),
            english: false,
            corrected: 0,
            showed: false,
            gone_at: None,
            pairing: false,
            pair_tail: 0,
            look: None,
            found: None,
            unanswered: 0,
            written: 0,
            undoes: false,
            glided: false,
            repicks: false,
        }
    }

    /// The time its windows read.
    #[cfg(test)]
    pub(crate) fn now(&mut self) -> i64 {
        (self.session.clock)()
    }

    /// Another field, or the same shown anew.
    pub fn start(&mut self, seen: &Context) {
        self.passed.clear();
        self.adopt(seen);
        self.forget();
        self.starting = true;
        self.showed = *seen != Context::default();
        self.silence = Silence::Taken;
        self.last = Last::Text;
        self.edited_at = (self.session.clock)();
        self.pressed = 0;
        self.unsure_until = self.edited_at + TOLD_WITHIN_MS;
        self.session.pairs.forget();
        (self.look, self.found, self.unanswered, self.written) = (None, None, 0, 0);
    }

    /// The move that makes the app tell what it has around the cursor, [seen] being what the proxy shows: back by one, over
    /// its last character. What the app tells then goes to [Editing::looked].
    pub fn look(&mut self, seen: &Context) -> Vec<Write> {
        if seen.before.is_empty() {
            return Vec::new();
        }
        let until = (self.session.clock)() + LOOK_MS;
        self.look = Some(Look { from: seen.clone(), ours: self.written, other: None, until });
        vec![Write::Move(-1)]
    }

    /// How long the look still waits for news, in ms.
    pub fn look_ms(&mut self) -> i64 {
        let now = (self.session.clock)();
        self.look.as_ref().map_or(0, |l| (l.until - now).max(0))
    }

    /// The app [told] its text after [Editing::look]'s move, or nothing for as long as was waited: the writes that end the
    /// look, or None to wait on.
    pub fn looked(&mut self, told: Option<&Context>) -> Option<Vec<Write>> {
        let Some(mut look) = self.look.take() else { return Some(Vec::new()) };
        let now = (self.session.clock)();
        // as before the move is no answer: a web page tells that first, an app that puts the cursor back nothing else. Nor is
        // an edit before told late: but at the start of a text the cursor cannot go back, and that is an answer
        let late = |t: &Context| !t.before.is_empty() && t.after == look.from.after && self.passed.contains(t);
        let told = told.filter(|t| **t != look.from && !late(t));
        if let Some(t) = told.filter(|t| look.over(t).is_none()) {
            if look.other.is_none() && t.before.is_empty() && !t.after.is_empty() {
                // at the start of the text the cursor stays, so there may be no more to come
                look.until = look.until.min(now + START_LOOK_MS);
            }
            look.other = Some(t.clone());
        }
        if now < look.until && (told.is_none() || look.other.as_ref() == told) {
            self.look = Some(look);
            return None;
        }
        // before the same text the cursor was not moved yet, and where none is shown it may have been: it goes on after it is
        let elsewhere = |o: &Context| o.before.is_empty() || !meet(&o.after, &look.from.after, false);
        let other = look.other.take().filter(|o| *o != Context::default() && elsewhere(o));
        let told = told.filter(|t| look.over(t).is_some()).or(other.as_ref());
        self.passed.clear();
        self.keep = PASSED;
        let Some(seen) = told else {
            // it may still come: the moves are made in turn
            let mut seen = look.from.clone();
            let passed = seen.before.split_off(seen.before.len() - 1);
            seen.after.splice(0..0, passed);
            self.forget();
            let writes = self.stepped(seen);
            self.found = Some(false);
            self.unanswered += 1;
            return Some(writes);
        };
        let over = look.over(seen);
        let mut truth = seen.clone();
        truth.before.extend(truth.after.drain(..over.unwrap_or(0)));
        // no part of what follows it
        let found = over.is_some() && meet(&truth.after, &look.from.after, false) && look.found(&truth.before);
        self.silence = Silence::Taken;
        (self.unanswered, self.written) = (0, 0);
        if found {
            self.agree(&truth);
            self.claim = None;
        } else {
            self.adopt(&truth);
            self.forget();
        }
        self.showed = true;
        let writes = over.map_or(Vec::new(), |_| self.stepped(seen.clone()));
        self.unsure_until = (self.session.clock)();
        self.found = Some(found);
        Some(writes)
    }

    /// The last look found what was written, and nothing was written since.
    pub fn found(&self) -> bool {
        self.found == Some(true)
    }

    /// The look's move back to where the cursor was, from [seen]: by one again, which undoes the one before whatever it
    /// went over. A web page counts characters, an emoji being one; other fields count its UTF-16 units.
    fn stepped(&mut self, seen: Context) -> Vec<Write> {
        self.pass_from(seen, Last::Text);
        vec![Write::Move(1)]
    }

    /// Whether the [units] before the cursor, or English's word being typed (None), are surely there to be deleted for the
    /// user's asking: [Ready::Look] where the app has not told of them, [Ready::Reset] where it would not on a look either.
    pub fn sure(&mut self, units: Option<usize>, seen: &Context) -> Ready {
        match units {
            Some(0) => Ready::Go,
            None if self.word.is_empty() => Ready::Go,
            _ if self.written == 0 || self.certain(seen) => Ready::Go,
            _ if self.answers(seen) => Ready::Look,
            _ => Ready::Reset,
        }
    }

    /// Whether English's word becoming [typed] takes letters of it out of the field, other than ⌫ its last: the nine keys'
    /// guess, which each key may turn into another word. To be looked for first, the engine having answered: nothing is
    /// learned from a word still typed.
    pub fn rewrites(&mut self, typed: &str, seen: &Context) -> bool {
        let erased = self.word.strip_prefix(typed).is_some_and(|last| last.chars().count() == 1);
        !erased && beyond(&self.word, typed) > 0 && self.may_look(seen)
    }

    /// The word just written was glided: Backspace takes it back whole, a pick puts another in its place.
    pub fn glided(&mut self) {
        (self.undoes, self.glided) = (true, true);
    }

    /// Whether marks are paired in this field (Android's FieldPolicy.pairs).
    pub fn pairs(&mut self, on: bool) {
        self.pairing = on;
        if !on {
            self.session.pairs.forget();
        }
    }

    /// A pair is open with “ or ‘, as the engine counts its quotes: where that falls, its count is to start anew.
    pub fn quote_open(&self) -> bool {
        self.session.pairs.quote_open()
    }

    /// The last news let go of a step over a quote's closer by its opener: the engine's count is to start anew.
    pub fn quote_left_open(&self) -> bool {
        self.session.quote_left_open()
    }

    /// The last [presses] Backspaces went at once.
    pub fn ran(&mut self, presses: u32) {
        self.pressed = presses;
    }

    /// Whether [news] is of the user's or the app's doing, too late for an answer to the keyboard's own edits, whatever the
    /// field shows: a tap may lead to text just like this.
    pub fn others(&mut self, news: News) -> bool {
        news != News::Again && !self.fresh()
    }

    /// The field shows [seen].
    pub fn told(&mut self, seen: &Context, news: News) -> Told {
        let told = self.looked_at(seen, news);
        if told == Told::Moved {
            self.session.pairs.forget();
        }
        told
    }

    fn looked_at(&mut self, seen: &Context, news: News) -> Told {
        if news != News::Again {
            let stood = self.silence == Silence::Taken && (self.session.clock)() - self.edited_at >= SILENT_MS;
            self.showed |= *seen != Context::default() || (stood && self.field() != *seen);
        }
        let told = self.judged(seen, news);
        if self.word.is_empty() || self.there(seen) {
            self.gone_at = None;
        } else if told == Told::Own && (self.heard || !self.fresh()) {
            self.forget();
            return Told::Moved;
        } else if news != News::Again {
            // sent; other text without the word may be the app telling of the letters one after another
            self.gone_at = (*seen == Context::default()).then(|| self.gone_at.unwrap_or((self.session.clock)()));
            if self.gone_at.is_some() {
                // known before the next message starts, for its capital
                return Told::Later(SILENT_MS + 1);
            }
        } else if self.gone_at.is_some_and(|t| (self.session.clock)() - t >= SILENT_MS) {
            self.forget();
            return Told::Moved;
        }
        told
    }

    /// Whether the field has the word being typed before the cursor, as far as it can be seen.
    fn there(&self, seen: &Context) -> bool {
        !self.showed || (seen.selected.is_empty() && seen.before.ends_with(&units(&self.word)))
    }

    fn judged(&mut self, seen: &Context, news: News) -> Told {
        let fresh = self.fresh();
        if fresh && self.starting {
            self.adopt(seen);
            return Told::Own;
        }
        if !fresh && news != News::Again {
            // a tap is told even where it leads to text just like this
            self.disown();
        }
        self.answered |= news == News::Text;
        if !self.heard {
            return self.answer(seen, news, fresh);
        }
        if *seen == self.shown {
            return Told::Own;
        }
        let field = self.field();
        if fresh && shows(&field, seen) {
            // more or less of the text: among text alike the cursor may also have moved
            self.disown();
            self.unsure_until = (self.session.clock)() + TOLD_WITHIN_MS;
            self.agree(seen);
            return Told::Own;
        }
        let later = match self.last {
            Last::Text => false,
            // it took all that was shown, and the text before that is shown only now
            Last::Backspace => {
                field.before.is_empty()
                    && !seen.before.is_empty()
                    && seen.selected.is_empty()
                    && seen.after == field.after
            }
            // sent
            Last::Return => *seen == Context::default(),
        };
        self.adopt(seen);
        if fresh && later {
            return Told::Own;
        }
        self.forget();
        Told::Moved
    }

    /// The app has not told of the last edits yet, as far as is known.
    fn answer(&mut self, seen: &Context, news: News, fresh: bool) -> Told {
        let field = self.field();
        let answer = self.answer.as_ref() == Some(seen);
        if fresh {
            self.answer = Some(seen.clone());
        }
        // a while after the edit it has settled: what is only like it is a change
        let held = self.claim.as_ref().is_some_and(|c| c.holds(seen));
        let expected = field == *seen || held || ((fresh || answer) && shows(&field, seen));
        if expected {
            // shown more of the text than expected, a state passed may be too
            let older = |p: &Context| cut(p, seen) || (field != *seen && shows(p, seen));
            let doubted = self.silence == Silence::Doubted || (self.silence == Silence::Late && field == *seen);
            if news == News::Text && doubted {
                self.silence = Silence::Taken;
            }
            if fresh && (news != News::Text || self.chained || self.passed.iter().any(older)) {
                return Told::Own;
            }
            if self.answered {
                if !self.claim.take().is_some_and(|c| c.holds(seen)) {
                    self.disown();
                }
                self.agree(seen);
            }
            return Told::Own;
        }
        if news != News::Again {
            if self.others_doing(seen, &field) {
                self.disown();
            } else if fresh && self.silence != Silence::Unknown {
                let late = self.english && self.silence != Silence::Doubted && self.passed.iter().any(|p| cut(p, seen));
                self.silence = if late { Silence::Late } else { Silence::Doubted };
            }
        }
        if news == News::Text && !self.passed.contains(seen) {
            // a part went in, or something else
            self.disown();
        }
        if fresh {
            return Told::Later(TOLD_WITHIN_MS + 1);
        }
        self.adopt(seen);
        // not taken, taken in part, made into something else, or a field that shows no text
        if answer {
            return Told::Own;
        }
        self.forget();
        Told::Moved
    }

    /// [seen], not the [field] the last edit was to make, says nothing of whether the app took it: the cursor is
    /// elsewhere in the same text, or what was there before the edit is gone too (sent).
    fn others_doing(&self, seen: &Context, field: &Context) -> bool {
        let whole = |c: &Context| [&c.before[..], &c.selected, &c.after].concat();
        let was = self.passed.back().is_some_and(|p| *p != Context::default());
        whole(seen) == whole(field) || (*seen == Context::default() && (was || self.last == Last::Return))
    }

    /// Before [key] goes to the input method [im], or a pick of the text [picked] (neither: the input method is left).
    /// [wanted]: what is on the bar is not to be dropped for text the engine only knows wrongly.
    pub fn ask(
        &mut self,
        seen: &Context,
        im: &str,
        key: Option<&str>,
        picked: Option<&str>,
        composing: bool,
        wanted: bool,
    ) -> Ready {
        self.english = im == youmo_engine::runtime::im::ENGLISH;
        if self.found == Some(false) {
            // the answer to what this was asked for already
            self.found = None;
            self.forget();
            return Ready::Reset;
        }
        self.repicks = self.english && !composing && self.glided && picked.is_some();
        if composing && self.english {
            let ready = self.ask_word(seen, key, picked);
            if ready == Ready::Reset {
                self.forget();
            }
            return ready;
        }
        let deletes = if self.repicks { Deletes::Undo } else { Deletes::of(im, key, picked, composing) };
        if deletes == Deletes::Any {
            if self.told(seen, News::Again) == Told::Moved {
                return Ready::Reset;
            }
            match self.held(deletes, seen) {
                Held::Look => return Ready::Look,
                Held::No if self.fresh() && self.answers(seen) => return Ready::Not,
                Held::No => {
                    self.forget();
                    return Ready::Reset;
                }
                Held::Yes => {}
            }
        }
        self.readiness(seen, deletes, composing || wanted)
    }

    /// The same with English's word being typed.
    fn ask_word(&mut self, seen: &Context, key: Option<&str>, picked: Option<&str>) -> Ready {
        // empty: other text went in after it
        if self.told(seen, News::Again) == Told::Moved || self.word.is_empty() {
            return Ready::Reset;
        }
        let there = self.there(seen);
        let goes_on = |k: &str| match k.as_bytes() {
            [c] => c.is_ascii_alphabetic() || b"'-".contains(c),
            _ => ["backspace", "pageUp", "pageDown"].contains(&k),
        };
        if picked.is_none() && key.is_none_or(goes_on) {
            // a Space or a mark still corrects: a field cleared has nothing for it to delete
            let unheard = !self.heard && (self.session.clock)() - self.edited_at >= UNHEARD_MS;
            let on = key.is_some_and(|k| !["pageUp", "pageDown"].contains(&k));
            return if unheard && on { Ready::Reset } else { Ready::Go };
        }
        let before = String::from_utf16_lossy(&seen.before);
        if picked.is_none() && (!there || before.strip_suffix(&self.word).is_some_and(mid_word)) {
            return Ready::Reset;
        }
        let replaced = picked.map_or(self.corrected, |text| beyond(&self.word, text));
        let own = replaced == 0 || self.characters(replaced as i32, seen).is_some();
        match picked {
            Some(_) if !there => Ready::Not,
            _ if own && (replaced == 0 || self.certain(seen)) => Ready::Go,
            _ if own && self.may_look(seen) => Ready::Look,
            // the app may yet tell of the letters; later, or where it answers no look, a pick kept would do nothing each time
            Some(_) if self.fresh() && self.answers(seen) => Ready::Not,
            _ => Ready::Reset,
        }
    }

    /// Whether the engine is to be reset first, as what it knows of the text before the cursor is not there, or, where
    /// it may delete some, not surely. [wanted]: what is on the bar is not to be dropped for the former.
    fn readiness(&mut self, seen: &Context, deletes: Deletes, wanted: bool) -> Ready {
        let told = self.told(seen, News::Again);
        if told == Told::Moved {
            return Ready::Reset;
        }
        // an app that shows no text at all: the engine would learn from what may be gone
        let absent = matches!(told, Told::Later(_)) && *seen == Context::default() && self.believed > 0;
        let held = match self.held(deletes, seen) {
            Held::Look => return Ready::Look,
            held => held == Held::Yes,
        };
        if held && !wanted && absent && !self.astray {
            let before = self.field().before;
            let wrote = String::from_utf16_lossy(&before[before.len().saturating_sub(self.believed)..]);
            self.forget();
            return Ready::Unseen(wrote);
        }
        if !held || (!wanted && (self.astray || absent)) {
            self.forget();
            return Ready::Reset;
        }
        Ready::Go
    }

    /// Whether [Editing::readiness] asks more than going on: a reset, or the context of a field that shows no text.
    #[cfg(test)]
    fn ready(&mut self, seen: &Context, deletes: Deletes, wanted: bool) -> bool {
        self.readiness(seen, deletes, wanted) != Ready::Go
    }

    /// Whether what may be deleted is the engine's.
    fn held(&mut self, deletes: Deletes, seen: &Context) -> Held {
        let shown = seen.before.len();
        let own = self.own.min(shown);
        let last = self.newest.max(if deletes == Deletes::Undo { self.whole } else { 0 });
        // what there is to delete, or none, where the engine is only to know the text before the cursor
        let (held, wanted) = match deletes {
            Deletes::Nothing => return Held::Yes,
            Deletes::Any if !self.wrote => return Held::Yes,
            Deletes::Any => (self.complete && self.own <= shown, own > 0),
            _ if self.newest == 0 => return Held::Yes,
            Deletes::Undo => (own >= last, self.undoes && last > 0),
            Deletes::Last => (own >= last, seen.before.last() == Some(&(b' ' as u16)) && last > 0),
        };
        match () {
            _ if !held => Held::No,
            _ if self.certain(seen) || (!wanted && self.taken(seen)) => Held::Yes,
            _ if wanted && self.may_look(seen) => Held::Look,
            () => Held::No,
        }
    }

    /// The engine's reply: [delete] code points before the cursor go, then [text] goes in; None, and nothing done,
    /// where they may not be deleted.
    pub fn write(&mut self, text: &str, delete: i32, seen: &Context) -> Option<Vec<Write>> {
        let sure = self.begin(seen);
        let gone = if delete > 0 { self.deletable(delete, seen)? } else { Vec::new() };
        let old = self.field().before;
        self.keep = PASSED + gone.len();
        for n in gone {
            self.delete(n);
        }
        let kept = self.field().before;
        let tail = std::mem::take(&mut self.pair_tail);
        let (rest, mark) = text.split_at(if tail <= text.len() { text.len() - tail } else { text.len() });
        let blind = self.blind();
        self.insert(rest, Last::Text);
        let paired = !mark.is_empty() && !blind && self.pair(mark);
        if !paired {
            self.insert(mark, Last::Text);
        }
        let new = units(text);
        self.own += new.len();
        self.believed += new.len();
        self.newest = new.len();
        self.whole = new.len();
        (self.undoes, self.glided) = (true, false);
        self.wrote = true;
        // joined to the character before it, it cannot be deleted alone
        let joined = !text.is_empty() && {
            // where nothing is shown before the cursor there may still be one
            let before = if kept.is_empty() { "a".into() } else { String::from_utf16_lossy(&kept) };
            let all = before + text;
            all.grapheme_indices(true).all(|(i, _)| i != all.len() - text.len())
        };
        if sure && !joined && !paired {
            let mut others = vec![old];
            for (end, _) in text.char_indices() {
                others.push([&kept[..], &units(&text[..end])].concat());
            }
            let unspaced = text.replace(' ', "");
            if unspaced != text {
                others.push([&kept[..], &units(&unspaced)].concat());
            }
            self.claim(others, seen, new.len());
        } else {
            self.disown();
        }
        Some(self.made())
    }

    /// The engine's reply to [key] (None: a pick or no key) as [Editing::write] makes it, then [typed], English's word as
    /// it now is, in place of the word the field has; [offered]: the first candidates for it. None: the engine is to be
    /// reset. [cursor_back] above 0: the engine paired [commit] itself and moves the cursor back after ([Editing::back]),
    /// so it is not paired again here.
    #[allow(clippy::too_many_arguments)]
    pub fn reply_to(
        &mut self,
        commit: &str,
        typed: &str,
        delete: i32,
        offered: &[String],
        seen: &Context,
        key: Option<&str>,
        cursor_back: i32,
    ) -> Option<Vec<Write>> {
        let paired = self.pairing && typed.is_empty() && cursor_back <= 0;
        self.pair_tail = if paired { mark_of(commit, key.unwrap_or(""), self.session.pairs.top()).len() } else { 0 };
        let writes = self.reply(commit, typed, delete, offered, seen);
        self.pair_tail = 0;
        writes
    }

    /// [Editing::reply_to] with no pair.
    pub fn reply(
        &mut self,
        commit: &str,
        typed: &str,
        delete: i32,
        offered: &[String],
        seen: &Context,
    ) -> Option<Vec<Write>> {
        if commit.is_empty() && delete == 0 && typed == self.word {
            return Some(Vec::new());
        }
        let word = std::mem::take(&mut self.word);
        let again = std::mem::take(&mut self.repicks) && !commit.is_empty();
        let mended = !word.is_empty() && !commit.is_empty() && commit.trim_end() != word;
        let erased = word.strip_prefix(typed).is_some_and(|last| last.chars().count() == 1);
        let writes = if commit.is_empty() && delete == 0 && erased {
            Some(self.backspace(seen))
        } else {
            self.put(&word, commit, typed, delete, seen)
        };
        if writes.is_none() {
            self.forget();
            return None;
        }
        (self.undoes, self.glided) = (again || mended, again);
        self.word = typed.to_string();
        // Space commits the correction, which is before the word as typed, or that
        let kept = offered.iter().position(|o| o.eq_ignore_ascii_case(typed));
        let first = &offered[..kept.map_or(offered.len(), |i| i + 1)];
        self.corrected = first.iter().map(|o| beyond(typed, o)).max().unwrap_or(0);
        writes
    }

    fn put(&mut self, word: &str, commit: &str, typed: &str, delete: i32, seen: &Context) -> Option<Vec<Write>> {
        let new = format!("{commit}{typed}");
        let old = match length_of_last(&seen.before, delete) {
            Some(n) if word.is_empty() => String::from_utf16_lossy(&seen.before[seen.before.len() - n..]),
            _ => word.to_string(),
        };
        let gone = if word.is_empty() { delete as usize } else { delete as usize + word.chars().count() };
        let shared = match () {
            _ if old.chars().count() != gone => 0,
            // a word remembered from its characters: it is there
            _ if old == new => old.len(),
            // elsewhere a character may be made of several
            _ if old.is_ascii() && new.is_ascii() => old.len() - beyond(&old, &new),
            () => 0,
        };
        let left = gone - old[..shared].chars().count();
        let writes = if left == 0 && shared == new.len() {
            self.newest = self.newest.max(units(commit).len());
            Vec::new()
        } else {
            self.write(&new[shared..], left as i32, seen)?
        };
        self.whole = units(commit).len();
        Some(writes)
    }

    /// Something was written, and the field shows no text all the same: where the cursor is in it is not known.
    pub fn blind(&self) -> bool {
        !self.starting && !self.showed
    }

    /// The engine is reset, not by what the field shows.
    pub fn drop_word(&mut self) {
        self.forget();
    }

    /// After a [Editing::write], the engine's own move: the cursor back by [count] code points, between a pair typed
    /// together. How many UTF-16 units that is.
    pub fn back(&mut self, count: i32) -> i32 {
        let mut field = self.field();
        let Some(units) = length_of_last(&field.before, count).filter(|n| *n > 0) else { return 0 };
        self.pass(Last::Text);
        let passed = field.before.split_off(field.before.len() - units);
        field.after.splice(0..0, passed);
        self.agree(&field);
        self.heard = false;
        self.disown();
        if let (true, Some(&o), Some(&c)) = (self.pairing, field.before.last(), field.after.first()) {
            // the engine's pair, its closer stepped over as one put in here
            let at = field.before.len() as i32;
            self.session.pairs.committed(&[o, c], 1, at - 1);
        }
        units as i32
    }

    /// [text] past the engine (a symbol, a digit): not its to delete.
    pub fn type_text(&mut self, text: &str, seen: &Context) -> Vec<Write> {
        self.typed(text, true, seen)
    }

    /// A paste: [Editing::type_text] as it is, no bracket closed nor stepped over (照原样上屏).
    pub fn paste(&mut self, text: &str, seen: &Context) -> Vec<Write> {
        self.typed(text, false, seen)
    }

    fn typed(&mut self, text: &str, paired: bool, seen: &Context) -> Vec<Write> {
        self.begin(seen);
        self.word.clear();
        if !paired || self.blind() || !self.pair(text) {
            self.insert(text, Last::Text);
        }
        self.disown();
        self.believed = 0;
        self.astray = true;
        self.made()
    }

    /// [text] past the engine in place of [replacing], the last press's of a run on one nine key, or a pair's first space:
    /// that stays where it is not what is just before the cursor. An opening mark goes with its closer, as by Backspace.
    /// None: only after a look, then asked again.
    pub fn replace(&mut self, text: &str, replacing: &str, seen: &Context) -> Option<Vec<Write>> {
        let replacing = self.session.before_cursor(replacing);
        let there = !replacing.is_empty() && seen.selected.is_empty() && seen.before.ends_with(&units(replacing));
        if there && self.answers(seen) {
            return None;
        }
        let there = there && self.certain(seen);
        self.begin(seen);
        self.word.clear();
        if there {
            self.closer_gone(Last::Text);
            for g in replacing.graphemes(true).rev() {
                self.delete(g.encode_utf16().count());
            }
        }
        self.insert(text, Last::Text);
        self.disown();
        self.believed = 0;
        self.astray = true;
        Some(self.made())
    }

    /// Return's [text], a key the engine handed back: it knows, and looks no further back.
    pub fn enter(&mut self, text: &str, seen: &Context) -> Vec<Write> {
        self.begin(seen);
        self.insert(text, Last::Return);
        let astray = self.astray;
        self.forget();
        self.astray = astray;
        self.made()
    }

    /// The user's Backspace: one deletion, also where the field shows nothing to delete.
    pub fn backspace(&mut self, seen: &Context) -> Vec<Write> {
        let sure = self.begin(seen);
        let old = self.field().before;
        // a pair refused is not there: its cursor's move made the app tell so
        let paired = *seen == self.field() && self.closer_gone(Last::Backspace);
        if !self.selected.is_empty() {
            self.pass(Last::Backspace);
            self.session.delete_selection();
        } else if let Some(last) = String::from_utf16_lossy(&old).graphemes(true).next_back() {
            self.delete(last.encode_utf16().count());
        } else {
            self.pass(Last::Backspace);
        }
        if sure && !paired {
            self.claim(vec![old], seen, 0);
        } else {
            self.disown();
        }
        let made = self.made();
        // whatever the session made of it, the key is never lost
        if made.is_empty() { vec![Write::Delete] } else { made }
    }

    /// An empty pair's closer, before its opener is deleted. False: none there.
    fn closer_gone(&mut self, last: Last) -> bool {
        if !self.pairing {
            return false;
        }
        let was = self.field();
        self.session.backspace_pair();
        let gone = !self.session.editor.made.is_empty();
        if gone {
            self.pass_from(was, last);
        }
        gone
    }

    fn claim(&mut self, mut others: Vec<Vec<u16>>, seen: &Context, mut new: usize) {
        if self.joined {
            // the app may yet refuse those before it too
            others.extend(self.passed.iter().map(|p| p.before.clone()));
            new += self.claim.as_ref().map_or(0, |c| c.new);
        }
        self.claim = Some(Claim { expected: self.field().before, others, after: seen.after.clone(), new });
    }

    /// Whether a look found the engine's text, and nothing changed after: the one ground to delete on.
    fn certain(&mut self, seen: &Context) -> bool {
        self.found() && *seen == self.field()
    }

    /// Whether a look at [seen] is worth its while. Not over an emoji or a joined letter, also one the
    /// text after makes of it: a native field's cursor would stop inside, a page's go on past it.
    fn answers(&self, seen: &Context) -> bool {
        let alone = String::from_utf16_lossy(&seen.before).graphemes(true).next_back().is_some_and(|last| {
            let on = last.to_owned() + &String::from_utf16_lossy(&seen.after);
            on.graphemes(true).next().is_some_and(|g| g.encode_utf16().count() == 1)
        });
        self.found.is_none() && self.unanswered < 2 && seen.selected.is_empty() && alone
    }

    /// Whether a look may find it: the field shows what was written, as far as the proxy knows.
    fn may_look(&mut self, seen: &Context) -> bool {
        self.answers(seen)
            && ((self.heard && *seen == self.shown)
                || *seen == self.field()
                || self.claim.as_ref().is_some_and(|c| c.holds(seen)))
    }

    /// Whether the app has told of the last edits, or taken them in silence as far as is known: enough to go on from the
    /// text, not to delete any.
    fn taken(&mut self, seen: &Context) -> bool {
        self.certain(seen) || (self.heard && self.claim.is_none() && *seen == self.shown) || self.silent(seen)
    }

    /// The last edits stand as made, and the app had the time to say otherwise. Not [Editing::heard]: what it says later
    /// is still its answer to them.
    fn silent(&mut self, seen: &Context) -> bool {
        (self.session.clock)() - self.edited_at >= SILENT_MS && self.stands(seen)
    }

    /// Perhaps with less shown before them, nothing said against them so far.
    fn stands(&mut self, seen: &Context) -> bool {
        !self.heard
            && self.silence == Silence::Taken
            && (*seen == self.field() || self.claim.as_ref().is_some_and(|c| c.holds(seen)))
    }

    /// Nothing before the cursor is surely the engine's.
    fn disown(&mut self) {
        self.own = 0;
        self.claim = None;
        self.complete = !self.wrote;
    }

    /// The engine is reset.
    fn forget(&mut self) {
        self.wrote = false;
        self.newest = 0;
        self.whole = 0;
        self.word.clear();
        self.gone_at = None;
        self.believed = 0;
        self.astray = false;
        self.disown();
    }

    /// The characters the engine may delete for [code_points] ([Editing::characters]); None unless [Editing::certain].
    fn deletable(&mut self, code_points: i32, seen: &Context) -> Option<Vec<usize>> {
        self.certain(seen).then(|| self.characters(code_points, seen)).flatten()
    }

    /// The last characters of [code_points], the last first, each one's code units; None unless they are all the engine's
    /// own, and whole characters, as a deletion takes no less of an emoji.
    fn characters(&self, code_points: i32, seen: &Context) -> Option<Vec<usize>> {
        let own = &seen.before[seen.before.len().saturating_sub(self.own)..];
        let n = length_of_last(own, code_points)?;
        if youmo_board::text::code_points(&own[own.len() - n..]).count() != code_points as usize {
            return None;
        }
        let mut left = n;
        let mut whole = Vec::new();
        for g in String::from_utf16_lossy(&seen.before).graphemes(true).rev() {
            if left == 0 {
                break;
            }
            let length = g.encode_utf16().count();
            left = left.checked_sub(length)?;
            whole.push(length);
        }
        Some(whole)
    }

    /// Before an edit: whether the app has told of all before it, or taken it in silence. English's letters
    /// come faster: those it may yet refuse are looked at together, once it had the time for the last.
    fn begin(&mut self, seen: &Context) -> bool {
        self.told(seen, News::Again);
        let found = self.certain(seen);
        let silent = found || self.silent(seen);
        self.showed |= silent && *seen != Context::default();
        self.joined = !self.heard && !silent;
        let silent = silent || (self.english && (self.silence == Silence::Late || self.stands(seen)));
        if self.heard || !self.fresh() {
            self.passed.clear();
        }
        self.keep = PASSED;
        // an app silent so far may still answer the edit before; a look's answer settled those
        self.chained = !found && !self.heard && self.fresh();
        // shown as written it may have been refused all the same: a look before a deletion tells
        let shown = self.heard || silent || *seen == self.field();
        found || (shown && (self.session.clock)() >= self.unsure_until)
    }

    /// [text] as a pair's mark where it opens one or closes the one the cursor is in; false, and nothing written, where
    /// it does neither. Not in a field that shows no text ([Editing::blind]): where its cursor is, is not known.
    fn pair(&mut self, text: &str) -> bool {
        if !self.pairing {
            return false;
        }
        let was = self.field();
        if !self.session.type_paired(&units(text)) {
            return false;
        }
        self.pass_from(was, Last::Text);
        true
    }

    fn insert(&mut self, text: &str, last: Last) {
        if !text.is_empty() {
            self.pass(last);
            let new = units(text);
            self.written += new.len();
            self.session.commit_text(&new, -1);
        }
    }

    fn delete(&mut self, units: usize) {
        self.pass(Last::Backspace);
        self.session.delete_surrounding(units as i32, 0, false);
        self.own = self.own.saturating_sub(units);
        self.believed = self.believed.saturating_sub(units);
        self.newest = self.newest.saturating_sub(units);
        self.written = self.written.saturating_sub(units);
        self.whole = self.whole.saturating_sub(units);
    }

    /// Before each write.
    fn pass(&mut self, last: Last) {
        let field = self.field();
        self.pass_from(field, last);
    }

    /// The same once made, the field as it was before.
    fn pass_from(&mut self, field: Context, last: Last) {
        while self.passed.len() >= self.keep {
            self.passed.pop_front();
        }
        self.passed.push_back(field);
        self.selected.clear();
        self.starting = false;
        // once nothing can come late it was no late state
        if self.silence == Silence::Doubted || (self.silence == Silence::Late && self.heard) {
            self.silence = Silence::Unknown;
        }
        self.answered = false;
        self.answer = None;
        self.heard = false;
        self.found = None;
        self.last = last;
        self.edited_at = (self.session.clock)();
        self.pressed = 0;
    }

    fn made(&mut self) -> Vec<Write> {
        std::mem::take(&mut self.session.editor.made)
    }

    fn fresh(&mut self) -> bool {
        (self.session.clock)() - self.edited_at <= TOLD_WITHIN_MS + i64::from(self.pressed) * PRESS_MS
    }

    /// The field as the edits leave it.
    fn field(&mut self) -> Context {
        let e = &mut self.session.editor;
        Context {
            before: e.text_before_cursor(i32::MAX).unwrap_or_default(),
            selected: self.selected.clone(),
            after: e.text_after_cursor(i32::MAX).unwrap_or_default(),
        }
    }

    /// The field is as the app shows it, no longer.
    fn agree(&mut self, seen: &Context) {
        // a field showing a window of its text counts its places from where that starts: the pairs keep theirs
        let shift = (self.session.pairs.top().is_some())
            .then(|| self.field())
            .filter(|field| shows(field, seen))
            .map(|field| seen.before.len() as i32 - field.before.len() as i32)
            .filter(|by| *by != 0);
        let start = seen.before.len() as i32;
        let end = start + seen.selected.len() as i32;
        let mut field = FieldModel::new(&[&seen.before[..], &seen.selected, &seen.after].concat(), start, true);
        field.select(start, end);
        self.session.editor.field = field;
        if let Some(by) = shift {
            self.session.pairs.shift(by);
            self.session.selection.reset_to(start, end);
        }
        self.session.on_cursor_update(start, end, -1, -1);
        // also where it is as it last was: the predictions of edits it did not take go
        self.session.selection.reset_to(start, end);
        self.selected.clone_from(&seen.selected);
        self.shown = seen.clone();
        self.heard = true;
        self.found = None;
        self.own = self.own.min(seen.before.len());
        self.believed = self.believed.min(seen.before.len());
    }

    /// The field is what it shows, none of it the engine's.
    fn adopt(&mut self, seen: &Context) {
        if !self.starting && self.fresh() {
            self.unsure_until = (self.session.clock)() + TOLD_WITHIN_MS;
        }
        self.agree(seen);
        self.disown();
        self.astray |= self.believed > 0;
        self.believed = 0;
    }
}
