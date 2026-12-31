//! What every program is told while there is no engine: no Chinese is typed, why is said once, and the settings can be opened.

use crate::{SETTINGS, settings_line};
use std::collections::HashMap;
use youmo_wire::message::{Answer, Envelope, Key, Look, Program, Request, Shown, TELLS_MS};
use youmo_wire::{PROTO, speaks};

struct Client {
    hello: Envelope,
    // its program's file
    program: Option<Program>,
    // its field, for an engine that comes
    focus: Option<Envelope>,
    // when each program was first told why, by its keys' clock and [youmo_wire::message::Field::once]
    told: HashMap<(u64, u32), i64>,
}

/// What a [Desk](crate::Desk) that comes now is to hear of a connection first.
pub(crate) struct Known {
    pub(crate) connection: u32,
    pub(crate) hello: Envelope,
    pub(crate) program: Option<Program>,
    pub(crate) focus: Option<Envelope>,
}

#[derive(Default)]
pub struct Blank {
    clients: HashMap<u32, Client>,
    settings: Option<&'static str>,
}

impl Client {
    // the program typed in, where what is typed is not a password
    fn typed_in(&self) -> Option<(u64, u32)> {
        match self.focus.as_ref()?.request {
            Request::Focus { context: Some(context), field } if !field.secret => Some(field.once(context)),
            _ => None,
        }
    }

    // pinyin typed or let go
    fn to_tell(&self, key: &Key) -> bool {
        let begins = || !key.up && self.typed_in().is_some_and(|of| !self.told.contains_key(&of));
        is_letter(key) && (self.telling(key) || begins())
    }

    fn telling(&self, key: &Key) -> bool {
        let since = self.typed_in().and_then(|of| self.told.get(&of));
        since.is_some_and(|at| (0..TELLS_MS).contains(&(key.time_ms - at)))
    }
}

fn is_letter(key: &Key) -> bool {
    u8::try_from(key.sym).is_ok_and(|c| c.is_ascii_lowercase()) && key.states == 0
}

impl Blank {
    /// As [Desk::hear](crate::Desk::hear). `why`: what is missing.
    pub fn hear(
        &mut self,
        connection: u32,
        e: &Envelope,
        version: &str,
        why: &str,
        look: &Look,
        in_front: impl Fn(u32) -> bool,
    ) -> Option<Answer> {
        if let Request::Hello { proto, .. } = e.request {
            if !speaks(proto) {
                return Some(Answer::Refused { proto: PROTO });
            }
            self.clients
                .insert(connection, Client { hello: e.clone(), program: None, focus: None, told: HashMap::new() });
            return Some(Answer::Welcome { proto: PROTO, version: version.to_owned(), chinese: true, notes: false });
        }
        let client = self.clients.get_mut(&connection)?;
        if let Request::Focus { context, .. } = e.request {
            // a password's by now or not
            if let Some(Request::Focus { context: Some(left), field }) = client.focus.as_ref().map(|e| &e.request)
                && field.program != Program::Untold
                && context != Some(*left)
            {
                client.told.remove(&(0, *left));
            }
            client.focus = Some(e.clone());
        }
        let nothing = Shown { chinese: true, ..Shown::default() };
        Some(match &e.request {
            Request::WouldTake { key, .. } => Answer::Would(client.to_tell(key) && in_front(connection)),
            // the letter is taken and put in, as what is said is gone with a key that is the program's
            Request::Key { key, .. } if client.to_tell(key) && in_front(connection) => {
                if let Some(of) = client.typed_in() {
                    client.told.entry(of).or_insert(key.time_ms);
                }
                let commit = if key.up { String::new() } else { char::from(key.sym as u8).to_string() };
                let look = Some(Box::new(look.clone()));
                Answer::Shown(Shown { taken: !key.up, commit, tip: why.to_owned(), look, ..nothing })
            }
            // a shell that asked first keeps this one to itself, and what is said is there for its time
            Request::Key { key, .. } if client.telling(key) && in_front(connection) => {
                Answer::Shown(Shown { tip: why.to_owned(), look: Some(Box::new(look.clone())), ..nothing })
            }
            Request::Menu => Answer::Menu(vec![settings_line()]),
            Request::MenuPick { id, .. } => {
                if id == SETTINGS && in_front(connection) {
                    self.settings = Some("home");
                }
                Answer::Shown(nothing)
            }
            Request::Seen { .. } | Request::Before { .. } | Request::Note(_) => return None,
            _ => Answer::Shown(nothing),
        })
    }

    pub fn gone(&mut self, connection: u32) {
        self.clients.remove(&connection);
    }

    /// As [Desk::told_program](crate::Desk::told_program).
    pub fn told_program(&mut self, connection: u32, program: Program) {
        if let Some(c) = self.clients.get_mut(&connection) {
            c.program = Some(program);
        }
    }

    /// Each connection there is, given up here.
    pub(crate) fn known(&mut self) -> impl Iterator<Item = Known> {
        let still = |e| Envelope { expires_ms: u64::MAX, ..e };
        self.clients.drain().map(move |(connection, Client { hello, program, focus, .. })| Known {
            connection,
            hello: still(hello),
            program,
            focus: focus.map(still),
        })
    }

    /// As [Desk::opens_settings](crate::Desk::opens_settings).
    pub fn opens_settings(&mut self) -> Option<&'static str> {
        self.settings.take()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use youmo_wire::message::Field;

    fn say(b: &mut Blank, connection: u32, request: Request, front: bool) -> Option<Answer> {
        let e = Envelope { seq: 1, expires_ms: u64::MAX, request };
        b.hear(connection, &e, "0.8.0", "why", &Look::default(), |_| front)
    }

    // what a key puts in and has said beside it
    fn typed(b: &mut Blank, connection: u32, key: Key, front: bool) -> (String, String) {
        let would = say(b, connection, Request::WouldTake { context: 1, key }, front);
        match say(b, connection, Request::Key { context: 1, key }, front) {
            Some(Answer::Shown(s)) if would == Some(Answer::Would(!s.tip.is_empty() && is_letter(&key))) => {
                (s.commit, s.tip)
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn why_is_said_once_to_the_program_in_front_as_a_word_begins_and_the_settings_open() {
        let mut b = Blank::default();
        assert_eq!(say(&mut b, 1, Request::Menu, true), None, "not greeted");
        for c in [1, 2] {
            let hello = Request::Hello { proto: PROTO, client: 7, version: String::new() };
            assert!(matches!(say(&mut b, c, hello, true), Some(Answer::Welcome { .. })));
        }
        let letter = |c: u8| Key { sym: i32::from(c), ..Key::default() };
        let focus =
            |secret| Request::Focus { context: Some(1), field: Field { secret, private: secret, ..Field::default() } };
        let nothing = (String::new(), String::new());
        assert_eq!(typed(&mut b, 1, letter(b'n'), true), nothing, "no field known");
        say(&mut b, 1, focus(true), true);
        assert_eq!(typed(&mut b, 1, letter(b'n'), true), nothing);
        say(&mut b, 1, focus(false), true);
        assert_eq!(typed(&mut b, 1, letter(b'n'), false), nothing);
        for other in [letter(b' '), letter(b'N'), Key { states: 4, ..letter(b'n') }, Key { up: true, ..letter(b'n') }] {
            assert_eq!(typed(&mut b, 1, other, true), nothing);
        }
        let at = |time_ms, c| Key { time_ms, ..letter(c) };
        let why = |c: &str| (c.to_owned(), "why".to_owned());
        assert_eq!(typed(&mut b, 1, at(1000, b'n'), true), why("n"));
        assert_eq!(typed(&mut b, 1, Key { up: true, ..at(1050, b'n') }, true), why(""));
        assert_eq!(typed(&mut b, 1, at(1100, b'i'), true), why("i"));
        assert_eq!(typed(&mut b, 1, at(1200, b' '), true), why(""), "the program's, and still said");
        assert_eq!(typed(&mut b, 1, at(8999, b'h'), true), why("h"), "as long as any notice");
        assert_eq!(typed(&mut b, 1, at(9000, b'a'), true), nothing, "not again");
        say(&mut b, 2, focus(false), true);
        assert_eq!(typed(&mut b, 2, letter(b'a'), true).1, "why");

        let of = |of| Request::Focus { context: Some(1), field: Field { of, ..Field::default() } };
        for (program, ms, said) in [(5, 0, true), (5, 8000, false), (6, 8000, true), (5, 8100, false), (6, 8200, true)]
        {
            say(&mut b, 2, of(program), true);
            assert_eq!(!typed(&mut b, 2, at(20_000 + ms, b'a'), true).1.is_empty(), said, "{program} {ms}");
        }
        // programs that cannot be told apart are told each time a field is come to, but not the only one of a connection
        for (context, program, ms, said) in [
            (1, Program::Unknown, 40_000, true),
            (2, Program::Unknown, 40_000, true),
            (2, Program::Untold, 40_000, false),
            (0, Program::Untold, 40_000, false),
            (3, Program::Untold, 40_000, false),
            (1, Program::Unknown, 48_000, true),
            (1, Program::Unknown, 56_000, false),
        ] {
            say(
                &mut b,
                2,
                Request::Focus { context: Some(context), field: Field { program, ..Field::default() } },
                true,
            );
            assert_eq!(!typed(&mut b, 2, at(ms, b'a'), true).1.is_empty(), said, "{context} {program:?}");
        }

        // one that turned into a password's before it was left is forgotten too
        let one = |secret| Field { secret, program: Program::Unknown, ..Field::default() };
        say(&mut b, 2, Request::Focus { context: Some(1), field: one(true) }, true);
        say(&mut b, 2, Request::Focus { context: None, field: Field::default() }, true);
        say(&mut b, 2, Request::Focus { context: Some(1), field: one(false) }, true);
        assert_eq!(typed(&mut b, 2, at(57_000, b'a'), true).1, "why");

        let pick = || Request::MenuPick { context: Some(1), id: SETTINGS.into() };
        say(&mut b, 1, pick(), false);
        assert_eq!(b.opens_settings(), None);
        say(&mut b, 1, pick(), true);
        assert_eq!((b.opens_settings(), b.opens_settings()), (Some("home"), None));
        let known = b.known().find(|k| k.connection == 1).unwrap();
        assert!(matches!(known.hello.request, Request::Hello { .. }));
        assert!(matches!(known.focus.unwrap().request, Request::Focus { context: Some(1), .. }));
        assert_eq!(b.known().count(), 0);
    }
}
