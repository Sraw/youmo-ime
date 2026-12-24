//! The addon's end of a [Link]: which field is typed in, and whose a key is while no engine answers.

use crate::keys;
use crate::starts::Starts;
use std::time::Instant;
use youmo_desk_ui::keys::{acts, is_letter};
use youmo_desk_ui::reply::fit;
use youmo_wire::link::{Link, Ports};
use youmo_wire::message::{Answer, BEFORE_MOST, Before, Field, Key, Program, Request, Shown};

// an engine that went on answering for this long is worth starting again
const SERVED_MS: u64 = 60_000;
// longer than an engine of before an update takes to leave
const REFUSED_MS: u64 = 5_000;

const REFUSED: &str = "打不了中文：幽默输入法更新过，请注销再登录";

pub struct Door<P: Ports> {
    link: Link<P>,
    starts: Starts,
    // the one typed in now
    field: Option<(u32, Field)>,
    composing: bool,
    // a word was begun that the engine was not told of, and goes on in the program
    unheard: bool,
    // the user was told here that there is no engine; whether the word it was said over goes on
    said: Option<bool>,
    notes: bool,
    // of the last answer, the engine's own part
    engine_us: u32,
    // since when this one answers, until it is known to stay
    met: Option<u64>,
    // since when every engine there was of another protocol
    refused: Option<u64>,
    // the text before the cursor, as the program had it since the last word went in
    before: Option<Before>,
}

impl<P: Ports> Door<P> {
    pub fn new(ports: P, starts: Starts) -> Door<P> {
        Door {
            link: Link::new(ports),
            starts,
            field: None,
            composing: false,
            unheard: false,
            said: None,
            notes: false,
            engine_us: 0,
            met: None,
            refused: None,
            before: None,
        }
    }

    /// In place of one that broke, in the field it was in: a word may have been begun there.
    pub fn after(ports: P, starts: Starts, field: Option<(u32, Field)>) -> Door<P> {
        Door { field, unheard: true, ..Door::new(ports, starts) }
    }

    /// None, as of all that answer here: the key is the program's, and so is what was composed.
    pub fn key(&mut self, context: u32, key: Key) -> Option<Shown> {
        if !key.up && !is_letter(&key) && acts(key.sym) {
            self.unheard = false;
        }
        if self.unheard && is_letter(&key) {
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
        shown
    }

    pub fn pick(&mut self, context: u32, page: u32, index: u32) -> Option<Shown> {
        self.ask(Request::Pick { context, page, index })
    }

    pub fn turn(&mut self, context: u32, page: u32, next: bool) -> Option<Shown> {
        self.ask(Request::Turn { context, page, next })
    }

    /// True: the field became another kind, and what was composed in it is gone from the engine.
    pub fn focus(&mut self, context: u32, field: Field) -> bool {
        let was = self.field.replace((context, field));
        if was == self.field {
            return false;
        }
        let same = was.is_some_and(|w| w.0 == context);
        self.unheard &= same;
        self.said = self.said.filter(|_| same);
        self.before = None;
        self.ask(Request::Focus { context: Some(context), field });
        same
    }

    pub fn left(&mut self, context: u32) {
        if self.field.take_if(|f| f.0 == context).is_some() {
            (self.unheard, self.said, self.before) = (false, None, None);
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
        self.unheard = false;
        self.ask(Request::Reset { context });
    }

    /// What the user is to be told in the candidates' place over a word begun with no engine: once each time a field is
    /// come to.
    pub fn trouble(&mut self) -> Option<&'static str> {
        let refused = self.refused.is_some_and(|since| self.link.ports.now_ms() >= since + REFUSED_MS);
        let why = if refused { Some(REFUSED) } else { self.starts.trouble() }?;
        self.said = match self.said {
            Some(goes_on) => Some(goes_on && self.unheard),
            None => self.unheard.then_some(true),
        };
        self.said.unwrap_or(false).then_some(why)
    }

    fn ask(&mut self, request: Request) -> Option<Shown> {
        let welcome = self.link.settle();
        let now = self.link.ports.now_ms();
        self.refused = self.link.ports.refused().then(|| self.refused.unwrap_or(now));
        if let Some(welcome) = welcome {
            self.starts.met();
            self.met = Some(now);
            self.notes = welcome.notes;
            // it knows nothing of the field yet
            if let (Some((context, field)), false) = (self.field, matches!(request, Request::Focus { .. })) {
                self.call(Request::Focus { context: Some(context), field });
            }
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
        self.call(request)
    }

    fn call(&mut self, request: Request) -> Option<Shown> {
        let reply = self.link.call(request);
        self.engine_us = reply.as_ref().map_or(0, |r| r.engine_us);
        let shown = match reply.map(|r| r.answer) {
            Some(Answer::Shown(shown)) => Some(fit(shown, false)),
            _ => None,
        };
        // the engine went with a word half typed, whose letters are now the program's
        self.unheard |= shown.is_none() && self.composing;
        self.composing = shown.as_ref().is_some_and(|s| !s.preedit.is_empty());
        if let Some(shown) = &shown {
            if !shown.commit.is_empty() {
                // the engine knows what it put in, and the program has not told of it yet
                self.before = None;
            }
            if self.met.is_some_and(|since| self.link.ports.now_ms() >= since + SERVED_MS) {
                self.met = None;
                self.starts.served();
            }
        }
        shown
    }
}

/// [keys::read]'s key, by the clock of the program's own where it tells the time.
pub fn key(sym: i32, states: i32, code: u32, time_ms: u32, now_ms: u64, up: bool, repeat: bool) -> Key {
    let time = if time_ms == 0 { now_ms as i64 } else { time_ms.into() };
    keys::read(sym, states, code, up, repeat, time)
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
    use youmo_wire::message::{Envelope, Program, Reply};

    #[derive(Default)]
    struct World {
        now: u64,
        // whether an engine is there
        up: bool,
        // its letters
        typed: String,
        heard: Vec<Request>,
        refuses: bool,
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
            let commit = match e.request {
                Request::Key { key, .. } if is_letter(&key) => {
                    w.typed.push(char::from(key.sym as u8));
                    String::new()
                }
                _ => std::mem::take(&mut w.typed),
            };
            let answer = Answer::Shown(Shown { preedit: w.typed.clone(), commit, taken: true, ..Shown::default() });
            self.1.push_back(Reply { seq: e.seq, engine_us: 1, answer }.frame()[4..].to_vec());
            Some(())
        }

        fn receive(&mut self, _: u64) -> Option<Vec<u8>> {
            self.1.pop_front()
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
            let welcome = Welcome { version: "0".into(), chinese: true, notes: false };
            Some(self.0.borrow().up.then(|| (Toy(self.0.clone(), VecDeque::new()), welcome)))
        }
    }

    const PLAIN: Field = Field { secret: false, private: false, address: false, program: Program::Ordinary };

    fn door(up: bool) -> (Shared, Door<Ours>, Starts) {
        let (world, starts) = (Shared::default(), Starts::default());
        world.borrow_mut().up = up;
        let door = Door::new(Ours(world.clone()), starts.clone());
        (world, door, starts)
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
    fn that_there_is_no_engine_is_said_over_one_word_each_time_a_field_is_come_to() {
        let (world, mut door, starts) = door(false);
        door.focus(1, PLAIN);
        letter(&mut door, 'n');
        assert_eq!(door.trouble(), None, "it may still come");
        starts.nowhere();
        let said = |door: &mut Door<Ours>, c| {
            letter(door, c);
            door.trouble().is_some()
        };
        assert_eq!(['i', 'h', ' ', 'n', 'i'].map(|c| said(&mut door, c)), [true, true, false, false, false]);
        door.focus(2, PLAIN);
        assert!(said(&mut door, 'n') && !said(&mut door, ' ') && !said(&mut door, 'n'));
        door.left(2);
        door.focus(2, PLAIN);
        assert!(said(&mut door, 'n') && !said(&mut door, ' '));
        *world.borrow_mut() = World { up: true, now: 60_000, ..World::default() };
        // a key looks for it, and one after that has it
        letter(&mut door, ' ');
        assert!(letter(&mut door, 'n').is_some());
        assert_eq!(starts.trouble(), None);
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
        let try_all = |starts: &Starts| (0..4).for_each(|_| starts.try_one(|| true, || None));
        try_all(&starts);
        letter(&mut door, 'n');
        world.borrow_mut().now = SERVED_MS - 1;
        letter(&mut door, 'i');
        starts.met();
        starts.try_one(|| true, || None);
        assert!(starts.trouble().is_some(), "not for long enough");
        world.borrow_mut().now = SERVED_MS;
        letter(&mut door, 'h');
        starts.met();
        starts.try_one(|| true, || None);
        assert_eq!(starts.trouble(), None);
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
