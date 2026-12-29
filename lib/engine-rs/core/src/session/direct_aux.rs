// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! 辅助码直接接着打: the last key or two read as the aux code of the last character too, without 形. The plain reading
//! stands beside it, and the scores say which goes first.

use super::coarse_candidates::{CoarseCandidates, word_text};
use super::habit_order::{Ctx, HabitOrder};
use super::pinyin_read::{Decoded, Read};
use super::pinyin_session::{PinyinSession, reranked, with_decoder_fitting};
use super::{Cand, Snapshot, holds};
use crate::lattice::DecoderState;
use crate::learn::habit_ranker::Tier;
use crate::pinyin::{Kind, SEPARATOR, SyllableGraph, Typed};
use crate::rerank::SentencePicker;
use crate::stroke::aux_code::{AuxKeys, AuxTable};
use crate::stroke::{AUX_SHOWN, AuxSource};
use crate::text::{Text, lossy, u16s};
use std::cell::RefCell;
use std::rc::Rc;

// log10 the aux reading's sentence is weighed with against the plain one's: a lone letter is as likely the next
// syllable's first key, and what is shown must not jump at it (measured: `youmo-eval aux-direct`)
const ONE_LETTER: f32 = -1.0;
const TWO_LETTERS: f32 = 0.0;

// how many of the aux reading are listed where it leads, and behind the plain first: with more, a word typed one key
// short, which the same keys are, leaves the first places
const LEADING: usize = 2;
const SECOND: usize = 1;

// the score of a reading there is none of
const NONE_READ: f32 = -60.0;

/// What [PinyinParts](super::pinyin_session::PinyinParts) gives for it: the table, asked as each input starts, what
/// the keys type of a code, and the picker, one for both readings: what it keeps from key to key changes its time and
/// memory, never a pick, and both are read after the same text.
pub struct DirectParts<'d> {
    pub table: AuxSource<'d>,
    pub keys: AuxKeys,
    pub reranker: Option<Box<dyn SentencePicker + 'd>>,
}

/// What a reading keeps from key to key.
#[derive(Default)]
struct Reader {
    decoder: Option<DecoderState>,
    habit_order: HabitOrder,
}

/// The session's side of it.
#[derive(Default)]
pub(super) struct Direct {
    // read for the input being typed; Some(None): no table
    table: Option<Option<Rc<AuxTable>>>,
    // 双拼's one reading by the first; 全拼's by the code's letters, as a key may be read with either
    readers: [Reader; 2],
    /// 形 is lit: the code is typed there.
    pub by_key: bool,
    // the plain reading alone is asked for
    plain: bool,
    /// The keys are read as going on, a code taken off after them.
    pub goes_on: bool,
}

impl Direct {
    pub fn reset_decoder(&mut self) {
        self.readers.iter_mut().for_each(|r| r.decoder = None);
    }
}

/// The aux reading among a [Read]'s candidates.
pub(super) struct DirectRead {
    /// Where the code of the reading weighed best starts in the input.
    at: usize,
    listed: Vec<Listed>,
}

/// A candidate of it, with its last character's code.
struct Listed {
    cand: Cand,
    // as its hint shows it, and its letters
    code: Text,
    letters: Vec<u8>,
    at: usize,
    decoded: Rc<Decoded>,
}

/// The keys before [at] read with the code there.
struct Coded {
    at: usize,
    typed: Vec<Vec<u16>>,
    decoded: Rc<Decoded>,
    listed: Vec<Cand>,
    score: f32,
}

impl DirectRead {
    fn of(&self, c: &Cand) -> Option<&Listed> {
        self.listed.iter().find(|l| Rc::ptr_eq(&l.cand, c))
    }

    /// [c]'s code as its hint, where it is the aux reading's.
    pub fn code(&self, c: &Cand) -> Option<&Text> {
        self.of(c).map(|l| &l.code)
    }

    /// The code of the one that shows as [text] with [hint].
    pub fn code_shown(&self, text: &[u16], hint: &[u16]) -> Option<&Text> {
        self.listed.iter().find(|l| l.code == hint && u16s(&l.cand.text) == text).map(|l| &l.code)
    }
}

/// Where in [input], read from [from], an aux code may start, a key at least since the last separator before it. In
/// 双拼 ([open] off): the last key where the keys since the separator are odd, the last two where even. In 全拼, whose
/// syllables have no fixed length: both.
fn codes_at(input: &[u16], from: usize, open: bool) -> impl Iterator<Item = usize> {
    let tail = input[from..].iter().rposition(|&c| c == SEPARATOR).map_or(from, |i| from + i + 1);
    let (end, keys) = (input.len(), input.len() - tail);
    let may = move |&letters: &usize| if open { keys > letters } else { keys >= 3 && (keys - letters) % 2 == 0 };
    (1..=2).filter(may).map(move |letters| end - letters)
}

/// The letters the key [c] types of a code; None for a key without any, or a letter chosen on the nine keys.
fn code_letters(keys: &AuxKeys, c: u16) -> Option<Vec<u16>> {
    match keys {
        AuxKeys::Nine(_) => keys.nine_letters(c),
        _ => (u16::from(b'a')..=u16::from(b'z')).contains(&c).then(|| keys.letters(c)),
    }
}

/// Whether the keys since the last separator can be whole syllables: all else fits no code, and need not be decoded.
fn ends_whole(graph: &SyllableGraph) -> bool {
    let n = graph.end();
    let tail = graph.input.iter().rposition(|&c| c == SEPARATOR).map_or(0, |i| i + 1);
    let mut on = vec![false; n + 1];
    (0..=tail.min(n)).for_each(|i| on[i] = true);
    for at in 0..n {
        if on[at] {
            graph.edges(at).filter(|&e| graph.kind(e) == Kind::Syllable).for_each(|e| on[graph.to(e)] = true);
        }
    }
    on[n]
}

/// The plain reading as it is weighed: the first shown, whether it is the decoder's own and not the user's or a
/// phrase, and the decoder's score.
struct Plain<'a> {
    first: &'a str,
    decoded: bool,
    score: f32,
}

fn weight(letters: usize) -> f32 {
    if letters == 1 { ONE_LETTER } else { TWO_LETTERS }
}

/// Whether the aux reading [text] of [score] goes first: with one letter also where the characters shown stay.
fn leads(plain: Option<&Plain>, letters: usize, text: &str, score: f32) -> bool {
    let Some(p) = plain else { return true };
    let stays = letters == 1 && p.first.starts_with(text);
    p.decoded && (stays || score + weight(letters) >= p.score)
}

/// [plain] with [aux] before it or after its first, [LEADING] or [SECOND] of them, each text once; and those put in.
fn merged(mut plain: Vec<Cand>, mut aux: Vec<Cand>, leads: bool) -> (Vec<Cand>, Vec<Cand>) {
    let at = usize::from(!leads).min(plain.len());
    aux.retain(|a| plain[..at].iter().all(|p| p.text != a.text));
    aux.truncate(if at == 0 { LEADING } else { SECOND });
    let mut out: Vec<Cand> = plain.drain(..at).collect();
    out.extend(aux.iter().cloned());
    out.extend(plain.into_iter().filter(|p| aux.iter().all(|a| a.text != p.text)));
    (out, aux)
}

fn last_char(text: &str) -> u32 {
    text.chars().next_back().map_or(0, u32::from)
}

impl PinyinSession<'_> {
    /// The aux reading put among [last_read](Self::last_read)'s candidates, where the keys may be one.
    pub(super) fn read_direct(&mut self) {
        let off = self.direct.as_ref().is_none_or(|d| d.by_key || d.plain);
        if off || self.held.is_some() || self.cursor < self.input.len() {
            return;
        }
        let from = self.read_from();
        let open = self.p.segmenter.spells_full_pinyin();
        let ats: Vec<usize> = codes_at(&self.input, from, open).collect();
        let mut found: Vec<Coded> = ats.into_iter().filter_map(|at| self.read_coded(from, at, open)).collect();
        if found.is_empty() {
            return;
        }
        let read = std::mem::take(&mut self.last_read);
        let lead = {
            let plain = read.candidates.first().map(|first| {
                let d = read.decoded.as_ref();
                let own = d.is_some_and(|d| holds(&d.sentences, first) || holds(&d.words, first));
                let used = read.ranks.get(&super::ById(first.clone())).is_some_and(|r| r.tier <= Tier::Used);
                let latin = first.text.is_ascii();
                let score = d.and_then(|d| d.sentences.first().or(d.words.first())).map_or(NONE_READ, |c| c.score);
                Plain { first: &first.text, decoded: own && !used && !latin, score }
            });
            let first = |c: &Coded| leads(plain.as_ref(), c.typed.len(), &c.listed[0].text, c.score);
            let weighed = |c: &Coded| c.score + weight(c.typed.len());
            found.sort_by(|a, b| first(b).cmp(&first(a)).then(weighed(b).total_cmp(&weighed(a))));
            first(&found[0])
        };
        // the best with either code, then the rest of the likelier
        let mut all: Vec<Cand> = found.iter().map(|c| c.listed[0].clone()).collect();
        all.extend(found[0].listed.iter().skip(1).cloned());
        let mut seen = std::collections::HashSet::new();
        all.retain(|c| seen.insert(c.text.clone()));
        let (candidates, listed) = merged(read.candidates, all, lead);
        let (table, keys) =
            (self.direct_table().expect("read by it"), &self.p.direct.as_ref().expect("read by it").keys);
        let listed: Vec<Listed> = listed
            .into_iter()
            .map(|cand| {
                let c = found.iter().find(|c| holds(&c.listed, &cand)).expect("one of theirs");
                let letters = table.code_of(last_char(&cand.text), &c.typed, keys).unwrap_or_default();
                Listed {
                    code: u16s(&keys.shown(letters)),
                    letters: letters.to_vec(),
                    at: c.at,
                    decoded: c.decoded.clone(),
                    cand,
                }
            })
            .collect();
        self.last_read = Read { candidates, ..read };
        let at = found[0].at;
        if lead {
            // as with 形: several letters a key, by the first candidate's
            let shown = match keys {
                AuxKeys::Letters => self.input[at..].to_vec(),
                _ => {
                    let letters: Vec<u8> = listed[0].letters.iter().copied().take(self.input.len() - at).collect();
                    u16s(&keys.shown(&letters))
                }
            };
            self.show_code(&found[0].decoded.graph, &listed[0].cand, at, &shown);
        }
        self.last_read.direct = Some(DirectRead { at, listed });
    }

    // the keys before [at] with those from it as the last character's code, None where they are none or fit nothing
    fn read_coded(&mut self, from: usize, at: usize, open: bool) -> Option<Coded> {
        let pressed = &self.recorder.pressed;
        // a syllable held as shown or taken off the bar over the code's keys reads them as pinyin
        let taken = |i| pressed.column(i) || pressed.pinned(i).is_some();
        if pressed.glided(at, self.input.len())
            || (at..self.input.len()).any(taken)
            || self.fixes.iter().any(|f| f.end > at)
        {
            return None;
        }
        let keys = &self.p.direct.as_ref()?.keys;
        let typed: Vec<Vec<u16>> = self.input[at..].iter().map(|&c| code_letters(keys, c)).collect::<Option<_>>()?;
        let table = self.direct_table()?;
        let (decoded, listed) = self.decode_direct(from, at, &table, &typed, open)?;
        listed.first()?;
        let all = decoded.sentences.iter().chain(&decoded.words);
        let score = all.filter(|c| self.fits_code(&decoded.graph, c, &table, &typed)).map(|c| c.score).next();
        Some(Coded { at, typed, decoded: Rc::new(decoded), listed, score: score.unwrap_or(NONE_READ) })
    }

    fn direct_table(&mut self) -> Option<Rc<AuxTable>> {
        let (d, p) = (self.direct.as_mut()?, self.p.direct.as_mut()?);
        d.table.get_or_insert_with(|| (p.table)()).clone()
    }

    // the keys before the code read whole, the last character with the code, and the first of them by the user's habits
    fn decode_direct(
        &mut self,
        from: usize,
        at: usize,
        table: &AuxTable,
        typed: &[Vec<u16>],
        open: bool,
    ) -> Option<(Decoded, Vec<Cand>)> {
        let touches = self.recorder.pressed.touches(from, at);
        let by_hand = self.recorder.pressed.by_hand(from, at);
        let grouped = self.keyed().is_some_and(|k| k.letters().is_grouped);
        let taps = if grouped { self.recorder.pressed.taps(from, at) } else { None };
        let pins = self.recorder.pressed.pins(from, at);
        let keys = Typed {
            taps: taps.as_deref(),
            touches: touches.as_deref(),
            by_hand: Some(&by_hand),
            pins: &pins,
            goes_on: true,
        };
        let graph = self.p.segmenter.segment(&self.input[from..at], &keys);
        if open && !ends_whole(&graph) {
            return None;
        }
        let which = if open { typed.len() - 1 } else { 0 };
        let (graph, free) = self.held_graph(graph);
        let (prev2, prev) = self.prev_pair();
        let after = self.ranked_after();
        let d = self.direct.as_mut().expect("asked for");
        let Reader { decoder: mut state, habit_order } = std::mem::take(&mut d.readers[which]);
        let fits = |c: u32| table.fits(c, typed);
        let p = &self.p;
        let user = self.user.as_ref().map(|u| &u.model);
        let cx = Ctx {
            data: p.data,
            index: p.index,
            user,
            recorder: &self.recorder,
            tone_allows: None,
            added: &*p.added_words,
            initials: p.segmenter.initials_alone(),
        };
        let habits = RefCell::new(habit_order);
        let (sentences, with, words, levels) = with_decoder_fitting(p, user, &mut state, Some(&fits), |d| {
            let decoding = d.decode(&graph, prev2, prev);
            let sentences: Vec<Cand> = decoding.sentences.into_iter().map(Rc::new).collect();
            let words: Vec<Cand> = decoding.words.into_iter().map(Rc::new).collect();
            let text = |w: i32| word_text(p.data, user, w);
            let mut ho = habits.borrow_mut();
            let (enforced, with) = ho.enforce(&cx, d, &graph, from, after.as_deref(), &sentences, &text);
            let first = sentences.first().or(words.first()).cloned();
            let read: Vec<Cand> = enforced.iter().chain(&words).cloned().collect();
            let levels = ho.levels(&cx, d, &graph, from, after.as_deref(), first.as_ref(), &read);
            (enforced, with, words, levels)
        });
        let habit_order = habits.into_inner();
        let fits = |c: &Cand| self.fits_code(&graph, c, table, typed);
        let first = sentences.iter().take(with).filter(|c| fits(c)).count();
        let sentences: Vec<Cand> = sentences.into_iter().filter(|c| fits(c)).collect();
        // none listed: nor of the user's own, put in with the levels
        let mut others = words.iter().chain(levels.iter().flat_map(|l| &l.injected));
        if sentences.is_empty() && !others.any(fits) {
            self.direct.as_mut().expect("asked for").readers[which] = Reader { decoder: state, habit_order };
            return None;
        }
        let before = self.text_before();
        let picker = self.p.direct.as_mut().and_then(|d| d.reranker.as_mut());
        let sentences = reranked(picker, &before, &[], sentences, first);
        let decoded = Decoded {
            graph: Rc::new(graph),
            free,
            sentences,
            words,
            more: false,
            with: first,
            levels: levels.into(),
            long: Rc::default(),
        };
        let listed = self.listed_direct(&habit_order, &decoded, table, typed);
        let d = self.direct.as_mut().expect("asked for");
        d.readers[which] = Reader { decoder: state, habit_order };
        Some((decoded, listed))
    }

    fn listed_direct(&self, habits: &HabitOrder, d: &Decoded, table: &AuxTable, typed: &[Vec<u16>]) -> Vec<Cand> {
        let user = self.model();
        let blocked = |c: &Cand| {
            c.words.len() > 1
                && user.is_some_and(|u| u.blocks_sentence(&u16s(&c.text), || self.entries(c, Some(&d.graph))))
        };
        let mut seen = std::collections::HashSet::new();
        let all: Vec<Cand> =
            d.sentences.iter().chain(&d.words).filter(|c| seen.insert(c.text.clone())).cloned().collect();
        let page = self.p.page_size;
        let ordered = habits.order(&self.ctx(), &d.graph, &all, &d.sentences, &d.levels, page);
        let mut out: Vec<Cand> = Vec::new();
        for c in &ordered.list {
            if out.len() == page {
                break;
            }
            if self.fits_code(&d.graph, c, table, typed) && !blocked(c) && out.iter().all(|x| x.text != c.text) {
                out.push(c.clone());
            }
        }
        let kept = |c: &Cand| ordered.tier(c).is_some_and(|t| t <= Tier::Mine);
        let coarse = CoarseCandidates { coarse: &self.p.coarse, data: self.p.data, index: self.p.index, user };
        let held = coarse.held(coarse.asked(&d.graph, &out, &kept), &out, page, &kept);
        // 往后排's word is past the page, and so are the coarse ones: none is put up front
        let demoted = |c: &Cand| {
            let code = self.demote_code(c, Some(&d.graph));
            self.demotion_of(c, Some(&d.graph), &code).is_some() && self.pinned_on(c, Some(&d.graph)).is_none()
        };
        out.retain(|c| !holds(&held, c) && !demoted(c));
        out
    }

    // whether [c] reads all the keys before the code, those since the last separator as whole syllables, its last
    // character having the code
    fn fits_code(&self, graph: &SyllableGraph, c: &Cand, table: &AuxTable, typed: &[Vec<u16>]) -> bool {
        if c.end != graph.end() || !table.fits(last_char(&c.text), typed) {
            return false;
        }
        let tail = graph.input.iter().rposition(|&c| c == SEPARATOR).map_or(0, |i| i + 1);
        let whole = |e: usize| graph.from(e) < tail || graph.kind(e) == Kind::Syllable;
        self.readings(c, graph).is_some_and(|r| r.iter().flat_map(|r| &r.edges).all(|&e| whole(e)))
    }

    // the code row as 形 shows it: `shuang pin ·f`
    fn show_code(&mut self, graph: &SyllableGraph, first: &Cand, at: usize, code: &[u16]) {
        let mut shown = self.preedit_of(graph, first, &mut Vec::new());
        shown.add(&[u16::from(b' '), AUX_SHOWN as u16], at, at, false);
        shown.add(code, at, self.input.len(), false);
        let mut preedit = self.picked_text();
        let picked = preedit.len();
        let marks = shown.marks.iter().map(|&(a, b)| ((a + picked) as i32, (b + picked) as i32)).collect();
        let (rest, mut places) = shown.places(picked, self.input.len());
        preedit.extend(rest);
        places.pieces = std::mem::take(&mut self.last_read.places.pieces);
        self.last_read.marks = marks;
        self.last_read.preedit = preedit;
        self.last_read.places = places;
    }

    /// What [c], a candidate of the last read, was read off: the aux reading's keys are those before its code.
    pub(super) fn decoded_for(&self, c: &Cand) -> Option<Rc<Decoded>> {
        let direct = self.last_read.direct.as_ref().and_then(|d| d.of(c));
        direct.map(|l| l.decoded.clone()).or_else(|| self.last_read.decoded.clone())
    }

    /// [c] picked where it is the aux reading's: as its pinyin alone would list it, so what is learned is of the
    /// pinyin.
    pub(super) fn pick_direct(&mut self, c: &Cand) -> Option<Snapshot> {
        let at = self.last_read.direct.as_ref()?.of(c)?.at;
        self.recorder.pressed.split_off(at);
        self.input.truncate(at);
        self.cursor = at;
        self.fix_log.clear();
        // read as it was listed: a syllable a key short at the end is one only where more follows
        self.direct_goes_on(true);
        self.read_plain();
        let place = |s: &Self| s.last_read.candidates.iter().position(|x| x.text == c.text && x.end == c.end);
        // a word is in the list however far down, a sentence may be only the code's
        while c.words.len() == 1 && place(self).is_none() && self.last_read.more_words() {
            self.read_until(self.last_read.candidates.len() + 1, false);
        }
        let index = place(self).unwrap_or_else(|| {
            self.last_read.candidates.push(c.clone());
            self.last_read.candidates.len() - 1
        });
        let picked = self.pick(index as i32);
        self.direct_goes_on(false);
        Some(picked)
    }

    fn direct_goes_on(&mut self, on: bool) {
        if let Some(d) = self.direct.as_mut() {
            d.goes_on = on;
        }
    }

    /// Reads without the aux reading.
    pub(super) fn read_plain(&mut self) {
        self.direct_plain(true);
        self.read();
        self.direct_plain(false);
    }

    fn direct_plain(&mut self, on: bool) {
        if let Some(d) = self.direct.as_mut() {
            d.plain = on;
        }
    }

    /// Reads without the aux reading, for a tap at [at] in the code row. Where the row then differs up to there, the
    /// place in the input the tap was on: another syllable may stand at [at], so the cursor alone goes there.
    pub(super) fn plain_place(&mut self, at: i32) -> Option<usize> {
        let code = self.last_read.direct.as_ref()?.at;
        let place = at.max(0) as usize;
        let to = self.last_read.places.input_at(place, self.read_from());
        // what is picked stands in both
        let on_picked = self.last_read.places.piece_at(place).is_some();
        let before = |s: &Self| {
            let end = s.last_read.places.preedit_at(code).min(s.last_read.preedit.len());
            lossy(&s.last_read.preedit[..end]).trim_end().to_owned()
        };
        let (row, was) = (self.last_read.preedit.clone(), before(self));
        self.read_plain();
        let on_code = place > was.encode_utf16().count();
        let same = on_picked || self.last_read.preedit == row || !on_code && before(self) == was;
        (!same).then_some(to)
    }

    /// The input is over.
    pub(super) fn end_direct(&mut self) {
        if let Some(d) = self.direct.as_mut() {
            d.table = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pinyin::NineKeyLetters;
    use crate::session::cand;

    fn at(input: &str) -> Option<usize> {
        codes_at(&u16s(input), 0, false).next()
    }

    #[test]
    fn where_syllables_have_no_fixed_length_the_last_key_and_the_last_two_may_be_a_code() {
        let at = |input: &str, from: usize| codes_at(&u16s(input), from, true).collect::<Vec<_>>();
        assert_eq!([at("", 0), at("a", 0), at("ab", 0)], [vec![], vec![], vec![1]]);
        assert_eq!([at("ping", 0), at("ping", 2), at("xi'an", 0)], [vec![3, 2], vec![3], vec![4]]);
    }

    #[test]
    fn the_last_key_is_a_code_after_whole_syllables_and_the_last_two_after_one_at_least() {
        assert_eq!([at(""), at("u"), at("uh"), at("uhp"), at("uhpb")], [None, None, None, Some(2), Some(2)]);
        assert_eq!([at("uhpbf"), at("uhpbfk"), at("uhpbfkd")], [Some(4), Some(4), Some(6)]);
    }

    #[test]
    fn keys_after_the_separator_alone_count() {
        assert_eq!([at("uhpb'f"), at("uhpb'fk"), at("u'pbf"), at("uhpb'")], [None, None, Some(4), None]);
        assert_eq!(codes_at(&u16s("uhpbf"), 2, false).next(), Some(4), "what is picked is left out");
        assert_eq!(codes_at(&u16s("uhpb"), 2, false).next(), None);
    }

    #[test]
    fn a_key_that_is_no_letter_is_no_code() {
        let of = |keys: &AuxKeys, c: char| code_letters(keys, c as u16).map(|l| lossy(&l));
        assert_eq!([';', 'P', 'f'].map(|c| of(&AuxKeys::Letters, c)), [None, None, Some("f".into())]);
        assert_eq!(of(&AuxKeys::Luan17, 'f'), Some("cf".into()));
        let sp = NineKeyLetters::nine_sp();
        let nine = AuxKeys::Nine(sp.clone());
        assert_eq!(code_letters(&nine, sp.key(u16::from(b'd'))).map(|l| lossy(&l)), Some("def".into()));
        assert_eq!([code_letters(&nine, sp.key(u16::from(b';'))), code_letters(&nine, u16::from(b'D'))], [None, None]);
    }

    fn plain(first: &str, decoded: bool) -> Plain<'_> {
        Plain { first, decoded, score: -10.0 }
    }

    #[test]
    fn one_letter_leads_where_the_characters_stay_or_it_reads_ten_times_better() {
        let p = plain("双拼法", true);
        assert!(leads(Some(&p), 1, "双拼", -30.0));
        assert!(!leads(Some(&p), 1, "双频", -9.5) && leads(Some(&p), 1, "双频", -9.0));
    }

    #[test]
    fn two_letters_lead_where_they_read_as_well() {
        let p = plain("双拼法", true);
        assert!(leads(Some(&p), 2, "双频", -10.0) && !leads(Some(&p), 2, "双拼", -10.1));
    }

    #[test]
    fn what_no_decoding_put_first_stays_first() {
        assert!(!leads(Some(&plain("双拼法", false)), 1, "双拼", 0.0));
        assert!(leads(None, 1, "双拼", -30.0));
    }

    #[test]
    fn it_takes_two_places_where_it_leads_and_else_the_second_alone() {
        let list = |t: &str| t.split(' ').map(|t| cand(t.into(), 4, 0.0, vec![0], vec![4])).collect::<Vec<_>>();
        let texts = |l: &[Cand]| l.iter().map(|c| c.text.clone()).collect::<Vec<_>>().join(" ");
        let (all, put) = merged(list("双频发 双频 双拼 双"), list("双拼 霜拼 爽拼 孀拼"), true);
        assert_eq!((texts(&all).as_str(), texts(&put).as_str()), ("双拼 霜拼 双频发 双频 双", "双拼 霜拼"));
        let (all, put) = merged(list("双频发 双频 双拼 双"), list("双拼 霜拼 爽拼"), false);
        assert_eq!((texts(&all).as_str(), texts(&put).as_str()), ("双频发 双拼 双频 双", "双拼"));
        let (all, _) = merged(list("双拼 双"), list("双拼 霜拼"), false);
        assert_eq!(texts(&all), "双拼 霜拼 双", "the first shown is no aux reading's");
        let (all, _) = merged(Vec::new(), list("双拼"), false);
        assert_eq!(texts(&all), "双拼");
    }
}
