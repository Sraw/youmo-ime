// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! An input method as its host sees it (`engine/session` of ime-core): [`Action`]s in, a [`Snapshot`] out, and
//! the pinyin session with the helpers it is made of. Time comes in as values ([`Clock`]), never read here.

pub mod aside_blocks;
pub mod coarse_candidates;
pub mod commit_journal;
pub mod commit_recorder;
pub mod demotions;
mod direct_aux;
#[cfg(feature = "golden")]
pub mod dump;
pub mod enforced;
pub mod field_journal;
pub mod habit_order;
pub mod long_placing;
mod marked;
pub mod nine_keys;
pub mod offer_rules;
pub mod pager;
mod pinyin_read;
pub(crate) mod pinyin_session;
pub mod prediction_order;
pub mod predictions;
pub mod preedit_places;
pub mod pressed_keys;
pub mod reading;
pub mod retype;
#[cfg(feature = "golden")]
pub mod script;
mod stood;
pub mod table_habit_order;
pub mod table_run;
pub mod table_run_words;

pub use commit_journal::CommitJournal;
pub use direct_aux::DirectParts;
pub use field_journal::FieldJournal;
pub use marked::SyllableShown;
pub use pager::Pager;
pub use pinyin_read::by_keys_read;
pub use pinyin_session::{
    DEFAULT_PAGE_SIZE, Keys, NINE_KEYS_SEPARATOR, NoParts, PinyinParts, PinyinSession, SharedExtensions, UserSide,
};
pub use pressed_keys::PressedKeys;
pub use retype::Retype;

pub use crate::handwriting::InkReading;
use crate::lattice::Candidate;
use crate::learn::Commit;
pub use crate::learn::control::learning_op::{BlockScope, Why};
use crate::phrase::{Now, Offered, TextVariables};
use crate::pinyin::Touch;
use crate::reading::WordReading;
use crate::text::Text;
use std::cell::{Cell, RefCell};
use std::hash::{Hash, Hasher};
use std::rc::Rc;

/// A candidate as the Kotlin sessions hold one: by identity, as `Candidate` has no equality of its own.
pub type Cand = Rc<Candidate>;

/// A [Cand] as a map key, by identity.
#[derive(Clone, Debug)]
pub struct ById(pub Cand);

impl PartialEq for ById {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for ById {}

impl Hash for ById {
    fn hash<H: Hasher>(&self, state: &mut H) {
        (Rc::as_ptr(&self.0) as usize).hash(state);
    }
}

/// Whether [list] holds [c] itself (`c in list` of candidates).
pub fn holds(list: &[Cand], c: &Cand) -> bool {
    list.iter().any(|x| Rc::ptr_eq(x, c))
}

/// `Candidate(...)` made anew.
pub fn cand(text: String, end: usize, score: f32, words: Vec<i32>, ends: Vec<usize>) -> Cand {
    Rc::new(Candidate { text, end, score, words, ends })
}

/// The clock a session reads (`uptime` and `now` of the Kotlin sessions), set by its owner: the parity scripts set
/// it so both engines see the same time.
#[derive(Debug, Default)]
pub struct Clock {
    /// `SystemClock.uptimeMillis()`.
    pub uptime: Cell<i64>,
    /// The wall clock for the phrases' variables: year, month, day, hour, minute, second.
    pub now: Cell<[i32; 6]>,
    /// What the built-in phrases beside a word (时间's 09:05) were last filled in as, by what from: there they are texts
    /// among emoji, so a pick finds here what to fill in anew.
    filled: RefCell<Vec<(String, String)>>,
}

impl Clock {
    pub fn shared() -> Rc<Clock> {
        Rc::new(Clock { uptime: Cell::new(0), now: Cell::new([2026, 1, 1, 0, 0, 0]), filled: RefCell::default() })
    }

    pub fn calendar(&self) -> Now {
        let [year, month, day, hour, minute, second] = self.now.get();
        Now::new(year, month, day, hour, minute, second)
    }

    /// [o]'s text, its variables text kept for [Self::template].
    pub fn fill(&self, o: Offered) -> String {
        if let Some(t) = o.phrase.template() {
            let mut filled = self.filled.borrow_mut();
            filled.retain(|(of, _)| of != t);
            filled.push((t.to_string(), o.text.clone()));
        }
        o.text
    }

    /// What [text], one that stands beside a word, was filled in from.
    pub fn template(&self, text: &str) -> Option<String> {
        self.filled.borrow().iter().find(|(_, t)| t == text).map(|(of, _)| of.clone())
    }

    /// [template] as it is now; None where it has nothing to say now (a lunar year past the table).
    pub fn typed(&self, template: &str) -> Option<String> {
        let now = self.calendar();
        (!TextVariables::lacks_value(template, &now)).then(|| TextVariables::expand(template, &now))
    }
}

/// `Session`: an input method engine as its host sees it.
pub trait Session {
    fn apply(&mut self, action: &Action) -> Snapshot;

    /// `reads`: whether [c] goes into the input now.
    fn reads(&self, c: u16) -> bool;

    /// `endsInput`.
    fn ends_input(&self, c: u16) -> bool {
        !self.reads(c)
    }

    /// Whether [c] commits the first shown and then starts the next input with itself (a table's 顶字).
    /// 笔画筛选 takes such a commit as the input's end (单 goes): a session committing part of an input mid-way would
    /// end 单 early.
    fn tops(&self, _c: u16) -> bool {
        false
    }

    fn takes_every_character(&self) -> bool {
        false
    }

    fn picks_by_digit(&self) -> bool {
        false
    }

    /// Whether [keys] more would all go into the input: a glide goes in whole or not at all.
    fn has_room(&self, _keys: usize) -> bool {
        true
    }

    fn learning(&self) -> bool;

    fn set_learning(&mut self, on: bool);

    /// Another field is come to, [wrote] what another input method wrote after this one's last commit.
    fn written_after(&mut self, _wrote: &[u16]) {}

    fn candidates(&mut self, from: i32, count: i32) -> Vec<Choice>;

    fn offers(&mut self, index: i32) -> Offers;

    fn why(&mut self, _index: i32) -> Option<Why> {
        None
    }

    fn reading_of(&mut self, _index: i32) -> Option<Vec<WordReading>> {
        None
    }

    /// [reading_of](Self::reading_of) as typed: also of a table's entry spelt in pinyin.
    fn typed_reading(&mut self, index: i32) -> Option<Vec<WordReading>> {
        self.reading_of(index)
    }

    fn looked_up(&mut self, _index: i32) -> Option<Text> {
        None
    }

    /// The variables text the candidate was filled in from: its text is what it said when it was listed, a pick types what
    /// it says then.
    fn template(&mut self, _index: i32) -> Option<String> {
        None
    }

    /// [text]'s [hint] over its characters, one each, where it is of aux codes: letters, never pinyin (`la`, `ou`).
    fn codes_over(&self, _text: &[u16], _hint: &[u16]) -> Vec<Text> {
        Vec::new()
    }

    /// 形 is lit ([on]) or no longer: while it is, the keys before it are no aux code of themselves (双拼直接接着打).
    /// What is typed as it is listed now, None where nothing changed.
    fn aux_by_key(&mut self, _on: bool) -> Option<Snapshot> {
        None
    }

    fn block_scope(&mut self, _index: i32) -> Option<BlockScope> {
        None
    }

    fn reread(&mut self) -> Option<Snapshot> {
        None
    }

    fn rereads(&self) -> bool {
        false
    }

    fn passed_on(&mut self) {}

    fn last_commit(&self) -> Option<Commit> {
        None
    }

    fn typed(&mut self, _text: &[u16]) {}

    /// The text before the cursor as the session has it: nothing without learning.
    fn before_cursor(&self) -> Text {
        Text::new()
    }

    /// The app typed the key passed on: [before], ending in it, is what the next words are ranked after. Nothing is
    /// learned with it.
    fn rank_after(&mut self, _before: &[u16]) {}

    /// How many picks of the start of what is typed stand before its rest; a Backspace that takes one back leaves
    /// fewer.
    fn picks_held(&self) -> usize {
        0
    }

    /// How many keys are typed and not put in yet, those of its picks too but not the one that starts a
    /// lookup: a Backspace may delete none, or two.
    fn keys_held(&self) -> usize {
        0
    }

    /// The pick gone back to, counted from 0, while a pick would take its place.
    fn piece_held(&self) -> Option<usize> {
        None
    }

    /// After a pick of the start, what filters the rest is dropped if it keeps no candidate of it; None where nothing
    /// is.
    fn unfilter_rest(&mut self) -> Option<Snapshot> {
        None
    }

    /// Whether the picks from now on put in for the user what is typed: the first of the list shown, then of lists not
    /// shown.
    fn unseen(&mut self, _on: bool) {}

    /// The [i]th of the list, which a filter kept: that one itself, though what is typed is put in for the user.
    fn pick_kept(&mut self, i: i32) -> Snapshot {
        self.apply(&Action::Pick(i))
    }

    /// [s] committed a word that was tapped, though its keys were typed for it: a space next is the user's own.
    fn tapped(&mut self, s: Snapshot) -> Snapshot {
        s
    }

    /// `handBack`: what is typed ended with nothing learned of what was not picked.
    fn hand_back(&mut self) -> HandedBack {
        let was = self.learning();
        self.set_learning(false);
        let keys = self.apply(&Action::CommitRaw).commit;
        self.set_learning(was);
        HandedBack { picked: Text::new(), record: None, keys }
    }
}

/// `Session.ERASED`: what the app typed for a Backspace it did itself.
pub const ERASED: u16 = 0x08;

/// `HandedBack`.
#[derive(Clone, Debug, PartialEq)]
pub struct HandedBack {
    pub picked: Text,
    pub record: Option<Commit>,
    pub keys: Text,
}

/// `Offer`: what a long press may offer, by its bit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Offer {
    Forget = 1,
    Pin = 2,
    Unpin = 4,
    Block = 8,
    DeletePhrase = 16,
    DeleteCommonWord = 32,
    /// 往后排, by [Action::Demote]; only on the first page.
    Demote = 64,
    /// 取消往后排, by [Action::Demote] off.
    Undemote = 128,
}

impl Offer {
    pub const ALL: [Offer; 8] = [
        Offer::Forget,
        Offer::Pin,
        Offer::Unpin,
        Offer::Block,
        Offer::DeletePhrase,
        Offer::DeleteCommonWord,
        Offer::Demote,
        Offer::Undemote,
    ];

    /// Kotlin's enum name.
    pub fn name(self) -> &'static str {
        match self {
            Offer::Forget => "FORGET",
            Offer::Pin => "PIN",
            Offer::Unpin => "UNPIN",
            Offer::Block => "BLOCK",
            Offer::DeletePhrase => "DELETE_PHRASE",
            Offer::DeleteCommonWord => "DELETE_COMMON_WORD",
            Offer::Demote => "DEMOTE",
            Offer::Undemote => "UNDEMOTE",
        }
    }
}

/// A `Set<Offer>`, as the bits the addon reads.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Offers(pub u32);

impl Offers {
    pub const NONE: Offers = Offers(0);

    pub fn of(offer: Offer) -> Offers {
        Offers(offer as u32)
    }

    pub fn add(&mut self, offer: Offer) {
        self.0 |= offer as u32;
    }

    pub fn has(self, offer: Offer) -> bool {
        self.0 & offer as u32 != 0
    }

    pub fn is_empty(self) -> bool {
        self.0 == 0
    }

    pub fn iter(self) -> impl Iterator<Item = Offer> {
        Offer::ALL.into_iter().filter(move |o| self.has(*o))
    }
}

/// `Choice`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Choice {
    pub text: Text,
    pub hint: Text,
    pub readings: Vec<Text>,
}

/// `glide.Glide`: a glide's path over its layout's keys, as data.
#[derive(Clone, Debug, PartialEq)]
pub struct GlidePath {
    pub path: Vec<f32>,
    pub keys: Vec<(u16, (f32, f32))>,
    pub shift: bool,
    pub caps_lock: bool,
}

/// `GlideReading`.
#[derive(Clone, Debug, PartialEq)]
pub struct GlideReading {
    pub keys: Text,
    pub word: Text,
    pub score: f32,
    pub pinyin: Text,
}

/// `Action`.
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    Key {
        char: u16,
        glided: bool,
        at: f32,
        touch: Option<Touch>,
        caps_lock: bool,
    },
    Backspace,
    Select(i32),
    Pick(i32),
    Forget(i32),
    Pin(i32),
    Unpin(i32),
    /// Puts the candidate at the index past the first page under its keys from now on, or ([on] false) back.
    Demote {
        index: i32,
        on: bool,
    },
    /// What a pick's or a long press's event carries: the candidate's text as the host showed it at the event's
    /// index; the engine acts where that text is now, or not at all. No session is given it.
    Shown(Text),
    Block(i32),
    NextPage,
    PreviousPage,
    Syllable {
        index: i32,
        of: i32,
    },
    Letter {
        letter: u16,
        again: bool,
        glided: bool,
    },
    NineKey {
        digit: u16,
        upper: bool,
        touch: Option<Touch>,
    },
    CommitRaw,
    Ink {
        piece: i32,
        reading: Option<InkReading>,
    },
    Glide {
        glide: Option<GlidePath>,
        readings: Option<Vec<GlideReading>>,
    },
    Stroke(u16),
    Cursor(i32),
    /// A tap on the preedit at a place: the cursor there, and the syllable it falls in listed ([Cursor](Self::Cursor)
    /// where syllables are not changed one at a time).
    Tap(i32),
    Step(i32),
    LookUp,
    Reset,
    DropPredictions,
    Context(Context),
}

/// `Action.Context`.
#[derive(Clone, Debug, PartialEq)]
pub struct Context {
    pub before: Text,
    pub cleared: bool,
    pub host: bool,
    pub started: bool,
    pub after: Option<Text>,
    pub selected: bool,
    pub offers: bool,
    pub said: bool,
    /// The end of [before] a session dropped had just written, whose space the next mark may take back; to a table, what
    /// another input method wrote after it.
    pub wrote: Text,
}

impl Context {
    /// `HOST_CHARS`.
    pub const HOST_CHARS: usize = 64;

    pub fn of(before: Text) -> Self {
        Context {
            before,
            cleared: false,
            host: false,
            started: false,
            after: None,
            selected: false,
            offers: true,
            said: false,
            wrote: Text::new(),
        }
    }
}

impl Action {
    /// `Syllable.ANY`.
    pub const ANY: i32 = -1;
    /// `Syllable.IDS`.
    pub const SYLLABLE_IDS: i32 = 97;
    /// `Syllable.MAX`.
    pub const SYLLABLE_MAX: usize = 64;
    /// `Shown.CHUNK`: how far past an index the host fetches candidates, as far as a moved text is looked for.
    pub const SHOWN_CHUNK: i32 = 32;

    /// `Action.Key(c)`.
    pub fn key(c: u16) -> Action {
        Action::Key { char: c, glided: false, at: f32::NAN, touch: None, caps_lock: false }
    }

    /// `Step.applyTo`.
    pub fn step_to(by: i32, cursor: usize, length: usize) -> usize {
        (cursor as i64 + by as i64).clamp(0, length as i64) as usize
    }
}

/// `Snapshot`: the engine's state after an action.
#[derive(Clone, Debug, PartialEq)]
pub struct Snapshot {
    pub commit: Text,
    pub preedit: Text,
    pub candidates: Vec<Text>,
    pub page: i32,
    pub has_previous_page: bool,
    pub has_next_page: bool,
    pub handled: bool,
    pub predicting: bool,
    pub hints: Vec<Text>,
    pub total: i32,
    pub first: i32,
    pub actionable: bool,
    pub labels: Text,
    pub syllables: Vec<Text>,
    pub syllables_id: i32,
    pub syllables_said: Vec<Text>,
    pub delete_before: i32,
    pub cursor: i32,
    pub looking_up: bool,
    pub readings: Vec<Vec<Text>>,
    pub picked: bool,
    pub space_picks: i32,
    pub space_marks: bool,
    pub space_picks_in: i64,
    /// Places of [preedit] read other than as typed (a key read as the one beside it, a misspelling), each
    /// `(first, last)`, drawn dimmer.
    pub preedit_marks: Vec<(i32, i32)>,
    /// The syllables of [preedit] a tap lists, each `(first, last)`, and which of them is listed now, -1 for none.
    pub preedit_syllables: Vec<(i32, i32)>,
    pub syllable_listed: i32,
    /// 展开候选's bar: lone characters only listed now, for the platforms to draw the bar as the engine has it.
    pub singles_only: bool,
    /// 辅助码: whether 形 would start an aux code now, and whether one is being typed.
    pub aux_code_offered: bool,
    pub aux_code_on: bool,
    /// What shows is written over the keys, not typed.
    pub inking: bool,
}

impl Snapshot {
    /// The constructor's required fields, the rest their defaults.
    pub fn new(
        commit: Text,
        preedit: Text,
        candidates: Vec<Text>,
        page: i32,
        has_previous_page: bool,
        has_next_page: bool,
        handled: bool,
        predicting: bool,
    ) -> Self {
        let total = candidates.len() as i32;
        Snapshot {
            commit,
            preedit,
            candidates,
            page,
            has_previous_page,
            has_next_page,
            handled,
            predicting,
            hints: Vec::new(),
            total,
            first: 0,
            actionable: false,
            labels: Text::new(),
            syllables: Vec::new(),
            syllables_id: 0,
            syllables_said: Vec::new(),
            delete_before: 0,
            cursor: -1,
            looking_up: false,
            readings: Vec::new(),
            picked: false,
            space_picks: -1,
            space_marks: false,
            preedit_syllables: Vec::new(),
            syllable_listed: -1,
            space_picks_in: 0,
            singles_only: false,
            aux_code_offered: false,
            aux_code_on: false,
            inking: false,
            preedit_marks: Vec::new(),
        }
    }
}
