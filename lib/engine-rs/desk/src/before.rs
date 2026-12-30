//! What the engine knows to stand before the cursor, by which a text a shell reads there is news to it or not.

use std::time::{Duration, Instant};
use youmo_host::key::{KeyStates, KeySyms};
use youmo_wire::message::{BEFORE_MOST, Before, Key};

// as much of a text as says it is the same one, where its start is out of sight
const OVERLAP: usize = 8;

/// None: not known.
#[derive(Default)]
pub(crate) struct Stands(Option<Vec<char>>);

impl Stands {
    /// `text` stands there. Whether the engine did not know.
    pub(crate) fn told(&mut self, text: &Before) -> bool {
        let text: Vec<char> = text.chars().collect();
        let known = self.0.as_ref().is_some_and(|known| {
            // one shorter than it may be is all there is
            known == &text
                || text.len() == BEFORE_MOST
                    && (known.ends_with(&text) || known.len() >= OVERLAP && text.ends_with(known))
        });
        if !known {
            self.0 = Some(text);
        }
        !known
    }

    /// The engine put `text` in. A mark ends what it goes on from, and so do letters in Chinese; English has them in it.
    pub(crate) fn put(&mut self, text: &str, cursor_back: u32, chinese: bool) {
        let Some(last) = text.chars().next_back() else { return };
        let goes_on = cursor_back == 0 && (!chinese || last.is_alphabetic() && !last.is_ascii());
        let Some(known) = self.0.as_mut().filter(|_| goes_on) else {
            self.0 = None;
            return;
        };
        known.extend(text.chars());
        known.drain(..known.len().saturating_sub(2 * BEFORE_MOST));
    }

    /// The program got `key`, which the engine knows no more of than that it did, but for a Backspace.
    pub(crate) fn passed(&mut self, key: &Key) {
        if key.up || crate::is_held(key.sym) {
            return;
        }
        let shift_too = key.states & !KeyStates::SHIFT == 0;
        if let Some(known) = self.0.as_mut().filter(|_| key.sym == KeySyms::BACKSPACE && shift_too) {
            known.pop();
        } else {
            self.0 = None;
        }
    }
}

// a word's length and some: past it there is more to delete than to type
const JUST_MOST: usize = 8;
/// As long as they are kept, once nothing more is typed.
pub(crate) const JUST_FOR: Duration = Duration::from_secs(5 * 60);

// what a word was asked for of, for the settings' page till it has it: of `field`, and since then
struct Asked {
    text: String,
    field: Option<(u64, u32)>,
    since: Instant,
}

/// The characters just typed in a field, for a word to be made of; in memory alone.
#[derive(Default)]
pub(crate) struct Just {
    field: Option<(u64, u32)>,
    // of the field typed in now: the client, and which of its programs
    program: Option<(u64, u64)>,
    text: Vec<char>,
    since: Option<Instant>,
    // of the program's field before this one, till a key in this one
    elsewhere: Vec<char>,
    asked: Option<Asked>,
}

impl Just {
    /// The engine put `text` in. A mark or a letter as typed begins anew.
    pub(crate) fn put(&mut self, field: Option<(u64, u32)>, text: &str) {
        self.typed(field);
        if self.field != field {
            self.text.clear();
            self.field = field;
        }
        for c in text.chars() {
            if c.is_alphabetic() && !c.is_ascii() { self.text.push(c) } else { self.text.clear() }
        }
        self.text.drain(..self.text.len().saturating_sub(JUST_MOST));
        self.since = Some(Instant::now());
    }

    /// The program got `key`, typed in `field`.
    pub(crate) fn passed(&mut self, field: Option<(u64, u32)>, key: &Key) {
        if key.up || crate::is_held(key.sym) {
            return;
        }
        self.typed(field);
        match key.sym {
            KeySyms::BACKSPACE if key.states & !KeyStates::SHIFT == 0 => _ = self.text.pop(),
            _ => self.text.clear(),
        }
    }

    // The page's own field may have the focus before the page asks: what is asked goes once another is typed in.
    fn typed(&mut self, field: Option<(u64, u32)>) {
        self.elsewhere.clear();
        self.asked.take_if(|a| a.field != field);
    }

    /// `text` stands before the cursor, which another may have moved.
    pub(crate) fn stands(&mut self, text: &str) {
        if !text.ends_with(&self.text.iter().collect::<String>()) {
            self.text.clear();
        }
    }

    /// `field` is typed in now, of `program`; None: not known, so another than any, be the field the same: a desktop may
    /// have one for all its programs.
    pub(crate) fn entered(&mut self, field: (u64, u32), program: Option<(u64, u64)>) {
        let before = std::mem::replace(&mut self.program, program);
        if program.is_none() || before != program {
            self.ends();
        } else if self.field != Some(field) && !self.text.is_empty() {
            self.elsewhere = std::mem::take(&mut self.text);
        }
    }

    /// A menu that took the focus acts for `field`, which the program may have made anew as it had it back.
    pub(crate) fn menu_picked(&mut self, field: Option<(u64, u32)>) {
        if !self.elsewhere.is_empty() {
            self.text = std::mem::take(&mut self.elsewhere);
            // with none held they are still whose they were
            self.field = field.or(self.field);
        }
    }

    /// The client `id` has no field any more.
    pub(crate) fn gone(&mut self, id: u64) {
        self.asked.take_if(|a| a.field.is_some_and(|f| f.0 == id));
        if self.field.is_some_and(|f| f.0 == id) {
            self.ends();
        }
    }

    /// A field nothing may be known of is typed in now.
    pub(crate) fn private(&mut self) {
        self.asked = None;
        self.elsewhere.clear();
    }

    /// What goes on is typed elsewhere, or as something else.
    pub(crate) fn ends(&mut self) {
        self.text.clear();
        self.elsewhere.clear();
    }

    /// The client `id` asks for a word of what was typed in `field`; with none held, in the one there was last, if that was
    /// its own.
    pub(crate) fn ask(&mut self, id: u64, field: Option<(u64, u32)>) {
        let here = self.field.is_some_and(|f| f.0 == id) && (field.is_none() || field == self.field);
        let text = if here { self.text.iter().collect() } else { String::new() };
        self.asked = Some(Asked { text, field: self.field, since: Instant::now() }).filter(|a| !a.text.is_empty());
    }

    pub(crate) fn take(&mut self) -> String {
        self.asked.take().map(|a| a.text).unwrap_or_default()
    }

    /// How long the first of the two is kept still, each forgotten here once that is over; None: there is nothing.
    pub(crate) fn left(&mut self, now: Instant) -> Option<Duration> {
        let left = |since| JUST_FOR.checked_sub(now.saturating_duration_since(since)).filter(|l| !l.is_zero());
        let text = self.since.filter(|_| !(self.text.is_empty() && self.elsewhere.is_empty())).and_then(left);
        if text.is_none() {
            self.ends();
        }
        self.asked.take_if(|a| left(a.since).is_none());
        text.into_iter().chain(self.asked.as_ref().and_then(|a| left(a.since))).min()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn told(stands: &mut Stands, text: &str) -> bool {
        stands.told(&text.into())
    }

    fn key(sym: i32, states: i32) -> Key {
        Key { sym, states, ..Key::default() }
    }

    #[test]
    fn what_the_engine_put_there_is_no_news_and_what_another_did_is() {
        let mut s = Stands::default();
        assert!(told(&mut s, ""), "nothing known yet");
        assert!(!told(&mut s, ""));
        s.put("你好", 0, true);
        assert!(!told(&mut s, "你好"));
        assert!(told(&mut s, "好") && told(&mut s, "") && told(&mut s, "他说你好"), "moved, sent, moved");
        s.passed(&key(KeySyms::BACKSPACE, 0));
        assert!(!told(&mut s, "他说你"));
        s.passed(&key(0xffe1, 0));
        s.passed(&Key { up: true, ..key(KeySyms::RETURN, 0) });
        assert!(!told(&mut s, "他说你"));
        for other in [key(KeySyms::RETURN, 0), key(KeySyms::BACKSPACE, KeyStates::CTRL), key('3' as i32, 0)] {
            s.passed(&other);
            assert!(told(&mut s, "他说你"), "{other:?}");
        }
    }

    #[test]
    fn of_a_long_text_its_end_says_it_is_the_same() {
        let mut s = Stands::default();
        let long: String = ('一'..).take(200).collect();
        let end = |n: usize| long.chars().skip(n - BEFORE_MOST).take(BEFORE_MOST).collect::<String>();
        assert!(told(&mut s, &end(100)));
        for at in 100..199 {
            s.put(&long.chars().nth(at).unwrap().to_string(), 0, true);
            assert!(!told(&mut s, &end(at + 1)));
        }
        for at in (150..199).rev() {
            s.passed(&key(KeySyms::BACKSPACE, 0));
            assert!(!told(&mut s, &end(at)), "{at}");
        }
        assert!(told(&mut s, &end(100)), "the cursor put elsewhere");
    }

    #[test]
    fn a_mark_put_in_ends_what_chinese_goes_on_from_and_not_english() {
        for (text, back, chinese, news) in [
            ("你", 0, true, false),
            ("，", 0, true, true),
            ("ni", 0, true, true),
            ("（）", 1, true, true),
            ("hello ", 0, false, false),
        ] {
            let mut s = Stands::default();
            told(&mut s, "a");
            s.put(text, back, chinese);
            assert_eq!(told(&mut s, &format!("a{text}")), news, "{text}");
        }
    }
}
