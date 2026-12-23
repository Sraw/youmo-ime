//! The addon's end of a [Link]: which field is typed in, and whose a key is while no engine answers.

use crate::keys;
use crate::starts::Starts;
use std::time::Instant;
use youmo_desk_ui::keys::{acts, is_letter};
use youmo_desk_ui::reply::fit;
use youmo_wire::link::{Link, Ports};
use youmo_wire::message::{Answer, Field, Key, Request, Shown};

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
}

impl<P: Ports> Door<P> {
    pub fn new(ports: P, starts: Starts) -> Door<P> {
        let link = Link::new(ports);
        Door { link, starts, field: None, composing: false, unheard: false, said: None, notes: false, engine_us: 0 }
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
        self.ask(Request::Focus { context: Some(context), field });
        same
    }

    pub fn left(&mut self, context: u32) {
        if self.field.take_if(|f| f.0 == context).is_some() {
            (self.unheard, self.said) = (false, None);
            self.ask(Request::Focus { context: None, field: Field::default() });
        }
    }

    pub fn reset(&mut self, context: u32) {
        self.unheard = false;
        self.ask(Request::Reset { context });
    }

    /// What the user is to be told in the candidates' place over a word begun with no engine: once each time a field is
    /// come to.
    pub fn trouble(&mut self) -> Option<&'static str> {
        let why = self.starts.trouble()?;
        self.said = match self.said {
            Some(goes_on) => Some(goes_on && self.unheard),
            None => self.unheard.then_some(true),
        };
        self.said.unwrap_or(false).then_some(why)
    }

    fn ask(&mut self, request: Request) -> Option<Shown> {
        if let Some(welcome) = self.link.settle() {
            self.starts.met();
            self.notes = welcome.notes;
            // it knows nothing of the field yet
            if let (Some((context, field)), false) = (self.field, matches!(request, Request::Focus { .. })) {
                self.call(Request::Focus { context: Some(context), field });
            }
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
        shown
    }
}

/// [keys::read]'s key, by the clock of the program's own where it tells the time.
pub fn key(sym: i32, states: i32, code: u32, time_ms: u32, now_ms: u64, up: bool, repeat: bool) -> Key {
    let time = if time_ms == 0 { now_ms as i64 } else { time_ms.into() };
    keys::read(sym, states, code, up, repeat, time)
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
            match e.request {
                Request::Key { key, .. } if is_letter(&key) => w.typed.push(char::from(key.sym as u8)),
                _ => w.typed.clear(),
            }
            let answer = Answer::Shown(Shown { preedit: w.typed.clone(), taken: true, ..Shown::default() });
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
}
