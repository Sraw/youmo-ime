// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The plain input method under the wrapping sessions' parity dumps (ime-eval's `StandInSession`), and the
//! questions every such dump answers (`SessionQuestions`): the wrappers are held to the Kotlin ones alone.

use crate::data::PinyinData;
use crate::learn::{LearnRecord, records};
use crate::pinyin::syllables;
use crate::session::script::{esc, unesc};
use crate::session::{Action, BlockScope, Choice, Offer, Offers, Session, Snapshot, dump};
use crate::table::TableDictionary;
use crate::text::{Text, u16s};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

/// What the stand-in and the hooks were told, as the dumps' `e` lines.
pub type Events = Rc<RefCell<Vec<String>>>;

/// A pick learned: the input, the text, its reading and the first candidate then.
pub type Learned<'d> = Box<dyn FnMut(&[u16], &[u16], &[u16], &[u16]) + 'd>;

/// The words for an input: each text and its reading.
pub type Words<'d> = Box<dyn Fn(&[u16]) -> Vec<(Text, Text)> + 'd>;

/// `StandInSession.spelled`'s map: each spelling's texts and readings.
pub type Spelled = HashMap<Text, Vec<(Text, Text)>>;

/// `StandInSession.Options`.
#[derive(Clone, Debug)]
pub struct Options {
    pub page: i32,
    pub hints: bool,
    pub labels: bool,
    pub unknown_total: bool,
    pub predict: Vec<Text>,
}

impl Default for Options {
    fn default() -> Self {
        Options { page: 5, hints: false, labels: false, unknown_total: false, predict: Vec::new() }
    }
}

/// `StandInSession`: letters and `'` typed, its candidates the words [words] gives the input, space and the keys it
/// does not read picking the first.
pub struct StandInSession<'d> {
    words: Words<'d>,
    options: Options,
    events: Events,
    learned: Learned<'d>,
    input: Text,
    page: i32,
    predicting: bool,
    learning: bool,
}

const APOSTROPHE: u16 = b'\'' as u16;

impl<'d> StandInSession<'d> {
    pub fn new(words: Words<'d>, options: Options, events: Events, learned: Learned<'d>) -> Self {
        StandInSession {
            words,
            options,
            events,
            learned,
            input: Text::new(),
            page: 0,
            predicting: false,
            learning: true,
        }
    }

    fn event(&self, e: String) {
        self.events.borrow_mut().push(e);
    }

    fn shown(&self) -> Vec<(Text, Text)> {
        if self.predicting {
            self.options.predict.iter().map(|p| (p.clone(), Text::new())).collect()
        } else if self.input.is_empty() {
            Vec::new()
        } else {
            (self.words)(&self.input)
        }
    }

    fn cleared(&mut self) -> Snapshot {
        self.input.clear();
        self.predicting = false;
        self.page = 0;
        self.snapshot(Text::new(), true)
    }

    fn type_char(&mut self, c: u16) -> Snapshot {
        self.predicting = false;
        self.input.push(c);
        self.page = 0;
        self.snapshot(Text::new(), true)
    }

    fn key(&mut self, c: u16) -> Snapshot {
        if self.reads(c) {
            self.type_char(c)
        } else if self.input.is_empty() {
            self.snapshot(Text::new(), false)
        } else if c == b' ' as u16 {
            self.pick(0)
        } else {
            let mut s = self.pick(0);
            s.commit.push(c);
            s
        }
    }

    fn pick(&mut self, index: i32) -> Snapshot {
        let all = self.shown();
        let Some((text, reading)) = usize::try_from(index).ok().and_then(|i| all.get(i)).cloned() else {
            return self.snapshot(Text::new(), true);
        };
        if self.predicting {
            self.event(format!("predicted\t{}", esc(&text)));
        } else {
            self.event(format!("picked\t{}\t{}", esc(&self.input), esc(&text)));
            if self.learning {
                (self.learned)(&self.input, &text, &reading, &all[0].0);
            }
            self.input.clear();
        }
        self.page = 0;
        self.predicting = !self.options.predict.is_empty();
        self.snapshot(text, true)
    }

    fn said(&mut self, what: &str, index: i32) -> Snapshot {
        if let Some((text, _)) = usize::try_from(index).ok().and_then(|i| self.shown().get(i).cloned()) {
            self.event(format!("{what}\t{}", esc(&text)));
        }
        self.snapshot(Text::new(), true)
    }

    fn snapshot(&self, commit: Text, handled: bool) -> Snapshot {
        let all = self.shown();
        let size = all.len() as i32;
        let from = (self.page * self.options.page).min(size);
        let to = size.min(from + self.options.page);
        let on: Vec<Text> = all[from as usize..to as usize].iter().map(|(t, _)| t.clone()).collect();
        let mut s = Snapshot::new(
            commit,
            self.input.clone(),
            on.clone(),
            self.page,
            self.page > 0,
            (self.page + 1) * self.options.page < size,
            handled,
            self.predicting && !all.is_empty(),
        );
        if self.options.hints {
            s.hints = on.iter().map(|t| hinted(t)).collect();
        }
        s.total = if self.options.unknown_total { -1 } else { size };
        s.first = from;
        if self.options.labels {
            s.labels = u16s("1234567890")[..on.len()].to_vec();
        }
        s
    }

    fn in_range(&self, index: i32) -> bool {
        index >= 0 && (index as usize) < self.shown().len()
    }
}

fn hinted(t: &[u16]) -> Text {
    let mut h = u16s("h");
    h.extend_from_slice(t);
    h
}

impl Session for StandInSession<'_> {
    fn apply(&mut self, action: &Action) -> Snapshot {
        match action {
            Action::Key { char, .. } => self.key(*char),
            Action::Letter { letter, .. } => self.type_char(*letter),
            Action::Backspace => {
                if self.input.is_empty() {
                    self.predicting = false;
                    self.snapshot(Text::new(), false)
                } else {
                    self.input.pop();
                    self.page = 0;
                    self.snapshot(Text::new(), true)
                }
            }
            Action::Select(i) => self.pick(self.page * self.options.page + i),
            Action::Pick(i) => self.pick(*i),
            Action::Forget(i) => self.said("forget", *i),
            Action::Pin(i) => self.said("pin", *i),
            Action::Unpin(i) => self.said("unpin", *i),
            Action::Block(i) => self.said("block", *i),
            Action::NextPage => {
                if (self.page + 1) * self.options.page < self.shown().len() as i32 {
                    self.page += 1;
                }
                self.snapshot(Text::new(), true)
            }
            Action::PreviousPage => {
                if self.page > 0 {
                    self.page -= 1;
                }
                self.snapshot(Text::new(), true)
            }
            Action::CommitRaw => {
                let raw = std::mem::take(&mut self.input);
                self.predicting = false;
                self.page = 0;
                let handled = !raw.is_empty();
                self.snapshot(raw, handled)
            }
            Action::Context(c) => {
                self.event(format!("context\t{}", esc(&c.before)));
                self.cleared()
            }
            Action::Reset => self.cleared(),
            Action::DropPredictions => {
                self.predicting = false;
                self.snapshot(Text::new(), true)
            }
            _ => self.snapshot(Text::new(), false),
        }
    }

    fn reads(&self, c: u16) -> bool {
        (b'a' as u16..=b'z' as u16).contains(&c) || c == APOSTROPHE
    }

    fn learning(&self) -> bool {
        self.learning
    }

    fn set_learning(&mut self, on: bool) {
        self.learning = on;
    }

    fn candidates(&mut self, from: i32, count: i32) -> Vec<Choice> {
        let all = self.shown();
        let to = (all.len() as i32).min(from.saturating_add(count));
        if from >= to {
            return Vec::new();
        }
        all[from as usize..to as usize]
            .iter()
            .map(|(t, _)| Choice {
                text: t.clone(),
                hint: if self.options.hints { hinted(t) } else { Text::new() },
                readings: Vec::new(),
            })
            .collect()
    }

    fn offers(&mut self, index: i32) -> Offers {
        if !self.in_range(index) {
            return Offers::NONE;
        }
        let mut o = Offers::of(Offer::Forget);
        o.add(Offer::Pin);
        o.add(Offer::Block);
        o
    }

    fn looked_up(&mut self, index: i32) -> Option<Text> {
        usize::try_from(index).ok().and_then(|i| self.shown().get(i).map(|(t, _)| t.clone()))
    }

    fn block_scope(&mut self, index: i32) -> Option<BlockScope> {
        self.in_range(index).then_some(BlockScope::Everywhere)
    }

    fn reread(&mut self) -> Option<Snapshot> {
        Some(self.snapshot(Text::new(), true))
    }

    fn rereads(&self) -> bool {
        true
    }

    fn passed_on(&mut self) {
        self.event("passedon".into());
    }

    fn typed(&mut self, text: &[u16]) {
        self.event(format!("typed\t{}", esc(text)));
    }
}

/// `StandInSession.spelled`: every dictionary word by its syllables' spellings run together, the text and its
/// syllables, in trie order.
pub fn spelled(data: &PinyinData) -> Spelled {
    let mut out = Spelled::new();
    let mut path = Vec::new();
    walk(data, 0, &mut path, &mut out);
    out
}

fn walk(data: &PinyinData, node: i32, path: &mut Vec<i32>, out: &mut Spelled) {
    let d = &data.dictionary;
    if !path.is_empty() {
        let spelt: Vec<&str> = path.iter().map(|&y| syllables().spelling(y)).collect();
        let key = u16s(&spelt.concat());
        let reading = u16s(&spelt.join(" "));
        for k in 0..d.word_count(node) {
            let word = data.vocabulary.utf16(d.word(node, k) as usize);
            out.entry(key.clone()).or_default().push((word, reading.clone()));
        }
    }
    let first = d.first_child(node);
    for child in first..first + d.child_count(node) {
        path.push(d.syllable(child));
        walk(data, child, path, out);
        path.pop();
    }
}

/// `StandInSession.coded`: a table's entries coded [code] exactly, in table order.
pub fn coded(table: &TableDictionary, code: &[u16]) -> Vec<(Text, Text)> {
    table.prefix_range(code).filter(|&i| table.code(i) == code).map(|i| (table.text(i), Text::new())).collect()
}

fn b(v: bool) -> String {
    (if v { "1" } else { "0" }).into()
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// A `Q` line.
pub fn q(out: &mut String, fields: &[String]) {
    out.push('Q');
    for f in fields {
        out.push('\t');
        out.push_str(f);
    }
    out.push('\n');
}

/// `SessionQuestions.ask`: [f]'s question of [s], answered as the session dump answers it; false for none of these.
pub fn ask<S: Session + ?Sized>(s: &mut S, f: &[&str], out: &mut String) -> bool {
    let int = |k: usize| -> i32 { f[k].parse().expect("a number") };
    match f[0] {
        "?cand" => {
            for c in s.candidates(int(1), int(2)) {
                let readings: Vec<String> = c.readings.iter().map(|r| esc(r)).collect();
                q(out, &[esc(&c.text), esc(&c.hint), readings.join(",")]);
            }
        }
        "?offers" => {
            let names: Vec<&str> = s.offers(int(1)).iter().map(|o| o.name()).collect();
            q(out, &[names.join(",")]);
        }
        "?why" => match s.why(int(1)) {
            None => q(out, &["-".into()]),
            Some(w) => q(
                out,
                &[
                    w.tier.map_or("-", |t| t.name()).into(),
                    w.uses.to_string(),
                    w.code.as_ref().map_or("-".into(), |c| esc(&c.kind)),
                    w.code.as_ref().map_or("-".into(), |c| esc(&c.keys)),
                    esc(&w.whole),
                    b(w.remembered),
                    b(w.long),
                ],
            ),
        },
        "?reading" => match s.reading_of(int(1)) {
            None => q(out, &["-".into()]),
            Some(r) => {
                let words: Vec<String> = r
                    .iter()
                    .map(|w| {
                        let spelt: Vec<&str> = w.syllables.iter().map(|&y| syllables().spelling(y)).collect();
                        format!("{}:{}:{}", esc(&u16s(&w.text)), w.word, spelt.join(" "))
                    })
                    .collect();
                q(out, &[words.join("\t")]);
            }
        },
        "?lookedup" => {
            let l = s.looked_up(int(1));
            q(out, &[l.map_or("-".into(), |t| esc(&t))]);
        }
        "?scope" => {
            let scope = s.block_scope(int(1)).map(|b| match b {
                BlockScope::Everywhere => "EVERYWHERE",
                BlockScope::UnderCode => "UNDER_CODE",
            });
            q(out, &[scope.unwrap_or("-").into()]);
        }
        "?last" => {
            let last = s.last_commit().map(|c| hex(&records::encode(&LearnRecord::Commit(c))));
            q(out, &[last.unwrap_or_else(|| "-".into())]);
        }
        "?reread" => match s.reread() {
            None => q(out, &["-".into()]),
            Some(snapshot) => dump::write(&snapshot, out),
        },
        "?handback" => {
            let h = s.hand_back();
            let record = h.record.map(|c| hex(&records::encode(&LearnRecord::Commit(c))));
            q(out, &[esc(&h.picked), esc(&h.keys), record.unwrap_or_else(|| "-".into())]);
        }
        "?passedon" => s.passed_on(),
        "?reads" => q(out, &[b(s.reads(unesc(f[1])[0]))]),
        "?ends" => q(out, &[b(s.ends_input(unesc(f[1])[0]))]),
        "?typed" => s.typed(&unesc(f.get(1).copied().unwrap_or(""))),
        "?props" => {
            let props = [s.takes_every_character(), s.picks_by_digit(), s.rereads(), s.learning()];
            q(out, &props.map(b));
        }
        _ => return false,
    }
    true
}
