// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! An English session driven by a script (ime-eval's `EnglishSessionDump` at the tag v0.7.3, whose doc gives its settings; the
//! format is `SessionDump`'s): the Kotlin session's lines are held to these byte for byte.

use super::{EnglishBlocks, EnglishData, EnglishParts, EnglishPhrases, EnglishSession, EnglishUser, MAX_CORRECTION};
use crate::learn::clock::LearnClock;
use crate::learn::log::{LearnLog, LogOptions};
use crate::phrase::{CustomPhrases, Now, PhraseBook};
use crate::pinyin::NineKeyLetters;
use crate::session::Session;
use crate::session::dump::write;
use crate::session::script::{action, esc, unesc};
use crate::text::Text;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex};

/// Runs [script] over [data], the lines into [out] (`EnglishSessionDump.run`).
pub fn run<'d>(data: &'d EnglishData<'d>, script: &str, out: &mut String) {
    let mut runner = Runner::new(data);
    for line in script.lines() {
        runner.line(line, out);
    }
}

/// `EnglishSessionDump.Config`: what the next `@new` session is made with.
struct Config {
    keys: NineKeyLetters,
    page: i32,
    coarse: Vec<String>,
    phrases: String,
    correction: f32,
    data: bool,
    user: bool,
    block: bool,
}

impl Config {
    fn new() -> Self {
        Config {
            keys: NineKeyLetters::standard().clone(),
            page: super::DEFAULT_PAGE_SIZE,
            coarse: Vec::new(),
            phrases: String::new(),
            correction: MAX_CORRECTION,
            data: true,
            user: true,
            block: true,
        }
    }

    fn set(&mut self, name: &str, arg: &str) {
        match name {
            "keys" => {
                self.keys = if arg == "-" || arg == "nine" {
                    NineKeyLetters::standard().clone()
                } else if let Some(groups) = arg.strip_prefix("nine:") {
                    NineKeyLetters::of(&groups.split(',').collect::<Vec<_>>())
                } else {
                    panic!("no keyboard {arg}")
                }
            }
            "page" => self.page = arg.parse().expect("a number"),
            "coarse" => self.coarse = list(arg).iter().map(|w| String::from_utf16_lossy(w)).collect(),
            "phrases" => self.phrases = String::from_utf16_lossy(&unesc(arg)),
            "correction" => self.correction = arg.parse().expect("a number"),
            "data" => self.data = arg == "on",
            "user" => self.user = arg == "on",
            "block" => self.block = arg == "on",
            _ => panic!("no setting @{name}"),
        }
    }
}

fn list(arg: &str) -> Vec<Text> {
    if arg == "-" || arg.is_empty() { Vec::new() } else { arg.split(',').map(unesc).collect() }
}

/// `EnglishSessionDump.Clock`: the learning clock the script sets.
struct LearnAt(AtomicI64);

impl LearnClock for LearnAt {
    fn now(&self) -> i64 {
        self.0.load(Ordering::SeqCst)
    }

    fn offset(&self, _at: i64) -> i32 {
        8 * 3_600_000
    }
}

fn b(v: bool) -> &'static str {
    if v { "1" } else { "0" }
}

fn q(out: &mut String, fields: &[String]) {
    out.push('Q');
    for f in fields {
        out.push('\t');
        out.push_str(f);
    }
    out.push('\n');
}

/// `EnglishSessionDump.Runner`.
struct Runner<'d> {
    data: &'d EnglishData<'d>,
    config: Config,
    learn_at: Arc<LearnAt>,
    user: Rc<EnglishUser>,
    blocks: Rc<RefCell<EnglishBlocks>>,
    now: Rc<Cell<[i32; 6]>>,
    session: Option<EnglishSession<'d>>,
}

impl<'d> Runner<'d> {
    fn new(data: &'d EnglishData<'d>) -> Self {
        let learn_at = Arc::new(LearnAt(AtomicI64::new(1_765_000_000_000)));
        let mut log = LearnLog::new(None, learn_at.clone(), LogOptions::default());
        log.open();
        Runner {
            data,
            config: Config::new(),
            learn_at,
            user: Rc::new(EnglishUser::new(Some(Arc::new(Mutex::new(log))))),
            blocks: Rc::new(RefCell::new(EnglishBlocks::in_memory())),
            now: Rc::new(Cell::new([2026, 1, 1, 0, 0, 0])),
            session: None,
        }
    }

    fn session(&mut self) -> &mut EnglishSession<'d> {
        self.session.as_mut().expect("@new first")
    }

    fn line(&mut self, raw: &str, out: &mut String) {
        if raw.trim().is_empty() {
            return;
        }
        let f: Vec<&str> = raw.split('\t').collect();
        if let Some(name) = f[0].strip_prefix('@') {
            out.push_str(raw);
            out.push('\n');
            self.set(name, f.get(1).copied().unwrap_or(""));
        } else if f[0].starts_with('?') {
            out.push_str(raw);
            out.push('\n');
            self.ask(&f, out);
        } else {
            out.push('>');
            out.push_str(raw);
            out.push('\n');
            let s = self.session().apply(&action(&f));
            write(&s, out);
        }
    }

    fn set(&mut self, name: &str, arg: &str) {
        match name {
            "new" => self.session = Some(self.make()),
            "learning" => self.session().set_learning(arg == "on"),
            "now" => {
                let v: Vec<i32> = arg.split(',').map(|n| n.parse().expect("a number")).collect();
                self.now.set([v[0], v[1], v[2], v[3], v[4], v[5]]);
            }
            "at" => self.learn_at.0.store(arg.parse().expect("milliseconds"), Ordering::SeqCst),
            "add" => self.user.add(&unesc(arg)),
            "restore" => self.user.restore_correction(&list(arg)),
            "forget" => self.user.forget_all(&list(arg)),
            "blockwords" => {
                self.blocks.borrow_mut().block(&list(arg));
            }
            "unblock" => {
                self.blocks.borrow_mut().unblock(&list(arg));
            }
            "clearblocks" => self.blocks.borrow_mut().clear(),
            _ => self.config.set(name, arg),
        }
    }

    fn make(&self) -> EnglishSession<'d> {
        let c = &self.config;
        let now = self.now.clone();
        let clock = Box::new(move || {
            let [y, mo, d, h, mi, s] = now.get();
            Now::new(y, mo, d, h, mi, s)
        });
        let book = PhraseBook::new(CustomPhrases::parse(&c.phrases), CustomPhrases::empty(), Box::new(|_| Ok(())));
        let user = if c.user { self.user.clone() } else { Rc::new(EnglishUser::off()) };
        let mut parts = EnglishParts::new(user);
        parts.page_size = c.page;
        parts.max_correction = c.correction;
        parts.coarse_words = c.coarse.clone();
        parts.nine_keys = c.keys.clone();
        parts.phrases = EnglishPhrases::new(book, clock);
        parts.blocks = c.block.then(|| self.blocks.clone());
        EnglishSession::new(c.data.then_some(self.data), parts)
    }

    fn ask(&mut self, f: &[&str], out: &mut String) {
        let int = |k: usize| -> i32 { f[k].parse().expect("a number") };
        let user = self.user.clone();
        let blocks = self.blocks.clone();
        let s = self.session();
        match f[0] {
            "?cand" => {
                for c in s.candidates(int(1), int(2)) {
                    let readings: Vec<String> = c.readings.iter().map(|r| esc(r)).collect();
                    q(out, &[esc(&c.text), esc(&c.hint), readings.join(",")]);
                }
            }
            "?offers" => {
                let names: Vec<&str> = s.offers(int(1)).iter().map(|o| o.name()).collect();
                q(out, &[names.join(",")]);
            }
            "?reread" => match s.reread() {
                None => q(out, &["-".into()]),
                Some(snapshot) => write(&snapshot, out),
            },
            "?handback" => {
                let h = s.hand_back();
                q(out, &[esc(&h.picked), esc(&h.keys), if h.record.is_none() { "-" } else { "+" }.into()]);
            }
            "?passedon" => s.passed_on(),
            "?reads" => q(out, &[b(s.reads(unesc(f[1])[0])).into()]),
            "?ends" => q(out, &[b(s.ends_input(unesc(f[1])[0])).into()]),
            "?typed" => s.typed(&unesc(f.get(1).copied().unwrap_or(""))),
            "?props" => {
                let props = [s.takes_every_character(), s.picks_by_digit(), s.rereads(), s.learning()];
                q(out, &props.map(|p| b(p).to_string()));
            }
            "?user" => {
                let w = unesc(f[1]);
                q(out, &[(user.count(&w) as i32).to_string(), b(user.never_corrected(&w)).into()]);
            }
            "?words" => {
                let mut words = user.words();
                words.sort();
                let counted: Vec<String> =
                    words.iter().map(|w| format!("{}={}", esc(w), user.count(w) as i32)).collect();
                q(out, &[counted.join(",")]);
            }
            "?blocked" => {
                let blocked: Vec<String> = blocks.borrow().blocked().iter().map(|w| esc(w)).collect();
                q(out, &[blocked.join(",")]);
            }
            other => panic!("no question {other}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_follower_from_the_log_is_no_panic() {
        let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../parity/english/fixture.data");
        let buf = std::fs::read(path).expect("parity/english/fixture.data");
        let data = EnglishData::open(&buf, true).expect("the fixture");
        let mut runner = Runner::new(&data);
        let zorpy: Vec<u16> = "zorpy".encode_utf16().collect();
        // a pair as a restored or damaged learn.log can hold it
        runner.user.commit(Some(&zorpy), &[], &[], 0);
        let mut out = String::new();
        for line in ["@new", "key\tz", "key\to", "key\tr", "key\tp", "key\ty", "key\t\\u0020"] {
            runner.line(line, &mut out);
        }
        assert!(out.contains(">key\t\\u0020"), "{out}");
    }
}
