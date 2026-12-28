// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::Action;
use super::pressed_keys::{PressedKeys, Run};
use crate::data::{PinyinData, PinyinDictionary};
use crate::learn::Take;
use crate::pinyin::flags::{SWAP_IN, SWAP_OUT};
use crate::pinyin::{Keyed, Kind, Meant, NineKeyLetters, SEPARATOR, SyllableGraph, split, syllables};
use crate::text::{Text, u16s};
use crate::util::LinkedMap;
use crate::util::java_compare;
use std::cmp::Ordering;
use std::collections::HashMap;

// how far past the middle a tap must go to count against a letter (the other letter's centre)
const OBJECTION: f32 = 0.5;

static NONE: Meant = Meant::new();

/// What the bar's habit says: how often each syllable was taken for some digits.
pub type Bar<'a> = &'a dyn Fn(&[u16]) -> HashMap<Text, i32>;

// a syllable taken at [at] for keys [was], [put] in their place, a [separator] added after, where it stands; [then] the input after
#[derive(Clone, Debug)]
struct Taken {
    at: usize,
    was: Text,
    spelling: Text,
    put: Text,
    separator: Option<usize>,
    // that separator was the user's, deleted since: drawn as the space between two syllables
    unseen: bool,
    then: Text,
    runs: Vec<Run>,
    // the keys meant by those pressed for it, others where [fixed]
    keys: Text,
    fixed: bool,
    // its last key was after the next's, and put in order; no longer where an edit came beside it
    swapped: bool,
    // a key's letter rather than a syllable
    letter: bool,
    // edited within since: its letters are typed ones
    cut: bool,
}

impl Taken {
    fn end(&self) -> usize {
        self.at + self.put.len()
    }

    // past its own separator, where that stands right after it
    fn past(&self) -> usize {
        self.end() + usize::from(self.separator == Some(self.end()))
    }

    // whether its letters are in the input in place of its keys
    fn spelt(&self) -> bool {
        !self.letter && self.put == self.spelling && self.put != self.was
    }

    // whether it is still in [input] as it was taken, [pressed] for as a whole, with nothing taken over it
    fn stands(&self, input: &[u16], pressed: &PressedKeys) -> bool {
        let pinned = !self.letter && self.put == self.was;
        let whole = |r: &Run| {
            r.length == self.put.len() && r.column == self.letter && r.pin.as_ref() == pinned.then_some(&self.spelling)
        };
        !self.cut
            && input.get(self.at..self.end()) == Some(&self.put[..])
            && matches!(&pressed.runs(self.at, self.end())[..], [r] if whole(r))
    }
}

/// A reading given back: the [had] places at [at] are its [keys] keys again.
#[derive(Debug, PartialEq, Eq)]
pub struct Given {
    pub at: usize,
    pub had: usize,
    pub keys: usize,
    /// Its last key was pressed after the one that follows.
    pub swapped: bool,
}

// the keys a syllable offered stands for
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Pressed {
    presses: usize,
    // read other than as typed
    meant: Meant,
    // the last one is the next syllable's
    swapped: bool,
}

impl Pressed {
    fn plain(presses: usize) -> Self {
        Pressed { presses, ..Pressed::default() }
    }
}

/// `isLetter`: an offered key's letter, a capital, as no syllable or initial is spelt.
pub fn is_letter(offered: &[u16]) -> bool {
    offered.len() == 1 && (b'A' as u16..=b'Z' as u16).contains(&offered[0])
}

fn upper(c: u16) -> bool {
    (b'A' as u16..=b'Z' as u16).contains(&c)
}

/// `NineKeys`: the bar of syllables over grouped keys' input, syllables taken off it, 连按 letters, and Backspace
/// giving a take back. The Kotlin one holds the recorder's [PressedKeys] and the segmenter; here each call is handed
/// them.
#[derive(Clone, Debug)]
pub struct NineKeys {
    letters: NineKeyLetters,
    taken: Vec<Taken>,
    /// `oneSeparates`: whether 1 separates syllables.
    pub one_separates: bool,
    /// See [super::Snapshot::syllables].
    pub offered: Vec<Text>,
    offered_at: i64,
    offered_keys: Vec<Pressed>,
    /// See [super::Snapshot::syllables_id].
    pub id: i32,
    // by where it starts, and where it ends
    best: HashMap<usize, (i32, usize)>,
    weights: Option<std::rc::Rc<[f32]>>,
}

impl NineKeys {
    pub fn new(letters: &NineKeyLetters) -> Self {
        NineKeys {
            one_separates: letters.separator == Some(super::pinyin_session::NINE_KEYS_SEPARATOR),
            letters: letters.clone(),
            taken: Vec::new(),
            offered: Vec::new(),
            offered_at: -1,
            offered_keys: Vec::new(),
            id: 0,
            best: HashMap::new(),
            weights: None,
        }
    }

    pub fn clear(&mut self) {
        self.taken.clear();
        self.show(Vec::new(), -1, Vec::new());
    }

    // a different list gets a new id: a pick from the last is stale
    fn show(&mut self, syllables: Vec<Text>, at: i64, keys: Vec<Pressed>) {
        if syllables == self.offered && at == self.offered_at && keys == self.offered_keys {
            return;
        }
        self.offered = syllables;
        self.offered_at = at;
        self.offered_keys = keys;
        self.id = (self.id + 1) % Action::SYLLABLE_IDS;
    }

    /// `forgetBest`.
    pub fn forget_best(&mut self) {
        self.best.clear();
    }

    /// `note`: the best reading's [syllables] from [from], the [k]th ending at [ends][k].
    pub fn note(&mut self, from: usize, ends: &[usize], syllables: &[i32]) {
        for (k, &s) in syllables.iter().enumerate() {
            self.best.insert(if k == 0 { from } else { ends[k - 1] }, (s, ends[k]));
        }
    }

    /// `offer`: what the first digits after [from] may be per [graph]: the best reading's syllable, then longer
    /// first, of a length the most taken, then those no tap clearly contradicts, then commoner; then initials.
    pub fn offer(
        &mut self,
        input: &[u16],
        from: usize,
        graph: &SyllableGraph,
        pressed: &PressedKeys,
        keyed: &dyn Keyed,
        bar: Bar,
        data: &PinyinData,
        chosen: &[(usize, usize)],
    ) {
        // a letter taken off the bar is a fixed letter as 连按's is, but done with
        let free = |i: usize| {
            !pressed.column(i) && pressed.pinned(i).is_none() && !chosen.iter().any(|&(a, b)| (a..b).contains(&i))
        };
        let Some(key) = (from..input.len()).find(|&i| keyed.is_key(input[i]) && free(i)) else {
            return self.show(Vec::new(), -1, Vec::new());
        };
        // an initial taken that binds this key as its final (grouped 双拼): its syllables from the initial on
        let pinned = || {
            let initial =
                |at: &usize| pressed.pinned(*at).is_some_and(|r| r.length == 1) && binds(graph, from, *at, key);
            key.checked_sub(1).filter(|&at| at >= from).filter(initial)
        };
        let at = if keyed.pins() { pinned() } else { bound_from(input, from, key, graph) }.unwrap_or(key);
        let (first, end) = self.best.get(&at).copied().unwrap_or((-1, at));
        let mut found = syllables_at(graph, from, at);
        // the one shown goes with all its keys, which another reading of it would leave
        let mut shown = None;
        for e in graph.edges(at - from).filter(|&e| graph.to(e) == end - from) {
            if let Some(fix) = graph.fix(e, first).filter(|f| f & SWAP_IN == 0) {
                let presses = graph.edge_text(e).len();
                found.insert(first, presses);
                let meant = graph.meant(e, first).into_iter().map(|(p, k)| (from + p, k)).collect();
                shown = Some(Pressed { presses, meant, swapped: fix & SWAP_OUT != 0 });
            }
        }
        let keys = |s: i32, len: usize| match &shown {
            Some(p) if s == first => pressed.keys(at, at + len, &p.meant),
            _ => pressed.keys(at, at + len, &Meant::new()),
        };
        let mut bars: HashMap<Text, HashMap<Text, i32>> = HashMap::new();
        let mut taken: HashMap<i32, i32> = HashMap::new();
        for (&s, &len) in found.iter() {
            let b = bars.entry(keys(s, len)).or_insert_with_key(|k| bar(k));
            taken.insert(s, b.get(&u16s(syllables().spelling(s))).copied().unwrap_or(0));
        }
        let taps = if keyed.pins() { None } else { pressed.taps(at, input.len()) };
        let objections: HashMap<i32, bool> = match &taps {
            None => HashMap::new(),
            Some(t) => {
                let typed = |s: i32, len: usize| {
                    keyed.keys_shown(&input[at..at + len], s).unwrap_or_else(|| u16s(syllables().spelling(s)))
                };
                found.iter().map(|(&s, &len)| (s, self.objected(input, at, &typed(s, len), len, t))).collect()
            }
        };
        let weights = self.weights(data);
        let mut order: Vec<i32> = found.keys().copied().collect();
        // the bar's top matches the code line; of the rest a reading of more digits is never under a shorter one
        order.sort_by(|&a, &b| {
            (b == first)
                .cmp(&(a == first))
                .then(found.get(&b).cmp(&found.get(&a)))
                .then(taken[&b].cmp(&taken[&a]))
                .then(objections.get(&a).copied().unwrap_or(false).cmp(&objections.get(&b).copied().unwrap_or(false)))
                .then(java_compare(weights[b as usize], weights[a as usize]))
        });
        let initials: Vec<Text> =
            if at == key { keyed.initials_of(input[at]).iter().map(|i| u16s(i)).collect() } else { Vec::new() };
        let mut presses: HashMap<Text, usize> = HashMap::new();
        for (&s, &len) in found.iter() {
            presses.insert(u16s(syllables().spelling(s)), len);
        }
        // an initial taken as a key that alone reads a same-looking syllable (zhuyin ㄓ for zhi and zh): the initial
        // only
        let keyed_shown: Vec<Text> =
            initials.iter().filter(|i| keyed.key_of(i).is_some()).map(|i| keyed.shown_offered(i)).collect();
        let mut offered: Vec<Text> = order
            .iter()
            .map(|&s| u16s(syllables().spelling(s)))
            .filter(|s| !keyed_shown.contains(&keyed.shown_offered(s)))
            .collect();
        offered.extend(initials);
        // the key's own letters last, in capitals (a is 啊, A the letter): abd, ing typed a letter at a time
        let own: Vec<Text> = if at == key && !upper(input[key]) {
            self.letters
                .letters(input[key])
                .iter()
                .filter(|&&c| (b'a' as u16..=b'z' as u16).contains(&c))
                .map(|&c| vec![c - 32])
                .collect()
        } else {
            Vec::new()
        };
        offered.truncate(Action::SYLLABLE_MAX - own.len());
        offered.extend(own);
        let first = shown.map(|p| (u16s(syllables().spelling(first)), p));
        let keys = offered.iter().map(|s| match &first {
            Some((shown, p)) if s == shown => p.clone(),
            _ => Pressed::plain(presses.get(s).copied().unwrap_or(1)),
        });
        let keys = keys.collect();
        self.show(offered, at as i64, keys);
    }

    /// What the [length] places at [at] may be instead, all of them, per [graph] of their [keys], [meant] by those
    /// pressed: [first], what it reads as now if typed [whole], then the most [taken], then commoner; of one key its
    /// initials too.
    pub fn offer_for(
        &mut self,
        at: usize,
        length: usize,
        keys: &[u16],
        meant: &Meant,
        graph: &SyllableGraph,
        (first, whole): (i32, bool),
        taken: &HashMap<Text, i32>,
        keyed: &dyn Keyed,
        data: &PinyinData,
    ) {
        let weights = self.weights(data);
        let count = |s: i32| taken.get(&u16s(syllables().spelling(s))).copied().unwrap_or(0);
        let mut order: Vec<i32> = syllables_over(graph, keys.len());
        order.sort_by(|&a, &b| {
            (b == first)
                .cmp(&(a == first))
                .then(count(b).cmp(&count(a)))
                .then(java_compare(weights[b as usize], weights[a as usize]))
        });
        let mut offered: Vec<Text> = order.iter().map(|&s| u16s(syllables().spelling(s))).collect();
        let is_first = |s: &Text| first >= 0 && *s == u16s(syllables().spelling(first));
        if let [key] = keys {
            // 双拼's initial would take the next key as its final
            let alone = |i: &Text| keyed.keys_offered(i).is_none() && !keyed.pins();
            for i in keyed.initials_of(*key).iter().map(|i| u16s(i)).filter(alone) {
                if keyed.key_of(&i).is_some() {
                    let shown = keyed.shown_offered(&i);
                    // what it reads as now stays, though it shows as the initial does
                    if whole && offered.first().is_some_and(|s| is_first(s) && keyed.shown_offered(s) == shown) {
                        continue;
                    }
                    offered.retain(|s| keyed.shown_offered(s) != shown);
                }
                offered.push(i);
            }
        }
        offered.truncate(Action::SYLLABLE_MAX);
        let pressed = Pressed { presses: length, meant: meant.clone(), swapped: false };
        let keys = vec![pressed; offered.len()];
        self.show(offered, at as i64, keys);
    }

    /// Where the [index]th reading offered stands, and over how many places.
    pub fn offered_span(&self, index: i32) -> Option<(usize, usize)> {
        let length = self.offered_keys.get(usize::try_from(index).ok()?)?.presses;
        Some((usize::try_from(self.offered_at).ok()?, length))
    }

    /// The [index]th reading offered in place of the one at [at]..[end], taken before or not; where it ends.
    pub fn take_again(
        &mut self,
        input: &mut Text,
        index: i32,
        at: usize,
        end: usize,
        pressed: &mut PressedKeys,
        keyed: &dyn Keyed,
    ) -> usize {
        let length = input.len();
        let keys = pressed.keys(at, end, &Meant::new());
        if input[at..end] != keys {
            let was = |t: &Taken| !t.letter && t.at == at && input[at..end] == t.put;
            if let Some(i) = self.taken.iter().rposition(was) {
                // read again on the keys meant
                self.put_back(i, input, pressed, true);
            } else {
                input.splice(at..end, keys.iter().copied());
                pressed.replace(at, end, keys.len(), keys.clone(), 0);
            }
        }
        self.shift(end, input.len() as i64 - length as i64);
        if self.offered_keys.first().is_some_and(|k| k.presses != keys.len()) {
            self.offered_keys = vec![Pressed::plain(keys.len()); self.offered.len()];
        }
        let before = self.taken.len();
        let cursor = input.len();
        self.take(input, index, Action::ANY, cursor, pressed, keyed);
        at + if self.taken.len() > before { self.taken[before].put.len() } else { keys.len() }
    }

    // the [i]th taken no more, its keys in its place again: those pressed, or the ones [meant]
    fn put_back(&mut self, i: usize, input: &mut Text, pressed: &mut PressedKeys, meant: bool) -> Taken {
        let mut t = self.taken.remove(i);
        let (at, to) = (t.at, t.past());
        if meant && t.fixed {
            input.splice(at..to, t.keys.iter().copied());
            pressed.replace(at, to, t.keys.len(), t.keys.clone(), 0);
        } else {
            input.splice(at..to, t.was.iter().copied());
            pressed.put_back(at, to, std::mem::take(&mut t.runs));
        }
        t
    }

    /// The syllables taken from [from] on now stand [by] further.
    pub fn shift(&mut self, from: usize, by: i64) {
        let places = self.taken.iter_mut().flat_map(|t| std::iter::once(&mut t.at).chain(&mut t.separator));
        for p in places.filter(|p| **p >= from) {
            *p = (*p as i64 + by) as usize;
        }
    }

    /// [added] keys put in for the [removed] at [at]: the syllables taken after them, and their separators, move along.
    pub fn edited(&mut self, at: usize, removed: usize, added: usize) {
        let to = at + removed;
        let within = |t: &Taken| !t.cut && at < t.end() && to > t.at;
        let cut: Vec<_> = self.taken.iter().filter(|t| within(t)).map(|t| t.at..t.end()).collect();
        for t in &mut self.taken {
            t.cut |= cut.iter().any(|c| c.contains(&t.at));
            t.swapped &= at > t.past() || to < t.end();
            t.separator = t.separator.filter(|s| !(at..to).contains(s));
        }
        self.shift(to, added as i64 - removed as i64);
    }

    /// Put back in place of [now]: what it offers from here on is told apart from all [now] offered.
    pub fn told_after(&mut self, now: &NineKeys) {
        self.id = (now.id + 1) % Action::SYLLABLE_IDS;
    }

    // whether [spelling]'s keys (its letters as typed, 双拼's the scheme's) from [at] were tapped at or past
    // the other letter's centre
    fn objected(&self, input: &[u16], at: usize, spelling: &[u16], presses: usize, taps: &[f32]) -> bool {
        (0..spelling.len().min(presses)).any(|k| {
            let tap = taps.get(k).copied().unwrap_or(f32::NAN);
            let group: &[u16] = if at + k < input.len() { self.letters.letters(input[at + k]) } else { &[] };
            let mut j = group.iter().position(|&c| c == spelling[k]).map_or(-1, |j| j as i64);
            if j < 0 && spelling[k] == b'v' as u16 {
                j = group.iter().position(|&c| c == b'u' as u16).map_or(-1, |j| j as i64);
            }
            !tap.is_nan()
                && at + k < input.len()
                && self.letters.weighs(input[at + k])
                && j >= 0
                && self.letters.against(input[at + k], j as usize, tap) >= OBJECTION
        })
    }

    /// `take`: puts the [index]th offered syllable in place of its digits; the new cursor, or None.
    pub fn take(
        &mut self,
        input: &mut Text,
        index: i32,
        of: i32,
        cursor: usize,
        pressed: &mut PressedKeys,
        keyed: &dyn Keyed,
    ) -> Option<usize> {
        if of != Action::ANY && of != self.id {
            return None;
        }
        let spelling = self.offered.get(usize::try_from(index).ok()?)?.clone();
        let at = self.offered_at as usize;
        let Pressed { presses, meant, swapped } = self.offered_keys[index as usize].clone();
        let end = at + presses;
        if swapped {
            input.swap(end - 1, end);
            pressed.swap(end - 1);
        }
        let was: Text = input[at..end].to_vec();
        let length_before = input.len();
        let runs = pressed.runs(at, at + was.len());
        let keys = pressed.keys(at, end, if swapped { &NONE } else { &meant });
        let fixed = !swapped && !meant.is_empty();
        if is_letter(&spelling) {
            input[at] = keyed.letter_taken(spelling[0]);
            pressed.set_column(at, vec![spelling[0] + 32]);
            let then = input.clone();
            self.taken.push(Taken {
                at,
                was,
                put: vec![input[at]],
                spelling,
                separator: None,
                unseen: false,
                then,
                runs,
                keys,
                fixed,
                swapped,
                letter: true,
                cut: false,
            });
            return Some(cursor);
        }
        if keyed.pins() {
            pressed.pin(at, end, spelling.clone(), keys.clone());
            let then = input.clone();
            let put = was.clone();
            self.taken.push(Taken {
                at,
                put,
                was,
                spelling,
                separator: None,
                unseen: false,
                then,
                runs,
                keys,
                fixed,
                swapped,
                letter: false,
                cut: false,
            });
            return Some(if cursor < at { cursor } else { cursor.max(end) });
        }
        // an initial taken as a key goes on into the next, no separator (no syllable is spelt as an initial)
        let key = keyed.key_of(&spelling);
        let put: Text = key.map_or_else(|| spelling.clone(), |k| vec![k]);
        if put == was {
            return Some(cursor);
        }
        input.splice(at..at + was.len(), put.iter().copied());
        let end = at + put.len();
        let added = key.is_none() && (end == input.len() || input[end] != SEPARATOR);
        if added {
            input.insert(end, SEPARATOR);
        }
        pressed.replace(at, at + was.len(), put.len(), keys.clone(), usize::from(added));
        self.shift(at + was.len(), input.len() as i64 - length_before as i64);
        self.taken.push(Taken {
            at,
            was: was.clone(),
            spelling,
            put,
            separator: added.then_some(end),
            unseen: false,
            then: input.clone(),
            runs,
            keys,
            fixed,
            swapped,
            letter: false,
            cut: false,
        });
        Some(if cursor < at { cursor } else { cursor.max(at + was.len()) + input.len() - length_before })
    }

    /// `letter`: puts [c] in as a letter typed as itself at [cursor]; the new cursor, or None for no letter. With
    /// [again] (连按) after the same key, or a letter after [picked], it replaces that with the key's next letter.
    pub fn letter(
        &mut self,
        input: &mut Text,
        c: u16,
        again: bool,
        picked: usize,
        cursor: usize,
        glided: bool,
        pressed: &mut PressedKeys,
        keyed: &dyn Keyed,
    ) -> Option<usize> {
        if !(b'a' as u16..=b'z' as u16).contains(&c) {
            return None;
        }
        let upper = c - 32;
        let same = cursor >= 1 && {
            let last = cursor - 1;
            last >= picked && keyed.is_key(input[last]) && self.letters.same_key(input[last], c)
        };
        if again && same {
            input[cursor - 1] = upper;
            pressed.set(cursor - 1, vec![c], true);
            return Some(cursor);
        }
        // which of its keys was pressed is not told: the letter itself where it is on more than one
        let key = if again && self.letters.keys_of(c).len() == 1 { self.letters.key(c) } else { upper };
        pressed.insert(cursor, &[key], glided, f32::NAN, Some(input), Some(&self.letters), None);
        input.insert(cursor, key);
        Some(cursor + 1)
    }

    /// The reading or letter taken that ends at [cursor], or whose own separator does, back as the keys pressed for it;
    /// none that starts before [from]. At the input's end the last one taken goes first, wherever it is, if the input
    /// is as it left it; but right after a 分词 pressed, that one does.
    pub fn give_back(
        &mut self,
        input: &mut Text,
        from: usize,
        cursor: usize,
        pressed: &mut PressedKeys,
    ) -> Option<Given> {
        let ends = |t: &Taken| t.at >= from && (t.end() == cursor || t.past() == cursor);
        let i = self
            .last_left(input, cursor, pressed)
            .or_else(|| self.taken.iter().rposition(|t| ends(t) && t.stands(input, pressed)))?;
        let had = self.taken[i].past() - self.taken[i].at;
        let last = self.put_back(i, input, pressed, false);
        let (at, keys) = (last.at, last.was.len());
        // where a reading leaves its keys in place, the one it was taken instead of is under it
        let under = |t: &Taken| t.at == at && t.put == last.was;
        while let Some(i) = self.taken.iter().rposition(|t| under(t) && t.stands(input, pressed)) {
            self.put_back(i, input, pressed, false);
        }
        self.shift(at + had, keys as i64 - had as i64);
        let next = at + keys;
        let swapped = last.swapped && !self.taken.iter().any(|t| t.at == next);
        Some(Given { at, had, keys, swapped })
    }

    /// Where the last one taken starts, if it is what [`give_back`](Self::give_back) gives back first at the input's
    /// end.
    pub fn last_start(&mut self, input: &[u16], cursor: usize, pressed: &PressedKeys) -> Option<usize> {
        self.last_left(input, cursor, pressed).map(|i| self.taken[i].at)
    }

    // the last taken, where the input is as it left it and [cursor] at its end, not after a 分词 pressed
    fn last_left(&mut self, input: &[u16], cursor: usize, pressed: &PressedKeys) -> Option<usize> {
        if cursor < input.len() || input.ends_with(&[SEPARATOR]) && !self.added_at(input, input.len() - 1) {
            return None;
        }
        // an edit within its keys took it back already
        let gone = |t: &Taken| t.then == input && t.put == t.was && pressed.pinned(t.at).is_none();
        while self.taken.last().is_some_and(gone) {
            self.taken.pop();
        }
        // the input itself, not its length: a letter typed as itself replaces the last key in place
        let last = self.taken.last().filter(|t| t.then == input)?;
        // a syllable changed before it moved it, and the input is as then again by other keys
        let stands =
            input.get(last.at..last.end()) == Some(&last.put) && last.separator.is_none_or(|s| s == last.end());
        stands.then(|| self.taken.len() - 1)
    }

    /// `takes`: the syllables taken and kept, for their digits, under [layout]; a pin an edit took off [pressed] is
    /// not.
    pub fn takes(&self, layout: &[u16], pressed: &PressedKeys) -> Vec<Take> {
        // the pin that stands at each place, or that a later take there (a syllable over its initial) was made on
        let mut standing: HashMap<usize, Option<&Text>> = HashMap::new();
        let mut kept: Vec<&Taken> = Vec::new();
        for t in self.taken.iter().rev().filter(|t| !t.letter) {
            if t.put == t.was {
                let pin = standing.entry(t.at).or_insert_with(|| pressed.pinned(t.at).and_then(|r| r.pin.as_ref()));
                if *pin != Some(&t.spelling) {
                    continue;
                }
                *pin = t.runs.first().and_then(|r| r.pin.as_ref());
            }
            kept.push(t);
        }
        kept.into_iter()
            .rev()
            .map(|t| Take { layout: layout.to_vec(), digits: t.keys.clone(), syllable: t.spelling.clone() })
            .collect()
    }

    /// `addedAt`: whether the separator at [at] is one a syllable taken put after itself, not one typed; none of its
    /// own once the syllable is edited.
    pub fn added_at(&self, input: &[u16], at: usize) -> bool {
        self.taken.iter().any(|t| t.separator == Some(at) && input[..at].ends_with(&t.put))
    }

    /// `keepAdded`: the separator at [at] a syllable taken put after itself, kept as though typed (shown, and left
    /// when the syllable is given back); whether there was one.
    pub fn keep_added(&mut self, input: &[u16], at: usize) -> bool {
        let is = self.added_at(input, at);
        for t in self.taken.iter_mut().filter(|t| is && t.separator == Some(at)) {
            t.separator = None;
            t.unseen = false;
            // the key it changed places with is past the user's separator
            t.swapped = false;
        }
        is
    }

    // the syllable taken, as its letters, that ends at [at]
    fn ended(&self, input: &[u16], at: usize, pressed: &PressedKeys) -> Option<usize> {
        self.taken.iter().rposition(|t| t.spelt() && t.end() == at && t.stands(input, pressed))
    }

    /// Whether the letters of a syllable taken end at [at], and if so whether a separator of its own is there.
    pub fn ends_at(&self, input: &[u16], at: usize, pressed: &PressedKeys) -> Option<bool> {
        self.ended(input, at, pressed).map(|i| self.taken[i].separator == Some(at))
    }

    /// The separator at [at] that the user typed after a syllable taken, and deletes, is the syllable's own from here
    /// on: without one its letters would run into those of the next taken. Whether there is such a syllable.
    pub fn own_deleted(&mut self, input: &[u16], at: usize, pressed: &PressedKeys) -> bool {
        let taken = self.ended(input, at, pressed).map(|i| &mut self.taken[i]).filter(|t| t.separator != Some(at));
        let is = taken.is_some();
        if let Some(t) = taken {
            t.separator = Some(at);
            t.unseen = true;
        }
        is
    }

    /// Whether the separator at [at] is one the user deleted, left for the syllable before it.
    pub fn unseen_at(&self, at: usize) -> bool {
        self.taken.iter().any(|t| t.unseen && t.separator == Some(at))
    }

    /// `anyTaken`.
    pub fn any_taken(&self) -> bool {
        self.taken.iter().any(|t| !t.letter)
    }

    /// For tests: the syllables that stand as they were taken, in their order, each and whether no letter goes on from
    /// its own.
    pub fn standing(&self, input: &[u16], pressed: &PressedKeys) -> Vec<(String, bool)> {
        let mut all: Vec<_> = self.taken.iter().filter(|t| !t.letter && t.stands(input, pressed)).collect();
        all.sort_by_key(|t| t.at);
        let lower = b'a' as u16..=b'z' as u16;
        let ended = |t: &Taken| !t.spelt() || input.get(t.end()).is_none_or(|c| !lower.contains(c));
        all.into_iter().map(|t| (String::from_utf16_lossy(&t.spelling), ended(t))).collect()
    }

    /// Whether a syllable taken starts between [at] and [end].
    pub fn taken_in(&self, at: usize, end: usize) -> bool {
        self.taken.iter().any(|t| !t.letter && (at..end).contains(&t.at))
    }

    // each syllable's commonest character's score; for the order offered only
    fn weights(&mut self, data: &PinyinData) -> std::rc::Rc<[f32]> {
        if self.weights.is_none() {
            let d = &data.dictionary;
            let w = (0..syllables().count() as i32)
                .map(|s| {
                    let node = d.child(PinyinDictionary::ROOT, s);
                    if node < 0 {
                        return f32::NEG_INFINITY;
                    }
                    let mut best: Option<f32> = None;
                    for i in 0..d.word_count(node) {
                        let v = data.model.score1(d.word(node, i));
                        // maxOf: the first of the greatest by Float.compare
                        if best.is_none_or(|b| java_compare(v, b) == Ordering::Greater) {
                            best = Some(v);
                        }
                    }
                    best.unwrap_or(f32::NEG_INFINITY)
                })
                .collect();
            self.weights = Some(w);
        }
        self.weights.clone().expect("weights")
    }
}

// the start of taken letters before [key] and its separator if [graph] reads them with [key] as one syllable
fn bound_from(input: &[u16], from: usize, key: usize, graph: &SyllableGraph) -> Option<usize> {
    if key < from + 2 || input[key - 1] != SEPARATOR {
        return None;
    }
    let mut start = key - 1;
    while start > from && (b'a' as u16..=b'z' as u16).contains(&input[start - 1]) {
        start -= 1;
    }
    (start < key - 1 && binds(graph, from, start, key)).then_some(start)
}

// whether [graph] reads a syllable from [start] over [key]
fn binds(graph: &SyllableGraph, from: usize, start: usize, key: usize) -> bool {
    graph.edges(start - from).any(|e| graph.kind(e) == Kind::Syllable && graph.to(e) > key - from)
}

// the syllables [graph] reads over all of its [length] keys
fn syllables_over(graph: &SyllableGraph, length: usize) -> Vec<i32> {
    syllables_at(graph, 0, 0).iter().filter(|&(_, &n)| n == length).map(|(&s, _)| s).collect()
}

/// Of the syllables [graph] reads over all of its [length] keys, the one [shown] stands for: itself, or where it is read
/// by a fuzzy sound alone the one of [own] typed; -1 for none.
pub fn own_reading(graph: &SyllableGraph, length: usize, shown: i32, own: &[i32]) -> i32 {
    let all = syllables_over(graph, length);
    if all.contains(&shown) { shown } else { all.into_iter().find(|s| own.contains(s)).unwrap_or(-1) }
}

// syllables [graph] reads at [at], each to its most presses, in read order
fn syllables_at(graph: &SyllableGraph, from: usize, at: usize) -> LinkedMap<i32, usize> {
    let mut found: LinkedMap<i32, usize> = LinkedMap::new();
    for e in graph.edges(at - from) {
        if graph.kind(e) != Kind::Syllable {
            continue;
        }
        let m = graph.matches(e);
        let length = graph.edge_text(e).len();
        // 嗯 as m, n, ng: the letters stand for those, as initials
        for i in 0..m.len() {
            let s = m.syllables[i];
            if m.flags[i] != 0 || split(syllables().spelling(s)).is_none() {
                continue;
            }
            let had = found.get(&s).copied();
            found.insert(s, had.map_or(length, |h| h.max(length)));
        }
    }
    found
}
