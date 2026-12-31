//! A talk from the key to the field: the engine's side, the shells' shared part, and a program's field as one may be.

use std::cell::RefCell;
use std::rc::Rc;

use youmo_desk_ui::voice::{END_AGAIN_MS, LAST_MS, Talk};
use youmo_desk_voice::fake::Fake;
use youmo_wire::message::{Answer, Envelope, Field as Kind, Request};

use super::*;
use crate::{Desk, Shortcuts, tests::typist};

const VOICE: i32 = 0xffe4;
const KEY: i32 = 'c' as i32;
// all that is said, as far as `text` goes
fn is_said(text: &str) -> bool {
    youmo_desk_voice::fake::SENTENCES.concat().repeat(3).starts_with(text)
}

const SAID: &str = "今天天气不错，";

/// The made-up words as the process tells them, its microphone closing as there after a second unasked.
#[derive(Default)]
struct Inside {
    talk: Option<(u32, Fake)>,
    asked: u64,
    mic: bool,
    begun: u32,
    // told in the next talk in place of any words, all at once
    instead: Vec<Said>,
    // known only at the talk's end
    last: &'static str,
    // it has not started yet
    starts: bool,
}

#[derive(Clone, Default)]
struct Listens(Rc<RefCell<Inside>>);

impl Speech for Listens {
    fn order(&mut self, order: Order, now_ms: u64) {
        let mut i = self.0.borrow_mut();
        i.asked = now_ms;
        match order {
            Order::Begin(talk, _) => (i.talk, i.mic, i.begun) = (Some((talk, Fake::new(now_ms))), true, i.begun + 1),
            Order::Asked => {}
            Order::Lift => {
                i.mic = false;
                i.talk.iter_mut().for_each(|t| t.1.lift(now_ms));
            }
            Order::Stop => (i.talk, i.mic) = (None, false),
        }
    }

    fn said(&mut self, now_ms: u64) -> Vec<(u32, Said)> {
        let mut i = self.0.borrow_mut();
        let unasked = i.asked + 1_000;
        if i.mic && now_ms > unasked {
            i.mic = false;
            i.talk.iter_mut().for_each(|t| t.1.lift(unasked));
        }
        if i.talk.is_none() || i.starts {
            return Vec::new();
        }
        let instead = std::mem::take(&mut i.instead);
        let Some((talk, fake)) = &mut i.talk else { return Vec::new() };
        let talk = *talk;
        if !instead.is_empty() {
            (i.talk, i.mic) = (None, false);
            return instead.into_iter().map(|s| (talk, s)).collect();
        }
        let mut said = fake.said(now_ms);
        if let (false, Some(at)) = (i.last.is_empty(), said.iter().position(|s| matches!(s, Said::Over(_)))) {
            said.insert(at, Said::Piece(i.last.into()));
        }
        said.into_iter().map(|s| (talk, s)).collect()
    }
}

struct Room {
    desk: Desk,
    listens: Listens,
    shell: Talk,
    now: u64,
    seq: u64,
    connection: u32,
    context: u32,
    kind: Kind,
    // the system's word of the voice key
    down: Option<bool>,
    front: bool,
    // the text in each field, and what is underlined in the one typed in
    fields: Vec<String>,
    marked: String,
    // the program takes no text now
    refuses: bool,
    // answers are lost on the way
    deaf: bool,
    aux: String,
    tip: String,
}

impl Room {
    fn new(name: &str) -> Room {
        let mut desk = Desk::new(typist(name), "0.8.0", false, Shortcuts::Shift).unwrap();
        let listens = Listens::default();
        desk.set_voice(Some(Voice::new(VOICE, Box::new(listens.clone()), 1)));
        let mut r = Room {
            desk,
            listens,
            shell: Talk::default(),
            now: 10_000,
            seq: 0,
            connection: 0,
            context: 0,
            kind: Kind::default(),
            down: None,
            front: true,
            fields: vec![String::new(); 2],
            marked: String::new(),
            refuses: false,
            deaf: false,
            aux: String::new(),
            tip: String::new(),
        };
        r.greet(youmo_wire::PROTO);
        r.enter(0);
        r
    }

    fn mic(&self) -> bool {
        let i = self.listens.0.borrow();
        i.mic && self.now <= i.asked + 1_000
    }

    fn say(&mut self, request: Request) -> Option<Answer> {
        self.seq += 1;
        let e = Envelope { seq: self.seq, expires_ms: self.now, request };
        self.desk.hear(self.connection, false, &e, self.now, |_| self.front)
    }

    // the same shell over a new connection
    fn greet(&mut self, proto: u16) {
        self.desk.gone(self.connection);
        self.connection += 1;
        self.say(Request::Hello { proto, client: 11, version: String::new() });
    }

    // as a shell does with every answer
    fn show(&mut self, request: Request) -> Option<Shown> {
        let answer = self.say(request);
        if self.deaf {
            if !self.shell.missed(self.now) {
                self.leave_tail();
            }
            return None;
        }
        let Some(Answer::Shown(mut shown)) = answer else { panic!("{answer:?}") };
        let at = self.context as usize;
        match self.shell.heard(&mut shown) {
            Some(piece) if !self.refuses => {
                self.fields[at] += &piece.text;
                self.shell.put(&piece, &mut shown);
            }
            _ => {}
        }
        self.fields[at] += &shown.commit;
        self.marked.clone_from(&shown.preedit);
        self.aux.clone_from(&shown.aux);
        self.tip.clone_from(&shown.tip);
        Some(shown)
    }

    fn leave_tail(&mut self) {
        let tail = std::mem::take(&mut self.marked);
        self.fields[self.context as usize] += &tail;
    }

    fn enter(&mut self, context: u32) {
        self.context = context;
        self.shell.enter(context);
        self.show(Request::Focus { context: Some(context), field: self.kind });
    }

    // as Windows and macOS leave one: the underlined words stay there
    fn leave(&mut self) {
        self.leave_tail();
        self.shell.tail_left();
        self.shell.enter(9);
        self.show(Request::Focus { context: None, field: Kind::default() });
    }

    fn key(&mut self, sym: i32, up: bool) -> bool {
        let key = Key { sym, up, time_ms: self.now as i64, ..Key::default() };
        self.show(Request::Key { context: self.context, key }).is_some_and(|s| s.taken)
    }

    // `ms` go by, the shell asking whenever it is due
    fn pass(&mut self, ms: u64) {
        let end = self.now + ms;
        while let Some(again) = self.shell.again_ms().map(u64::from).filter(|a| self.now + a <= end) {
            self.now += again;
            let ask = self.shell.ask(self.kind, self.down);
            self.show(Request::Voice(ask));
        }
        self.now = end;
    }

    // a key as the shells give one, after the talk's last words
    fn key_after(&mut self, sym: i32) -> bool {
        let until = self.now + LAST_MS;
        self.shell.end();
        while self.shell.owes() && self.now < until {
            let ask = self.shell.ask(self.kind, self.down);
            self.show(Request::Voice(ask));
            self.now += END_AGAIN_MS;
        }
        self.key(sym, false)
    }

    fn tap(&mut self) {
        self.key(VOICE, false);
        self.pass(80);
        self.key(VOICE, true);
    }

    // held for `ms`, not let go
    fn hold(&mut self, ms: u64) {
        self.key(VOICE, false);
        self.pass(ms);
    }

    fn text(&self) -> &str {
        &self.fields[0]
    }
}

#[test]
fn a_talk_says_from_its_first_moment_that_it_is_not_ready_and_till_its_process_says_more() {
    let mut r = Room::new("voice-prepares");
    r.listens.0.borrow_mut().starts = true;
    r.key(VOICE, false);
    assert_eq!(r.aux, "", "it may be a shortcut yet");
    r.pass(80);
    r.key(VOICE, true);
    assert_eq!(r.aux, PREPARES, "with the answer to the tap");
    r.pass(3_000);
    assert_eq!((r.aux.as_str(), r.tip.as_str(), r.text()), (PREPARES, "", ""));
    r.listens.0.borrow_mut().starts = false;
    r.pass(200);
    assert_eq!(r.aux, "正在听…");
    r.tap();
    r.pass(5_000);
    assert_eq!((r.aux.as_str(), r.text().is_empty()), ("", false));

    r.listens.0.borrow_mut().starts = true;
    r.hold(400);
    assert_eq!(r.aux, PREPARES, "held");
    r.key(VOICE, true);
    r.pass(500);
    assert_eq!(r.aux, PREPARES, "let go of before it was ready");
}

#[test]
fn a_talk_that_ends_before_its_process_says_anything_leaves_no_sign_of_getting_ready() {
    let mut r = Room::new("voice-prepares-no-more");
    let begins = |r: &mut Room| {
        r.listens.0.borrow_mut().starts = true;
        r.tap();
        r.pass(300);
        assert_eq!(r.aux, PREPARES);
    };
    begins(&mut r);
    r.key(KeySyms::ESCAPE, false);
    assert_eq!((r.aux.as_str(), r.tip.as_str()), ("", ""));
    r.pass(1_000);
    assert_eq!(r.aux, "", "Esc");

    // no pack, a process that does not start, or one that is out of time
    for why in ["还没有语音包：在设置的首页导入", "语音识别出错"] {
        begins(&mut r);
        r.listens.0.borrow_mut().instead = vec![Said::Over(why.into())];
        r.listens.0.borrow_mut().starts = false;
        r.pass(150);
        assert_eq!((r.aux.as_str(), r.tip.as_str()), ("", why));
        r.key('5' as i32, false);
        assert_eq!((r.aux.as_str(), r.tip.as_str()), ("", ""));
    }

    begins(&mut r);
    r.leave();
    assert_eq!(r.aux, "", "in no field");
    r.enter(1);
    r.pass(1_000);
    assert_eq!(r.aux, "", "in another field");
    assert!(!r.mic());
}

#[test]
fn held_nothing_goes_in_before_the_lift_and_then_all_of_it_once() {
    let mut r = Room::new("voice-held");
    r.hold(200);
    assert!(!r.mic(), "no microphone before it is known to be held");
    r.pass(4_000);
    assert!(r.mic());
    assert_eq!(r.text(), "");
    assert!(r.marked.starts_with("今天天气不错，hello"), "{}", r.marked);
    let shown = r.marked.clone();
    r.key(VOICE, true);
    assert!(!r.mic(), "the lift closes it at once");
    assert_eq!(r.text(), "", "the last words are waited for");
    r.pass(1_000);
    assert!(r.text().starts_with(&shown), "{}", r.text());
    assert_eq!((r.marked.as_str(), r.shell.again_ms()), ("", None), "and it is over");
}

#[test]
fn tapped_sentences_go_in_as_they_are_said_and_the_second_tap_waits_for_the_last_words() {
    let mut r = Room::new("voice-tapped");
    r.tap();
    r.pass(3_200);
    assert_eq!(r.text(), SAID);
    assert!(!r.marked.is_empty());
    let shown = format!("{}{}", r.text(), r.marked);
    r.key(VOICE, false);
    assert!(!r.mic());
    r.key(VOICE, true);
    r.pass(300);
    assert_eq!((r.text(), r.marked.is_empty()), (SAID, false), "underlined until they are known");
    r.pass(700);
    assert!(r.text().starts_with(&shown) && r.marked.is_empty(), "{}", r.text());
    assert_eq!(r.listens.0.borrow().begun, 1, "the second tap begins no other");
}

#[test]
fn any_key_while_the_last_words_are_waited_for_puts_in_what_shows() {
    let mut r = Room::new("voice-key-ends");
    r.tap();
    r.pass(3_200);
    let shown = format!("{}{}", r.text(), r.marked);
    r.key(VOICE, false);
    r.key(VOICE, true);
    r.pass(100);
    let marked = format!("{}{}", r.text(), r.marked);
    assert!(marked.starts_with(&shown));
    assert!(!r.key(0xff0d, false), "Return is the program's, after the words");
    assert_eq!((r.text(), r.marked.as_str()), (marked.as_str(), ""));
    r.pass(2_000);
    assert_eq!(r.text(), marked, "nothing after them");
}

#[test]
fn a_key_that_waits_ends_the_talk_and_has_its_last_words_before_it() {
    const RETURN: i32 = 0xff0d;
    const LAST: &str = "再见。";
    let whole = |name: &str, ends: &dyn Fn(&mut Room) -> bool| {
        let mut r = Room::new(name);
        r.listens.0.borrow_mut().last = LAST;
        r.tap();
        r.pass(3_200);
        let shown = format!("{}{}", r.text(), r.marked);
        assert!(!ends(&mut r), "Return is the program's");
        let there = r.text().to_owned();
        assert!(there.starts_with(&shown) && there.ends_with(LAST) && r.marked.is_empty() && !r.mic(), "{there}");
        r.pass(2_000);
        assert_eq!((r.text(), r.shell.again_ms()), (there.as_str(), None));
    };
    whole("voice-waits-going", &|r| r.key_after(RETURN));
    let closed = |r: &mut Room| {
        r.key(VOICE, false);
        r.key(VOICE, true);
        r.pass(100);
        r.key_after(RETURN)
    };
    whole("voice-waits-closed", &closed);
    // held down still, and let go after it
    let mut r = Room::new("voice-waits-held");
    r.listens.0.borrow_mut().last = LAST;
    r.hold(3_200);
    let shown = r.marked.clone();
    assert!(!r.key_after(RETURN));
    let there = r.text().to_owned();
    assert!(there.starts_with(&shown) && there.ends_with(LAST) && !r.mic(), "{there}");
    r.key(VOICE, true);
    r.pass(1_000);
    assert_eq!((r.text(), r.listens.0.borrow().begun), (there.as_str(), 1));
}

#[test]
fn a_key_does_not_wait_for_longer_than_it_may_and_puts_in_what_shows() {
    let mut r = Room::new("voice-waits-long");
    r.tap();
    r.pass(3_200);
    let shown = format!("{}{}", r.text(), r.marked);
    // it hangs
    r.listens.0.borrow_mut().talk = None;
    let before = r.now;
    assert!(!r.key_after(0xff0d));
    assert_eq!((r.text(), r.marked.as_str()), (shown.as_str(), ""));
    assert!((LAST_MS..LAST_MS + END_AGAIN_MS).contains(&(r.now - before)));
    assert!(!r.shell.lasts() && !r.mic());
}

#[test]
fn a_key_that_waited_ends_no_later_talk_even_where_its_answer_is_lost() {
    let mut r = Room::new("voice-waits-lost");
    r.tap();
    r.pass(3_200);
    r.shell.end();
    r.deaf = true;
    r.key(0xff0d, false);
    r.deaf = false;
    r.tap();
    r.pass(1_000);
    assert!(r.mic() && r.listens.0.borrow().begun == 2);
}

#[test]
fn a_field_that_turns_into_a_passwords_while_a_key_waits_gets_nothing() {
    let mut r = Room::new("voice-waits-secret");
    r.tap();
    r.pass(3_200);
    r.listens.0.borrow_mut().last = "再见。";
    let there = r.text().to_owned();
    r.kind.secret = true;
    r.key_after(0xff0d);
    r.pass(1_000);
    assert_eq!((r.text(), r.mic()), (there.as_str(), false));
}

#[test]
fn a_key_that_never_came_up_is_let_go_and_never_a_tap() {
    let mut r = Room::new("voice-lost-lift");
    r.down = Some(true);
    r.hold(2_000);
    assert!(r.mic());
    r.down = Some(false);
    r.pass(150);
    assert!(!r.mic());
    r.pass(1_000);
    assert_ne!(r.text(), "");
    // and before it was known to be held
    let mut r = Room::new("voice-lost-lift-early");
    r.down = Some(false);
    r.hold(3_000);
    assert_eq!((r.mic(), r.text(), r.listens.0.borrow().begun), (false, "", 0));
}

#[test]
fn with_another_key_or_a_click_it_is_no_voice_key() {
    let mut r = Room::new("voice-combo");
    r.key(VOICE, false);
    r.pass(80);
    let ctrl = Key { sym: KEY, states: 4, time_ms: r.now as i64, ..Key::default() };
    let shown = r.show(Request::Key { context: 0, key: ctrl }).unwrap();
    assert!(!shown.taken, "Ctrl+C is the program's");
    r.pass(1_000);
    r.key(VOICE, true);
    r.pass(1_000);
    assert_eq!((r.listens.0.borrow().begun, r.text()), (0, ""));

    r.key(VOICE, false);
    r.shell.clicked();
    r.pass(1_000);
    r.key(VOICE, true);
    assert_eq!((r.listens.0.borrow().begun, r.text()), (0, ""));
}

#[test]
fn a_shortcut_with_the_voice_key_is_said_to_be_the_programs() {
    let mut r = Room::new("voice-shortcut");
    // Ctrl+C, Ctrl+Tab
    for (sym, held) in [(KEY, 80), (0xff09, 80), (KEY, 1_000)] {
        r.key(VOICE, false);
        r.pass(80);
        let key = Key { sym, states: KeyStates::CTRL, time_ms: r.now as i64, ..Key::default() };
        assert_eq!(r.say(Request::WouldTake { context: 0, key }), Some(Answer::Would(false)), "{sym:#x}");
        assert_eq!(r.say(Request::Seen { context: 0, key }), None);
        r.pass(held);
        r.key(VOICE, true);
        r.pass(1_000);
        assert_eq!((r.listens.0.borrow().begun, r.text()), (0, ""), "{sym:#x} {held}");
    }
}

#[test]
fn a_wheel_with_the_key_is_a_zoom_and_in_a_talk_it_is_nothing() {
    let mut r = Room::new("voice-wheel");
    r.key(VOICE, false);
    r.shell.wheeled();
    r.pass(1_000);
    assert_eq!(r.listens.0.borrow().begun, 0);
    r.key(VOICE, true);
    r.hold(1_500);
    r.shell.wheeled();
    r.pass(300);
    assert!(r.mic() && !r.marked.is_empty());
}

#[test]
fn a_click_or_a_key_in_a_held_talk_keeps_what_was_heard() {
    for click in [true, false] {
        let mut r = Room::new(if click { "voice-held-click" } else { "voice-held-key" });
        r.hold(2_500);
        let shown = r.marked.clone();
        assert!(!shown.is_empty());
        if click {
            r.shell.clicked();
            r.pass(100);
        } else {
            r.key(0xff51, false);
        }
        assert!(!r.mic());
        r.pass(1_000);
        assert!(r.text().starts_with(&shown) && r.marked.is_empty(), "{click} {}", r.text());
    }
}

#[test]
fn why_a_talk_ended_stays_while_the_key_is_let_go_and_words_are_taken_and_goes_with_the_next_key() {
    for words in [None, Some("一")] {
        let mut r = Room::new(&format!("voice-why-{}", words.is_some()));
        let why = "没有找到麦克风";
        r.listens.0.borrow_mut().instead =
            words.map(|w| Said::Piece(w.into())).into_iter().chain([Said::Over(why.into())]).collect();
        r.hold(800);
        assert_eq!((r.tip.as_str(), r.text()), (why, words.unwrap_or_default()));
        r.key(VOICE, true);
        r.pass(500);
        assert_eq!(r.tip, why);
        r.key(KEY, false);
        assert_eq!(r.tip, "");
    }
}

// `said` at once in a talk, the key held or tapped
fn told(name: &str, held: bool, said: Vec<Said>) -> Room {
    let mut r = Room::new(name);
    r.listens.0.borrow_mut().instead = said;
    if held {
        r.hold(800)
    } else {
        r.tap()
    }
    r.pass(300);
    r
}

#[test]
fn a_line_break_or_a_mark_that_turns_text_is_a_space_to_the_field() {
    let acts = "\n\r\t\u{1b}\u{7f}\u{85}\u{2028}\u{2029}\u{202a}\u{202e}\u{2066}\u{2069}";
    let (text, plain) = (format!("一{acts}二\u{200d}"), format!("一{}二\u{200d}", " ".repeat(12)));
    for held in [true, false] {
        let r = told(&format!("voice-plain-tail-{held}"), held, vec![Said::Tail(text.clone())]);
        assert_eq!((r.marked.as_str(), r.text()), (plain.as_str(), ""));
        let r = told(&format!("voice-plain-piece-{held}"), held, vec![Said::Piece(text.clone())]);
        let (marked, there) = if held { (plain.as_str(), "") } else { ("", plain.as_str()) };
        assert_eq!((r.marked.as_str(), r.text()), (marked, there));
        let r =
            told(&format!("voice-plain-over-{held}"), held, vec![Said::Piece(text.clone()), Said::Over(String::new())]);
        assert_eq!((r.marked.as_str(), r.text()), ("", plain.as_str()));
    }
}

#[test]
fn a_talk_brings_only_so_many_characters() {
    let half = || "字".repeat(MOST / 2 + 1);
    for held in [true, false] {
        let r = told(&format!("voice-most-{held}"), held, vec![Said::Piece(half()), Said::Tail(half())]);
        assert_eq!(format!("{}{}", r.text(), r.marked).chars().count(), MOST);
        let said = vec![Said::Piece(half()), Said::Piece(half()), Said::Piece(half()), Said::Over(String::new())];
        let r = told(&format!("voice-most-over-{held}"), held, said);
        assert_eq!((r.text().chars().count(), r.marked.as_str()), (MOST, ""));
    }
}

#[test]
fn another_notice_goes_as_a_talk_begins_and_never_hides_why_it_ended() {
    let mut r = Room::new("voice-over-a-notice");
    r.desk.notice = Some(("调频", r.now as i64));
    r.key(VOICE, false);
    assert_eq!(r.tip, "调频");
    r.pass(400);
    assert!(r.mic() && r.tip.is_empty(), "{}", r.tip);
    r.listens.0.borrow_mut().instead = vec![Said::Over("没有找到麦克风".into())];
    r.pass(200);
    assert_eq!(r.tip, "没有找到麦克风");
    r.key(VOICE, true);
    assert_eq!(r.tip, "没有找到麦克风");

    // all told in the one answer in which it would have been cleared
    let mut r = Room::new("voice-over-a-notice-at-once");
    r.desk.notice = Some(("调频", r.now as i64));
    r.listens.0.borrow_mut().instead = vec![Said::Over("还没有语音包".into())];
    r.hold(800);
    assert_eq!(r.tip, "还没有语音包");
}

#[test]
fn the_voice_key_itself_is_always_the_programs() {
    let mut r = Room::new("voice-key-through");
    assert!(!r.key(VOICE, false));
    r.pass(1_000);
    assert!(!r.key(VOICE, true));
}

#[test]
fn esc_drops_what_is_underlined_and_nothing_else() {
    let mut r = Room::new("voice-esc");
    r.tap();
    r.pass(3_200);
    assert!(!r.marked.is_empty());
    assert!(r.key(0xff1b, false), "it is the talk's");
    r.pass(1_000);
    assert_eq!((r.text(), r.marked.as_str(), r.mic()), (SAID, "", false));
    assert!(!r.key(0xff1b, false), "and the program's again");
}

#[test]
fn a_piece_the_program_refused_or_whose_answer_was_lost_comes_again_and_once() {
    let mut r = Room::new("voice-again");
    r.tap();
    r.refuses = true;
    r.pass(2_500);
    assert_eq!(r.text(), "");
    r.refuses = false;
    r.pass(200);
    assert_eq!(r.text(), SAID);

    let mut r = Room::new("voice-lost-answer");
    r.tap();
    r.pass(1_700);
    assert_eq!((r.text(), r.marked.as_str()), ("", SAID));
    // the piece is in the answers lost, and the words are underlined in the field all the while
    r.deaf = true;
    r.pass(700);
    assert_eq!((r.text(), r.marked.as_str()), ("", SAID));
    r.deaf = false;
    r.pass(200);
    assert_eq!(r.text(), SAID);
    assert!(!r.marked.contains(SAID), "one of it in the field: {}", r.marked);
}

#[test]
fn a_key_before_the_shell_told_of_a_piece_does_not_bring_it_again() {
    let mut r = Room::new("voice-key-after-piece");
    r.tap();
    while r.text().is_empty() {
        r.pass(100);
    }
    r.key(KEY, false);
    r.key(KEY, true);
    r.pass(500);
    assert_eq!((r.text(), r.marked.as_str()), (SAID, "c"));
}

#[test]
fn a_key_is_asked_for_while_words_of_a_talk_that_is_over_wait_to_go_in() {
    let mut r = Room::new("voice-key-over");
    r.tap();
    r.pass(1_000);
    let ctrl = Key { sym: KEY, states: 4, time_ms: r.now as i64, ..Key::default() };
    assert!(!r.show(Request::Key { context: 0, key: ctrl }).unwrap().taken);
    let enter = Key { sym: 0xff0d, time_ms: r.now as i64, ..Key::default() };
    let would =
        |r: &mut Room| matches!(r.say(Request::WouldTake { context: 0, key: enter }), Some(Answer::Would(true)));
    assert!(would(&mut r));
    r.pass(500);
    assert!(!r.mic() && !would(&mut r), "they are in the field");
}

#[test]
fn another_field_typed_in_closes_the_microphone_at_once() {
    let mut r = Room::new("voice-straight-over");
    r.hold(1_500);
    r.leave_tail();
    r.shell.tail_left();
    r.enter(1);
    assert!(!r.listens.0.borrow().mic);
    r.pass(2_000);
    assert_eq!(r.fields[1], "");
}

#[test]
fn an_engine_back_after_the_words_were_left_as_text_gives_only_what_came_after_them() {
    let mut r = Room::new("voice-back-late");
    r.tap();
    r.pass(1_000);
    let left = r.marked.clone();
    r.deaf = true;
    r.pass(6_000);
    r.deaf = false;
    assert_eq!((r.text(), r.shell.again_ms()), (left.as_str(), None));
    r.enter(0);
    r.pass(3_000);
    assert!(r.text().len() > left.len(), "what was said meanwhile is there: {}", r.text());
    assert!(is_said(r.text()), "each word once: {}", r.text());
}

#[test]
fn words_left_as_text_with_their_piece_on_the_way_are_not_given_again() {
    let mut r = Room::new("voice-left-crossed");
    r.tap();
    r.pass(1_700);
    assert_eq!(r.marked, SAID);
    // the answer with the piece is lost, and the program ends the composition
    r.deaf = true;
    r.pass(700);
    r.leave_tail();
    r.shell.tail_left();
    r.deaf = false;
    // a lost ask that told of it, and another
    r.now += 100;
    let ask = r.shell.ask(r.kind, None);
    r.say(Request::Voice(ask));
    assert!(r.shell.missed(r.now));
    r.key(KEY, false);
    r.pass(1_000);
    assert_eq!(r.text().matches(SAID).count(), 1, "{}", r.text());
    assert!(r.text().starts_with(SAID) && r.text().contains("he"), "nor is what followed lost: {}", r.text());
}

#[test]
fn a_talk_goes_on_over_a_new_connection_and_its_words_are_in_the_field_once() {
    let mut r = Room::new("voice-reconnect");
    r.tap();
    r.pass(1_700);
    r.deaf = true;
    r.pass(600);
    r.greet(youmo_wire::PROTO);
    r.deaf = false;
    r.pass(300);
    assert!(r.mic());
    assert_eq!(r.text(), SAID);
    assert!(!r.marked.contains(SAID), "{}", r.marked);
}

#[test]
fn an_engine_gone_for_long_leaves_the_words_in_the_field_and_does_not_give_them_again() {
    let mut r = Room::new("voice-gone-long");
    r.tap();
    r.pass(1_700);
    r.deaf = true;
    r.pass(7_000);
    assert_eq!((r.text(), r.marked.as_str(), r.shell.again_ms()), (SAID, "", None));
    assert!(!r.mic(), "with nobody asking it closed");
}

#[test]
fn nobody_asking_closes_the_microphone_and_the_words_wait_for_the_same_field() {
    let mut r = Room::new("voice-unasked");
    r.hold(1_500);
    let shown = r.marked.clone();
    // the program hangs, and comes back
    r.now += 4_000;
    r.pass(300);
    assert!(!r.mic());
    r.pass(1_000);
    assert!(r.text().starts_with(&shown) && !shown.is_empty(), "{}", r.text());
    let mut r = Room::new("voice-forgotten");
    r.hold(1_500);
    r.now += 11_000;
    r.pass(1_000);
    assert_eq!(r.text(), "", "too long ago");
}

#[test]
fn nothing_goes_into_another_field_and_what_was_shown_stays_in_the_first() {
    let mut r = Room::new("voice-other-field");
    r.tap();
    r.pass(3_200);
    let shown = format!("{}{}", r.text(), r.marked);
    r.leave();
    assert!(!r.mic());
    r.enter(1);
    r.pass(3_000);
    r.key(KEY, false);
    assert_eq!((r.fields[0].as_str(), r.fields[1].as_str()), (shown.as_str(), ""));
}

#[test]
fn a_piece_waits_for_its_field_and_is_given_there_alone() {
    let mut r = Room::new("voice-waits-field");
    r.tap();
    r.refuses = true;
    r.pass(2_500);
    r.marked.clear();
    r.shell.enter(9);
    r.show(Request::Focus { context: None, field: Kind::default() });
    r.refuses = false;
    r.enter(1);
    r.pass(500);
    assert_eq!(r.fields[1], "");
    r.enter(0);
    r.pass(500);
    assert!(r.text().starts_with(SAID) && is_said(r.text()), "{}", r.text());
}

#[test]
fn a_field_turned_into_a_passwords_gets_nothing_and_closes_the_microphone() {
    let mut r = Room::new("voice-secret");
    r.hold(2_000);
    r.kind.secret = true;
    r.pass(150);
    assert_eq!((r.mic(), r.text(), r.marked.as_str()), (false, "", ""));
    r.key(VOICE, true);
    r.hold(2_000);
    assert_eq!((r.mic(), r.text(), r.listens.0.borrow().begun), (false, "", 1), "nor is any begun there");
}

#[test]
fn words_the_program_took_with_the_cursor_moved_are_not_typed_again() {
    let mut r = Room::new("voice-tail-left");
    r.tap();
    r.pass(1_200);
    let left = r.marked.clone();
    assert!(!left.is_empty());
    r.leave_tail();
    r.shell.tail_left();
    r.pass(1_500);
    assert_eq!(r.text(), SAID);
}

#[test]
fn spaces_said_stay_and_what_was_typed_before_goes_in_as_letters() {
    let mut r = Room::new("voice-spaces");
    for c in "nihao".chars() {
        r.key(c as i32, false);
        r.key(c as i32, true);
    }
    assert_eq!(r.marked, "ni hao");
    r.tap();
    assert_eq!((r.text(), r.marked.as_str()), ("nihao", ""));
    r.pass(3_600);
    assert!(r.marked.contains("hello w") && r.shell.spoken(), "{}", r.marked);
}

#[test]
fn a_screen_reader_leaves_only_the_held_key() {
    let mut r = Room::new("voice-reader");
    let mut voice = Voice::new(VOICE, Box::new(r.listens.clone()), 1);
    voice.set_taps(false);
    r.desk.set_voice(Some(voice));
    r.tap();
    r.pass(1_000);
    assert_eq!((r.mic(), r.shell.again_ms()), (false, None));
    r.hold(1_000);
    assert!(r.mic());
}

#[test]
fn an_older_text_service_hears_of_no_talk() {
    let mut r = Room::new("voice-older");
    r.greet(youmo_wire::message::VOICE_PROTO - 1);
    r.enter(0);
    r.hold(1_000);
    r.key(VOICE, true);
    assert_eq!((r.listens.0.borrow().begun, r.shell.again_ms()), (0, None));
}

#[test]
fn a_key_after_the_words_were_left_as_text_does_not_bring_them_again() {
    let mut r = Room::new("voice-key-back-late");
    r.tap();
    r.pass(1_000);
    r.deaf = true;
    r.pass(6_000);
    r.deaf = false;
    r.key(KEY, false);
    r.key(KEY, true);
    r.pass(1_000);
    assert!(is_said(r.text()) && !r.text().is_empty(), "{}", r.text());
}

#[test]
fn a_talk_begun_while_words_of_the_last_wait_loses_none_of_them() {
    let mut r = Room::new("voice-two-talks");
    r.tap();
    r.refuses = true;
    r.pass(2_500);
    r.key(VOICE, false);
    r.key(VOICE, true);
    r.pass(1_000);
    r.tap();
    r.pass(500);
    r.refuses = false;
    r.pass(300);
    let first = r.text().to_owned();
    assert!(first.starts_with(SAID) && is_said(&first), "{first}");
    r.pass(2_500);
    assert!(r.text().strip_prefix(&first).is_some_and(|t| t.starts_with(SAID)), "{}", r.text());
}

#[test]
fn words_after_a_piece_refused_are_never_taken_for_the_pieces_own() {
    // however far the next sentence was when the field was left
    for ms in (2_100..5_000).step_by(100) {
        let mut r = Room::new(&format!("voice-refused-{ms}"));
        r.tap();
        r.pass(1_700);
        r.marked.clear();
        r.refuses = true;
        r.pass(ms - 1_700);
        r.leave();
        r.refuses = false;
        r.enter(0);
        r.pass(1_000);
        assert!(is_said(r.text()), "after {ms}: {}", r.text());
    }
}

#[test]
fn a_program_that_takes_no_words_is_not_asked_without_a_rest() {
    let mut r = Room::new("voice-refuses");
    r.tap();
    r.refuses = true;
    r.pass(2_500);
    let before = r.seq;
    r.pass(1_000);
    assert!((5..=12).contains(&(r.seq - before)), "{}", r.seq - before);
}

#[test]
fn a_text_service_that_asks_before_it_gives_a_key_gives_the_voice_key_and_those_of_a_talk() {
    let mut r = Room::new("voice-asks-first");
    // as Windows does
    let gives = |r: &mut Room, sym: i32, up: bool| {
        let key = Key { sym, up, time_ms: r.now as i64, ..Key::default() };
        let would = matches!(r.say(Request::WouldTake { context: 0, key }), Some(Answer::Would(true)));
        if would { r.key(sym, up) } else { r.say(Request::Seen { context: 0, key }).is_some() }
    };
    const RETURN: i32 = 0xff0d;
    assert!(!gives(&mut r, VOICE, false));
    r.pass(80);
    assert!(!gives(&mut r, VOICE, true), "the program has it too");
    r.pass(3_200);
    assert!(r.mic() && r.text() == SAID, "{}", r.text());
    let shown = format!("{}{}", r.text(), r.marked);
    assert!(!gives(&mut r, RETURN, false));
    assert_eq!(r.text(), shown, "the words are there before the program has the key");
    gives(&mut r, VOICE, false);
    gives(&mut r, VOICE, true);
    r.pass(1_000);
    assert!(gives(&mut r, 0xff1b, false), "Esc is the talk's");
    assert!(!r.mic());
    let key = Key { sym: RETURN, time_ms: r.now as i64, ..Key::default() };
    assert_eq!(
        r.say(Request::WouldTake { context: 0, key }),
        Some(Answer::Would(false)),
        "with no talk it is asked no more"
    );
}

#[test]
fn a_password_field_opens_no_microphone_even_for_a_moment() {
    let mut r = Room::new("voice-secret-pressed");
    r.key(VOICE, false);
    r.kind.secret = true;
    r.pass(1_000);
    assert_eq!(r.listens.0.borrow().begun, 0);
}

#[test]
fn with_another_modifier_held_first_it_is_no_voice_key() {
    let mut r = Room::new("voice-ctrl-shift");
    let key = Key { sym: VOICE, states: KeyStates::SHIFT, time_ms: r.now as i64, ..Key::default() };
    r.show(Request::Key { context: 0, key });
    r.pass(1_000);
    r.key(VOICE, true);
    r.pass(300);
    assert_eq!(r.listens.0.borrow().begun, 0);
}

#[test]
fn an_engine_with_a_talk_is_not_at_rest() {
    let mut r = Room::new("voice-rests");
    assert!(!r.desk.talks());
    r.tap();
    assert!(r.desk.talks());
    r.refuses = true;
    r.pass(2_500);
    r.key(KEY, false);
    assert!(r.desk.talks(), "words on their way");
    r.refuses = false;
    r.pass(500);
    assert!(!r.desk.talks());
}

#[test]
fn the_voice_key_is_the_one_set_or_none() {
    use Computer::{Linux, Mac, Windows};
    const ALT_R: i32 = 0xffea;
    let of = |set| [Windows, Linux, Mac].map(|computer| key(computer, set));
    assert_eq!(of("Default"), [VOICE, VOICE, ALT_R]);
    assert_eq!(of(""), of("Default"), "settings.json not read yet");
    assert_eq!(of("RightCtrl"), [VOICE; 3]);
    assert_eq!(of("RightAlt"), [VOICE, ALT_R, ALT_R]);
    assert_eq!(of("None"), [0; 3]);
}

#[test]
fn with_another_key_set_that_one_begins_a_talk_and_with_none_nothing_does() {
    let mut r = Room::new("voice-key-set");
    r.desk.set_voice_key(key(Computer::Windows, "None"));
    r.tap();
    r.key(0, false);
    r.pass(1_000);
    assert_eq!(r.listens.0.borrow().begun, 0);
    r.desk.set_voice_key(key(Computer::Linux, "RightAlt"));
    r.tap();
    assert_eq!(r.listens.0.borrow().begun, 0, "the old one");
    r.key(0xffea, false);
    r.pass(1_000);
    assert!(r.mic());
}

#[test]
fn where_the_system_tells_of_keys_no_talk_begins_on_a_text_services_word() {
    thread_local!(static DOWN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });
    let mut r = Room::new("voice-holds");
    r.desk.set_holds(Some(|key| key == VOICE && DOWN.get()));
    let mut tries = |down_first: bool, down_then: bool, front: bool| {
        r.front = front;
        let begun = r.listens.0.borrow().begun;
        DOWN.set(down_first);
        r.key(VOICE, false);
        DOWN.set(down_then);
        r.pass(1_000);
        r.key(VOICE, true);
        r.listens.0.borrow().begun > begun
    };
    assert!(!tries(false, false, true));
    assert!(!tries(false, true, true));
    assert!(!tries(true, false, true));
    assert!(!tries(true, true, false));
    assert!(tries(true, true, true));

    // over a program raised above the engine the system says of no key that it is down
    let mut r = Room::new("voice-vouched");
    r.desk.set_holds(Some(|_| false));
    r.desk.set_vouched(true);
    for (front, begun) in [(false, 0), (true, 1)] {
        r.front = front;
        r.key(VOICE, false);
        r.pass(1_000);
        r.key(VOICE, true);
        assert_eq!(r.listens.0.borrow().begun, begun, "{front}");
    }

    let mut r = Room::new("voice-holds-tap");
    r.desk.set_holds(Some(|_| true));
    r.key(VOICE, false);
    r.front = false;
    r.key(VOICE, true);
    assert_eq!(r.listens.0.borrow().begun, 0, "a tap let go in another program");
}

#[test]
fn the_microphone_closes_as_the_user_goes_to_another_program_that_says_nothing() {
    let mut r = Room::new("voice-front");
    r.desk.set_holds(Some(|_| true));
    r.tap();
    r.pass(500);
    assert!(r.mic());
    r.front = false;
    r.pass(1_500);
    assert!(!r.mic());
}

#[test]
fn words_left_while_an_asking_is_out_are_not_underlined_by_its_answer() {
    let shown = |preedit: &str| {
        let voice = youmo_wire::message::Voice { again_ms: 100, spoken: true, ..Default::default() };
        Shown { preedit: preedit.into(), voice: Some(Box::new(voice)), ..Shown::default() }
    };
    let mut talk = Talk::default();
    talk.enter(1);
    talk.heard(&mut shown("ab"));
    talk.ask(Kind::default(), None);
    talk.tail_left();
    talk.unsaid();
    let mut answer = shown("abc");
    talk.heard(&mut answer);
    assert_eq!((answer.preedit.as_str(), talk.spoken()), ("", false));
    assert_eq!(talk.ask(Kind::default(), None).left, 2);
    let mut answer = shown("c");
    talk.heard(&mut answer);
    assert_eq!((answer.preedit.as_str(), talk.spoken()), ("c", true));
}
