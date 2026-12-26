//! What the keys of a letter keyboard past the full one send (the board crate's `letter_board`) for Android, over
//! [crate::policy_door].

use jni_sys::jint;
use youmo_board::im_keyboards::Layout;
use youmo_board::letter_board::{Face, LetterBoard, Now, Sent};

use crate::policy_door::{In, Out};

impl Out {
    fn sent(self, sent: Option<Sent>) -> Self {
        match sent {
            None => self.number(0),
            Some(Sent::Key(c)) => self.number(1).number(c as i32),
            Some(Sent::Commit { text, replacing }) => self.number(2).text(&text).text(&replacing),
        }
    }
}

struct Key {
    id: String,
    send: String,
    label: String,
    letters: String,
}

impl Key {
    fn read(i: &mut In) -> Key {
        Key { id: i.text(), send: i.text(), label: i.text(), letters: i.text() }
    }

    fn face(&self) -> Face<'_> {
        Face { id: &self.id, send: &self.send, label: &self.label, letters: &self.letters }
    }
}

pub(crate) fn new(i: &mut In) -> LetterBoard {
    let kind = Layout::ALL[i.number() as usize];
    LetterBoard::of(kind, i.flag(), i.number(), i.groups()).expect("a letter keyboard").0
}

// RustLetterBoard's ops
pub(crate) fn call(b: &mut LetterBoard, op: jint, i: &mut In) -> Out {
    let o = Out::default();
    match op {
        0 => {
            let (key, at) = (Key::read(i), i.flag().then(|| (i.double() as f32, i.double() as f32)));
            let (time, composing, upper, spells) = (i.number(), i.flag(), i.flag(), i.flag());
            let (marks, nine_one) = (i.pairs(), i.texts());
            let now = Now { time, composing, marks: &marks, nine_one: &nine_one, upper, spells };
            o.sent(b.press(key.face(), at, now))
        }
        1 => {
            let c = i.text().chars().next().expect("a character");
            o.sent(b.picked(c, Now { spells: i.flag(), ..Now::default() }))
        }
        2 => o.maybe(b.peek(&i.text(), i.number()).as_deref()),
        3 => o.all(i.many(Key::read), |o, key| o.text(&b.typing_mark(key.face()))),
        4 => {
            b.set_nine_letters(&i.nine_keys());
            o
        }
        5 => {
            b.set_table_keys(&i.text());
            o
        }
        _ => {
            b.reset();
            o
        }
    }
}
