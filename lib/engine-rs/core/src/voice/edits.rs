// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! 语音先问再记 (`VoiceEdits.kt`): follows voice's text in the field and asks about a word of it deleted and retyped with
//! the same syllables, tones aside; the user's tap adds it. Memory only; anything that does not match ends it. The
//! text is followed as cells, one a UTF-16 unit.

use super::homophones::TONE_STRIDE;
use super::{is_han, syllable_ids};
use crate::learn::Simplifier;
use crate::learn::imported::spelled;
use crate::session::Context;
use crate::text::Text;
use std::collections::{HashSet, VecDeque};

/// `MAX_CHARS`: the cells followed at most.
pub const MAX_CHARS: usize = 256;
// as VoiceHomophones' MAX_WORD
const MAX_WORD: i64 = 12;
const MAX_TYPED: usize = 4;

/// `VoiceEdits.Words`: what an edit reads of the user's words and the dictionary.
pub trait Words {
    fn readings(&mut self, c: u16) -> Option<Vec<i32>>;
    /// Read once an edit is made: [Words::takes] asks of these, so the table is built once.
    fn mine(&mut self) -> Mine;
    fn pinyin_of(&mut self, text: &[u16]) -> Option<Text>;
    /// Whether voice, with [word] added and [replacing] removed, would put it in for [heard] at [at] of [text].
    fn takes(
        &mut self,
        text: &[u16],
        at: usize,
        heard: &[u16],
        word: &[u16],
        pinyin: &[u16],
        replacing: Option<&[u16]>,
    ) -> Takes;
}

/// `VoiceEdits.Takes`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Takes {
    /// Not even always put in: read otherwise, inside a longer word and so on.
    No,
    /// Only always put in: the word model does not take it here.
    IfAlways,
    Yes,
}

/// `VoiceEdits.Mine`: [always] the added words voice always puts in.
#[derive(Clone, Debug, Default)]
pub struct Mine {
    pub added: HashSet<Text>,
    pub learned: HashSet<Text>,
    pub blocked: HashSet<Text>,
    pub always: HashSet<Text>,
}

/// `VoiceEdits.Ask`: [replaces] this window's earlier prompt at the same place, removed as this one goes in; [hint]
/// the once-only 「把整个词删掉重打，语音才能记住」; [always] 「以后总是换」; [added] the word was added already.
#[derive(Clone, Debug, PartialEq)]
pub struct Ask {
    pub word: Text,
    pub pinyin: Text,
    pub heard: Text,
    pub replaces: Option<Text>,
    pub hint: bool,
    pub cells: HashSet<i32>,
    pub always: bool,
    pub added: bool,
}

impl Ask {
    fn hint() -> Ask {
        Ask {
            word: Text::new(),
            pinyin: Text::new(),
            heard: Text::new(),
            replaces: None,
            hint: true,
            cells: HashSet::new(),
            always: false,
            added: false,
        }
    }
}

/// `VoiceEdits.Reply`: whether a window is still open, and what to ask once confirmed.
#[derive(Clone, Debug, PartialEq)]
pub struct Reply {
    pub open: bool,
    pub ask: Option<Ask>,
}

// [syllable]: the one the user typed for it (a pinyin commit's reading), -1 for none known
#[derive(Clone, Copy, Debug)]
struct Cell {
    id: i32,
    heard: u16,
    now: u16,
    syllable: i32,
}

impl Cell {
    fn of(id: i32, c: u16) -> Cell {
        Cell { id, heard: c, now: c, syllable: -1 }
    }
}

// [here]: its prompt added it; one added before stays when another takes its place
struct Remembered {
    cells: HashSet<i32>,
    word: Text,
    here: bool,
}

// a range of cells, end excluded
type Range = (usize, usize);

/// Traditional to simplified, as learning reads text.
pub type SimplifyText = Box<dyn Fn(&[u16]) -> Text>;

/// `VoiceEdits`.
#[derive(Default)]
pub struct VoiceEdits {
    // none: as it is
    simplify: Option<SimplifyText>,
    cells: Option<Vec<Cell>>,
    next_id: i32,
    // -1 while not known: voice's anchor not read yet, or a Backspace over what cannot be counted
    cursor: i64,
    gap_at: i64,
    gone: Vec<Cell>,
    fill: Text,
    fill_syllables: Vec<i32>,
    // the gap is a selection still in the field: typed over, it is what is replaced
    selection: bool,
    // the engines' commits made while open, for the app's report of each ([VoiceEdits::put_in])
    claimed: VecDeque<(Text, Option<Ask>)>,
    // till the app's read confirms it
    pending: Option<Ask>,
    asked: HashSet<Text>,
    remembered: Vec<Remembered>,
    // those the last of [remembered] put out, for its undo
    put_out: Vec<Remembered>,
    pub hinted: bool,
}

impl VoiceEdits {
    /// The constructor, [simplifier] as `simplify`.
    pub fn new(simplifier: Simplifier) -> Self {
        Self::simplified_by(Box::new(move |t| simplifier.simplify(t)))
    }

    /// As [VoiceEdits::new], the simplifier asked at its first use.
    pub fn simplified_by(simplify: SimplifyText) -> Self {
        VoiceEdits { simplify: Some(simplify), cursor: -1, gap_at: -1, ..Default::default() }
    }

    fn simplify(&self, t: &[u16]) -> Text {
        self.simplify.as_ref().map_or_else(|| t.to_vec(), |s| s(t))
    }

    /// `open`: whether a window is followed.
    pub fn open(&self) -> bool {
        self.cells.is_some()
    }

    fn cells(&self) -> &Vec<Cell> {
        self.cells.as_ref().expect("open")
    }

    fn cells_mut(&mut self) -> &mut Vec<Cell> {
        self.cells.as_mut().expect("open")
    }

    /// `clear`: learning off, another field, or input finished.
    pub fn clear(&mut self) {
        self.cells = None;
        self.cursor = -1;
        self.close_gap();
        self.claimed.clear();
        self.pending = None;
        self.asked.clear();
        self.remembered.clear();
        self.put_out.clear();
    }

    /// `said`: [before] read once it was in (None: not read). Joins the window if it goes on at its end.
    pub fn said(&mut self, text: &[u16], before: Option<&[u16]>) {
        let said = self.simplify(text);
        if said.is_empty() {
            return;
        }
        let read = before.map(|b| self.simplify(b));
        if self.cells.is_some() && self.goes_on(read.as_deref(), &said) {
            for &c in &said {
                let id = self.take_id();
                self.cells_mut().push(Cell::of(id, c));
            }
            self.cursor = self.cells().len() as i64;
            self.trim();
            self.pending = None;
            // what was typed before and never reported (a talk on meanwhile) is no report to wait for
            self.claimed.clear();
            return;
        }
        self.clear();
        let cells: Vec<Cell> = said.iter().map(|&c| Cell::of(self.take_id(), c)).collect();
        self.cells = Some(cells);
        self.trim();
        let anchored = read.is_some_and(|r| ends_with_part(&r, &self.field_text()));
        self.cursor = if anchored { self.cells().len() as i64 } else { -1 };
    }

    fn take_id(&mut self) -> i32 {
        let id = self.next_id;
        self.next_id = self.next_id.wrapping_add(1);
        id
    }

    fn trim(&mut self) {
        let over = self.cells().len() as i64 - MAX_CHARS as i64;
        if over <= 0 {
            return;
        }
        self.cells_mut().drain(..over as usize);
        if self.cursor >= 0 {
            self.cursor -= over;
        }
    }

    /// `backspace`.
    pub fn backspace(&mut self) {
        if self.cells.is_none() {
            return;
        }
        self.pending = None;
        if self.cursor < 0 {
            return self.clear();
        }
        // where the unit a Backspace takes is part of an emoji sequence, the editor decides: the cursor is unknown
        let taken = if self.selection {
            None
        } else if let Some(&c) = self.fill.last() {
            Some(c)
        } else if self.gap_at > 0 {
            Some(self.cells()[self.gap_at as usize - 1].now)
        } else if self.gap_at < 0 && self.cursor > 0 {
            Some(self.cells()[self.cursor as usize - 1].now)
        } else {
            None
        };
        if taken.is_some_and(|c| !countable(c)) {
            self.cursor = -1;
            return;
        }
        if self.selection {
            self.selection = false;
            self.cursor = self.gap_at;
        } else if !self.fill.is_empty() {
            self.fill.pop();
            self.fill_syllables.pop();
            self.cursor -= 1;
        } else if self.gap_at >= 0 {
            if self.gap_at == 0 {
                return self.clear();
            }
            let at = self.gap_at as usize - 1;
            let cell = self.cells_mut().remove(at);
            self.gone.insert(0, cell);
            self.gap_at -= 1;
            self.cursor = self.gap_at;
        } else if self.cursor == 0 {
            self.clear();
        } else {
            self.gap_at = self.cursor - 1;
            let at = self.gap_at as usize;
            let cell = self.cells_mut().remove(at);
            self.gone.push(cell);
            self.cursor = self.gap_at;
        }
    }

    /// `committed`: [typed] from keys or pen, not 联想 nor a table's; [reading] the syllables typed. Anything but
    /// Chinese into the gap ends the window.
    pub fn committed(&mut self, words: &mut dyn Words, text: &[u16], typed: bool, reading: Option<&[u16]>) {
        if self.cells.is_none() {
            return;
        }
        self.pending = None;
        let t = self.simplify(text);
        let typed_chinese = typed && t.iter().all(|&c| is_han(c));
        if self.cursor < 0 || self.gap_at < 0 || !typed_chinese {
            return self.clear();
        }
        self.selection = false;
        self.fill.extend_from_slice(&t);
        let syllables = reading.map(syllable_ids);
        match syllables {
            Some(s) if s.len() == t.len() && s.iter().all(|&x| x >= 0) => self.fill_syllables.extend(s),
            _ => self.fill_syllables.extend(std::iter::repeat_n(-1, t.len())),
        }
        self.cursor = self.gap_at + self.fill.len() as i64;
        if self.fill.len() > self.gone.len() {
            return self.clear();
        }
        // Chinese typed again with what followed it (a mark) not yet: judged now
        let chinese_gone = self.gone.iter().position(|c| !is_han(c.now)).unwrap_or(self.gone.len());
        let n = self.fill.len();
        if n < chinese_gone || (n < self.gone.len() && n != chinese_gone) {
            self.claimed.push_back((t, None));
            return;
        }
        let ask = self.filled(words);
        self.claimed.push_back((t, ask));
    }

    // what was deleted and not refilled is what to ask
    fn filled(&mut self, words: &mut dyn Words) -> Option<Ask> {
        let at = self.gap_at as usize;
        let n = self.fill.len();
        let back: Vec<Cell> =
            (0..n).map(|i| Cell { now: self.fill[i], syllable: self.fill_syllables[i], ..self.gone[i] }).collect();
        let rest: Vec<Cell> = self.gone[n..].to_vec();
        self.close_gap();
        self.cells_mut().splice(at..at, back);
        if !rest.is_empty() {
            self.gap_at = (at + n) as i64;
            self.gone.extend(rest);
        }
        self.cursor = (at + n) as i64;
        self.decide(words, at, n)
    }

    /// `putIn`: the app put [text] in: an engine's commit told already, or anything else, which ends the window.
    pub fn put_in(&mut self, text: &[u16]) -> Reply {
        if self.cells.is_none() {
            return Reply { open: false, ask: None };
        }
        let t = self.simplify(text);
        match self.claimed.pop_front() {
            Some((said, ask)) if said == t => {
                self.pending = ask.clone();
                Reply { open: true, ask }
            }
            _ => {
                self.clear();
                Reply { open: false, ask: None }
            }
        }
    }

    /// `confirm`: checked against the field as the prompt is to show: the ask if as followed, else the window ends.
    pub fn confirm(&mut self, before: Option<&[u16]>, after: Option<&[u16]>) -> Option<Ask> {
        let ask = self.pending.take()?;
        let b = before.map(|b| self.simplify(b));
        // a gap left after what was typed (a mark deleted with the word) is the field's as followed
        let typing = !self.fill.is_empty() || self.selection;
        let Some(b) = b.filter(|_| !typing && self.cursor >= 0) else {
            self.clear();
            return None;
        };
        let text = self.field_text();
        let k = self.cursor as usize;
        let after_ok = after.is_none_or(|a| starts_with_part(&self.simplify(a), &text[k..]));
        if !ends_with_part(&b, &text[..k]) || !after_ok {
            self.clear();
            return None;
        }
        if ask.hint {
            self.hinted = true;
        } else {
            self.asked.insert(ask.word.clone());
        }
        Some(ask)
    }

    /// `remembered`: one asked at the same place again takes its place.
    pub fn remembered(&mut self, ask: &Ask) {
        if ask.hint {
            return;
        }
        // one added by a prompt here is so still as the next asks whether always to put it in
        let here = !ask.added || self.added_here(&ask.word);
        let all = std::mem::take(&mut self.remembered);
        (self.put_out, self.remembered) =
            all.into_iter().partition(|r| Some(&r.word) == ask.replaces.as_ref() || r.word == ask.word);
        self.remembered.push(Remembered { cells: ask.cells.clone(), word: ask.word.clone(), here });
    }

    /// Whether a prompt of this window added [word], not the user before.
    pub fn added_here(&self, word: &[u16]) -> bool {
        self.remembered.iter().any(|r| r.here && r.word == word)
    }

    /// `forgot`: what the last remembered put out is remembered again as it is forgotten.
    pub fn forgot(&mut self, word: &[u16]) {
        if self.remembered.last().is_some_and(|r| r.word == word) {
            self.remembered.pop();
            self.remembered.append(&mut self.put_out);
        } else {
            self.remembered.retain(|r| r.word != word);
        }
    }

    fn goes_on(&self, read: Option<&[u16]>, said: &[u16]) -> bool {
        if self.gap_at >= 0 || self.cursor != self.cells().len() as i64 {
            return false;
        }
        let Some(read) = read else { return false };
        let mut all = self.field_text();
        all.extend_from_slice(said);
        ends_with_part(read, &all)
    }

    /// `context`: the cursor found in the followed text, a stretch found deleted or selected; else the window ends.
    pub fn context(&mut self, c: &Context) {
        if self.cells.is_none() {
            return;
        }
        self.pending = None;
        if c.cleared || (c.before.is_empty() && !c.said) {
            return self.clear();
        }
        let b = self.simplify(&c.before);
        let a = c.after.as_ref().map(|a| self.simplify(a));
        let a = a.as_deref();
        if !self.fill.is_empty() {
            if c.selected || !at(&b, a, &self.field_text(), self.cursor) {
                self.clear();
            }
            return;
        }
        let waiting = self.cursor < 0;
        if self.selection {
            self.restore_gap();
        }
        let text = self.field_text();
        if c.selected {
            let span = if waiting { None } else { deleted(&b, a, &text) };
            return self.selected_in(span);
        }
        if let Some(k) = cursor_in(&b, a, &text) {
            if self.gap_at >= 0 && k as i64 != self.gap_at {
                self.close_gap();
            }
            self.cursor = k as i64;
            return;
        }
        if waiting {
            return self.clear();
        }
        match deleted(&b, a, &text) {
            Some(span) => self.deleted_in(span),
            None => self.clear(),
        }
    }

    fn selected_in(&mut self, span: Option<Range>) {
        let Some((from, to)) = span else { return self.clear() };
        self.close_gap();
        self.selection = true;
        self.gap_at = from as i64;
        let removed: Vec<Cell> = self.cells_mut().drain(from..to).collect();
        self.gone.extend(removed);
        self.cursor = from as i64;
    }

    fn deleted_in(&mut self, (from, to): Range) {
        let removed: Vec<Cell> = self.cells_mut()[from..to].to_vec();
        if self.gap_at >= 0 && to as i64 == self.gap_at {
            self.gone.splice(0..0, removed);
            self.cells_mut().drain(from..to);
            self.gap_at = from as i64;
        } else if self.gap_at >= 0 && from as i64 == self.gap_at {
            self.gone.extend(removed);
            self.cells_mut().drain(from..to);
        } else {
            self.close_gap();
            self.gap_at = from as i64;
            self.cells_mut().drain(from..to);
            self.gone.extend(removed);
        }
        self.cursor = self.gap_at;
    }

    fn field_text(&self) -> Text {
        let Some(cells) = &self.cells else { return Text::new() };
        let mut out = Text::with_capacity(cells.len() + self.fill.len());
        for (i, c) in cells.iter().enumerate() {
            if i as i64 == self.gap_at {
                self.gap_text(&mut out);
            }
            out.push(c.now);
        }
        if self.gap_at == cells.len() as i64 {
            self.gap_text(&mut out);
        }
        out
    }

    fn gap_text(&self, out: &mut Text) {
        if self.selection {
            out.extend(self.gone.iter().map(|c| c.now));
        } else {
            out.extend_from_slice(&self.fill);
        }
    }

    fn close_gap(&mut self) {
        self.gap_at = -1;
        self.gone.clear();
        self.fill.clear();
        self.fill_syllables.clear();
        self.selection = false;
    }

    fn restore_gap(&mut self) {
        let at = self.gap_at as usize;
        let gone = std::mem::take(&mut self.gone);
        self.cells_mut().splice(at..at, gone);
        self.close_gap();
    }

    fn decide(&mut self, words: &mut dyn Words, at: usize, n: usize) -> Option<Ask> {
        let heard: Text = self.cells().iter().map(|c| c.heard).collect();
        let now: Text = self.cells().iter().map(|c| c.now).collect();
        let (x, y) = (&heard[at..at + n], &now[at..at + n]);
        if x == y {
            return None;
        }
        let core = changed(x, y, at);
        // every character changed a Chinese one of the BMP, of the same syllable
        for k in core.0..core.1 {
            if !is_han(heard[k]) || !is_han(now[k]) || alike(words, heard[k], now[k]).is_empty() {
                return None;
            }
        }
        let mine = words.mine();
        let mut spans: Vec<Range> = Vec::new();
        let mut put = |r: Range| {
            if !spans.contains(&r) {
                spans.push(r);
            }
        };
        // (a) the user's word over it, the longest
        if let Some(r) = own_over(&now, core, &mine) {
            put(r);
        }
        // (b) 2–4 characters deleted: the changed ones first, then all typed
        if (2..=MAX_TYPED).contains(&n) && y.iter().all(|&c| is_han(c)) {
            if core.1 - core.0 >= 2 {
                put(core);
            }
            put((at, at + n));
        }
        for span in spans {
            if let Some(ask) = self.asking(words, span, &heard, &now, &mine) {
                return Some(ask);
            }
        }
        // one character typed again: say once how to have it remembered, where it would work
        if n == 1 && !self.hinted { self.hint_around(words, core.0, &heard, &now, &mine) } else { None }
    }

    fn hint_around(&self, words: &mut dyn Words, c: usize, heard: &[u16], now: &[u16], mine: &Mine) -> Option<Ask> {
        let c = c as i64;
        let around = [(c - 1, c), (c, c + 1), (c - 2, c), (c - 1, c + 1), (c, c + 2)];
        for (first, last) in around {
            if first < 0 || last >= heard.len() as i64 {
                continue;
            }
            let span = (first as usize, last as usize + 1);
            if self.asking(words, span, heard, now, mine).is_some() {
                return Some(Ask::hint());
            }
        }
        None
    }

    fn asking(&self, words: &mut dyn Words, span: Range, heard: &[u16], now: &[u16], mine: &Mine) -> Option<Ask> {
        let w = &now[span.0..span.1];
        let xw = &heard[span.0..span.1];
        if w.len() < 2 || w == xw || !w.iter().all(|&c| is_han(c)) {
            return None;
        }
        if mine.always.contains(w) || self.asked.contains(w) {
            return None;
        }
        if mine.blocked.iter().any(|b| !b.is_empty() && super::contains(w, b)) {
            return None;
        }
        let pinyin = self.pinyin_of(words, span, heard, now, w)?;
        let ids: HashSet<i32> = (span.0..span.1).map(|k| self.cells()[k].id).collect();
        // voice is judged without the earlier one at the same place, which goes as this goes in
        let replaces = self
            .remembered
            .iter()
            .find(|r| r.word != w && r.cells.iter().any(|i| ids.contains(i)))
            .map(|r| r.word.clone());
        let added = mine.added.contains(w);
        let ask = |always: bool| Ask {
            word: w.to_vec(),
            pinyin: pinyin.clone(),
            heard: xw.to_vec(),
            replaces: replaces.clone(),
            hint: false,
            cells: ids.clone(),
            always,
            added,
        };
        // another tone: the recognizers listen for it by its syllables, the replacing after them never puts it in, so
        // neither its judgement nor 「总是换」 counts; added already, asking again changes nothing
        if (span.0..span.1).any(|k| heard[k] != now[k] && same(words, heard[k], now[k]).is_empty()) {
            return if added { None } else { Some(Ask { added: false, ..ask(false) }) };
        }
        // one added already and corrected again where voice left it: only 「总是换」 would help
        let always = match words.takes(heard, span.0, xw, w, &pinyin, replaces.as_deref()) {
            Takes::No => return None,
            Takes::IfAlways => true,
            Takes::Yes => added,
        };
        Some(ask(always))
    }

    // the typed syllable where the char may read so, else its reading, else the dictionary's for the word. A typed
    // syllable none of those has asks nothing: voice could not hear it as typed
    fn pinyin_of(&self, words: &mut dyn Words, span: Range, heard: &[u16], now: &[u16], w: &[u16]) -> Option<Text> {
        let mut each: Vec<Vec<i32>> = Vec::with_capacity(span.1 - span.0);
        for k in span.0..span.1 {
            let r = if heard[k] == now[k] {
                words.readings(now[k]).unwrap_or_default()
            } else {
                alike(words, heard[k], now[k])
            };
            let mut may: Vec<i32> = Vec::new();
            for s in r.iter().map(|x| x / TONE_STRIDE) {
                if !may.contains(&s) {
                    may.push(s);
                }
            }
            let typed = self.cells()[k].syllable;
            each.push(if typed < 0 {
                may
            } else if may.contains(&typed) {
                vec![typed]
            } else {
                return None;
            });
        }
        if each.iter().any(Vec::is_empty) {
            return None;
        }
        let mut dictionary: Option<Option<Vec<i32>>> = None;
        let mut syllables = Vec::with_capacity(each.len());
        for (i, s) in each.iter().enumerate() {
            if s.len() == 1 {
                syllables.push(s[0]);
                continue;
            }
            let d = dictionary.get_or_insert_with(|| words.pinyin_of(w).map(|p| syllable_ids(&p)));
            match d.as_ref().and_then(|d| d.get(i)).filter(|x| s.contains(x)) {
                Some(&x) => syllables.push(x),
                None => return None,
            }
        }
        Some(spelled(&syllables))
    }
}

// the first and last changed, end excluded
fn changed(x: &[u16], y: &[u16], at: usize) -> Range {
    let n = x.len();
    let mut p = 0;
    while p < n && x[p] == y[p] {
        p += 1;
    }
    let mut s = 0;
    while s < n - p && x[n - 1 - s] == y[n - 1 - s] {
        s += 1;
    }
    (at + p, at + n - s)
}

fn own_over(now: &[u16], core: Range, mine: &Mine) -> Option<Range> {
    let (first, last) = (core.0 as i64, core.1 as i64 - 1);
    let least = 2.max(core.1 - core.0) as i64;
    for len in (least..=MAX_WORD).rev() {
        for from in 0.max(last + 1 - len)..=first.min(now.len() as i64 - len) {
            let w = &now[from as usize..(from + len) as usize];
            if mine.added.contains(w) || mine.learned.contains(w) {
                return Some((from as usize, (from + len) as usize));
            }
        }
    }
    None
}

// y's readings of a syllable x may read as, any tone
fn alike(words: &mut dyn Words, x: u16, y: u16) -> Vec<i32> {
    let Some(rx) = words.readings(x) else { return Vec::new() };
    let Some(ry) = words.readings(y) else { return Vec::new() };
    ry.into_iter().filter(|r| rx.iter().any(|it| it / TONE_STRIDE == r / TONE_STRIDE)).collect()
}

// one not known taken as any of its syllable
fn same(words: &mut dyn Words, x: u16, y: u16) -> Vec<i32> {
    let Some(rx) = words.readings(x) else { return Vec::new() };
    let Some(ry) = words.readings(y) else { return Vec::new() };
    ry.into_iter()
        .filter(|&r| {
            rx.iter().any(|&it| {
                it == r || (it / TONE_STRIDE == r / TONE_STRIDE && (it % TONE_STRIDE == 0 || r % TONE_STRIDE == 0))
            })
        })
        .collect()
}

// one a Backspace takes alone: no surrogate, no joiner, selector or mark
fn countable(c: u16) -> bool {
    !(0xD800..0xE000).contains(&c) && !super::joining(c) && !(0xFE00..=0xFE0F).contains(&c)
}

fn at(b: &[u16], a: Option<&[u16]>, text: &[u16], k: i64) -> bool {
    if k < 0 || k as usize > text.len() {
        return false;
    }
    let k = k as usize;
    ends_with_part(b, &text[..k]) && a.is_none_or(|a| starts_with_part(a, &text[k..]))
}

// the one place both sides match; with nothing read after, the furthest the before-text reaches; None for none or
// several
fn cursor_in(b: &[u16], a: Option<&[u16]>, text: &[u16]) -> Option<usize> {
    if a.is_none() {
        return (1..=text.len()).rev().find(|&k| ends_with_part(b, &text[..k]));
    }
    let mut found = (0..=text.len()).filter(|&k| at(b, a, text, k as i64));
    let first = found.next()?;
    found.next().is_none().then_some(first)
}

// of the stretches that fit, the one keeping most of the window (what surrounds it is unknown); one keeping none
// cannot be told from the cursor put elsewhere
fn deleted(b: &[u16], a: Option<&[u16]>, text: &[u16]) -> Option<Range> {
    let a = a?;
    let mut best = None;
    let mut best_kept = 0;
    let mut tie = false;
    for from in 0..text.len() {
        if !ends_with_part(b, &text[..from]) {
            continue;
        }
        for to in from + 1..=text.len() {
            if !starts_with_part(a, &text[to..]) {
                continue;
            }
            let kept = from + text.len() - to;
            if kept > best_kept {
                best = Some((from, to));
                best_kept = kept;
                tie = false;
            } else if kept == best_kept {
                tie = true;
            }
        }
    }
    best.filter(|_| !tie)
}

/// `endsWithPart`: or with as much of [s] as was read.
pub fn ends_with_part(read: &[u16], s: &[u16]) -> bool {
    if read.len() >= s.len() { read.ends_with(s) } else { read.len() >= Context::HOST_CHARS && s.ends_with(read) }
}

/// `startsWithPart`.
pub fn starts_with_part(read: &[u16], s: &[u16]) -> bool {
    if read.len() >= s.len() { read.starts_with(s) } else { read.len() >= Context::HOST_CHARS && s.starts_with(read) }
}

#[cfg(test)]
#[path = "edits_tests.rs"]
mod tests;
