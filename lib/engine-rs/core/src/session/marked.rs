// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! A syllable of the input tapped and changed alone: its characters and other readings listed, those beside it held
//! as shown.

use super::nine_keys::{self, NineKeys};
use super::pinyin_read::is_one_han;
use super::pinyin_session::{Held, Piece, PinyinSession};
use super::predictions::ModelWords;
use super::pressed_keys::PressedKeys;
use super::stood::Stood;
use super::{Action, Cand, Snapshot};
use crate::data::NO_WORD;
use crate::lattice::{Candidate, Decoder, TextWordsScratch, previous};
use crate::pinyin::flags::{FIXED, SWAP_OUT};
use crate::pinyin::{
    Hold, Kind, Meant, Pin, SEPARATOR, SyllableGraph, Typed, is_letter, skip_separators, syllables, tone_of,
};
use crate::text::{Text, u16s};
use std::rc::Rc;
use std::sync::Arc;

// characters shown on each side that a character is weighed among
const BESIDE: usize = 3;

/// A syllable shown: its [place] in the preedit, its keys [at]..[end], what it [read]s as and its character.
#[derive(Clone, Debug)]
pub struct SyllableShown {
    pub place: usize,
    pub at: usize,
    pub end: usize,
    pub read: Arc<[i32]>,
    pub text: Text,
}

/// A syllable of the input held as shown, [at]..[end] without the separators after it (see [`Hold`]).
#[derive(Clone, Debug)]
pub(super) struct Fixed {
    pub at: usize,
    pub end: usize,
    read: Option<(Kind, Arc<[i32]>)>,
    pub chosen: Option<(Text, i32)>,
}

/// The syllable tapped, the [index]th of [row], and what the sentence has [now] for each.
pub(super) struct Mark {
    row: Vec<Fixed>,
    now: Vec<Text>,
    pub(super) stands: Vec<Stood>,
    index: usize,
    // what it reads as
    syllable: i32,
    // the reading at the left that is its own, -1 for none
    current: i32,
    // its own reading was tapped at the left: its characters alone
    own: bool,
    cursor: usize,
    // a piece of what stands before it was put in, for the list to follow
    lead: bool,
    // the places of keys put in order over two syllables, each to be read alone
    swapped: Vec<usize>,
}

impl Mark {
    pub fn cursor(&self) -> usize {
        self.cursor
    }

    pub fn at(&self) -> usize {
        self.row[self.index].at
    }

    pub fn now(&self) -> &Text {
        &self.now[self.index]
    }

    pub fn leads(&self) -> bool {
        self.lead
    }

    // typed whole, not by its start
    fn whole(&self) -> bool {
        self.row[self.index].read.as_ref().is_none_or(|(kind, _)| *kind == Kind::Syllable)
    }

    /// What is shown after it, up to a syllable with no character.
    pub fn after(&self) -> impl Iterator<Item = &Text> {
        self.now[self.index + 1..].iter().take_while(|t| !t.is_empty())
    }
}

// the syllable a tap hit: which one of the row, and what it reads as
type Hit = (usize, i32);

/// What stands on both sides of the syllable listed, and the words before that.
pub(super) struct Sides {
    prev: (i32, i32),
    left: Text,
    right: Text,
    now: Text,
}

impl Sides {
    /// The characters [listed], the last decode's best, by how likely the text is with each in it and by what their
    /// keys cost, best first.
    pub fn order(&self, d: &Decoder, words: &ModelWords, listed: Vec<Cand>) -> Vec<Cand> {
        let costs = d.first_costs(listed.len());
        let parts = d.parts();
        // as a word over all the input is scored: the user's uses of it are the habits', which order the list after
        let words = words.with_scorer(parts.whole.unwrap_or(parts.scorer));
        let mut scratch = TextWordsScratch::default();
        let weigh = |c: Cand| {
            let text = [&self.left[..], &u16s(&c.text), &self.right].concat();
            let cost = costs.get(&c.words[0]).copied().unwrap_or(0.0);
            let score = cost + words.log_prob_in(&text, self.prev.0, self.prev.1, &mut scratch);
            Rc::new(Candidate { score, ..(*c).clone() })
        };
        let mut all: Vec<Cand> = listed.into_iter().map(weigh).collect();
        all.sort_by(|a, b| b.score.total_cmp(&a.score));
        all
    }

    pub fn is_now(&self, c: &Cand) -> bool {
        u16s(&c.text) == self.now
    }
}

/// What a Backspace after a change puts back, while the input is still as the change left it.
pub(super) struct Before {
    then: Text,
    // where the pieces picked end: under others the input before is not theirs
    picked: Vec<usize>,
    input: Text,
    pressed: PressedKeys,
    nine_keys: Option<NineKeys>,
    fixes: Vec<Fixed>,
    stood: Vec<Stood>,
}

impl PinyinSession<'_> {
    pub(super) fn mark(&self) -> Option<&Mark> {
        self.held.as_ref().and_then(|h| h.mark.as_ref())
    }

    /// A tap at [at] in the preedit: the cursor goes there, and the syllable it falls in is the one listed; a tap
    /// where the cursor of the one listed is lets it go.
    pub(super) fn tap(&mut self, at: i32) -> Snapshot {
        let own = self.mark().is_some_and(|m| m.own);
        let was = self.unmark();
        let place = at.max(0) as usize;
        let places = &self.last_read.places;
        let hit = if places.piece_at(place).is_some() { None } else { places.syllable_at(place) };
        let row = if self.predicting || self.held.is_some() { None } else { hit.and_then(|h| self.marks(h)) };
        let Some((row, now, (index, syllable))) = row else { return self.act(&Action::Cursor(at)) };
        // no cursor before a character chosen, as before a piece picked
        let cursor = match &row[index] {
            Fixed { chosen: Some(_), end, .. } => *end,
            _ => self.last_read.places.input_at(place, self.read_from()),
        };
        if was.is_some() && was == hit && cursor == self.cursor {
            return self.moved(self.input.len());
        }
        self.cursor_moved = true;
        // the whole's: the candidates listed from here on are the syllable's
        let stands = self.stands();
        let read = &self.last_read;
        let (preedit, places, marks) = (read.preedit.clone(), read.places.clone(), read.marks.clone());
        let (from, start) = (self.read_from(), row[index].at);
        let to = skip_separators(&self.input, row[index].end);
        let swapped = self.swapped();
        let lead = start > from;
        if lead {
            let text = now[..index].concat();
            let words = self.words.last_two(&text);
            self.pieces.push(Piece { text, words, end: start, entries: None, learned: None, swapped: None });
        }
        swapped.iter().for_each(|&at| self.swap_keys(at));
        let input = self.input.split_off(to);
        let pressed = self.recorder.pressed.split_off(to);
        self.cursor = to;
        let mark =
            Mark { row, now, stands, index, syllable, current: -1, own: own && was == hit, cursor, lead, swapped };
        self.held = Some(Held { pieces: Vec::new(), input, pressed, preedit, places, marks, mark: Some(mark) });
        self.read();
        self.snapshot(Text::new(), true)
    }

    // where the sentence shown reads a syllable's last key and the next one's first swapped
    fn swapped(&self) -> Vec<usize> {
        let read = &self.last_read;
        let (Some(best), Some(decoded)) = (&read.best, &read.decoded) else { return Vec::new() };
        let graph = &decoded.graph;
        if !graph.has_slips() {
            return Vec::new();
        }
        let out = |&(&s, &e): &(&i32, &usize)| graph.fix(e, s).is_some_and(|f| f & SWAP_OUT != 0);
        let mut from = graph.start;
        let mut places = Vec::new();
        for (&word, &to) in best.words.iter().zip(&best.ends) {
            let r = if word == NO_WORD { None } else { self.reading(graph, from, to, word) };
            if let Some(r) = r {
                let swaps = r.syllables.iter().zip(&r.edges).filter(out);
                places.extend(swaps.map(|(_, &e)| self.read_from() + graph.to(e) - 1));
            }
            from = to;
        }
        places
    }

    // every syllable shown, held as it is, with the sentence's character, and which one starts at [hit], read as what
    fn marks(&self, hit: usize) -> Option<(Vec<Fixed>, Vec<Text>, Hit)> {
        let graph = self.last_read.decoded.as_ref()?.graph.clone();
        let best = self.last_read.best.clone()?;
        let base = self.read_from();
        let (mut row, mut now, mut index) = (Vec::new(), Vec::new(), None);
        let mut from = graph.start;
        for (&word, &to) in best.words.iter().zip(&best.ends) {
            let r = if word == NO_WORD { None } else { self.reading(&graph, from, to, word) };
            // a phrase's character is no word
            if r.is_none()
                && let Some(f) = self.fixes.iter().find(|f| f.at == base + from)
                && let Some((text, _)) = &f.chosen
            {
                if f.at == hit {
                    index = Some((row.len(), -1));
                }
                row.push(f.clone());
                now.push(text.clone());
            }
            from = to;
            let Some(r) = r else { continue };
            let text = String::from_utf16_lossy(&self.text(word));
            let characters: Vec<char> = text.chars().collect();
            for (k, (&s, &e)) in r.syllables.iter().zip(&r.edges).enumerate() {
                let at = base + graph.from(e);
                let end = at + graph.edge_text(e).len();
                if at == hit && !is_letter(s) {
                    index = Some((row.len(), s));
                }
                let chosen = self.fixes.iter().find(|f| f.at == at && f.end == end).and_then(|f| f.chosen.clone());
                let read = Some((graph.kind(e), self.read_alike(&graph, e, s)));
                row.push(Fixed { at, end, read, chosen });
                let c = characters.get(k).filter(|_| characters.len() == r.syllables.len());
                now.push(c.map_or_else(Text::new, |c| u16s(&c.to_string())));
            }
        }
        index.map(|i| (row, now, i))
    }

    // what edge [e], shown as [syllable], may still be: its fuzzy partners, or all that shows the same
    fn read_alike(&self, graph: &SyllableGraph, e: usize, syllable: i32) -> Arc<[i32]> {
        let all = &graph.matches(e).syllables;
        if graph.kind(e) != Kind::Syllable {
            let shown = self.shown(graph, e, syllable);
            return all.iter().copied().filter(|&s| self.shown(graph, e, s) == shown).collect();
        }
        let Some(k) = self.p.segmenter.bar() else {
            return if graph.is_slip(e) { [syllable].into() } else { all.as_slice().into() };
        };
        let mut spelt = u16s(syllables().spelling(syllable));
        let read = if k.pins() {
            let keys = graph.edge_text(e);
            let pins = &[Pin { at: 0, keys: keys.len(), spelling: spelt }];
            k.segment_typed(keys, &Typed { pins, ..Typed::default() })
        } else {
            spelt.push(SEPARATOR);
            k.segment_typed(&spelt, &Typed::default())
        };
        let whole = |&w: &usize| read.kind(w) == Kind::Syllable && read.to(w) == read.end();
        let partners: Vec<i32> =
            read.edges(0).filter(whole).flat_map(|w| read.matches(w).syllables.iter().copied()).collect();
        all.iter().copied().filter(|s| *s == syllable || partners.contains(s)).collect()
    }

    // [own] and what else [graph], of the syllable listed alone, reads over its [length] keys as they were typed
    fn read_any(&self, graph: &SyllableGraph, length: usize, own: Option<&[i32]>) -> Arc<[i32]> {
        let mut all = own.unwrap_or_default().to_vec();
        for e in graph.edges(graph.start) {
            if graph.edge_text(e).len() == length && graph.kind(e) == Kind::Syllable && !graph.is_slip(e) {
                all.extend(graph.matches(e).syllables.iter().filter(|&&s| !is_letter(s)));
            }
        }
        all.sort_unstable();
        all.dedup();
        all.into()
    }

    // the characters of every reading listed, not of the one shown alone
    fn mixes(&self, m: &Mark) -> bool {
        self.p.segmenter.bar().is_some() && !m.own && m.whole()
    }

    /// The reading [c] of the syllable listed brings with it; None where the one shown reads it too.
    fn read_of(&self, c: &Cand) -> Option<(Kind, Arc<[i32]>)> {
        let m = self.mark().filter(|m| self.mixes(m) && c.words[0] != NO_WORD)?;
        let graph = &self.last_read.decoded.as_ref()?.graph;
        let r = self.reading(graph, graph.start, graph.end(), c.words[0])?;
        let f = &m.row[m.index];
        if let Some((_, own)) = &f.read {
            let to = graph.start + f.end - f.at;
            let shown = Hold { from: graph.start, to, read: f.read.clone(), chosen: None };
            let reads = |g: SyllableGraph| self.walk(&g, g.start, g.end(), c.words[0]).is_some();
            if own.contains(&r.syllables[0]) || graph.held(&[shown]).is_some_and(reads) {
                return None;
            }
        }
        Some((Kind::Syllable, self.read_alike(graph, r.edges[0], r.syllables[0])))
    }

    /// What the characters listed are weighed among: on keys of several letters, where the small model, which picks
    /// among the first of them, is there.
    pub(super) fn sides(&self) -> Option<Sides> {
        let m = self.mark().filter(|m| m.whole() && self.p.segmenter.bar().is_some() && self.p.reranker.is_some())?;
        let mut before = self.text_before();
        let low = |c: u16| (0xDC00..0xE000).contains(&c);
        let mut starts = before.iter().enumerate().rev().filter(|&(_, &c)| !low(c)).map(|(i, _)| i);
        let start = starts.nth(BESIDE - 1).unwrap_or(0);
        let left = before.split_off(start);
        let prev = previous(&self.words.last_two(&before));
        Some(Sides { prev, left, right: m.after().take(BESIDE).flatten().copied().collect(), now: m.now().clone() })
    }

    /// What the small model reads after each of the characters listed.
    pub(super) fn read_after(&self) -> Text {
        self.sides().map_or_else(Text::new, |s| s.right)
    }

    /// Every syllable shown that a tap lists.
    pub fn syllables_shown(&self) -> Vec<SyllableShown> {
        let places = &self.last_read.places.syllables;
        let Some((row, now, _)) = places.first().and_then(|p| self.marks(p.2)) else { return Vec::new() };
        let shown = |&(place, _, at): &(usize, usize, usize)| {
            let i = row.iter().position(|f| f.at == at)?;
            let read = row[i].read.as_ref().map_or_else(|| Vec::new().into(), |r| r.1.clone());
            Some(SyllableShown { place, at, end: row[i].end, read, text: now[i].clone() })
        };
        places.iter().filter_map(shown).collect()
    }

    /// The syllable listed let go, the whole input read again; where that syllable starts.
    pub(super) fn unmark(&mut self) -> Option<usize> {
        let mark = self.taken_apart()?;
        self.read();
        Some(mark.at())
    }

    // the input put together again, not read yet
    fn taken_apart(&mut self) -> Option<Mark> {
        self.mark()?;
        let mut h = self.held.take()?;
        let mark = h.mark.take()?;
        if mark.lead {
            self.pieces.pop();
        }
        self.put_back(h);
        mark.swapped.iter().for_each(|&at| self.swap_keys(at));
        self.cursor = mark.cursor;
        Some(mark)
    }

    fn as_it_is(&self) -> Before {
        Before {
            then: Text::new(),
            picked: self.pieces.iter().map(|p| p.end).collect(),
            input: self.input.clone(),
            pressed: self.recorder.pressed.clone(),
            nine_keys: self.nine_keys.clone(),
            fixes: self.fixes.clone(),
            stood: self.stood.clone(),
        }
    }

    fn changed(&mut self, before: Before) -> Snapshot {
        self.fix_log.push(Before { then: self.input.clone(), ..before });
        self.cursor = self.input.len();
        self.read();
        self.snapshot(Text::new(), true)
    }

    // what was chosen or taken there already, again: nothing for a Backspace to take back
    fn unchanged(&mut self, before: Before) -> Snapshot {
        self.input = before.input;
        self.recorder.pressed = before.pressed;
        self.nine_keys = before.nine_keys;
        self.stood = before.stood;
        self.cursor = self.input.len();
        self.read();
        self.snapshot(Text::new(), true)
    }

    /// The character [c] picked for the syllable listed; of a lone syllable, the pick it would be anyway.
    pub(super) fn pick_marked(&mut self, c: &Cand) -> Snapshot {
        let read = self.read_of(c);
        let mut mark = self.taken_apart().expect("a syllable listed");
        if mark.row.len() == 1 && !mark.lead && self.fixes.is_empty() {
            self.cursor = self.input.len();
            self.read();
            if let Some(picked) = self.pick_text(&c.text, c.end) {
                return picked;
            }
        }
        let before = self.as_it_is();
        let text = u16s(&c.text);
        if mark.row[mark.index].chosen.as_ref().is_some_and(|(t, _)| *t == text) {
            return self.unchanged(before);
        }
        let word = if c.words[0] == NO_WORD { self.p.index.find(&text) } else { c.words[0] };
        self.note_stood(mark.stands);
        mark.row[mark.index].chosen = Some((text, word));
        if read.is_some() {
            mark.row[mark.index].read = read;
        }
        mark.swapped.iter().for_each(|&at| self.swap_keys(at));
        self.fix_row(mark.row);
        self.changed(before)
    }

    // [row], of what is read, in place of what was held there: what the pieces picked cover stays for when they are
    // taken back
    fn fix_row(&mut self, row: Vec<Fixed>) {
        let from = self.read_from();
        self.fixes.retain(|f| f.end <= from);
        self.fixes.extend(row);
    }

    /// The [index]th reading offered taken for the syllable listed, in place of the one it had; that one itself lists
    /// its own characters alone.
    pub(super) fn take_marked(&mut self, index: i32, of: i32) -> Snapshot {
        let stale = self.nine_keys.as_ref().is_none_or(|n| {
            of != Action::ANY && of != n.id || usize::try_from(index).ok().is_none_or(|i| i >= n.offered.len())
        });
        if stale {
            return self.snapshot(Text::new(), true);
        }
        let of_current = |m: &Mark| {
            let spelt = |n: &NineKeys| n.offered[index as usize] == u16s(syllables().spelling(m.current));
            m.whole() && m.current >= 0 && self.nine_keys.as_ref().is_some_and(spelt)
        };
        if self.mark().is_some_and(of_current) {
            if let Some(m) = self.held.as_mut().and_then(|h| h.mark.as_mut()) {
                m.own = true;
            }
            self.read();
            return self.snapshot(Text::new(), true);
        }
        let mut mark = self.taken_apart().expect("a syllable listed");
        let before = self.as_it_is();
        mark.swapped.iter().for_each(|&at| self.swap_keys(at));
        let read = self.input.clone();
        self.note_stood(std::mem::take(&mut mark.stands));
        let k = self.p.segmenter.bar().expect("a bar");
        let n = self.nine_keys.as_mut().expect("nine keys");
        let letter = nine_keys::is_letter(&n.offered[index as usize]);
        let was = &mark.row[mark.index];
        let length = self.input.len();
        let end = n.take_again(&mut self.input, index, was.at, was.end, &mut self.recorder.pressed, k);
        let pins = |k: &PressedKeys| k.pins(0, length);
        if self.input == read && was.chosen.is_none() && pins(&self.recorder.pressed) == pins(&before.pressed) {
            return self.unchanged(before);
        }
        let delta = self.input.len() as i64 - length as i64;
        let moved = |p: usize| (p as i64 + delta) as usize;
        let mut fixes = mark.row.clone();
        for (i, f) in fixes.iter_mut().enumerate() {
            if i == mark.index {
                *f = Fixed { at: f.at, end, read: None, chosen: None };
            } else if i > mark.index {
                (f.at, f.end) = (moved(f.at), moved(f.end));
            }
        }
        self.stood_replaced(was.at, was.end - was.at, moved(was.end) - was.at, !letter);
        self.fix_row(fixes);
        self.changed(before)
    }

    // the keys meant by those from [at] to [end], a syllable read through one pressed twice, left out or swapped
    fn meant_over(&self, at: usize, end: usize) -> Meant {
        let from = self.read_from();
        let Some(graph) = self.last_read.decoded.as_ref().map(|d| &d.graph).filter(|_| at >= from) else {
            return Meant::new();
        };
        let mut over = graph.edges(at - from).filter(|&e| graph.edge_text(e).len() == end - at);
        let meant = over.find_map(|e| {
            let m = graph.matches(e);
            let i = m.flags.iter().position(|f| f & FIXED != 0)?;
            Some(graph.meant(e, m.syllables[i]))
        });
        meant.unwrap_or_default().into_iter().map(|(p, k)| (from + p, k)).collect()
    }

    /// The readings the syllable listed may have instead, on its own keys.
    pub(super) fn offer_marked(&mut self) {
        let Some(m) = self.mark() else { return };
        let (at, end) = (m.row[m.index].at, m.row[m.index].end);
        let Some(k) = self.p.segmenter.bar() else { return };
        let meant = self.meant_over(at, end);
        let keys = self.recorder.pressed.keys(at, end, &meant);
        let graph = k.segment_typed(&keys, &Typed::default());
        let learns = self.learning() && self.recorder.learns();
        let taken = if learns {
            self.recorder.habits.bar(&self.recorder.take_layout, &keys)
        } else {
            std::collections::HashMap::new()
        };
        let data = self.p.data;
        let own = m.row[m.index].read.as_ref().map_or(&[][..], |r| &r.1);
        let whole = m.whole();
        let first = nine_keys::own_reading(&graph, keys.len(), m.syllable, own);
        if let Some(n) = self.nine_keys.as_mut() {
            n.offer_for(at, end - at, &keys, &meant, &graph, (first, whole), &taken, k, data);
        }
        if let Some(m) = self.held.as_mut().and_then(|h| h.mark.as_mut()) {
            m.current = first;
        }
    }

    /// What [graph], read from [from], is held to.
    fn holds(&self, from: usize, graph: &SyllableGraph) -> Vec<Hold> {
        let hold = |f: &Fixed, chosen| Hold { from: f.at - from, to: f.end - from, read: f.read.clone(), chosen };
        if let Some(m) = self.mark() {
            let f = &m.row[m.index];
            let mut h = hold(f, None);
            if self.mixes(m) {
                h.read = Some((Kind::Syllable, self.read_any(graph, f.end - f.at, f.read.as_ref().map(|r| &r.1[..]))));
            }
            return vec![h];
        }
        let here = |f: &&Fixed| f.at >= from && f.end <= self.input.len();
        self.fixes.iter().filter(here).map(|f| hold(f, f.chosen.clone())).collect()
    }

    /// [graph] with what is held; and as it was, for the readings offered. Held syllables that cannot stand go.
    pub(super) fn held_graph(&mut self, graph: SyllableGraph) -> (SyllableGraph, Option<Rc<SyllableGraph>>) {
        if self.fixes.is_empty() && self.mark().is_none() {
            return (graph, None);
        }
        let mut holds = self.holds(self.read_from(), &graph);
        if holds.is_empty() {
            return (graph, None);
        }
        if let Some(g) = graph.held(&holds) {
            return (g, Some(Rc::new(graph)));
        }
        // how a letter alone is read changes with what is typed on: those with a character do without first
        for free in [|h: &Hold| h.chosen.is_some(), |_: &Hold| true] {
            holds.iter_mut().filter(|h| free(h)).for_each(|h| h.read = None);
            if let Some(g) = graph.held(&holds) {
                return (g, Some(Rc::new(graph)));
            }
        }
        if self.mark().is_none() {
            self.fixes.clear();
        }
        (graph, None)
    }

    /// The character chosen for the syllable at [at] of the input.
    pub(super) fn chosen_at(&self, at: usize) -> Option<&Text> {
        self.fixes.iter().find(|f| f.at == at).and_then(|f| f.chosen.as_ref()).map(|(t, _)| t)
    }

    /// Where characters were chosen: no keys left to read there.
    pub(super) fn chosen_spans(&self) -> Vec<(usize, usize)> {
        self.fixes.iter().filter(|f| f.chosen.is_some()).map(|f| (f.at, f.end)).collect()
    }

    /// The input about to have [added] keys for the [removed] at [at]: what is held moves along; one edited within,
    /// or typed on at its end, is free again.
    pub(super) fn edited(&mut self, at: usize, removed: usize, added: usize, separates: bool) {
        if let Some(n) = self.nine_keys.as_mut() {
            n.edited(at, removed, added);
        }
        // the key that goes back with a piece is no longer the one after it
        self.pieces.iter_mut().filter(|p| at <= p.end).for_each(|p| p.swapped = None);
        self.stood_edited(at, removed, added, separates);
        self.fixes_edited(at, removed, added, separates);
    }

    /// [edited](Self::edited) where the readings taken have moved already.
    pub(super) fn fixes_edited(&mut self, at: usize, removed: usize, added: usize, separates: bool) {
        self.fixes.retain(|f| {
            f.at >= at + removed || f.end < at || f.end == at && (removed > 0 || separates || f.chosen.is_some())
        });
        for f in self.fixes.iter_mut().filter(|f| f.at >= at + removed) {
            f.at = f.at + added - removed;
            f.end = f.end + added - removed;
        }
    }

    /// A Backspace right after a change takes it back; at a chosen character's end, the character.
    pub(super) fn take_back_fix(&mut self) -> bool {
        if self.cursor == self.input.len()
            && self
                .fix_log
                .last()
                .is_some_and(|b| b.then == self.input && b.picked.iter().copied().eq(self.pieces.iter().map(|p| p.end)))
            && let Some(mut b) = self.fix_log.pop()
        {
            if let (Some(n), Some(now)) = (b.nine_keys.as_mut(), self.nine_keys.as_ref()) {
                n.told_after(now);
            }
            self.input = b.input;
            self.recorder.pressed = b.pressed;
            self.nine_keys = b.nine_keys;
            self.fixes = b.fixes;
            self.stood = b.stood;
            self.cursor = self.input.len();
            return true;
        }
        // the character chosen in the syllable whose reading would be given back goes first, alone; one a piece picked
        // covers shows nowhere
        let from = self.read_from();
        if self.cursor == self.input.len()
            && self.fixes.iter().any(|f| f.chosen.is_some())
            && let Some((at, ..)) = self
                .nine_keys
                .clone()
                .and_then(|mut n| n.give_back(&mut self.input.clone(), &mut self.recorder.pressed.clone()))
            && let Some(f) = self.fixes.iter_mut().find(|f| f.at == at && f.at >= from && f.chosen.is_some())
        {
            f.chosen = None;
            self.fix_log.clear();
            return true;
        }
        let added = self
            .nine_keys
            .as_ref()
            .filter(|_| self.cursor > 0)
            .is_some_and(|n| n.added_at(&self.input, self.cursor - 1));
        let mut end = if added { self.cursor - 1 } else { self.cursor };
        // a tone after a character chosen shows nowhere, and stays typed
        while end > from && tone_of(self.input[end - 1]) > 0 {
            end -= 1;
        }
        match self.fixes.iter_mut().find(|f| f.end == end && f.at >= from && f.chosen.is_some()) {
            Some(f) => {
                f.chosen = None;
                self.fix_log.clear();
                true
            }
            None => false,
        }
    }

    /// A reading taken from the left while others are held goes with them in one order.
    pub(super) fn take_held(&mut self, index: i32, take: impl FnOnce(&mut Self) -> Option<usize>) -> Option<usize> {
        let before = (!self.fixes.is_empty() || !self.fix_log.is_empty()).then(|| self.as_it_is());
        let n = self.nine_keys.as_ref()?;
        let (at, was) = n.offered_span(index)?;
        let letter = nine_keys::is_letter(&n.offered[index as usize]);
        let length = self.input.len();
        let cursor = take(self)?;
        let put = was + self.input.len() - length;
        self.stood_replaced(at, was, put, !letter);
        if let Some(before) = before {
            self.fixes_edited(at, was, put, false);
            self.fix_log.push(Before { then: self.input.clone(), ..before });
        }
        Some(cursor)
    }

    /// Enter's text where characters were chosen in the middle: each in place of its letters.
    pub(super) fn raw_with_chosen(&self, from: usize) -> Text {
        let mut out = Text::new();
        let mut at = from;
        for f in self.fixes.iter().filter(|f| f.at >= from) {
            let Some((text, _)) = &f.chosen else { continue };
            out.extend(self.p.segmenter.typed_or_self(&self.input[at..f.at]));
            out.extend_from_slice(text);
            at = f.end;
        }
        out.extend(self.p.segmenter.typed_or_self(&self.input[at..]));
        out
    }

    /// Whether [c] may be offered: for the syllable listed, one character over all of it.
    pub(super) fn listed_now(&self, graph: &SyllableGraph, c: &Cand) -> bool {
        match self.mark() {
            Some(_) => c.end == graph.end() && c.words.len() == 1 && is_one_han(&u16s(&c.text)),
            None if !graph.has_chosen() => true,
            None => {
                let mut from = graph.start;
                c.words.iter().zip(&c.ends).all(|(&word, &to)| {
                    let at = std::mem::replace(&mut from, to);
                    if word == NO_WORD {
                        return graph.agrees(at, to, graph.phrase_over(at, to).unwrap_or(&[]));
                    }
                    graph.agrees(at, to, &self.text(word))
                })
            }
        }
    }
}
