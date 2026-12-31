//! The addon's end of a [Link]: which field is typed in, and whose a key is while no engine answers.

use crate::keys;
use crate::starts::Starts;
use std::collections::HashMap;
use std::time::Instant;
use youmo_desk_ui::keys::{acts, is_letter};
use youmo_desk_ui::reply::fit;
use youmo_wire::link::{Link, Ports, Wait};
use youmo_wire::message::{
    Answer, BEFORE_MOST, Before, Candidate, Card, Field, Key, MenuLine, Program, Request, Shown, TELLS_MS,
};

// an engine that went on answering for this long is worth starting again
const SERVED_MS: u64 = 60_000;
// longer than an engine of before an update takes to leave
const REFUSED_MS: u64 = 5_000;

// the engine's row that shuts a card
const SHUT: u32 = u32::MAX;

const REFUSED: &str = "打不了中文：幽默输入法更新过，请注销再登录";

/// When each program was told why no Chinese is typed, by [Field::once]: for as long as any notice.
#[derive(Default)]
pub struct Told(HashMap<(u64, u32), u64>);

impl Told {
    /// Whether it is said now in this field; `begins`: a word was begun, over which it may be said first.
    pub fn says(&mut self, field: Option<(u32, Field)>, begins: bool, now: u64) -> bool {
        let Some((context, field)) = field.filter(|(_, f)| !f.secret) else { return false };
        let program = field.once(context);
        if begins {
            self.0.entry(program).or_insert(now);
        }
        self.0.get(&program).is_some_and(|at| now < at + TELLS_MS as u64)
    }

    pub fn left(&mut self, context: u32) {
        self.0.remove(&(0, context));
    }
}

pub struct Door<P: Ports> {
    link: Link<P>,
    starts: Starts,
    // the one typed in now
    field: Option<(u32, Field)>,
    composing: bool,
    // a word was begun that the engine was not told of, and goes on in the program
    unheard: bool,
    // the engine went with a word half typed, and the program was not given its letters yet
    lost: bool,
    told: Told,
    notes: bool,
    // of the last answer, the engine's own part
    engine_us: u32,
    // since when this one answers, until it is known to stay
    met: Option<u64>,
    // of the last one that answered
    version: Option<String>,
    // since when every engine there was of another protocol
    refused: Option<u64>,
    // the text before the cursor, as the program had it since the last word went in
    before: Option<Before>,
    // the rows on show in the candidates' place, by what a click on each says
    rows: Option<Vec<Option<u32>>>,
    chinese: bool,
}

/// The menu of a candidate: its lines by their ids, and the page's number now that it was looked at.
pub struct Held {
    pub page: u32,
    pub lines: Vec<(u32, String)>,
}

impl<P: Ports> Door<P> {
    pub fn new(ports: P, starts: Starts) -> Door<P> {
        Door {
            link: Link::new(ports),
            starts,
            field: None,
            composing: false,
            unheard: false,
            lost: false,
            told: Told::default(),
            notes: false,
            engine_us: 0,
            met: None,
            version: None,
            refused: None,
            before: None,
            rows: None,
            chinese: true,
        }
    }

    /// In place of one that broke, in the field it was in: a word may have been begun there.
    pub fn after(ports: P, starts: Starts, field: Option<(u32, Field)>) -> Door<P> {
        Door { field, unheard: true, ..Door::new(ports, starts) }
    }

    /// None, as of all that answer here: the key is the program's, and so is what was composed.
    pub fn key(&mut self, context: u32, key: Key) -> Option<Shown> {
        if !key.up {
            self.starts.want(true);
        }
        if !key.up && !is_letter(&key) && acts(key.sym) {
            self.unheard = false;
        }
        if self.unheard && is_letter(&key) {
            self.lost = false;
            return None;
        }
        let began = Instant::now();
        let shown = self.ask(Request::Key { context, key });
        if !key.up && acts(key.sym) && shown.as_ref().is_none_or(|s| !s.taken) {
            // the program changes its text by it, and tells anew
            self.before = None;
        }
        match &shown {
            Some(_) if self.notes => {
                self.link.tell(Request::Note(format!(
                    "key {} us, engine {}",
                    began.elapsed().as_micros(),
                    self.engine_us
                )));
            }
            None if !key.up && acts(key.sym) => self.unheard = is_letter(&key),
            _ => {}
        }
        self.listed(shown)
    }

    pub fn pick(&mut self, context: u32, page: u32, index: u32) -> Option<Shown> {
        let shown = self.ask(match &self.rows {
            // one to be read is none the engine has, which does nothing
            Some(rows) => {
                let row = rows.get(index as usize).copied().flatten().unwrap_or(rows.len() as u32);
                Request::Choose { context, page, row }
            }
            None => Request::Pick { context, page, index },
        });
        self.listed(shown)
    }

    pub fn turn(&mut self, context: u32, page: u32, next: bool) -> Option<Shown> {
        let shown = self.ask(Request::Turn { context, page, next });
        self.listed(shown)
    }

    /// The menu of the candidate at `index`. The engine shows it in the candidates' place, where nothing can be picked:
    /// fcitx5 has a menu of its own for it, and does not tell when that is put away, so it is shut at once. None takes
    /// nothing off the field: the word goes in with what is asked next.
    pub fn held(&mut self, context: u32, page: u32, index: u32) -> Option<Held> {
        if self.rows.is_some() {
            return None;
        }
        let composing = self.composing || self.lost;
        let held = self.looked_at(context, page, index);
        self.lost = held.is_none() && composing;
        held
    }

    fn looked_at(&mut self, context: u32, page: u32, index: u32) -> Option<Held> {
        self.settled(false);
        // one click, and one wait for all of it
        let wait = self.link.wait_from_now();
        let shown = self.ask_in(Request::Hold { context, page, index }, wait)?;
        let Some(card) = shown.card else { return Some(Held { page: shown.page, lines: Vec::new() }) };
        let lines = card.rows.into_iter().filter_map(|r| Some((r.id?, labelled(r.text, &r.comment)))).collect();
        let shut = self.ask_in(Request::Choose { context, page: shown.page, row: SHUT }, wait)?;
        Some(Held { page: shut.page, lines })
    }

    /// The line `row` of that menu.
    pub fn act(&mut self, context: u32, page: u32, index: u32, row: u32) -> Option<Shown> {
        self.settled(false);
        let wait = self.link.wait_from_now();
        let shown = self.ask_in(Request::Hold { context, page, index }, wait)?;
        let shown = if shown.card.is_some() {
            self.ask_in(Request::Choose { context, page: shown.page, row }, wait)
        } else {
            Some(shown)
        };
        self.listed(shown)
    }

    /// The lines of the tray's menu. None: no engine answers. `again`: by a clock and not the user.
    pub fn menu(&mut self, again: bool) -> Option<Vec<MenuLine>> {
        if again {
            self.settles(false);
        } else {
            self.settled(false);
        }
        let reply = self.link.call(Request::Menu);
        self.stood();
        match reply?.answer {
            Answer::Menu(lines) => Some(lines),
            _ => None,
        }
    }

    pub fn menu_pick(&mut self, context: Option<u32>, id: &str) -> Option<Shown> {
        self.starts.want(true);
        let shown = self.ask(Request::MenuPick { context, id: id.to_owned() });
        self.listed(shown)
    }

    /// 中 or else 英 from here on.
    pub fn turn_to(&mut self, context: Option<u32>, chinese: bool) -> Option<Shown> {
        self.starts.want(true);
        let shown = self.ask(Request::Mode { context, chinese });
        self.listed(shown)
    }

    /// 中, else 英, as the last answer had it.
    pub fn chinese(&self) -> bool {
        self.chinese
    }

    // a card as a list of candidates: fcitx5's window has nothing else
    fn listed(&mut self, shown: Option<Shown>) -> Option<Shown> {
        self.rows = None;
        let mut shown = shown?;
        let Some(card) = shown.card.take() else { return Some(shown) };
        let Card { title, lines, rows } = *card;
        self.rows = Some(lines.iter().map(|_| None).chain(rows.iter().map(|r| r.id)).collect());
        let line = |text| Candidate { text, ..Candidate::default() };
        let row = |r: youmo_wire::message::Row| Candidate { comment: r.comment, ..line(r.text) };
        let candidates = lines.into_iter().map(line).chain(rows.into_iter().map(row)).collect();
        let (highlighted, has_previous, has_next) = (None, false, false);
        Some(Shown { aux: title, candidates, vertical: true, highlighted, has_previous, has_next, ..shown })
    }

    /// True: the field became another kind, and what was composed in it is gone from the engine.
    pub fn focus(&mut self, context: u32, field: Field) -> bool {
        let was = self.field.replace((context, field));
        if was == self.field {
            return false;
        }
        let same = was.is_some_and(|w| w.0 == context);
        if let Some((left, _)) = was.filter(|_| !same) {
            self.told.left(left);
        }
        self.unheard &= same;
        self.composing &= same;
        self.before = None;
        self.rows = None;
        self.ask(Request::Focus { context: Some(context), field });
        same
    }

    pub fn left(&mut self, context: u32) {
        if self.field.take_if(|f| f.0 == context).is_some() {
            (self.unheard, self.before) = (false, None);
            self.told.left(context);
            self.ask(Request::Focus { context: None, field: Field::default() });
        }
    }

    /// The program's text before the cursor, by [last]. Kept until a word is begun, and only of a field that may be read.
    pub fn before(&mut self, context: u32, text: &str) {
        let read = self
            .field
            .is_some_and(|(id, f)| id == context && !f.secret && !f.private && f.program == Program::Ordinary);
        if read {
            self.before = Some(text.into());
        }
    }

    pub fn reset(&mut self, context: u32) {
        (self.unheard, self.composing, self.lost) = (false, false, false);
        self.rows = None;
        self.ask(Request::Reset { context });
    }

    /// What the user is to be told in the candidates' place, from a word begun with no engine on.
    pub fn trouble(&mut self) -> Option<&'static str> {
        let refused = self.refused.is_some_and(|since| self.link.ports.now_ms() >= since + REFUSED_MS);
        let why = if refused { Some(REFUSED) } else { self.starts.trouble() }?;
        let now = self.link.ports.now_ms();
        self.told.says(self.field, self.unheard, now).then_some(why)
    }

    fn settled(&mut self, tells_field: bool) {
        self.starts.want(false);
        self.settles(tells_field);
    }

    fn settles(&mut self, tells_field: bool) {
        let welcome = self.link.settle();
        let now = self.link.ports.now_ms();
        self.refused = self.link.ports.refused().then(|| self.refused.unwrap_or(now));
        if let Some(welcome) = welcome {
            self.starts.met();
            self.met = Some(now);
            self.told = Told::default();
            // the one before went for an update
            let was = self.version.replace(welcome.version.clone());
            if was.is_some_and(|was| was != welcome.version) {
                self.starts.served();
            }
            self.notes = welcome.notes;
            self.chinese = welcome.chinese;
            if std::mem::take(&mut self.composing) {
                (self.lost, self.unheard) = (true, true);
            }
            // it knows nothing of the field yet
            if let (Some((context, field)), false) = (self.field, tells_field) {
                self.call(Request::Focus { context: Some(context), field }, self.link.wait_from_now());
            }
        }
    }

    fn ask(&mut self, request: Request) -> Option<Shown> {
        // a new engine is told of the field in a wait of its own
        self.settled(matches!(request, Request::Focus { .. }));
        let wait = self.link.wait_from_now();
        self.ask_in(request, wait)
    }

    fn ask_in(&mut self, request: Request, wait: Wait) -> Option<Shown> {
        // the field was left or changed, and its letters seen to, or it is given them now
        if std::mem::take(&mut self.lost) && !matches!(request, Request::Focus { .. } | Request::Reset { .. }) {
            return None;
        }
        if let Request::Key { context, key } = &request
            && !key.up
            && !self.composing
            && is_letter(key)
            && let Some(text) = &self.before
        {
            // not waited for
            self.link.tell(Request::Before { context: *context, text: text.clone() });
        }
        self.call(request, wait)
    }

    fn call(&mut self, request: Request, wait: Wait) -> Option<Shown> {
        let reply = self.link.call_in(request, wait);
        self.engine_us = reply.as_ref().map_or(0, |r| r.engine_us);
        let shown = match reply.map(|r| r.answer) {
            Some(Answer::Shown(shown)) => Some(fit(shown, false)),
            _ => None,
        };
        // the engine went with a word half typed, whose letters are now the program's
        self.unheard |= shown.is_none() && self.composing;
        self.composing = shown.as_ref().is_some_and(|s| !s.preedit.is_empty());
        if let Some(shown) = &shown {
            self.chinese = shown.chinese;
            if !shown.commit.is_empty() {
                // the engine knows what it put in, and the program has not told of it yet
                self.before = None;
            }
        }
        self.stood();
        shown
    }

    // Of an answer, and not of an engine found gone: when it went nobody knows.
    fn stood(&mut self) {
        if !self.link.is_up() {
            self.met = None;
        } else if self.met.is_some_and(|since| self.link.ports.now_ms() >= since + SERVED_MS) {
            self.met = None;
            self.starts.served();
        }
    }
}

/// [keys::read]'s key, by the clock of the program's own where it tells the time.
pub fn key(sym: i32, states: i32, code: u32, time_ms: u32, now_ms: u64, up: bool, repeat: bool) -> Key {
    let time = if time_ms == 0 { now_ms as i64 } else { time_ms.into() };
    keys::read(sym, states, code, up, repeat, time)
}

// fcitx5's menu has no second column: what 撤销 takes back is told beside it
fn labelled(text: String, comment: &str) -> String {
    match comment {
        "" | "›" => text,
        said => format!("{text}　{said}"),
    }
}

fn joined(parts: [&str; 2], by: &str) -> String {
    parts.into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(by)
}

/// What is said beside a candidate: there is no room over its characters for the readings.
pub fn beside(candidate: &Candidate) -> String {
    joined([&candidate.readings.join(" "), &candidate.comment], " ")
}

/// What is said over the candidates.
pub fn above(shown: &Shown) -> String {
    joined([&shown.aux, &shown.tip], "  ")
}

/// Whether that is a notice and nothing else is on show: it goes after [TELLS_MS].
pub fn tells(s: &Shown) -> bool {
    !s.tip.is_empty() && s.aux.is_empty() && s.preedit.is_empty() && s.candidates.is_empty()
}

/// The end of `text` before its character `cursor` that the engine may be told.
pub fn last(text: &str, cursor: usize) -> &str {
    let text = text.char_indices().nth(cursor).map_or(text, |(end, _)| &text[..end]);
    text.char_indices().rev().nth(BEFORE_MOST - 1).map_or(text, |(from, _)| &text[from..])
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::collections::VecDeque;
    use std::rc::Rc;
    use youmo_wire::link::{Pipe, Welcome};
    use youmo_wire::message::{Envelope, Program, Reply, Row};

    #[derive(Default)]
    struct World {
        now: u64,
        // whether an engine is there
        up: bool,
        // its letters
        typed: String,
        heard: Vec<Request>,
        refuses: bool,
        chinese: bool,
        version: &'static str,
        // how long each answer takes
        takes: u64,
    }

    type Shared = Rc<RefCell<World>>;

    struct Toy(Shared, VecDeque<Vec<u8>>);

    impl Pipe for Toy {
        fn send(&mut self, frame: &[u8], _: u64) -> Option<()> {
            let mut w = self.0.borrow_mut();
            if !w.up {
                return None;
            }
            let e = Envelope::read(&frame[4..]).unwrap();
            w.heard.push(e.request.clone());
            if !e.request.answered() {
                return Some(());
            }
            // a card is page 5, and 6 with its rows shut, 7 once one opened another
            let row = |id, text: &str| Row { id, text: text.into(), comment: String::new() };
            let card = || {
                let rows = vec![row(None, "屏蔽后不再出现"), row(Some(3), "屏蔽"), row(Some(4), "固定首位")];
                Some(Box::new(Card { title: "你".into(), lines: Vec::new(), rows }))
            };
            let on = |page, card| Answer::Shown(Shown { page, card, preedit: w.typed.clone(), ..Shown::default() });
            let special = match &e.request {
                Request::Hold { .. } => Some(on(5, card())),
                Request::Choose { page: 5, row: SHUT, .. } => Some(on(6, None)),
                Request::Choose { page: 5, .. } => Some(on(7, card())),
                Request::Menu => Some(Answer::Menu(vec![MenuLine { id: "pinyin".into(), ..MenuLine::default() }])),
                _ => None,
            };
            if let Some(answer) = special {
                self.1.push_back(Reply { seq: e.seq, engine_us: 1, answer }.frame()[4..].to_vec());
                return Some(());
            }
            w.chinese = !matches!(&e.request, Request::MenuPick { .. });
            let commit = match e.request {
                Request::Key { key, .. } if is_letter(&key) => {
                    w.typed.push(char::from(key.sym as u8));
                    String::new()
                }
                _ => std::mem::take(&mut w.typed),
            };
            let (preedit, chinese) = (w.typed.clone(), w.chinese);
            let answer = Answer::Shown(Shown { preedit, chinese, commit, taken: true, ..Shown::default() });
            self.1.push_back(Reply { seq: e.seq, engine_us: 1, answer }.frame()[4..].to_vec());
            Some(())
        }

        fn receive(&mut self, wait: u64) -> Option<Vec<u8>> {
            let mut w = self.0.borrow_mut();
            let takes = w.takes;
            w.now += takes.min(wait);
            self.1.pop_front().filter(|_| takes <= wait)
        }
    }

    struct Ours(Shared);

    impl Ports for Ours {
        type Pipe = Toy;
        fn now_ms(&self) -> u64 {
            self.0.borrow().now
        }
        fn dial(&mut self, _: u64) {}
        fn refused(&self) -> bool {
            self.0.borrow().refuses
        }
        fn dialled(&mut self) -> Option<Option<(Toy, Welcome)>> {
            let welcome = Welcome { version: self.0.borrow().version.into(), chinese: true, notes: false };
            Some(self.0.borrow().up.then(|| (Toy(self.0.clone(), VecDeque::new()), welcome)))
        }
    }

    const PLAIN: Field = Field { secret: false, private: false, address: false, program: Program::Ordinary, of: 1 };

    fn door(up: bool) -> (Shared, Door<Ours>, Starts) {
        let (world, starts) = (Shared::default(), Starts::default());
        world.borrow_mut().up = up;
        let door = Door::new(Ours(world.clone()), starts.clone());
        (world, door, starts)
    }

    // whether another engine is started for a user who asks
    fn wanted(starts: &Starts) -> bool {
        let mut tried = false;
        starts.want(true);
        starts.try_one(|| !std::mem::replace(&mut tried, true), || None);
        tried
    }

    fn letter(door: &mut Door<Ours>, c: char) -> Option<String> {
        door.key(1, Key { sym: c as i32, ..Key::default() }).map(|s| s.preedit)
    }

    #[test]
    fn a_word_the_engine_died_in_goes_on_in_the_program_and_the_next_one_is_the_engines() {
        let (world, mut door, _) = door(true);
        door.focus(1, PLAIN);
        assert_eq!(letter(&mut door, 'n').as_deref(), Some("n"));
        world.borrow_mut().up = false;
        assert_eq!(letter(&mut door, 'i'), None);
        *world.borrow_mut() = World { up: true, ..World::default() };
        // it is there again, and the rest of the word is not its
        assert_eq!((letter(&mut door, 'h'), letter(&mut door, 'a')), (None, None));
        assert!(letter(&mut door, ' ').is_some());
        assert_eq!(letter(&mut door, 'h').as_deref(), Some("h"));
        // told of the field before the first key
        let heard = &world.borrow().heard;
        assert_eq!(heard[0], Request::Focus { context: Some(1), field: PLAIN });
        assert!(matches!(heard[1], Request::Key { .. }));
    }

    #[test]
    fn a_word_begun_with_no_engine_is_the_programs_to_its_end() {
        let (world, mut door, _) = door(false);
        door.focus(1, PLAIN);
        assert_eq!(letter(&mut door, 'n'), None);
        *world.borrow_mut() = World { up: true, now: 60_000, ..World::default() };
        assert_eq!((letter(&mut door, 'i'), letter(&mut door, 'h')), (None, None));
        // another field's word is another
        door.focus(2, PLAIN);
        assert_eq!(letter(&mut door, 'h').as_deref(), Some("h"));
    }

    #[test]
    fn a_field_is_told_once_and_again_as_another_kind() {
        let (world, mut door, _) = door(true);
        assert!(!door.focus(1, PLAIN) && !door.focus(1, PLAIN));
        letter(&mut door, 'n');
        let private = Field { private: true, ..PLAIN };
        assert!(door.focus(1, private));
        [2, 1, 1].into_iter().for_each(|context| door.left(context));
        let told =
            |r: &Request| if let Request::Focus { context, field } = r { Some((*context, *field)) } else { None };
        let focused: Vec<_> = world.borrow().heard.iter().filter_map(told).collect();
        assert_eq!(focused, [(Some(1), PLAIN), (Some(1), private), (None, Field::default())]);
    }

    #[test]
    fn that_there_is_no_engine_is_said_once_in_each_program_for_as_long_as_any_notice() {
        let (world, mut door, starts) = door(false);
        door.focus(1, PLAIN);
        letter(&mut door, 'n');
        assert_eq!(door.trouble(), None, "it may still come");
        starts.nowhere();
        let said = |door: &mut Door<Ours>, c| {
            letter(door, c);
            door.trouble().is_some()
        };
        door.reset(1);
        assert!(!said(&mut door, ' '), "no word is begun");
        assert_eq!(['i', 'h', ' ', 'n'].map(|c| said(&mut door, c)), [true; 4]);
        door.focus(2, PLAIN);
        world.borrow_mut().now = TELLS_MS as u64 - 1;
        assert!(said(&mut door, 'n'));
        world.borrow_mut().now += 1;
        assert!(!said(&mut door, 'i'));
        door.left(2);
        door.focus(1, PLAIN);
        assert!(!said(&mut door, 'n'));
        door.focus(3, Field { of: 5, secret: true, ..PLAIN });
        assert!(!said(&mut door, 'n'));
        door.focus(4, Field { of: 5, ..PLAIN });
        assert!(!said(&mut door, ' ') && said(&mut door, 'n'), "another program");
        let unknown = Field { program: Program::Unknown, of: 0, ..PLAIN };
        door.focus(5, unknown);
        assert!(said(&mut door, 'n'));
        world.borrow_mut().now += TELLS_MS as u64;
        assert!(!said(&mut door, 'i'));
        door.focus(6, unknown);
        assert!(said(&mut door, 'n'), "it may be another program");
        world.borrow_mut().now += TELLS_MS as u64;
        assert!(!said(&mut door, 'i'));
        door.left(6);
        door.focus(6, unknown);
        assert!(said(&mut door, 'n'), "GNOME Shell has one field for all");
        *world.borrow_mut() = World { up: true, now: 60_000, ..World::default() };
        // a key looks for it, and one after that has it
        letter(&mut door, ' ');
        assert!(letter(&mut door, 'n').is_some());
        assert_eq!(starts.trouble(), None);
        *world.borrow_mut() = World { now: 120_000, ..World::default() };
        letter(&mut door, ' ');
        starts.nowhere();
        assert!(said(&mut door, 'n'), "once for each engine that went");
    }

    #[test]
    fn what_is_taken_back_is_told_in_the_menus_line() {
        assert_eq!(labelled("撤销".into(), "已屏蔽「你」"), "撤销　已屏蔽「你」");
        assert_eq!(["", "›"].map(|c| labelled("屏蔽".into(), c)), ["屏蔽", "屏蔽"]);
    }

    #[test]
    fn a_candidates_menu_is_looked_at_and_shut_and_a_line_of_it_opens_it_again() {
        let (world, mut door, _) = door(true);
        door.focus(1, PLAIN);
        letter(&mut door, 'n');
        let held = door.held(1, 4, 2).unwrap();
        assert_eq!(held.lines, [(3, "屏蔽".to_owned()), (4, "固定首位".to_owned())], "none that is only to read");
        assert_eq!(held.page, 6, "each showing has a number of its own");
        world.borrow_mut().heard.clear();
        // another step takes the candidates' place, as candidates
        let shown = door.act(1, 6, 2, 3).unwrap();
        assert_eq!((&*shown.aux, shown.vertical, shown.card.is_none()), ("你", true, true));
        let texts: Vec<_> = shown.candidates.iter().map(|c| &*c.text).collect();
        assert_eq!(texts, ["屏蔽后不再出现", "屏蔽", "固定首位"]);
        assert!(door.held(1, 7, 0).is_none());
        door.pick(1, 7, 0);
        door.act(1, 7, 2, 3);
        door.pick(1, 7, 1);
        door.pick(1, 8, 1);
        let choose = |page, row| Request::Choose { context: 1, page, row };
        let hold = |page| Request::Hold { context: 1, page, index: 2 };
        let pick = Request::Pick { context: 1, page: 8, index: 1 };
        let heard = &world.borrow().heard;
        assert_eq!(*heard, [hold(6), choose(5, 3), choose(7, 3), hold(7), choose(5, 3), choose(7, 3), pick]);
    }

    #[test]
    fn a_click_holds_the_program_up_no_longer_than_a_key_may() {
        let clicks: [fn(&mut Door<Ours>) -> bool; 2] = [|d| d.held(1, 4, 2).is_some(), |d| d.act(1, 4, 2, 3).is_some()];
        for click in clicks {
            for (takes, done, took) in [(150, true, 300), (300, false, 400)] {
                let (world, mut door, _) = door(true);
                door.focus(1, PLAIN);
                world.borrow_mut().takes = takes;
                assert_eq!((click(&mut door), world.borrow().now), (done, took));
            }
        }
    }

    #[test]
    fn the_mode_is_as_last_told_and_the_menu_takes_nothing_off_what_is_typed() {
        let (_, mut door, _) = door(true);
        door.focus(1, PLAIN);
        assert!(door.chinese());
        letter(&mut door, 'n');
        assert_eq!(door.menu(false).unwrap()[0].id, "pinyin");
        assert_eq!(letter(&mut door, 'i').as_deref(), Some("ni"));
        door.menu_pick(Some(1), "english");
        assert!(!door.chinese());
    }

    // a word whose engine went as a menu was asked for, and another is there
    fn lost_in(menu: fn(&mut Door<Ours>)) -> (Shared, Door<Ours>) {
        let (world, mut door, _) = door(true);
        door.focus(1, PLAIN);
        letter(&mut door, 'n');
        letter(&mut door, 'i');
        world.borrow_mut().up = false;
        menu(&mut door);
        *world.borrow_mut() = World { up: true, now: 60_000, ..World::default() };
        (world, door)
    }

    #[test]
    fn a_word_whose_engine_went_as_a_menu_was_asked_for_is_the_programs_whatever_comes_next() {
        let menus: [fn(&mut Door<Ours>); 2] =
            [|door| assert!(door.menu(false).is_none()), |door| assert!(door.held(1, 4, 2).is_none())];
        for menu in menus {
            for next in ['h', ' '] {
                let (_, mut door) = lost_in(menu);
                assert_eq!(letter(&mut door, next), None, "{next:?} has the program given its letters");
                assert_eq!(letter(&mut door, 'a').is_none(), next == 'h', "the rest of the word");
                assert!(letter(&mut door, ' ').is_some(), "once");
                assert_eq!(letter(&mut door, 'm').as_deref(), Some("m"));
            }
            type Next = fn(&mut Door<Ours>) -> Option<Shown>;
            let nexts: [Next; 4] =
                [|d| d.pick(1, 4, 0), |d| d.turn(1, 4, true), |d| d.act(1, 4, 0, 3), |d| d.menu_pick(Some(1), "wubi")];
            for next in nexts {
                let (_, mut door) = lost_in(menu);
                assert!(next(&mut door).is_none());
                assert!(letter(&mut door, 'h').is_none(), "the rest of the word");
                assert!(next(&mut door).is_some(), "once");
            }
            // the menus asked for again, now with an engine, take nothing off it
            let (_, mut door) = lost_in(menu);
            assert!(door.menu(false).is_some());
            assert!(door.held(1, 4, 2).is_none());
            assert_eq!(letter(&mut door, ' '), None);
        }
    }

    #[test]
    fn a_word_that_was_lost_is_not_another_fields_nor_one_the_program_put_away() {
        let away: [fn(&mut Door<Ours>); 3] = [|d| d.reset(1), |d| _ = d.focus(2, PLAIN), |d| d.left(1)];
        for away in away {
            let (world, mut door) = lost_in(|door| assert!(door.menu(false).is_none()));
            away(&mut door);
            door.focus(2, PLAIN);
            let told = Request::Focus { context: Some(2), field: PLAIN };
            assert_eq!(world.borrow().heard.iter().filter(|r| **r == told).count(), 1);
            assert_eq!(letter(&mut door, 'h').as_deref(), Some("h"));
        }
        // the same one as another kind has them, and its engine is told of it
        let (world, mut door) = lost_in(|door| assert!(door.menu(false).is_none()));
        let private = Field { private: true, ..PLAIN };
        assert!(door.focus(1, private));
        assert_eq!(world.borrow().heard, [Request::Focus { context: Some(1), field: private }]);
        letter(&mut door, ' ');
        assert_eq!(letter(&mut door, 'h').as_deref(), Some("h"));
    }

    #[test]
    fn the_next_word_of_a_field_the_program_reset_is_the_engines() {
        let menus: [fn(&mut Door<Ours>); 2] =
            [|d| assert!(d.menu(false).is_none()), |d| assert!(d.held(1, 4, 2).is_none())];
        for menu in menus {
            let (_, mut door) = lost_in(menu);
            door.reset(1);
            assert_eq!(letter(&mut door, 'h').as_deref(), Some("h"));
        }
    }

    #[test]
    fn telling_a_new_engine_of_the_field_takes_nothing_off_the_wait_for_what_is_asked() {
        let asks: [fn(&mut Door<Ours>) -> bool; 3] =
            [|d| letter(d, ' ').is_some(), |d| d.held(1, 4, 2).is_some(), |d| d.act(1, 4, 2, 3).is_some()];
        for ask in asks {
            let (world, mut door, _) = door(true);
            door.focus(1, PLAIN);
            // one that hung, after which waits are short
            world.borrow_mut().takes = 1_000;
            assert_eq!(letter(&mut door, 'n'), None);
            world.borrow_mut().takes = 100;
            assert!(ask(&mut door));
        }
    }

    #[test]
    fn a_program_that_does_not_tell_the_time_has_ours() {
        assert_eq!(key('a' as i32, 0, 0, 0, 7, false, false).time_ms, 7);
        assert_eq!(key('a' as i32, 0, 0, 5, 7, false, false).time_ms, 5);
    }

    #[test]
    fn an_engine_is_one_that_stays_once_it_answered_for_a_minute() {
        let (world, mut door, starts) = door(true);
        door.focus(1, PLAIN);
        letter(&mut door, 'n');
        (0..4).for_each(|_| _ = wanted(&starts));
        world.borrow_mut().now = SERVED_MS - 1;
        letter(&mut door, 'i');
        starts.met();
        wanted(&starts);
        assert!(starts.trouble().is_some(), "not for long enough");
        world.borrow_mut().now = SERVED_MS;
        letter(&mut door, 'h');
        starts.met();
        assert!(wanted(&starts));
        assert_eq!(starts.trouble(), None);
    }

    #[test]
    fn one_found_gone_after_long_did_not_stay_for_that_but_one_gone_for_an_update_takes_none_of_the_tries() {
        for (next, tried) in [("", false), ("0.9.0", true)] {
            let (world, mut door, starts) = door(true);
            door.focus(1, PLAIN);
            letter(&mut door, 'n');
            (0..3).for_each(|_| assert!(wanted(&starts)));
            *world.borrow_mut() = World { up: false, now: SERVED_MS, ..World::default() };
            assert_eq!(letter(&mut door, 'i'), None);
            *world.borrow_mut() = World { up: true, now: 2 * SERVED_MS, version: next, ..World::default() };
            assert!(letter(&mut door, ' ').is_some());
            assert_eq!(wanted(&starts), tried, "{next}");
        }
    }

    #[test]
    fn a_menu_asked_for_by_the_clock_has_no_engine_started() {
        let (_, mut door, starts) = door(false);
        let (to, tried) = std::sync::mpsc::channel();
        std::thread::spawn(move || starts.try_one(|| to.send(()).is_ok(), || None));
        assert!(door.menu(true).is_none());
        assert!(tried.recv_timeout(std::time::Duration::from_millis(50)).is_err());
        assert!(door.menu(false).is_none());
        tried.recv_timeout(std::time::Duration::from_secs(5)).unwrap();
    }

    #[test]
    fn an_engine_of_another_protocol_is_said_once_it_does_not_leave() {
        let (world, mut door, _) = door(false);
        world.borrow_mut().refuses = true;
        door.focus(1, PLAIN);
        letter(&mut door, 'n');
        assert_eq!(door.trouble(), None);
        world.borrow_mut().now = REFUSED_MS;
        letter(&mut door, 'i');
        assert_eq!(door.trouble(), Some(REFUSED));
        *world.borrow_mut() = World { up: true, now: 60_000, ..World::default() };
        letter(&mut door, ' ');
        letter(&mut door, 'n');
        assert_eq!(door.trouble(), None);
    }

    #[test]
    fn the_text_before_the_cursor_is_told_as_a_word_is_begun_and_of_no_field_not_to_be_read() {
        let (world, mut door, _) = door(true);
        let told = |world: &Shared| -> Vec<String> {
            let told = |r: Request| if let Request::Before { text, .. } = r { Some(text.to_string()) } else { None };
            world.borrow_mut().heard.drain(..).filter_map(told).collect()
        };
        door.focus(1, PLAIN);
        door.before(1, "今");
        door.before(1, "今天");
        door.before(2, "another's");
        door.key(1, Key { sym: 0xff51, ..Key::default() });
        assert_eq!(told(&world), [""; 0], "nothing is typed yet");
        letter(&mut door, 'n');
        door.before(1, "今天天");
        letter(&mut door, 'i');
        assert_eq!(told(&world), ["今天"]);
        letter(&mut door, ' ');
        letter(&mut door, 'n');
        assert_eq!(told(&world), [""; 0], "from before what went in");
        letter(&mut door, ' ');
        door.before(1, "今天天气");
        letter(&mut door, 'n');
        assert_eq!(told(&world), ["今天天气"]);
        letter(&mut door, ' ');
        letter(&mut door, 'n');
        assert_eq!(told(&world), [""; 0], "the engine knows what it put in");
        for field in [
            Field { secret: true, ..PLAIN },
            Field { private: true, ..PLAIN },
            Field { program: Program::Terminal, ..PLAIN },
            Field { program: Program::Unknown, ..PLAIN },
        ] {
            letter(&mut door, ' ');
            door.focus(1, field);
            door.before(1, "密");
            letter(&mut door, 'n');
            assert_eq!(told(&world), [""; 0], "{field:?}");
        }
    }

    #[test]
    fn no_more_than_sixty_four_characters_before_the_cursor() {
        assert_eq!(last("今天天气", 2), "今天");
        assert_eq!((last("", 0), last("ab", 9)), ("", "ab"));
        assert_eq!(last(&format!("好{}天", "😀".repeat(64)), 65), "😀".repeat(64));
        assert_eq!(last(&format!("好{}", "😀".repeat(63)), 64).chars().count(), 64);
    }
}
