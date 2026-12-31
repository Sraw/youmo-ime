//! An engine for the tests, in the socket's place: letters are composed, a space puts 你好 or 你 in, Shift turns to English.
//! z is a space it takes long over, or with nothing composed a mark that goes in; y a letter it takes as long over.

use crate::shell::Shell;
use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;
use std::time::Duration;
use youmo_door::doors::Doors;
use youmo_wire::link::{Pipe, Ports, Welcome};
use youmo_wire::message::{Answer, Candidate, Envelope, Field, MenuLine, Reply, Request, Shown};

const SLOW: Duration = Duration::from_millis(200);

#[derive(Default)]
pub struct World {
    pub now: u64,
    // whether an engine is there
    pub up: bool,
    pub heard: Vec<Request>,
    typed: String,
    field: Field,
    english: bool,
    // of English, said over the next key
    tip: &'static str,
}

pub type Shared = Rc<RefCell<World>>;

pub fn shell(up: bool) -> (Shell<Ours>, Shared) {
    let world = Rc::new(RefCell::new(World { up, ..World::default() }));
    let (dials, clock) = (world.clone(), world.clone());
    (Shell::new(Doors::new(move |_| Ours(dials.clone())), move || clock.borrow().now), world)
}

pub struct Ours(Shared);

impl Ports for Ours {
    type Pipe = Toy;
    fn now_ms(&self) -> u64 {
        self.0.borrow().now
    }
    fn dial(&mut self, _: u64) {}
    fn refused(&self) -> bool {
        false
    }
    fn dialled(&mut self) -> Option<Option<(Toy, Welcome)>> {
        let welcome = Welcome { version: String::new(), chinese: true, notes: false };
        Some(self.0.borrow().up.then(|| (Toy(self.0.clone(), VecDeque::new()), welcome)))
    }
}

pub struct Toy(Shared, VecDeque<Vec<u8>>);

impl Pipe for Toy {
    fn send(&mut self, frame: &[u8], _: u64) -> Option<()> {
        let mut w = self.0.borrow_mut();
        if !w.up {
            return None;
        }
        let e = Envelope::read(&frame[4..]).unwrap();
        w.heard.push(e.request.clone());
        if e.request.answered() {
            let answer = w.answer(e.request);
            self.1.push_back(Reply { seq: e.seq, engine_us: 1, answer }.frame()[4..].to_vec());
        }
        Some(())
    }

    fn receive(&mut self, _: u64) -> Option<Vec<u8>> {
        self.1.pop_front()
    }
}

impl World {
    fn answer(&mut self, request: Request) -> Answer {
        let (mut commit, mut taken) = (String::new(), false);
        self.tip = "";
        match request {
            Request::Menu => {
                let line = |id: &str, one_of| MenuLine { id: id.into(), label: id.into(), checked: one_of, one_of };
                return Answer::Menu(vec![line("pinyin", true), line("", false), line("settings", false)]);
            }
            Request::Focus { field, .. } => {
                self.field = field;
                self.typed.clear();
            }
            Request::Reset { .. } => self.typed.clear(),
            Request::Mode { chinese, .. } => self.english = !chinese,
            Request::Pick { .. } => commit = self.word(),
            Request::Key { key, .. } if !key.up && !self.field.secret => match u8::try_from(key.sym) {
                Ok(c) if c.is_ascii_lowercase() && c != b'z' && !self.english => {
                    if c == b'y' {
                        std::thread::sleep(SLOW);
                    }
                    self.typed.push(c.into());
                    taken = true;
                }
                Ok(b'z') => {
                    std::thread::sleep(SLOW);
                    (commit, taken) = (if self.typed.is_empty() { "，".into() } else { self.word() }, true);
                }
                // a pair, and the cursor between
                Ok(b'"') => {
                    let shown =
                        Shown {
                            taken: true, commit: "“”".into(), cursor_back: 1, chinese: true, ..Shown::default()
                        };
                    return Answer::Shown(shown);
                }
                Ok(b' ') if !self.typed.is_empty() => (commit, taken) = (self.word(), true),
                Err(_) if key.sym == 0xffe1 => {
                    self.english = !self.english;
                    self.tip = if self.english { "英文" } else { "中文" };
                    commit = std::mem::take(&mut self.typed);
                }
                _ => {}
            },
            _ => {}
        }
        let preedit = match self.typed.strip_prefix("ni") {
            Some(rest) if !rest.is_empty() => format!("ni {rest}"),
            _ => self.typed.clone(),
        };
        let word = Candidate { label: "1".into(), text: "你好".into(), ..Candidate::default() };
        Answer::Shown(Shown {
            taken,
            commit,
            preedit_cursor: preedit.len() as u32,
            candidates: if preedit.is_empty() { Vec::new() } else { vec![word] },
            page: 4,
            preedit,
            tip: self.tip.into(),
            chinese: !self.english,
            ..Shown::default()
        })
    }

    fn word(&mut self) -> String {
        if std::mem::take(&mut self.typed).len() > 2 { "你好".into() } else { "你".into() }
    }
}
