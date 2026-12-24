//! Which field is typed in. macOS makes and drops a controller for it as it likes, and may end a field's session and
//! begin it again within one key, so a field is known by its program and its own name, and is left only once another is
//! typed in or it has not come back for a moment.

use std::sync::{Mutex, MutexGuard, PoisonError};

/// How long a field let go may take to come back.
const BACK_MS: i64 = 150;
// past it the one longest unused is forgotten: come back, it is a new one
const MOST: usize = 256;

/// What the shell does, in this order.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum Act {
    /// What is composed there goes in as it is, and the engine is told that no field is typed in.
    Leave {
        field: u32,
    },
    Enter {
        field: u32,
    },
}

#[derive(Default)]
struct State {
    // the last used at the end
    known: Vec<(String, String, u32)>,
    given: u32,
    now: Option<u32>,
    // when the field let go is left
    until: Option<i64>,
}

impl State {
    fn number(&mut self, program: String, name: String) -> u32 {
        let known = self.known.iter().position(|(p, n, _)| *p == program && *n == name);
        let field = match known {
            Some(at) => self.known.remove(at).2,
            None => {
                self.given += 1;
                self.given
            }
        };
        if self.known.len() == MOST {
            self.known.remove(0);
        }
        self.known.push((program, name, field));
        field
    }

    fn leave(&mut self) -> Vec<Act> {
        self.until = None;
        self.now.take().map(|field| Act::Leave { field }).into_iter().collect()
    }
}

#[derive(Default, uniffi::Object)]
pub struct Fields(Mutex<State>);

impl Fields {
    fn state(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[uniffi::export]
impl Fields {
    #[uniffi::constructor]
    pub fn new() -> Self {
        Fields::default()
    }

    /// `activateServer:`, or a key of the field: the system may send one without the other.
    pub fn entered(&self, program: String, name: String) -> Vec<Act> {
        let mut s = self.state();
        let field = s.number(program, name);
        if s.now == Some(field) {
            s.until = None;
            return Vec::new();
        }
        let mut acts = s.leave();
        s.now = Some(field);
        acts.push(Act::Enter { field });
        acts
    }

    /// Whether it is the one typed in: a word about another comes late.
    pub fn is_current(&self, program: String, name: String) -> bool {
        let s = self.state();
        s.known.iter().any(|(p, n, field)| s.now == Some(*field) && *p == program && *n == name)
    }

    /// `deactivateServer:`: how long until [Fields::passed] is to be asked; none where it is another's, late.
    pub fn let_go(&self, program: String, name: String, now_ms: i64) -> Option<i64> {
        let mut s = self.state();
        let field = s.known.iter().find(|(p, n, _)| *p == program && *n == name)?.2;
        if s.now != Some(field) {
            return None;
        }
        s.until = Some(now_ms + BACK_MS);
        Some(BACK_MS)
    }

    pub fn passed(&self, now_ms: i64) -> Vec<Act> {
        let mut s = self.state();
        if s.until.is_some_and(|until| now_ms >= until) { s.leave() } else { Vec::new() }
    }

    pub fn current(&self) -> Option<u32> {
        self.state().now
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn enter(f: &Fields, program: &str, name: &str) -> Vec<Act> {
        f.entered(program.into(), name.into())
    }

    fn let_go(f: &Fields, name: &str, now: i64) -> Option<i64> {
        f.let_go("a".into(), name.into(), now)
    }

    #[test]
    fn a_session_ended_and_begun_again_at_every_key_is_one_field() {
        let f = Fields::new();
        assert_eq!(enter(&f, "a", "1"), [Act::Enter { field: 1 }]);
        for t in 0..20 {
            assert_eq!(let_go(&f, "1", t * 100), Some(BACK_MS));
            assert_eq!(f.passed(t * 100 + 40), []);
            assert_eq!(enter(&f, "a", "1"), []);
            assert_eq!(f.passed(t * 100 + 99_999), [], "came back");
        }
    }

    #[test]
    fn a_field_is_left_for_another_at_once_and_for_none_after_a_moment() {
        let f = Fields::new();
        enter(&f, "a", "1");
        assert_eq!(let_go(&f, "1", 1000), Some(BACK_MS));
        assert_eq!(enter(&f, "b", "1"), [Act::Leave { field: 1 }, Act::Enter { field: 2 }]);
        assert_eq!(let_go(&f, "1", 1010), None, "said late, of the one left");
        assert_eq!((f.passed(9999), f.current()), (vec![], Some(2)));
        f.let_go("b".into(), "1".into(), 2000);
        assert_eq!(f.passed(2000 + BACK_MS), [Act::Leave { field: 2 }]);
        assert_eq!((f.passed(9999), f.current()), (vec![], None));
        assert_eq!(enter(&f, "a", "1"), [Act::Enter { field: 1 }], "the number it had");
    }

    #[test]
    fn a_number_is_never_anothers() {
        let f = Fields::new();
        for i in 0..MOST as u32 + 1 {
            assert_eq!(enter(&f, "a", &i.to_string()).last(), Some(&Act::Enter { field: i + 1 }));
        }
        let back = enter(&f, "a", "0");
        assert_eq!(back.last(), Some(&Act::Enter { field: MOST as u32 + 2 }), "forgotten, so new");
        assert_eq!(f.state().known.len(), MOST);
    }
}
