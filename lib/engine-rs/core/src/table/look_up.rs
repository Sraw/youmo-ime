// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use crate::learn::Commit;
use crate::pinyin::NineKeyLetters;
use crate::reading::WordReading;
use crate::session::{Action, BlockScope, Choice, Context, Offer, Offers, Session, Snapshot, Why};
use crate::text::Text;

/// How a step of the lookup ended (`PinyinLookUp.Ends`): the table's to turn into a snapshot.
// a step is made and taken at once, never stored: no box for its snapshot
#[allow(clippy::large_enum_variant)]
pub enum Looked {
    /// Still looking up: what it shows.
    Shown(Snapshot),
    /// A word picked, with its record.
    Picked(Text, Option<Commit>),
    /// Text put in, then a key the app's.
    Passed(Text, Option<Commit>, u16),
    /// What was typed, raw, with the record of what was picked of it.
    Typed(Text, Option<Commit>),
    /// Left by a Reset or a context.
    Left(Action),
    /// Dropped, nothing put in.
    Dropped,
}

/// A session a lookup reads by.
pub trait LookUpSession: Session {
    /// `handBack`: what is typed ended with nothing learned of what was not picked.
    fn hand_back(&mut self) -> HandedBack;
}

/// `HandedBack`.
#[derive(Clone, Debug, PartialEq)]
pub struct HandedBack {
    pub picked: Text,
    pub record: Option<Commit>,
    pub keys: Text,
}

/// A table's pinyin lookup (反查): [pinyin] reads the keys, each candidate hinted with its
/// table code. Learned as full pinyin learns it; nothing is pinned or blocked here.
pub struct PinyinLookUp<'d> {
    pinyin: Box<dyn LookUpSession + 'd>,
    labels: Text,
    // the keys of several letters it is typed on
    letters: Option<NineKeyLetters>,
    pub on: bool,
    /// The key that started it, None where the 拼 key's letters did.
    pub key: Option<u16>,
    keys: Text,
    looked_up: Option<Snapshot>,
}

fn is_letter(c: u16) -> bool {
    (b'a' as u16..=b'z' as u16).contains(&c)
}

impl<'d> PinyinLookUp<'d> {
    pub fn new(pinyin: Box<dyn LookUpSession + 'd>, labels: Text, letters: Option<NineKeyLetters>) -> Self {
        PinyinLookUp { pinyin, labels, letters, on: false, key: None, keys: Text::new(), looked_up: None }
    }

    /// `start`: a lookup after [commit], learned after [context]; by [key], or with [first] looked up at once.
    pub fn start(
        &mut self,
        context: Context,
        commit: &[u16],
        key: Option<u16>,
        first: Option<Action>,
        code_of: &dyn Fn(&[u16]) -> Text,
    ) -> (Text, Looked) {
        self.on = true;
        self.key = key;
        self.pinyin.apply(&Action::Context(context));
        match first {
            None => (Text::new(), Looked::Shown(self.idle(commit))),
            Some(f) => (commit.to_vec(), self.type_key(&f, code_of)),
        }
    }

    /// `drop`: ends it, what was picked put in, the keys after handed back; nothing learned of them.
    pub fn drop_back(&mut self) -> HandedBack {
        let back = if self.keys.is_empty() {
            HandedBack { picked: Text::new(), record: None, keys: Text::new() }
        } else {
            self.pinyin.hand_back()
        };
        self.end();
        back
    }

    pub fn learning(&self) -> bool {
        self.pinyin.learning()
    }

    pub fn set_learning(&mut self, on: bool) {
        self.pinyin.set_learning(on);
    }

    /// `reads`.
    pub fn reads(&self, c: u16) -> bool {
        let on = |l: &NineKeyLetters| l.is_code(c) || l.separator == Some(c);
        is_letter(c) || c == b'\'' as u16 || self.letters.as_ref().is_some_and(on)
    }

    /// `apply`.
    pub fn apply(&mut self, action: &Action, code_of: &dyn Fn(&[u16]) -> Text) -> Looked {
        match action {
            Action::Key { char, .. } => {
                if self.reads(*char) {
                    self.type_key(action, code_of)
                } else {
                    self.pass_on(*char)
                }
            }
            Action::Backspace => self.backspace(code_of),
            Action::CommitRaw => {
                let (text, record) = self.typed();
                self.end();
                Looked::Typed(text, record)
            }
            Action::Reset | Action::Context(_) => {
                self.end();
                Looked::Left(action.clone())
            }
            Action::Pin(_) | Action::Unpin(_) | Action::Demote { .. } => Looked::Shown(self.shown_or_idle()),
            Action::Cursor(_) | Action::Tap(_) | Action::Step(_) => {
                if self.keys.is_empty() {
                    Looked::Shown(self.idle(&[]))
                } else {
                    // a table's pinyin is not changed a syllable at a time
                    let s = match action {
                        Action::Tap(at) => self.pinyin.apply(&Action::Cursor(*at)),
                        _ => self.pinyin.apply(action),
                    };
                    self.looked_of(s, code_of)
                }
            }
            // the key alone: nothing to pick, and space drops it
            Action::Select(_) if self.keys.is_empty() => {
                self.end();
                Looked::Dropped
            }
            _ => {
                let s = self.pinyin.apply(action);
                self.looked_of(s, code_of)
            }
        }
    }

    // [action] as the pinyin reads it: a letter on keys of several is one told, and nine keys part syllables by 1
    fn read(&self, action: &Action) -> Action {
        match (action, &self.letters) {
            (Action::Key { char, glided, .. }, Some(_)) if is_letter(*char) => {
                Action::Letter { letter: *char, again: false, glided: *glided }
            }
            (Action::Key { char, .. }, Some(l)) if *char == b'\'' as u16 => Action::key(l.separator.unwrap_or(*char)),
            _ => action.clone(),
        }
    }

    fn type_key(&mut self, action: &Action, code_of: &dyn Fn(&[u16]) -> Text) -> Looked {
        let s = self.pinyin.apply(&self.read(action));
        // a key it would not take (' first) is swallowed: the app must not get what the preedit does not show
        if !s.handled {
            return Looked::Shown(self.shown_or_idle());
        }
        // not one it took and put nothing in for, as a 分词 beside another
        if let Action::Key { char, .. } = action
            && self.pinyin.keys_held() > self.keys.len()
        {
            self.keys.push(*char);
        }
        self.looked_of(s, code_of)
    }

    fn pass_on(&mut self, c: u16) -> Looked {
        let mut text = Text::new();
        if !self.keys.is_empty() {
            // back in a word picked, the first shown is that word alone
            self.pinyin.apply(&Action::Step(i32::MAX));
            text = self.pinyin.apply(&Action::Select(0)).commit;
        }
        let mut record = if text.is_empty() { None } else { self.pinyin.last_commit() };
        if text.is_empty() {
            (text, record) = self.typed();
        }
        self.end();
        Looked::Passed(text, record, c)
    }

    fn backspace(&mut self, code_of: &dyn Fn(&[u16]) -> Text) -> Looked {
        let cursor = self.looked_up.as_ref().map(|s| s.cursor);
        if self.keys.is_empty() || (self.key.is_none() && self.keys.len() == 1 && cursor != Some(0)) {
            self.end();
            Looked::Dropped
        } else if cursor == Some(0) {
            Looked::Shown(self.shown_or_idle())
        } else {
            let s = self.pinyin.apply(&Action::Backspace);
            // none deleted where it only took a pick back
            self.keys.truncate(self.pinyin.keys_held());
            self.looked_of(s, code_of)
        }
    }

    // what was typed, raw: the key too, unless a word was picked
    fn typed(&mut self) -> (Text, Option<Commit>) {
        // with none, the last record is an earlier lookup's
        let picked = self.pinyin.picks_held() > 0;
        let raw = if self.keys.is_empty() { Text::new() } else { self.pinyin.apply(&Action::CommitRaw).commit };
        let keys_alone = raw.len() == self.keys.len() && raw.iter().all(|&c| is_letter(c) || c == b'\'' as u16);
        let text = match self.key {
            Some(k) if keys_alone => [&[k][..], &raw].concat(),
            _ => raw,
        };
        (text, self.pinyin.last_commit().filter(|_| picked))
    }

    fn looked_of(&mut self, s: Snapshot, code_of: &dyn Fn(&[u16]) -> Text) -> Looked {
        if !s.commit.is_empty() {
            self.end();
            return Looked::Picked(s.commit, self.pinyin.last_commit());
        }
        let preedit = if s.preedit.is_empty() { self.shown_keys() } else { s.preedit.clone() };
        let hints = s.candidates.iter().map(|c| code_of(c)).collect();
        // the lookup has the keys, whatever the pinyin session says of them
        let shown = Snapshot { preedit, handled: true, predicting: false, hints, looking_up: true, ..s };
        self.looked_up = Some(shown.clone());
        Looked::Shown(shown)
    }

    fn idle(&self, commit: &[u16]) -> Snapshot {
        let mut s = Snapshot::new(commit.to_vec(), self.shown_keys(), Vec::new(), 0, false, false, true, false);
        s.labels = self.labels.clone();
        s.looking_up = true;
        s
    }

    fn shown_or_idle(&self) -> Snapshot {
        self.looked_up.clone().unwrap_or_else(|| self.idle(&[]))
    }

    /// `shown`: what it shows, nothing put in.
    pub fn shown(&self) -> Snapshot {
        match &self.looked_up {
            Some(s) => Snapshot { commit: Text::new(), ..s.clone() },
            None => self.idle(&[]),
        }
    }

    fn shown_keys(&self) -> Text {
        let mut t: Text = self.key.into_iter().collect();
        t.extend_from_slice(&self.keys);
        t
    }

    fn end(&mut self) {
        // no 联想 after a lookup, and no context carried into the next one
        self.pinyin.apply(&Action::Reset);
        self.on = false;
        self.key = None;
        self.looked_up = None;
        self.keys.clear();
    }

    pub fn candidates(&mut self, from: i32, count: i32, code_of: &dyn Fn(&[u16]) -> Text) -> Vec<Choice> {
        self.pinyin
            .candidates(from, count)
            .into_iter()
            .map(|c| Choice { hint: code_of(&c.text), text: c.text, readings: Vec::new() })
            .collect()
    }

    /// `offers`: forget and block alone; the pin belongs to the table's code.
    pub fn offers(&mut self, index: i32) -> Offers {
        Offers(self.pinyin.offers(index).0 & (Offer::Forget as u32 | Offer::Block as u32))
    }

    pub fn why(&mut self, index: i32) -> Option<Why> {
        self.pinyin.why(index)
    }

    pub fn typed_reading(&mut self, index: i32) -> Option<Vec<WordReading>> {
        self.pinyin.typed_reading(index)
    }

    pub fn reading_of(&mut self, index: i32) -> Option<Vec<WordReading>> {
        self.pinyin.reading_of(index)
    }

    pub fn block_scope(&self) -> Option<BlockScope> {
        Some(BlockScope::Everywhere)
    }

    pub fn reread(&mut self, code_of: &dyn Fn(&[u16]) -> Text) -> Option<Snapshot> {
        let s = self.pinyin.reread()?;
        match self.looked_of(s, code_of) {
            Looked::Shown(s) => Some(s),
            _ => None,
        }
    }

    pub fn picks_held(&self) -> usize {
        self.pinyin.picks_held()
    }

    pub fn keys_held(&self) -> usize {
        self.pinyin.keys_held()
    }

    pub fn piece_held(&self) -> Option<usize> {
        self.pinyin.piece_held()
    }

    pub fn rereads(&self) -> bool {
        self.pinyin.rereads()
    }
}
