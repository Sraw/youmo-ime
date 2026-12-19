//! A held candidate's menu, the keyboard's notice, its floating rows and its sizes for Android (the board crate's
//! `candidate_menu`, `card_nav`, `notice`, `word_offer`, `notice_place`, `code_row`, `keyboard_sizes`, `finger_menu`),
//! through [crate::policy_door]; nothing calls back.

use jni_sys::{JNIEnv, jclass, jdoubleArray, jint, jsize};
use youmo_board::candidate_menu::{self, Act, Line, Phrase, Said};
use youmo_board::card_nav::{self, CardNav, Focus, Head, Shows};
use youmo_board::code_row;
use youmo_board::finger_menu::{InputMethodMenu, MenuRow};
use youmo_board::im_keyboards::Layout;
use youmo_board::keyboard_sizes::{self as sizes, KeyboardSizes, Room, Setting};
use youmo_board::notice::{ChipTyping, Cover, NoticeState};
use youmo_board::notice_place::{self as place, Chip, Docked, Frame, Place, Slide};
use youmo_board::word_offer::{WordOfferGate, readable};
use youmo_engine::learn::control::learning_op::{BlockScope, Menu, MenuItem, OnCandidate, Why, WordKind};
use youmo_engine::learn::control::{LearningOp, LearningResult};
use youmo_engine::learn::habit_ranker::Tier;
use youmo_engine::learn::record::Code;
use youmo_engine::session::{OfferedWord, WordOffer};
use youmo_scene::theme::model::KeyboardSizes as ThemeSizes;
use youmo_scene::theme::values::Twin;

use crate::floating_door;
use crate::panel_door;
use crate::policy_door::{In, Out};
use crate::touch_door::guarded;

/// RustCandidateMenu's and RustNotice's ops.
pub(crate) fn answer(op: jint, i: &mut In) -> Out {
    let o = Out::default();
    match op {
        60 | 61 => {
            let (menu, index, text, paged) = (i.menu(), i.number() as i32, i.units().unwrap_or_default(), i.flag());
            if op == 61 {
                return o.act(candidate_menu::forget(&menu, index, &text, paged).as_ref());
            }
            match candidate_menu::lines(&menu, index, &text, paged) {
                Some(lines) => o.lines(&lines),
                None => o.maybe(None),
            }
        }
        62 => o.lines(&candidate_menu::phrase_lines(i.flag())),
        63 => {
            let (offset, cursor, aux) = (i.number() as usize, i.number(), i.number() as usize);
            let preedit = i.units().unwrap_or_default();
            o.number(code_row::tap_at(offset, usize::try_from(cursor).ok(), aux, &preedit) as i32)
        }
        // 64 is the menu's, below
        65 => {
            let (code, cursor) = (i.units().unwrap_or_default(), i.number() as usize);
            let (before, after) = code_row::magnified(&code, cursor);
            o.text(&before).text(&after)
        }
        _ => {
            let (current, fit) = (i.text(), i.number());
            let enabled = i.many(In::text);
            let menu =
                InputMethodMenu::of(&enabled, &current, usize::try_from(fit).unwrap_or(0)).toward(i.maybe().as_deref());
            let o = o.number(menu.start as i32).number(menu.current.map_or(-1, |c| c as i32));
            o.all(&menu.methods, |o, m| o.text(m))
        }
    }
}

impl In<'_> {
    fn menu(&mut self) -> LearningResult {
        use MenuItem::*;
        let text = self.units().unwrap_or_default();
        let kinds = [WordKind::Dictionary, WordKind::Mine, WordKind::Added, WordKind::Imported];
        let kind = kinds[self.number() as usize];
        let all =
            [Delete, Block, Pin, Unpin, Demote, Undemote, DeletePhrase, DeleteCommonWord, NoPredict, MenuItem::Why];
        let items = self.many(|i| all[i.number() as usize]);
        let scope = if self.flag() { BlockScope::UnderCode } else { BlockScope::Everywhere };
        let why = self.flag().then(|| self.why());
        LearningResult::Menu(Menu { text, kind, items, why, scope })
    }

    fn why(&mut self) -> Why {
        use Tier::*;
        let tiers = [Pinned, FirstHere, Across, Alone, Used, Floored, Lifted, Mine, Dictionary, Imported];
        Why {
            tier: usize::try_from(self.number()).ok().map(|t| tiers[t]),
            uses: self.number() as i32,
            // its keys are not asked for
            code: self.units().map(|kind| Code::new(kind, vec![])),
            whole: self.units().unwrap_or_default(),
            remembered: self.flag(),
            long: self.flag(),
            demoted: self.flag(),
        }
    }
}

impl Out {
    fn said(self, s: &Said) -> Self {
        let count = s.count.map(|c| c.to_string());
        self.text(s.key).units(s.text.as_deref()).units(s.im.as_deref()).maybe(count.as_deref())
    }

    fn act(self, act: Option<&Act>) -> Self {
        match act {
            None => self.number(0),
            Some(Act::Learn(op, done)) => self.number(1).op(op).said(done),
            Some(Act::Report(op, done)) => self.number(2).op(op).said(done),
            Some(Act::Phrase(p)) => self.number(match p {
                Phrase::Commit => 3,
                Phrase::Copy => 4,
                Phrase::Edit => 5,
                Phrase::Delete => 6,
                Phrase::Restore => 7,
            }),
        }
    }

    fn op(self, op: &LearningOp) -> Self {
        let (paged, OnCandidate { act, index, text }) = match op {
            LearningOp::OnPage(on) => (true, on),
            LearningOp::OnCandidate(on) => (false, on),
            _ => unreachable!("a candidate's menu acts on it"),
        };
        self.flag(paged).number(*act as i32).number(*index).units(Some(text))
    }

    fn lines(self, lines: &[Line]) -> Self {
        self.number(lines.len() as i32).all(lines, |o, line| {
            let o = o.said(&line.label).flag(line.enabled).act(line.act.as_ref()).flag(line.then.is_some());
            match &line.then {
                Some(then) => o.lines(then),
                None => o,
            }
        })
    }
}

/// What RustNotice.kt's classes keep here.
pub(crate) enum Kept {
    /// Each act to undo by its number.
    Notice(NoticeState<i64>),
    /// And the offer whose pause ended, till the field is read.
    Offer(WordOfferGate, Option<WordOffer>),
    Typing(ChipTyping),
    Card(CardNav),
}

impl Kept {
    pub(crate) fn new(kind: jint, i: &mut In) -> Self {
        match kind {
            30 => Self::Notice(NoticeState::default()),
            31 => Self::Offer(WordOfferGate::default(), None),
            32 => Self::Typing(ChipTyping::default()),
            _ => {
                let all = [Shows::Nothing, Shows::Looked, Shows::Line, Shows::Char, Shows::Word];
                Self::Card(CardNav::of(all[i.number() as usize]))
            }
        }
    }

    pub(crate) fn call(&mut self, op: jint, i: &mut In) -> Out {
        let o = Out::default();
        match self {
            Self::Offer(gate, due) if op == 0 => {
                *due = None;
                let id = i.number() as i32;
                let words = i.many(|i| OfferedWord { text: i.units().unwrap_or_default(), code: vec![] });
                o.flag(gate.offered(Some(WordOffer { id, words })))
            }
            Self::Offer(_, due) => {
                let words = due.take().and_then(|offer| readable(offer, &i.units().unwrap_or_default()));
                o.all(words.map(|d| d.words).unwrap_or_default(), |o, (at, _)| o.number(at as i32))
            }
            Self::Typing(t) if op == 0 => o.flag(t.editor_preedit(&i.text())),
            Self::Typing(t) if op == 1 => o.flag(t.bar_preedit(&i.text())),
            // both as they are now, then the notice comes up
            Self::Typing(t) => {
                t.editor_preedit(&i.text());
                t.bar_preedit(&i.text());
                t.chip_shown();
                o
            }
            Self::Notice(_) | Self::Card(_) => o,
        }
    }

    pub(crate) fn tell(&mut self, op: jint, a: i64, b: i64) -> i64 {
        match self {
            Self::Notice(n) => noticed(n, op, a, b),
            Self::Offer(gate, due) => match op {
                0 => gate.offered(None).into(),
                1 => {
                    gate.down();
                    0
                }
                2 => gate.up().into(),
                3 => gate.released().into(),
                4 => {
                    gate.noticed();
                    0
                }
                5 => {
                    gate.hidden();
                    0
                }
                6 => {
                    gate.shown(a as i32, b);
                    0
                }
                7 => gate.seen(a).map_or(i64::MIN, i64::from),
                _ => {
                    *due = gate.ready(a & 1 != 0, a & 2 != 0, a & 4 != 0);
                    due.is_some().into()
                }
            },
            Self::Typing(t) => match op {
                0 => t.typed().into(),
                _ => t.key(a != 0).into(),
            },
            Self::Card(nav) => {
                let changed = match op {
                    0 => false,
                    1 => nav.open(),
                    2 => nav.pick(a as usize),
                    3 => nav.back(),
                    4 => return nav.grows_anew((a >= 0).then_some(a != 0), b != 0).into(),
                    _ => return nav.two_columns(a & 1 != 0, a & 2 != 0, a & 4 != 0).into(),
                };
                let (head, char) = match nav.head() {
                    Head::Title => (0, 0),
                    Head::Looked => (1, 0),
                    Head::Compact => (2, 0),
                    Head::Line => (3, 0),
                    Head::Char => (4, 0),
                    Head::Word => (5, 0),
                    Head::WordChar(at) => (6, at as i64 + 1),
                };
                let focus = match nav.focus() {
                    Focus::None => 0,
                    Focus::Card => 1,
                    Focus::Word => 2,
                    Focus::Back => 3,
                };
                head | focus << 4 | i64::from(nav.expanded()) << 8 | i64::from(changed) << 9 | char << 16
            }
        }
    }
}

fn noticed(n: &mut NoticeState<i64>, op: jint, a: i64, b: i64) -> i64 {
    match op {
        // how long, and whether one lapsed
        0 => {
            let shown = n.show((a != 0).then_some(a), b & 1 != 0, b & 2 != 0, None);
            shown.ms << 1 | i64::from(shown.lapsed.is_some())
        }
        1 => n.typed().into(),
        2 => n.dismiss().is_some().into(),
        3 => match n.cover() {
            Cover::Away => 0,
            Cover::Hide => 1,
            Cover::None => 2,
        },
        4 => n.uncover().into(),
        5 => {
            n.gone();
            0
        }
        6 => n.choose().into(),
        7 => n.undo(&a).into(),
        _ => n.holds_undo().into(),
    }
}

/// The figures of a place or a size; read in order.
pub(crate) struct Figures<'a>(&'a [f64]);

impl Figures<'_> {
    pub(crate) fn next(&mut self) -> f64 {
        let (first, rest) = self.0.split_first().expect("a figure");
        self.0 = rest;
        *first
    }

    pub(crate) fn float(&mut self) -> f32 {
        self.next() as f32
    }

    pub(crate) fn int(&mut self) -> i32 {
        self.next() as i32
    }

    pub(crate) fn flag(&mut self) -> bool {
        self.next() != 0.0
    }

    /// Kotlin's null is no number.
    fn maybe(&mut self) -> Option<i32> {
        let v = self.next();
        (!v.is_nan()).then_some(v as i32)
    }

    pub(crate) fn frame(&mut self) -> Frame {
        Frame { left: self.int(), top: self.int(), right: self.int(), bottom: self.int() }
    }

    fn chip(&mut self) -> Chip {
        Chip { width: self.int(), height: self.int(), gap: self.int() }
    }

    fn setting(&mut self) -> Setting {
        Setting { follow: self.flag(), portrait: self.int(), landscape: self.int() }
    }

    fn twin(&mut self) -> Option<Twin> {
        let (portrait, landscape) = (self.next(), self.next());
        (!portrait.is_nan()).then_some(Twin { portrait, landscape })
    }

    fn sizes(&mut self) -> KeyboardSizes {
        KeyboardSizes {
            height: self.setting(),
            side_padding: self.setting(),
            bottom_padding: self.setting(),
            bottom_flush: self.flag(),
            theme: ThemeSizes { height: self.twin(), side_padding: self.twin(), bottom_padding: self.twin() },
        }
    }

    fn layout(&mut self) -> Layout {
        Layout::ALL[self.int() as usize]
    }
}

const SLIDES: [Slide; 4] = [Slide::Up, Slide::Down, Slide::Left, Slide::Right];

fn placed(p: Place) -> [f64; 3] {
    [p.left.into(), p.top.into(), p.slide as i32 as f64]
}

fn one(v: impl Into<f64>) -> [f64; 3] {
    [v.into(), 0.0, 0.0]
}

fn flag(on: bool) -> [f64; 3] {
    one(i32::from(on))
}

fn worked(op: jint, f: &mut Figures) -> [f64; 3] {
    match op {
        0 => {
            let (screen, board, chip) = (f.frame(), f.frame(), f.chip());
            let strip = f.flag().then(|| f.frame());
            placed(place::floating(&screen, &board, &chip, strip.as_ref()))
        }
        1 => {
            let chip = f.chip();
            let (window_width, candidates, bar_top, above_top) = (f.int(), f.flag(), f.int(), f.int());
            let (bottom, limit, strip_top) = (f.maybe(), f.int(), f.maybe());
            let below = bottom.map(|b| (b, limit));
            placed(Docked { window_width, candidates, bar_top, above_top, below, strip_top }.place(&chip))
        }
        2 => {
            let at = place::strip(&f.frame(), &f.frame(), f.int(), f.int());
            [at.x.into(), at.y.into(), i32::from(at.below).into()]
        }
        3 => {
            let (left, right) = place::strip_beside(f.int(), f.int(), (f.int(), f.int()));
            [left.into(), right.into(), 0.0]
        }
        4 => {
            let notice = Place { left: f.int(), top: f.int(), slide: SLIDES[f.int() as usize] };
            let row = MenuRow {
                key_center: f.int(),
                cell: f.int(),
                outer: (f.int(), f.int()),
                count: f.int(),
                start: f.int(),
            };
            let (left, top) = row.place(&notice, f.int(), f.int());
            [left.into(), top.into(), 0.0]
        }
        // below 0, which no scroll is: in sight already
        5 => one(code_row::scroll_for(f.int(), f.int(), f.int(), f.int()).unwrap_or(-1)),
        6 => one(code_row::keyboard_dp(f.layout(), f.flag())),
        7 => one(code_row::strip_dp(f.layout())),
        8 => flag(code_row::shows_strip(f.layout())),
        9 => one(f.sizes().height_px(f.int(), f.flag(), f.next() as f32, f.flag())),
        10 => one(f.sizes().percent_height_px(f.int(), f.int(), f.flag())),
        11 => one(f.sizes().side_padding_dp(f.flag())),
        12 => one(f.sizes().bottom_padding_dp(f.flag())),
        13 => flag(f.sizes().flush()),
        14 => flag(f.sizes().compact()),
        15 => {
            let requested = f.int();
            let (available, bars, bottom_padding, handle) = (f.int(), f.int(), f.int(), f.int());
            let room = Room { available, bars, bottom_padding, handle, rows: f.next(), density: f.next() as f32 };
            one(sizes::keys_height(requested, &room))
        }
        16 => one(sizes::ime_room(f.int(), f.int(), f.int(), f.flag())),
        17 => one(card_nav::width(f.int(), f.int(), f.flag())),
        19 => {
            let at = place::StripPlace { x: f.int(), y: f.int(), below: f.flag() };
            let top = place::label_top(&at, f.int(), f.int(), &f.frame(), f.int(), &f.frame());
            [i32::from(top.is_some()).into(), top.unwrap_or(0).into(), 0.0]
        }
        _ => {
            let two = f.flag();
            [card_nav::reading_rows(two) as f64, card_nav::word_rows(two) as f64, 0.0]
        }
    }
}

/// What [figure] reads and answers at most: no allocation, as a finger's every move asks.
const READ: usize = 32;
const ANSWERED: usize = 6;

/// [values] read in order by [answer], its first six (or as many as there are) left with what it says.
///
/// # Safety
/// [env] the calling thread's, [values] a live double array of three at least, [READ] at most.
pub(crate) unsafe fn figured(
    env: *mut JNIEnv,
    values: jdoubleArray,
    answer: impl FnOnce(&mut Figures) -> [f64; ANSWERED],
) {
    // SAFETY: as above; the regions are within the array's own length, and no longer than what they fill
    unsafe {
        let n = ((**env).GetArrayLength.unwrap())(env, values) as usize;
        let mut told = [0.0; READ];
        let read = n.min(READ);
        ((**env).GetDoubleArrayRegion.unwrap())(env, values, 0, read as jsize, told.as_mut_ptr());
        if let Some(answer) = guarded(env, None, || Some(answer(&mut Figures(&told[..read])))) {
            ((**env).SetDoubleArrayRegion.unwrap())(env, values, 0, n.min(ANSWERED) as jsize, answer.as_ptr());
        }
    }
}

/// [op]'s place or size out of [values].
///
/// # Safety
/// As [figured].
pub(crate) unsafe extern "system" fn figure(env: *mut JNIEnv, _: jclass, op: jint, values: jdoubleArray) {
    let answer = |f: &mut Figures| match op {
        0..20 => {
            let [a, b, c] = worked(op, f);
            [a, b, c, 0.0, 0.0, 0.0]
        }
        20..60 => floating_door::worked(op, f),
        _ => panel_door::worked(op, f),
    };
    // SAFETY: as above
    unsafe { figured(env, values, answer) }
}
