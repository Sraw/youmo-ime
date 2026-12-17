//! What every program is told while there is no engine: no key is taken, why is said once, and the settings can be opened.

use crate::{SETTINGS, settings_line};
use std::collections::HashMap;
use youmo_wire::message::{Answer, Envelope, Look, Request, Shown};
use youmo_wire::{PROTO, speaks};

#[derive(Default)]
pub struct Blank {
    // by connection: whether it was told why
    told: HashMap<u32, bool>,
    settings: Option<&'static str>,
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
            self.told.insert(connection, false);
            return Some(Answer::Welcome { proto: PROTO, version: version.to_owned(), chinese: true, notes: false });
        }
        let told = self.told.get_mut(&connection)?;
        let nothing = Shown { chinese: true, ..Shown::default() };
        Some(match &e.request {
            Request::WouldTake { .. } => Answer::Would(false),
            Request::Menu => Answer::Menu(vec![settings_line()]),
            Request::MenuPick { id, .. } => {
                if id == SETTINGS && in_front(connection) {
                    self.settings = Some("home");
                }
                Answer::Shown(nothing)
            }
            Request::Focus { context: Some(_), field } if !*told && !field.secret && in_front(connection) => {
                *told = true;
                Answer::Shown(Shown { tip: why.to_owned(), look: Some(Box::new(look.clone())), ..nothing })
            }
            Request::Seen { .. } | Request::Note(_) => return None,
            _ => Answer::Shown(nothing),
        })
    }

    pub fn gone(&mut self, connection: u32) {
        self.told.remove(&connection);
    }

    /// As [Desk::opens_settings](crate::Desk::opens_settings).
    pub fn opens_settings(&mut self) -> Option<&'static str> {
        self.settings.take()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use youmo_wire::message::{Field, Key};

    #[test]
    fn no_key_is_taken_and_why_is_said_once_to_the_program_in_front() {
        let mut b = Blank::default();
        let mut say = |connection, request, front: bool| {
            let e = Envelope { seq: 1, expires_ms: u64::MAX, request };
            b.hear(connection, &e, "0.8.0", "why", &Look::default(), |_| front)
        };
        let (context, field) = (Some(1), Field::default());
        assert_eq!(say(1, Request::Menu, true), None, "not greeted");
        for c in [1, 2] {
            let hello = Request::Hello { proto: PROTO, client: 7, version: String::new() };
            assert!(matches!(say(c, hello, true), Some(Answer::Welcome { .. })));
        }
        let mut tip = |connection, request, front| match say(connection, request, front) {
            Some(Answer::Shown(s)) => s.tip,
            other => panic!("{other:?}"),
        };
        let secret = Field { secret: true, private: true };
        assert_eq!(tip(1, Request::Focus { context, field: secret }, true), "");
        assert_eq!(tip(1, Request::Focus { context, field }, false), "");
        assert_eq!(tip(1, Request::Focus { context, field }, true), "why");
        assert_eq!(tip(1, Request::Focus { context, field }, true), "");
        assert_eq!(tip(2, Request::Focus { context, field }, true), "why");
        assert_eq!(say(1, Request::WouldTake { context: 1, key: Key::default() }, true), Some(Answer::Would(false)));
        let pick = || Request::MenuPick { context, id: SETTINGS.into() };
        say(1, pick(), false);
        assert_eq!(b.opens_settings(), None);
        let e = Envelope { seq: 9, expires_ms: u64::MAX, request: pick() };
        b.hear(1, &e, "", "", &Look::default(), |_| true);
        assert_eq!((b.opens_settings(), b.opens_settings()), (Some("home"), None));
    }
}
