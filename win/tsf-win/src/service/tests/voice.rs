//! A talk, whose words the engine made here has.

use super::*;
use crate::mouse::saw;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    VIRTUAL_KEY, VK_ESCAPE, VK_MENU, VK_RCONTROL, VK_RETURN, VK_SHIFT, VK_TAB,
};
use youmo_wire::message::VoiceAsk;

const RIGHT_CTRL: i32 = 0xffe4;

fn talk(piece: Option<(u32, &str)>) -> Option<Voice> {
    let piece = piece.map(|(number, text)| Piece { talk: 1, number, text: text.into() });
    Some(Voice { again_ms: 60_000, key: RIGHT_CTRL, spoken: false, lasts: false, piece })
}

impl Program {
    // one in which `tail` is underlined
    fn talking(tail: &str) -> Program {
        let p = Program::new();
        p.engine.model().leaves = Some(RIGHT_CTRL);
        p.engine.model().talk = talk(None);
        p.voice_key(true);
        p.voice_key(false);
        p.hears(None, tail);
        assert_eq!(p.field.text(), tail);
        p
    }

    fn voice_key(&self, down: bool) {
        self.voice_key_with(down, down);
    }

    // `is_down`: whether it is by the time its message comes
    fn voice_key_with(&self, down: bool, is_down: bool) {
        DOWN.replace(if is_down { vec![VK_RCONTROL] } else { Vec::new() });
        let keys: ITfKeyEventSink = self.service.to_interface();
        let (w, l) = (WPARAM(VK_CONTROL.0.into()), 1 | 1 << 24);
        let taken = |asked: Result<BOOL>| asked.unwrap().as_bool();
        // SAFETY: on the service's thread.
        unsafe {
            if down {
                assert!(taken(keys.OnTestKeyDown(&self.context, w, LPARAM(l))));
                assert!(!taken(keys.OnKeyDown(&self.context, w, LPARAM(l))), "the program has it all the same");
            } else {
                let l = LPARAM(l | 0b11 << 30);
                assert!(taken(keys.OnTestKeyUp(&self.context, w, l)));
                assert!(!taken(keys.OnKeyUp(&self.context, w, l)));
            }
        }
    }

    // the engine has these at the next asking
    fn hears(&self, piece: Option<(u32, &str)>, tail: &str) {
        {
            let mut model = self.engine.model();
            (model.talk, model.tail) = (talk(piece), tail.into());
        }
        self.service.speak();
    }

    // ten seconds later, with the field as it is
    fn gives_up(&self) {
        let (name, _) = self.service.owed.get().unwrap();
        self.service.owed.set(Some((name, 0)));
        self.hears(Some((1, "A B.")), "");
    }

    fn ends(&self) {
        {
            let mut model = self.engine.model();
            (model.talk, model.tail) = (None, String::new());
        }
        self.service.speak();
    }

    fn asks(&self) -> Vec<VoiceAsk> {
        let of = |r: &Request| if let Request::Voice(ask) = r { Some(*ask) } else { None };
        self.engine.model().heard.iter().filter_map(of).collect()
    }

    fn last_ask(&self) -> VoiceAsk {
        self.asks().pop().unwrap()
    }

    fn composing(&self) -> bool {
        self.service.composing()
    }
}

#[test]
fn a_sentence_goes_in_once_ahead_of_the_words_after_it() {
    let p = Program::talking("你好 ab");
    assert!(p.composing() && p.window().is_some(), "{}", p.field.text());
    p.hears(Some((1, "你好。")), "x y");
    assert_eq!((p.field.text().as_str(), p.last_ask().put), ("你好。x y", None));
    // it comes again until it is known to be there
    p.hears(Some((1, "你好。")), "x y z");
    assert_eq!((p.field.text().as_str(), p.last_ask().put), ("你好。x y z", Some((1, 1))));
    p.hears(Some((2, "好 的。")), "");
    p.ends();
    assert_eq!((p.field.text().as_str(), p.last_ask().put), ("你好。好 的。", Some((1, 2))));
    assert!(!p.composing() && p.window().is_none());
    let asked = p.asks().len();
    p.service.speak();
    assert_eq!(p.asks().len(), asked, "it is over");
}

#[test]
fn a_sentence_put_off_goes_in_once_and_is_told_of_once_it_is_there() {
    let p = Program::talking("a b");
    p.field.puts_off.set(true);
    for tail in ["c d", "c d e"] {
        p.hears(Some((1, "A B.")), tail);
        assert_eq!((p.field.text().as_str(), p.last_ask().put), ("a b", None));
    }
    p.field.lets_in();
    assert_eq!(p.field.text(), "A B.c d e");
    p.hears(None, "c d e");
    assert_eq!((p.field.text().as_str(), p.last_ask().put), ("A B.c d e", Some((1, 1))));
}

#[test]
fn a_sentence_a_program_does_not_let_in_comes_as_soon_as_it_does() {
    let p = Program::talking("a b");
    for refuses in [&p.field.refuses, &p.field.read_only] {
        refuses.set(true);
        p.hears(Some((1, "A B.")), "c d");
        p.hears(Some((1, "A B.")), "c d");
        assert_eq!((p.field.text().as_str(), p.last_ask().put), ("a b", None));
        refuses.set(false);
    }
    p.hears(Some((1, "A B.")), "c d");
    assert_eq!(p.field.text(), "A B.c d");
    assert_eq!(p.engine.resets(), 0);
}

#[test]
fn a_sentence_refused_halfway_takes_the_place_of_the_words_left_there_when_it_comes_again() {
    for typed in ["", "!"] {
        let p = Program::talking("a b");
        p.field.fails.set(2);
        for _ in 0..2 {
            p.hears(Some((1, "A B.")), "c d");
            assert_eq!((p.field.text().as_str(), p.last_ask().put, p.composing()), ("a b", None, false));
        }
        assert_eq!(p.field.fails.get(), 0);
        if !typed.is_empty() {
            p.field.types(typed);
        }
        p.hears(Some((1, "A B.")), "c d");
        assert_eq!(p.field.text(), format!("A B.{typed}c d"));
        p.hears(None, "c d");
        assert_eq!((p.last_ask().put, p.last_ask().left), (Some((1, 1)), 0));
    }
}

#[test]
fn a_sentence_refused_halfway_does_not_come_again_where_the_words_left_there_were_changed() {
    let p = Program::talking("a b");
    p.field.fails.set(1);
    p.hears(Some((1, "A B.")), "");
    p.field.selection.set((0, 1));
    p.field.types("x");
    p.hears(Some((1, "A B.")), "");
    p.hears(None, "");
    assert_eq!((p.field.text().as_str(), p.last_ask().put), ("x b", Some((1, 1))));
}

#[test]
fn a_sentence_refused_as_the_program_ends_the_underlined_words_takes_their_place_later() {
    let p = Program::talking("a b");
    p.field.puts_off.set(true);
    p.hears(Some((1, "A B.")), "c d");
    p.field.puts_off.set(false);
    p.field.fails.set(1);
    p.ends_the_code();
    p.field.lets_in();
    assert_eq!((p.field.text().as_str(), p.field.fails.get()), ("a b", 0));
    p.hears(Some((1, "A B.")), "c d");
    assert_eq!(p.field.text(), "A B.c d");
}

#[test]
fn words_left_by_a_talk_that_is_over_are_no_part_of_the_next() {
    let p = Program::talking("a b");
    p.field.fails.set(1);
    p.hears(Some((1, "A B.")), "");
    p.ends();
    p.engine.model().talk = talk(None);
    p.voice_key(true);
    p.voice_key(false);
    p.hears(Some((1, "C.")), "");
    assert_eq!(p.field.text(), "a bC.");
}

#[test]
fn a_program_that_allows_no_composition_gets_the_sentences_alone() {
    let p = Program::talking("");
    p.field.no_composition.set(true);
    p.hears(None, "a b");
    p.hears(Some((1, "A B.")), "c d");
    assert_eq!(p.field.text(), "A B.");
    assert!(p.window().is_some(), "and says that it listens");
    p.hears(None, "c d");
    let ask = p.last_ask();
    assert_eq!((ask.put, ask.left, p.engine.resets()), (Some((1, 1)), 0, 0), "nothing was left there");
}

#[test]
fn the_underlined_words_a_program_ends_stay_with_their_spaces_and_are_told_of() {
    let p = Program::talking("a b c");
    p.ends_the_code();
    assert_eq!(p.field.text(), "a b c");
    assert!(!p.composing());
    p.hears(None, "");
    assert_eq!((p.last_ask().left, p.engine.resets()), (5, 0));
    p.hears(None, "d e");
    assert_eq!(p.field.text(), "a b cd e", "the talk goes on after them");
}

#[test]
fn a_field_left_keeps_the_underlined_words_with_their_spaces() {
    let p = Program::talking("a b c");
    p.service.focus(None, false);
    assert_eq!(p.field.text(), "a b c");
    let asked = p.asks().len();
    p.service.speak();
    assert_eq!(p.asks().len(), asked);
}

#[test]
fn an_answer_that_does_not_come_leaves_the_words_underlined_for_a_while_and_then_as_they_are() {
    let p = Program::talking("a b c");
    p.engine.model().ends_after = Some(0);
    let began = Instant::now();
    p.service.speak();
    assert!(p.composing());
    while p.composing() {
        assert!(began.elapsed() < Duration::from_secs(20));
        std::thread::sleep(Duration::from_millis(100));
        p.service.speak();
    }
    assert!(began.elapsed() > Duration::from_secs(4));
    assert_eq!(p.field.text(), "a b c");
    assert!(!p.service.unheard.get(), "no word of letters was cut short");
}

#[test]
fn a_letter_with_no_engine_goes_in_after_the_words() {
    let p = Program::talking("a b");
    p.engine.model().ends_after = Some(0);
    p.types("n");
    assert_eq!(p.field.text(), "a bn");
}

#[test]
fn a_field_that_turned_into_a_password_is_asked_for_no_more() {
    let p = Program::talking("a b");
    p.field.scopes.borrow_mut().push(IS_PASSWORD);
    let asked = p.asks().len();
    p.service.speak();
    p.service.speak();
    assert_eq!(p.asks().len(), asked);
    assert!(p.engine.fields().last().unwrap().1.secret && !p.composing());
}

#[test]
fn words_on_their_way_go_into_no_field_that_turned_into_a_password() {
    // refused till then
    let p = Program::talking("a b");
    p.field.read_only.set(true);
    p.hears(Some((1, "A B.")), "c d");
    p.field.scopes.borrow_mut().push(IS_PASSWORD);
    p.field.read_only.set(false);
    p.service.speak();
    p.service.speak();
    assert_eq!((p.field.text().as_str(), p.composing()), ("a b", false));
    drop(p);
    // put off till then
    let p = Program::talking("a b");
    p.field.puts_off.set(true);
    p.hears(Some((1, "A B.")), "c d");
    p.field.scopes.borrow_mut().push(IS_PASSWORD);
    p.field.lets_in();
    p.service.speak();
    assert_eq!((p.field.text().as_str(), p.composing()), ("a b", false));
    drop(p);
    // left before that was seen, and let in at once by then
    let p = Program::talking("a b");
    p.field.puts_off.set(true);
    p.hears(Some((1, "A B.")), "c d");
    p.field.scopes.borrow_mut().push(IS_PASSWORD);
    p.field.puts_off.set(false);
    p.service.focus(None, false);
    p.field.lets_in();
    assert_eq!(p.field.text(), "a b");
    drop(p);
    // the program ends the underlined words meanwhile
    let p = Program::talking("a b");
    p.field.puts_off.set(true);
    p.hears(Some((1, "A B.")), "c d");
    p.field.scopes.borrow_mut().push(IS_PASSWORD);
    p.field.puts_off.set(false);
    p.ends_the_code();
    p.field.lets_in();
    p.service.speak();
    assert_eq!((p.field.text().as_str(), p.composing()), ("a b", false));
    drop(p);
    // a letter typed after them goes in without them
    let p = Program::talking("a b");
    p.field.puts_off.set(true);
    p.hears(Some((1, "A B.")), "c d");
    p.service.field().unwrap().text.add_typed('n');
    p.field.scopes.borrow_mut().push(IS_PASSWORD);
    p.field.lets_in();
    p.service.speak();
    assert_eq!((p.field.text().as_str(), p.composing()), ("a bn", false));
}

#[test]
fn words_said_go_into_no_field_that_turns_into_a_password_as_they_are_underlined() {
    let p = Program::talking("");
    let service = p.service.clone();
    *p.field.on_start.borrow_mut() = Some(Box::new(move || {
        let field = service.field().unwrap();
        field.kind.set(Some(message::Field { secret: true, ..message::Field::default() }));
        service.turned_into(&field);
    }));
    p.hears(None, "a b");
    assert!(p.field.on_start.borrow().is_none());
    assert_eq!((p.field.text().as_str(), p.composing()), ("", false));
}

#[test]
fn a_talk_is_not_asked_after_while_the_screen_is_locked() {
    let p = Program::talking("a b");
    let asked = p.asks().len();
    AWAY.set(true);
    p.service.speak();
    AWAY.set(false);
    assert_eq!((p.asks().len(), p.field.text().as_str(), p.composing()), (asked, "a b", true));
    p.service.speak();
    assert_eq!(p.asks().len(), asked + 1);
}

#[test]
fn a_field_that_takes_no_keys_any_more_is_left() {
    let p = Program::talking("a b");
    p.field.says_read_only.set(true);
    p.service.speak();
    assert_eq!(p.engine.fields().last().unwrap().0, None);
}

#[test]
fn what_the_mouse_does_while_the_key_is_held_is_told_before_it_is_let_go() {
    for (message, told) in [(WM_LBUTTONDOWN, true), (WM_MOUSEWHEEL, true), (WM_MOUSEMOVE, false)] {
        let p = Program::new();
        p.engine.model().leaves = Some(RIGHT_CTRL);
        p.engine.model().talk = talk(None);
        p.voice_key(true);
        saw(message);
        p.voice_key(false);
        let model = p.engine.model();
        let up = model.heard.iter().rposition(|r| matches!(r, Request::Key { .. })).unwrap();
        let before = model.heard[..up].iter().any(|r| matches!(r, Request::Voice(VoiceAsk { clicked: true, .. })));
        assert_eq!(before, told, "{message:#x}");
    }
}

#[test]
fn a_tap_from_before_the_program_hung_is_told_to_be_none_before_its_release() {
    // how long ago the press was and the release
    for (press, release, told) in [
        (3_100, 3_000, true),
        (1_300, 1_200, true),
        (900, 800, false),
        // held until just now
        (3_000, 10, false),
        // no messages of its keys: the time is of one before them
        (9_000, 9_000, false),
        // the clock's steps
        (0, -10, false),
    ] {
        let p = Program::new();
        p.engine.model().leaves = Some(RIGHT_CTRL);
        p.engine.model().talk = talk(None);
        let now = now_ms() as u32;
        let sent = |ago: i32| SENT.set(Some(now.wrapping_sub(ago as u32)));
        sent(press);
        p.voice_key(true);
        sent(release);
        // pressed again by now, which says nothing of the tap
        p.voice_key_with(false, true);
        SENT.take();
        let model = p.engine.model();
        let up = model.heard.iter().rposition(|r| matches!(r, Request::Key { .. })).unwrap();
        let before = model.heard[..up].iter().any(|r| matches!(r, Request::Voice(VoiceAsk { down: Some(false), .. })));
        assert_eq!(before, told, "{press} {release}");
    }
}

#[test]
fn a_talk_is_asked_after_by_itself_and_whether_the_key_is_held() {
    let p = Program::new();
    p.engine.model().leaves = Some(RIGHT_CTRL);
    p.engine.model().talk = talk(None).map(|t| Voice { again_ms: 10, ..t });
    p.voice_key(true);
    let asked = |down: bool| {
        let since = p.asks().len();
        for _ in 0..500 {
            pump();
            if p.asks()[since..].iter().any(|a| a.down == Some(down)) {
                return true;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        false
    };
    assert!(asked(true));
    // its release went to another window
    DOWN.take();
    assert!(asked(false));
    p.ends();
    let since = p.asks().len();
    std::thread::sleep(Duration::from_millis(50));
    pump();
    assert_eq!(p.asks().len(), since);
}

#[test]
fn a_key_that_repeats_as_it_is_held_does_not_put_off_the_asking() {
    let p = Program::new();
    p.engine.model().leaves = Some(RIGHT_CTRL);
    p.engine.model().talk = talk(None).map(|t| Voice { again_ms: 50, ..t });
    p.voice_key(true);
    let since = p.asks().len();
    let keys: ITfKeyEventSink = p.service.to_interface();
    let began = Instant::now();
    while began.elapsed() < Duration::from_millis(500) {
        // SAFETY: on the service's thread.
        let taken = unsafe { keys.OnKeyDown(&p.context, WPARAM(VK_CONTROL.0.into()), LPARAM(1 | 1 << 24 | 1 << 30)) };
        assert!(!taken.unwrap().as_bool());
        pump();
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(p.asks().len() - since >= 3, "{}", p.asks().len() - since);
}

#[test]
fn a_new_engine_is_told_at_once_of_the_words_left_there_from_the_one_before() {
    let mut p = Program::talking("a b");
    p.engine.model().ends_after = Some(0);
    let next = Engine::start();
    p.service.speak();
    p.engine = next;
    let began = Instant::now();
    while p.asks().is_empty() {
        assert!(began.elapsed() < Duration::from_secs(4));
        std::thread::sleep(Duration::from_millis(20));
        p.service.speak();
    }
    assert_eq!((p.asks()[0].left, p.field.text().as_str(), p.composing()), (3, "a b", false));
}

#[test]
fn the_words_of_a_screen_locked_for_long_stay_as_text() {
    let p = Program::talking("a b");
    AWAY.set(true);
    let began = Instant::now();
    while p.composing() {
        assert!(began.elapsed() < Duration::from_secs(20));
        std::thread::sleep(Duration::from_millis(100));
        p.service.speak();
    }
    AWAY.set(false);
    assert!(began.elapsed() > Duration::from_secs(4));
    assert_eq!(p.field.text(), "a b");
}

#[test]
fn a_program_that_runs_its_messages_as_a_sentence_goes_in_gets_it_once() {
    for tail in ["a b", ""] {
        let p = Program::talking(tail);
        let service = p.service.clone();
        *p.field.on_text.borrow_mut() = Some(Box::new(move || service.speak()));
        p.hears(Some((1, "A B.")), "");
        assert!(p.field.on_text.borrow().is_none());
        p.hears(None, "");
        assert_eq!((p.field.text().as_str(), p.last_ask().put), ("A B.", Some((1, 1))));
    }
}

#[test]
fn words_a_program_took_away_and_did_not_end_are_not_put_in_again() {
    let emptied = |text: &str| {
        let p = Program::talking("a b");
        p.field.selection.set((0, 3));
        p.field.types(text);
        assert!(p.composing());
        p
    };
    for text in ["", "x"] {
        let p = emptied(text);
        p.hears(Some((1, "A B.")), "c");
        assert_eq!((p.field.text(), p.composing()), (format!("{text}c"), true));
        p.hears(None, "c");
        assert_eq!((p.last_ask().put, p.last_ask().left), (Some((1, 1)), 0));
        // one at a time
        drop(p);

        let p = emptied(text);
        p.hears(None, "a b c");
        assert_eq!((p.field.text().as_str(), p.composing()), (text, false));
        p.hears(None, "");
        assert_eq!(p.last_ask().left, 5);
        p.hears(None, "d");
        assert_eq!(p.field.text(), format!("{text}d"), "the talk goes on after them");
    }
}

#[test]
fn a_letter_said_is_not_written_again_as_its_field_turns_into_a_password() {
    let p = Program::talking("a");
    p.field.scopes.borrow_mut().push(IS_PASSWORD);
    *p.field.on_text.borrow_mut() = Some(Box::new(|| ()));
    p.ends_the_code();
    assert!(p.field.on_text.borrow().is_some());
    assert_eq!((p.field.text().as_str(), p.composing()), ("a", false));
}

#[test]
fn a_talk_tries_a_composition_again_though_the_last_one_was_refused() {
    let p = Program::talking("");
    p.field.no_composition.set(true);
    p.hears(None, "a b");
    p.ends();
    p.field.no_composition.set(false);
    p.engine.model().talk = talk(None);
    p.voice_key(true);
    p.voice_key(false);
    p.hears(None, "c d");
    assert_eq!((p.field.text().as_str(), p.composing()), ("c d", true));
}

#[test]
fn a_sentence_a_program_never_lets_in_ends_the_talk() {
    let p = Program::talking("a b");
    p.field.refuses.set(true);
    p.hears(Some((1, "A B.")), "");
    let (name, _) = p.service.owed.get().unwrap();
    p.service.owed.set(Some((name, 0)));
    p.hears(Some((1, "A B.")), "");
    let asked = p.asks().len();
    p.service.speak();
    assert_eq!(p.asks().len(), asked);
    p.field.refuses.set(false);
    p.types("n");
    assert_eq!((p.field.text().as_str(), p.composing()), ("a bn", true), "nor does it come with the next key");
    assert_eq!(p.service.shown.borrow().tip, "");
}

#[test]
fn all_that_was_said_goes_in_ahead_of_the_key_that_ends_the_talk() {
    let p = Program::talking("");
    {
        let mut model = p.engine.model();
        model.leaves = Some('n' as i32);
        (model.talk, model.then) = (talk(Some((1, "A B."))), talk(Some((2, "c"))).into_iter().collect());
    }
    p.types("n");
    assert_eq!(p.field.text(), "A B.cn");
}

#[test]
fn a_key_asks_three_times_at_most_for_what_was_said() {
    let p = Program::talking("");
    {
        let mut model = p.engine.model();
        model.leaves = Some('n' as i32);
        model.talk = talk(Some((1, "a")));
        model.then = [(2, "b"), (3, "c"), (4, "d"), (5, "e")].into_iter().filter_map(|t| talk(Some(t))).collect();
    }
    p.types("n");
    assert_eq!(p.field.text(), "abcdn");
}

#[test]
fn a_key_that_took_most_of_its_time_asks_for_no_more() {
    let p = Program::talking("");
    {
        let mut model = p.engine.model();
        (model.leaves, model.slow) = (Some('n' as i32), Duration::from_millis(2_600));
        (model.talk, model.then) = (talk(Some((1, "a"))), talk(Some((2, "b"))).into_iter().collect());
    }
    let since = p.asks().len();
    p.types("n");
    assert_eq!((p.asks().len(), p.field.text().as_str()), (since, "an"));
}

#[test]
fn the_voice_keys_own_press_asks_nothing_before_its_release() {
    let p = Program::talking("");
    p.engine.model().talk = talk(Some((1, "A B.")));
    let keys: ITfKeyEventSink = p.service.to_interface();
    let (w, l) = (WPARAM(VK_CONTROL.0.into()), LPARAM(1 | 1 << 24));
    DOWN.replace(vec![VK_RCONTROL]);
    // SAFETY: on the service's thread.
    assert!(unsafe { keys.OnTestKeyDown(&p.context, w, l) }.unwrap().as_bool());
    // a short tap: up already as it is dealt with
    DOWN.take();
    let since = p.asks().len();
    // SAFETY: as above.
    assert!(!unsafe { keys.OnKeyDown(&p.context, w, l) }.unwrap().as_bool());
    assert_eq!((p.asks().len(), p.field.text().as_str()), (since, "A B."));
}

#[test]
fn a_talk_given_up_with_none_of_its_words_in_the_field_says_so() {
    let p = Program::talking("");
    p.field.read_only.set(true);
    p.engine.model().bare = true;
    p.hears(Some((1, "A B.")), "");
    let look = Look { paper: 31, ..Look::default() };
    p.service.dressed.replace(Some(Box::new(look)));
    p.gives_up();
    assert_eq!((p.field.text().as_str(), p.service.shown.borrow().tip.as_str()), ("", NOTHING_IN));
    assert_eq!(p.service.shown.borrow().look.as_ref().map(|l| l.paper), Some(31));
    assert!(p.window().is_some());
}

#[test]
fn a_talk_given_up_where_no_window_can_be_placed_keeps_no_notice() {
    let p = Program::talking("");
    p.field.refuses.set(true);
    p.hears(Some((1, "A B.")), "");
    p.gives_up();
    assert_eq!(p.service.shown.borrow().tip, "");
    assert!(p.window().is_none());
}

#[test]
fn a_talk_given_up_does_not_say_nothing_went_in_where_a_refused_sentence_left_its_words() {
    let p = Program::talking("a b");
    p.field.fails.set(2);
    p.hears(Some((1, "A B.")), "");
    p.gives_up();
    assert_eq!((p.field.text().as_str(), p.composing()), ("a b", false));
    assert_eq!(p.service.shown.borrow().tip, "");
}

#[test]
fn a_letter_typed_as_a_sentence_is_given_up_goes_in() {
    let p = Program::talking("");
    p.field.refuses.set(true);
    p.hears(Some((1, "A B.")), "");
    let (name, _) = p.service.owed.get().unwrap();
    p.service.owed.set(Some((name, 0)));
    p.field.refuses.set(false);
    p.types("n");
    assert!(p.field.text().ends_with('n'), "{}", p.field.text());
}

#[test]
fn edits_put_off_do_not_pile_up() {
    let p = Program::talking("a b");
    p.field.puts_off.set(true);
    p.hears(Some((1, "A B.")), "c");
    let waiting = p.field.waiting.borrow().len();
    for tail in ["c d", "c d e"] {
        p.hears(Some((1, "A B.")), tail);
    }
    assert_eq!(p.field.waiting.borrow().len(), waiting);
    p.field.lets_in();
    assert_eq!(p.field.text(), "A B.c d e");
}

const RETURN: i32 = 0xff0d;

impl Program {
    // A talk with "a b" underlined, which a key ends: `tails` is what is underlined then, one after another, before the
    // last sentence, "A B C.", is known. The keys that type nothing here are left to the program.
    fn ending(tails: &[&'static str]) -> Program {
        let p = Program::talking("a b");
        let going = talk(None).map(|v| Voice { lasts: true, ..v });
        {
            let mut model = p.engine.model();
            model.talk = going;
            model.leaves = Some(RETURN);
            model.last = talk(Some((1, "A B C."))).map(|v| (tails.iter().copied().collect(), v));
        }
        p.service.speak();
        p
    }

    // the program takes the user elsewhere from its handler of the next text put in, which ends the engine's talk
    fn is_left_as_text_goes_in(&self) {
        let (service, model) = (self.service.clone(), self.engine.0.clone());
        *self.field.on_text.borrow_mut() = Some(Box::new(move || {
            {
                let mut model = model.lock().unwrap();
                (model.talk, model.last) = (None, None);
                model.tail.clear();
            }
            service.focus(None, false);
        }));
    }

    // the keys the engine was given going down, and the askings before each that said that it waits
    fn waited(&self) -> Vec<(i32, usize)> {
        let mut asks = 0;
        let mut keys = Vec::new();
        for r in &self.engine.model().heard {
            match r {
                Request::Voice(ask) if ask.end => asks += 1,
                Request::Key { key, .. } if !key.up && key.sym != RIGHT_CTRL => {
                    keys.push((key.sym, std::mem::take(&mut asks)));
                }
                _ => {}
            }
        }
        keys
    }
}

#[test]
fn a_key_that_ends_a_talk_has_the_last_words_go_in_first() {
    let p = Program::ending(&["a b c", "a b c d"]);
    let since = Instant::now();
    assert!(!p.press(usize::from(VK_RETURN.0)), "it is the program's");
    assert!(since.elapsed() < LAST_WORDS, "{:?}", since.elapsed());
    assert_eq!((p.field.text().as_str(), p.composing()), ("A B C.", false));
    assert_eq!(p.waited(), [(RETURN, 3)]);
    assert_eq!(p.last_ask().put, Some((1, 1)));
}

#[test]
fn the_keys_after_one_that_waited_keep_their_order_and_do_not_wait() {
    let p = Program::ending(&["a b c"]);
    p.types("ni");
    assert_eq!(p.field.text(), "A B C.ni");
    assert_eq!(p.waited(), [(i32::from(b'n'), 2), (i32::from(b'i'), 0)]);
}

#[test]
fn a_character_that_waited_goes_in_where_the_program_types_none_it_was_told_is_taken() {
    let p = Program::ending(&["a b c"]);
    p.engine.model().leaves = Some('3' as i32);
    let keys: ITfKeyEventSink = p.service.to_interface();
    let (w, l) = (WPARAM('3' as usize), LPARAM(1));
    // SAFETY: on the service's thread.
    unsafe {
        assert!(keys.OnTestKeyDown(&p.context, w, l).unwrap().as_bool());
        assert!(keys.OnKeyDown(&p.context, w, l).unwrap().as_bool());
    }
    assert_eq!((p.field.text().as_str(), p.composing()), ("A B C.3", false));
}

// whether the key is said to be taken
fn is_taken(p: &Program, key: VIRTUAL_KEY) -> bool {
    let keys: ITfKeyEventSink = p.service.to_interface();
    // SAFETY: on the service's thread.
    unsafe { keys.OnTestKeyDown(&p.context, WPARAM(key.0.into()), LPARAM(1)).unwrap().as_bool() }
}

#[test]
fn a_key_that_types_nothing_is_said_to_be_the_programs_after_the_words_went_in() {
    // Alt and Shift: a letter or a Tab is to come with them
    for key in [VK_TAB, VK_MENU, VK_SHIFT] {
        let p = Program::ending(&["a b c"]);
        assert!(!is_taken(&p, key), "{key:?}");
        assert_eq!((p.field.text().as_str(), p.composing()), ("A B C.", false), "{key:?}");
    }
    // the words never come, and the program asks twice about the one key
    let p = Program::ending(&[]);
    p.engine.model().last = None;
    let since = Instant::now();
    is_taken(&p, VK_TAB);
    is_taken(&p, VK_TAB);
    let took = since.elapsed();
    assert!(took >= LAST_WORDS && took < LAST_WORDS * 3 / 2, "{took:?}");
}

#[test]
fn a_key_just_after_the_last_sentence_has_the_engine_told_first_that_it_is_there() {
    // a sentence that is in the field, which the engine has not heard yet
    let over = || {
        let p = Program::talking("a b");
        p.engine.model().over = true;
        p.hears(Some((1, "A B.")), "");
        assert_eq!((p.field.text().as_str(), p.last_ask().put), ("A B.", None));
        p
    };
    {
        let p = over();
        assert!(!is_taken(&p, VK_TAB));
        let heard = p.engine.model().heard.clone();
        let told = heard.iter().position(|r| matches!(r, Request::Voice(ask) if ask.put == Some((1, 1))));
        let asked = heard.iter().position(|r| matches!(r, Request::WouldTake { key, .. } if key.vk == VK_TAB.0));
        assert!(told.is_some() && told < asked, "{told:?} {asked:?}");
    }
    let p = over();
    p.engine.model().leaves = Some('3' as i32);
    assert!(is_taken(&p, VIRTUAL_KEY('3' as u16)));
    let keys: ITfKeyEventSink = p.service.to_interface();
    // SAFETY: on the service's thread.
    let taken = unsafe { keys.OnKeyDown(&p.context, WPARAM('3' as usize), LPARAM(1)) };
    assert_eq!((taken.unwrap().as_bool(), p.field.text().as_str()), (true, "A B.3"), "not every program types it");
}

#[test]
fn a_sentence_a_program_fails_to_take_holds_no_key_up_as_words_still_to_come_do() {
    let took = |p: &Program, key| {
        let since = Instant::now();
        assert!(!is_taken(p, key));
        since.elapsed()
    };
    const SHORT: Duration = Duration::from_secs(1);
    {
        // the voice key is up again, and the last words take longer than a sentence there already may
        let p = Program::ending(&["a b c"; 15]);
        let took = took(&p, VK_TAB);
        assert_eq!((p.field.text().as_str(), p.composing()), ("A B C.", false), "{took:?}");
    }
    {
        let p = Program::ending(&["a b c"]);
        p.field.fails.set(u32::MAX);
        let took = took(&p, VK_TAB);
        assert!(took < SHORT, "it came as the key waited: {took:?}");
    }
    let p = Program::talking("a b");
    p.field.fails.set(u32::MAX);
    p.hears(Some((1, "A B.")), "");
    for key in [VK_TAB, VK_RETURN] {
        let took = took(&p, key);
        assert!(took < SHORT, "{key:?} {took:?}");
    }
}

#[test]
fn a_program_that_gives_a_key_without_asking_has_the_last_words_first() {
    let p = Program::ending(&["a b c"]);
    let keys: ITfKeyEventSink = p.service.to_interface();
    // SAFETY: on the service's thread.
    let taken = unsafe { keys.OnKeyDown(&p.context, WPARAM(VK_RETURN.0.into()), LPARAM(1)) };
    assert!(!taken.unwrap().as_bool());
    assert_eq!((p.field.text().as_str(), p.composing()), ("A B C.", false));
}

#[test]
fn the_engine_hears_of_a_key_the_program_has_while_the_voice_key_is_down() {
    let p = Program::new();
    p.engine.model().leaves = Some(RIGHT_CTRL);
    p.engine.model().talk = talk(None);
    p.voice_key(true);
    assert!(!is_taken(&p, VK_TAB));
    pump();
    // told and not asked, so a question after it has it heard
    p.service.speak();
    let heard = p.engine.model().heard.clone();
    assert!(heard.iter().any(|r| matches!(r, Request::Seen { key, .. } if key.vk == VK_TAB.0)), "{heard:?}");
}

#[test]
fn a_shift_tapped_that_waited_is_still_a_tap() {
    let p = Program::ending(&["a b c"; 12]);
    p.engine.model().leaves = Some(0xffe1);
    let keys: ITfKeyEventSink = p.service.to_interface();
    let (w, up) = (WPARAM(VK_SHIFT.0.into()), LPARAM(0xc000_0001_u32 as isize));
    let since = Instant::now();
    // SAFETY: on the service's thread.
    unsafe {
        assert!(keys.OnTestKeyDown(&p.context, w, LPARAM(1)).unwrap().as_bool());
        let _ = keys.OnKeyDown(&p.context, w, LPARAM(1)).unwrap();
        assert!(since.elapsed() > Duration::from_millis(300), "it waited");
        let _ = keys.OnTestKeyUp(&p.context, w, up).unwrap();
        let _ = keys.OnKeyUp(&p.context, w, up).unwrap();
    }
    let time = |r: &Request| if let Request::Key { key, .. } = r { Some((key.sym, key.time_ms)) } else { None };
    let times: Vec<_> = p.engine.model().heard.iter().filter_map(time).filter(|t| t.0 == 0xffe1).collect();
    assert!(times.len() == 2 && times[1].1 - times[0].1 < 250, "{times:?}");
}

#[test]
fn a_key_waits_no_longer_than_it_may() {
    let p = Program::ending(&[]);
    p.engine.model().last = None;
    let since = Instant::now();
    assert!(!p.press(usize::from(VK_RETURN.0)));
    let took = since.elapsed();
    assert!(took >= LAST_WORDS && took < LAST_WORDS * 2, "{took:?}");
    assert_eq!(p.field.text(), "a b");
    assert!(matches!(p.waited()[..], [(RETURN, 2..)]), "and then the engine has it: {:?}", p.waited());
}

#[test]
fn a_letter_goes_in_after_the_words_where_the_engine_goes_as_it_waits() {
    let p = Program::ending(&["a b c", "a b c", "a b c", "a b c"]);
    // the question, and two askings
    p.engine.model().ends_after = Some(3);
    let since = Instant::now();
    p.types("n");
    assert!(since.elapsed() < LAST_WORDS, "{:?}", since.elapsed());
    assert_eq!((p.field.text().as_str(), p.composing()), ("a b cn", false));
}

#[test]
fn a_field_that_turns_into_a_password_as_a_key_waits_gets_no_more_words() {
    let p = Program::ending(&["a b c", "a b c d"]);
    let field = p.field.clone();
    *p.field.on_text.borrow_mut() = Some(Box::new(move || field.scopes.borrow_mut().push(IS_PASSWORD)));
    let since = Instant::now();
    assert!(!p.press(usize::from(VK_RETURN.0)));
    assert!(since.elapsed() < LAST_WORDS, "{:?}", since.elapsed());
    p.service.speak();
    let there = p.field.text();
    assert!(["a b", "a b c"].contains(&there.as_str()) && !p.composing(), "{there}");
    assert!(p.engine.fields().last().unwrap().1.secret);
}

#[test]
fn a_field_left_as_a_key_waits_keeps_its_words_and_gets_no_more() {
    let p = Program::ending(&["a b c", "a b c d"]);
    p.is_left_as_text_goes_in();
    let since = Instant::now();
    assert!(!p.press(usize::from(VK_RETURN.0)));
    assert!(since.elapsed() < LAST_WORDS, "{:?}", since.elapsed());
    p.service.speak();
    assert_eq!((p.field.text().as_str(), p.composing()), ("a b c", false));
}

#[test]
fn a_field_left_as_the_last_sentence_goes_in_has_it_and_the_key_once() {
    for (key, there) in [('3', "A B C.3"), (' ', "A B C. ")] {
        let p = Program::ending(&[]);
        p.engine.model().leaves = Some(key as i32);
        p.is_left_as_text_goes_in();
        let keys: ITfKeyEventSink = p.service.to_interface();
        // SAFETY: on the service's thread.
        unsafe {
            assert!(keys.OnTestKeyDown(&p.context, WPARAM(key as usize), LPARAM(1)).unwrap().as_bool());
            assert!(keys.OnKeyDown(&p.context, WPARAM(key as usize), LPARAM(1)).unwrap().as_bool());
        }
        assert!(p.field.on_text.borrow().is_none());
        assert_eq!((p.field.text().as_str(), p.composing()), (there, false));
    }
}

#[test]
fn a_field_left_as_a_sentence_goes_in_has_it_once_and_nothing_after_it() {
    let p = Program::talking("a b");
    p.is_left_as_text_goes_in();
    p.hears(Some((1, "A B.")), "c d");
    assert!(p.field.on_text.borrow().is_none());
    assert_eq!((p.field.text().as_str(), p.composing()), ("A B.", false));
}

#[test]
fn a_key_does_not_wait_for_a_sentence_the_program_does_not_let_in() {
    let p = Program::ending(&[]);
    p.field.read_only.set(true);
    let since = Instant::now();
    p.press(usize::from(VK_RETURN.0));
    assert!(since.elapsed() < LAST_WORDS, "{:?}", since.elapsed());
    assert!(matches!(p.waited()[..], [(RETURN, 1..)]), "{:?}", p.waited());
}

#[test]
fn neither_esc_nor_a_repeat_nor_a_release_waits() {
    let p = Program::ending(&["a b c"]);
    let keys: ITfKeyEventSink = p.service.to_interface();
    let press = |key: u16, l: u32| {
        let (w, l) = (WPARAM(key.into()), LPARAM(l as isize));
        // SAFETY: on the service's thread.
        unsafe {
            if l.0 as u32 >> 31 == 0 {
                let _ = keys.OnTestKeyDown(&p.context, w, l).unwrap();
                let _ = keys.OnKeyDown(&p.context, w, l).unwrap();
            } else {
                let _ = keys.OnTestKeyUp(&p.context, w, l).unwrap();
                let _ = keys.OnKeyUp(&p.context, w, l).unwrap();
            }
        }
    };
    press(VK_RETURN.0, 1 | 1 << 30);
    press(VK_RETURN.0, 1 | 0b11 << 30);
    press(VK_ESCAPE.0, 1);
    assert!(p.asks().iter().all(|a| !a.end));
    assert_eq!(p.waited().iter().map(|k| k.0).collect::<Vec<_>>(), [RETURN, 0xff1b]);
}
