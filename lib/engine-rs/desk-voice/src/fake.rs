//! Words with no microphone and no model, a character at a time, for trying where they go: into other programs' fields by
//! a clock and not by a key.

use crate::line::Said;

const PREPARE_MS: u64 = 300;
const CHAR_MS: u64 = 150;
/// From the lift to the last words, as measured of the real one.
const REST_MS: u64 = 500;
/// The last characters a recognizer still changes.
const CHANGES: usize = 3;

pub const SENTENCES: [&str; 4] = ["今天天气不错，", "hello world，", "我们下午三点开会。", "记得带上电脑。"];

pub struct Fake {
    began: u64,
    // the sentence being said, and how many came before it
    at: usize,
    sentence_began: u64,
    // of the sentence, put in the field by another hand
    typed: usize,
    shown: String,
    listening: bool,
    lifted: Option<u64>,
}

impl Fake {
    pub fn new(now_ms: u64) -> Fake {
        let sentence_began = now_ms + PREPARE_MS;
        Fake { began: now_ms, at: 0, sentence_began, typed: 0, shown: String::new(), listening: false, lifted: None }
    }

    pub fn lift(&mut self, now_ms: u64) {
        self.lifted.get_or_insert(now_ms);
    }

    pub fn typed(&mut self) {
        self.typed += self.shown.chars().count();
        self.shown.clear();
    }

    /// Since last asked.
    pub fn said(&mut self, now_ms: u64) -> Vec<Said> {
        let mut out = Vec::new();
        if !self.listening && now_ms >= self.began + PREPARE_MS {
            self.listening = true;
            out.push(Said::Status("正在听…".into()));
        }
        // nothing is said past the lift
        let until = self.lifted.unwrap_or(now_ms).min(now_ms);
        loop {
            let sentence = SENTENCES[self.at % SENTENCES.len()];
            let said = (until.saturating_sub(self.sentence_began) / CHAR_MS) as usize;
            let of = |n: usize| sentence.chars().take(n).skip(self.typed).collect::<String>();
            let all = sentence.chars().count();
            if said > all + CHANGES {
                out.push(Said::Piece(of(all)));
                self.sentence_began += (all + CHANGES + 1) as u64 * CHAR_MS;
                (self.at, self.typed) = (self.at + 1, 0);
                self.shown.clear();
                continue;
            }
            let tail = of(said);
            if let Some(lifted) = self.lifted
                && now_ms >= lifted + REST_MS
            {
                if !tail.is_empty() {
                    out.push(Said::Piece(tail));
                }
                out.push(Said::Over(String::new()));
            } else if tail != self.shown {
                self.shown.clone_from(&tail);
                out.push(Said::Tail(tail));
            }
            return out;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // every 100 ms from 0; what was put in the field, and the tail then
    fn run(until: u64, mut at: impl FnMut(u64, &mut Fake)) -> (String, String) {
        let (mut fake, mut field, mut tail) = (Fake::new(0), String::new(), String::new());
        for now in (0..=until).step_by(100) {
            at(now, &mut fake);
            for said in fake.said(now) {
                match said {
                    Said::Tail(t) => tail = t,
                    Said::Piece(p) => {
                        field += &p;
                        tail.clear();
                    }
                    Said::Over(_) => return (field, tail),
                    Said::Here | Said::Mic(_) | Said::Status(_) => {}
                }
            }
        }
        (field, tail)
    }

    #[test]
    fn it_says_its_sentences_one_after_another_and_the_rest_after_the_lift() {
        let (field, tail) = run(3_500, |_, _| {});
        assert_eq!((field.as_str(), tail.is_empty()), (SENTENCES[0], false));
        let (field, _) = run(9_000, |now, fake| {
            if now == 3_000 {
                fake.lift(now);
            }
        });
        assert!(field.starts_with("今天天气不错，hello w"), "{field}");
    }

    #[test]
    fn what_was_left_in_the_field_is_not_said_again() {
        let mut left = String::new();
        let (field, _) = run(3_000, |now, fake| {
            if now == 1_000 {
                left = fake.shown.clone();
                fake.typed();
            }
        });
        assert!(!left.is_empty());
        assert_eq!(left + &field, SENTENCES[0]);
    }
}
