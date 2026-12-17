// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! What a key does to the session typing and what is left to the app, over a session that says what
//! it was told.

use crate::small::{listed, text};
use youmo_engine::pinyin::CHAIZI;
use youmo_engine::runtime::EngineSession;
use youmo_engine::runtime::keyboard::{
    CHAIZI_U, Keyboard, RECALL, REMEMBER, STROKE_ZERO, event, letter_key, pinyin_nine_key, stroke_key, syllable_key,
};
use youmo_engine::session::{Action, Choice, Context, OfferedWord, Offers, Session, Snapshot, WordOffer};
use youmo_engine::text::{Text, u16s};

/// Reads lower-case letters (and, [digits], 2 to 9); offers the input in capitals, then its first letter with a `!`;
/// a pick of the first offers `next`.
#[derive(Default)]
pub struct Told {
    pub digits: bool,
    pub told: Vec<String>,
    learned: Vec<bool>,
    learning: bool,
    input: String,
    predicting: bool,
    // a key it does not read commits a letter of the input, the rest kept
    ends_in_part: bool,
    // such a key is said handled
    ends_handled: bool,
    // each key deletes one before the cursor, its input kept as it is
    deletes: bool,
    offer: Option<WordOffer>,
    /// The text before the cursor has it offer `next`.
    pub associates: bool,
    // every character is a key of its, as English's
    english: bool,
    /// It has something to keep as the input is ended.
    pub inked: bool,
}

impl Told {
    fn all(&self) -> Vec<String> {
        match (self.predicting, self.input.chars().next()) {
            (true, _) => vec!["next".into()],
            (_, None) => Vec::new(),
            (_, Some(first)) => vec![self.input.to_uppercase(), format!("{first}!")],
        }
    }

    fn last(&self) -> &str {
        self.told.last().expect("told something")
    }
}

/// An action as [Told] keeps it: a key's place is no number, and equal to none.
pub fn said(action: &Action) -> String {
    format!("{action:?}")
}

fn key(c: char) -> String {
    said(&Action::key(c as u16))
}

impl Session for Told {
    fn takes_every_character(&self) -> bool {
        self.english
    }
    fn reads(&self, c: u16) -> bool {
        let c = c as u8 as char;
        c.is_ascii_lowercase() || self.digits && ('2'..='9').contains(&c)
    }
    fn learning(&self) -> bool {
        self.learning
    }
    fn set_learning(&mut self, on: bool) {
        self.learning = on;
    }
    fn candidates(&mut self, from: i32, count: i32) -> Vec<Choice> {
        let all = self.all().into_iter().skip(from as usize).take(count as usize);
        all.map(|t| Choice { text: u16s(&t), ..Choice::default() }).collect()
    }
    fn offers(&mut self, _: i32) -> Offers {
        Offers::NONE
    }
    fn apply(&mut self, action: &Action) -> Snapshot {
        self.told.push(said(action));
        self.learned.push(self.learning);
        let (mut commit, mut handled) = (String::new(), true);
        match action {
            Action::Key { char, .. } => {
                self.predicting = false;
                if self.deletes {
                    return Snapshot { delete_before: 1, ..self.shown(",", true) };
                }
                if self.reads(*char) {
                    self.input.push(*char as u8 as char);
                } else if self.ends_in_part && self.input.len() > 1 {
                    commit = self.input.remove(0).to_uppercase().collect();
                } else {
                    commit = std::mem::take(&mut self.input).to_uppercase();
                    handled = self.ends_handled;
                }
            }
            Action::Backspace => {
                handled = self.input.pop().is_some();
                self.predicting &= handled;
            }
            Action::Select(i) | Action::Pick(i) => match self.all().get(*i as usize) {
                None => handled = !self.input.is_empty(),
                Some(picked) => {
                    commit = picked.clone();
                    if *i == 1 {
                        self.input.remove(0);
                    } else {
                        self.input.clear();
                        self.predicting = !self.predicting;
                    }
                }
            },
            Action::Step(_) => handled = self.input.len() > 1,
            Action::CommitRaw => commit = std::mem::take(&mut self.input),
            Action::Reset | Action::Context(_) => {
                self.input.clear();
                self.predicting = self.associates && matches!(action, Action::Context(c) if c.offers);
            }
            _ => {}
        }
        let remembered = match action {
            Action::Remember { before, .. } => Some(OfferedWord { text: before.clone(), code: u16s("iije") }),
            _ => None,
        };
        Snapshot { remembered, ..self.shown(&commit, handled) }
    }
}

impl Told {
    fn shown(&self, commit: &str, handled: bool) -> Snapshot {
        let candidates: Vec<Text> = self.all().iter().map(|t| u16s(t)).collect();
        let shown =
            Snapshot::new(u16s(commit), u16s(&self.input), candidates, 0, false, false, handled, self.predicting);
        Snapshot { word_offer: self.offer.clone(), ..shown }
    }
}

impl EngineSession for Told {
    fn end_input(&mut self) -> Option<Snapshot> {
        self.inked.then(|| self.shown("ink", true))
    }
}

/// A keyboard over [Told].
struct Typist {
    keyboard: Keyboard,
    session: Told,
}

impl Typist {
    fn over(nine_keys: bool, session: Told) -> Typist {
        Typist { keyboard: Keyboard::new(nine_keys), session }
    }

    fn new() -> Typist {
        Self::over(false, Told::default())
    }

    /// On the nine keys.
    fn nine() -> Typist {
        Self::over(true, Told { digits: true, ..Told::default() })
    }

    /// Of a table whose codes are the digits 2 to 9.
    fn digits() -> Typist {
        Self::over(false, Told { digits: true, ..Told::default() })
    }

    fn event(&mut self, event: i32, arg: i32) -> Snapshot {
        self.keyboard.on_event(&mut self.session, event, arg, true, None)
    }

    fn carrying(&mut self, event: i32, arg: i32, payload: &Action) -> Snapshot {
        self.keyboard.on_event(&mut self.session, event, arg, true, Some(payload))
    }

    fn char(&mut self, c: char) -> Snapshot {
        self.event(event::CHAR, c as i32)
    }

    fn typed(&mut self, keys: &str) -> Snapshot {
        keys.chars().map(|c| self.char(c)).last().unwrap()
    }

    fn context(&mut self, c: &Context, learning: bool) -> bool {
        self.keyboard.context(&mut self.session, c, learning)
    }
}

fn told(c: &Context) -> String {
    said(&Action::Context(Context { host: true, ..c.clone() }))
}

#[test]
fn a_word_remembered_is_told_once() {
    let mut t = Typist::new();
    let word = OfferedWord { text: u16s("汪小明"), code: u16s("iije") };
    let tapped = Action::Remember { id: 1, index: 0, before: word.text.clone() };
    assert_eq!(t.carrying(event::CHAR, REMEMBER, &tapped).remembered, Some(word));
    assert_eq!(t.event(event::CHAR, RECALL).remembered, None);
}

#[test]
fn a_cursor_tap_while_idle_withdraws_the_word_offered() {
    let mut t = Typist::new();
    let words = vec![OfferedWord { text: u16s("汪小明"), code: u16s("iije") }];
    t.session.offer = Some(WordOffer { id: 1, words });
    let shown = t.carrying(event::CHAR, REMEMBER, &Action::OfferShown(1)).word_offer;
    assert!(shown.is_some() && shown == t.session.offer);
    assert_eq!(t.event(event::CURSOR, 0).word_offer, None);
}

#[test]
fn a_strokes_key_is_its_stroke_and_handled_whatever_the_session() {
    let mut t = Typist::new();
    t.typed("ni");
    for c in "hspnz".encode_utf16() {
        assert!(t.event(event::CHAR, stroke_key(c)).handled);
        assert_eq!(t.session.last(), said(&Action::Stroke(c)));
    }
}

#[test]
fn a_syllables_key_is_its_place_in_the_list_it_was_shown_in() {
    let last = (Action::SYLLABLE_MAX as i32 - 1, Action::SYLLABLE_IDS - 1);
    let mut t = Typist::nine();
    for (index, of) in [(0, 0), (5, 7), last] {
        t.event(event::CHAR, syllable_key(index, of) as i32);
        assert_eq!(t.session.last(), said(&Action::Syllable { index, of }));
    }
}

#[test]
fn only_the_nine_keys_swallow_escape_with_nothing_typed_or_read_a_syllable() {
    let mut table = Typist::digits();
    assert!(!table.event(event::ESCAPE, 0).handled);
    let c = syllable_key(0, 0);
    assert!(!table.event(event::CHAR, c as i32).handled);
    assert_eq!(table.session.told, [said(&Action::key(c))]);
    assert!(Typist::nine().event(event::ESCAPE, 0).handled);
}

#[test]
fn a_digit_or_a_keypads_picks_while_typing_where_it_is_no_code() {
    let mut table = Typist::digits();
    table.typed("21");
    assert_eq!(table.session.told, [key('2'), said(&Action::Select(0))]);

    let mut table = Typist::digits();
    table.char('2');
    table.event(event::KEYPAD, '1' as i32);
    assert_eq!(table.session.told, [key('2'), said(&Action::Select(0))]);

    // the keypad's 2 is a code of the nine keys', and no key of theirs
    let mut nine = Typist::nine();
    nine.typed("64");
    let s = nine.event(event::KEYPAD, '2' as i32);
    assert!(s.handled);
    assert_eq!(text(&s.commit), "6!");
    assert_eq!(nine.session.told, [key('6'), key('4'), said(&Action::Select(1))]);
}

#[test]
fn a_keypad_digit_with_nothing_typed_is_the_apps() {
    let mut t = Typist::nine();
    for c in "2390".chars() {
        assert!(!t.event(event::KEYPAD, c as i32).handled, "{c}");
    }
    assert!(t.session.told.iter().all(|a| !a.starts_with("Key") && !a.starts_with("Select")), "{:?}", t.session.told);
    // what may follow a pick goes away with it
    t.char('6');
    assert!(t.char(' ').predicting);
    let s = t.event(event::KEYPAD, '5' as i32);
    assert!(!s.handled && !s.predicting);
}

#[test]
fn a_keypad_mark_goes_as_the_keyboards_own() {
    let mut t = Typist::new();
    assert!(!t.event(event::KEYPAD, '.' as i32).handled);
    assert_eq!(t.session.told, [key('.')]);
}

#[test]
fn letters_are_typed_and_with_nothing_typed_the_other_keys_are_the_apps() {
    let mut t = Typist::new();
    // told all the same, to end what the session would run on from
    for c in " 1,A".chars() {
        assert!(!t.char(c).handled, "{c}");
    }
    assert_eq!(t.session.told, [key(' '), key('1'), key(','), key('A')]);
    t.session.told.clear();
    for other in [event::ENTER, event::ESCAPE, event::PAGE_DOWN, event::OTHER] {
        assert!(!t.event(other, 0).handled, "{other}");
    }
    assert!(t.session.told.is_empty(), "{:?}", t.session.told);

    let s = t.typed("nih");
    assert!(s.handled);
    assert_eq!(text(&s.preedit), "nih");
    assert_eq!(t.session.told, [key('n'), key('i'), key('h')]);
}

#[test]
fn an_emoji_key_ends_what_is_typed_and_is_the_apps() {
    let mut t = Typist::new();
    t.typed("ab");
    let s = t.event(event::CHAR, 0x1F600);
    assert_eq!((text(&s.commit).as_str(), s.handled), ("AB", false));
    assert_eq!(t.session.last(), key('\u{FFFD}'));
}

#[test]
fn a_key_of_no_character_is_swallowed_while_typing() {
    let mut t = Typist::new();
    t.typed("ab");
    let s = t.event(event::OTHER, 0);
    assert!(s.handled && s.commit.is_empty());
    assert_eq!((text(&s.preedit).as_str(), t.session.last()), ("ab", key('b').as_str()));
}

#[test]
fn what_a_key_deleted_is_not_deleted_again_as_the_same_is_shown_again() {
    for (typed, then) in [("a", event::OTHER), ("", event::CURSOR)] {
        let mut t = Typist::over(false, Told { deletes: true, input: typed.into(), ..Told::default() });
        assert_eq!(t.char(',').delete_before, 1);
        assert_eq!(t.event(then, 0).delete_before, 0, "{typed:?}");
    }
}

#[test]
fn whether_to_learn_is_told_with_each_key() {
    let mut t = Typist::new();
    for (c, learning) in [('a', false), (' ', false), ('b', true)] {
        t.keyboard.on_event(&mut t.session, event::CHAR, c as i32, learning, None);
    }
    assert_eq!(t.session.learned, [false, false, true]);
}

#[test]
fn space_and_the_digits_pick() {
    let mut t = Typist::new();
    t.typed("ab");
    assert_eq!(text(&t.char(' ').commit), "AB");
    t.typed("ab");
    assert_eq!(text(&t.char('2').commit), "a!");
    assert_eq!(t.session.last(), said(&Action::Select(1)));
    t.typed("c0");
    assert_eq!(t.session.last(), said(&Action::Select(9)));
}

#[test]
fn enter_keeps_the_keys_as_typed_and_escape_drops_them() {
    for (event, kept) in [(event::ENTER, "ab"), (event::ESCAPE, "")] {
        let mut t = Typist::new();
        t.typed("ab");
        let s = t.event(event, 0);
        assert!(s.handled && s.preedit.is_empty());
        assert_eq!(text(&s.commit), kept);
    }
}

// the app typing the key would put it before what is still composing
#[test]
fn a_key_not_read_is_the_apps_only_once_nothing_is_left_typed() {
    let nine_zero = pinyin_nine_key(b'0' as u16);
    let rows = [
        ("a mark, the rest left typed", false, true, ',' as i32, (true, "A", "b"), false),
        ("a mark, nothing left", false, false, ',' as i32, (false, "AB", ""), false),
        ("a mark, the session saying handled", false, false, ',' as i32, (false, "AB", ""), true),
        ("the nine keys' 0, the rest left typed", true, true, nine_zero, (true, "A", "b"), false),
        ("the nine keys' 0, nothing left: typed after", true, false, nine_zero, (true, "AB0", ""), false),
        ("笔画's 0, nothing left: typed after", false, false, STROKE_ZERO, (true, "AB0", ""), false),
    ];
    for (why, nine, ends_in_part, key, (handled, commit, preedit), ends_handled) in rows {
        let mut t = Typist::over(nine, Told { ends_in_part, ends_handled, ..Told::default() });
        t.typed("ab");
        let s = t.event(event::CHAR, key);
        assert_eq!(
            (s.handled, text(&s.commit).as_str(), text(&s.preedit).as_str()),
            (handled, commit, preedit),
            "{why}"
        );
        assert!(!s.predicting && (!s.preedit.is_empty() || s.candidates.is_empty()), "{why}");
    }
}

#[test]
fn what_may_follow_goes_with_the_next_key() {
    let picked = || {
        let mut t = Typist::new();
        t.typed("ab");
        assert!(t.char(' ').predicting);
        t
    };
    let mut t = picked();
    let s = t.char(' ');
    assert!(!s.handled && !s.predicting);
    assert_eq!(t.session.last(), key(' '));

    let mut t = picked();
    assert!(!t.event(event::ENTER, 0).handled);
    assert_eq!(t.session.last(), said(&Action::Reset));
    assert!(picked().event(event::ESCAPE, 0).handled);

    let s = picked().char('c');
    assert!(s.handled);
    assert_eq!(text(&s.preedit), "c");
}

#[test]
fn the_text_before_the_cursor_is_told_only_with_nothing_shown() {
    let mut t = Typist::new();
    let (hello, x) = (Context::of(u16s("你好")), Context::of(u16s("x")));
    t.context(&hello, true);
    assert_eq!(t.session.last(), told(&hello));
    t.typed("ab");
    t.context(&x, true);
    assert_eq!(t.session.last(), key('b'));
    t.char(' ');
    t.context(&x, true);
    assert_eq!(t.session.last(), said(&Action::Select(0)));
    t.event(event::RESET, 0);
    t.context(&x, true);
    assert_eq!(t.session.last(), told(&x));
    // the first told of a field just focused: whether to learn comes with it
    t.context(&hello, false);
    assert!(!t.session.learning);
    t.context(&x, true);
    assert!(t.session.learning);
    // a field started, and the text after the cursor
    for c in [Context { started: true, ..hello }, Context { after: Some(u16s("好")), ..x }] {
        t.context(&c, true);
        assert_eq!(t.session.last(), told(&c));
    }
}

#[test]
fn keys_that_turn_the_page_or_tap_the_input_are_the_sessions_while_typing() {
    let mut t = Typist::new();
    t.typed("ab");
    for (event, arg, action) in [
        (event::PAGE_DOWN, 0, Action::NextPage),
        (event::PAGE_UP, 0, Action::PreviousPage),
        (event::CURSOR, 1, Action::Cursor(1)),
    ] {
        t.event(event, arg);
        assert_eq!(t.session.last(), said(&action));
    }
}

#[test]
fn a_pick_or_a_long_press_is_of_its_place_among_all() {
    let mut t = Typist::new();
    t.typed("ab");
    for (event, at, action) in [
        (event::FORGET, 1, Action::Forget(1)),
        (event::PIN, 1, Action::Pin(1)),
        (event::UNPIN, 0, Action::Unpin(0)),
        (event::BLOCK, 2, Action::Block(2)),
        (event::DEMOTE, 1, Action::Demote { index: 1, on: true }),
        (event::UNDEMOTE, 3, Action::Demote { index: 3, on: false }),
    ] {
        let s = t.event(event, at);
        assert_eq!(t.session.last(), said(&action));
        assert!(s.handled && text(&s.preedit) == "ab");
    }
    assert_eq!(text(&t.event(event::PICK, 1).commit), "a!");
    assert_eq!(t.session.last(), said(&Action::Pick(1)));
}

// the session read on since the host fetched its list
#[test]
fn the_word_shown_is_the_one_taken_where_it_is_now_or_none_is() {
    let typed = || {
        let mut t = Typist::new();
        t.typed("ab");
        t
    };
    let shown = |t: &str| Action::Shown(u16s(t));
    let mut t = typed();
    assert_eq!(text(&t.carrying(event::PICK, 0, &shown("a!")).commit), "a!");
    assert_eq!(t.session.last(), said(&Action::Pick(1)));

    let mut t = typed();
    let s = t.carrying(event::PICK, 0, &shown("XY"));
    assert!(s.handled && s.commit.is_empty() && text(&s.preedit) == "ab");
    assert_eq!(t.session.last(), key('b'));

    let mut t = typed();
    t.carrying(event::BLOCK, 0, &shown("a!"));
    t.carrying(event::PIN, 1, &shown("XY"));
    assert_eq!(t.session.last(), said(&Action::Block(1)));
}

#[test]
fn backspace_and_a_reset_are_the_sessions_and_an_unknown_event_the_apps() {
    let mut t = Typist::new();
    t.typed("ab");
    assert_eq!(text(&t.event(event::BACKSPACE, 0).preedit), "a");
    t.event(event::RESET, 0);
    assert_eq!(t.session.last(), said(&Action::Reset));
    assert!(!t.event(event::BACKSPACE, 0).handled && !t.event(99, 0).handled);
}

// a key the app typed itself, as a password box's
#[test]
fn what_the_app_types_is_not_told_to_pinyin_but_puts_in_what_was_typed() {
    let mut t = Typist::new();
    assert!(!t.event(event::TYPED, 'c' as i32).handled);
    assert!(t.session.told.is_empty());
    t.typed("ab");
    let s = t.event(event::TYPED, 'c' as i32);
    assert_eq!((text(&s.commit).as_str(), s.handled), ("ab", false));
    assert!(s.preedit.is_empty() && listed(&s).is_empty());
}

#[test]
fn a_key_that_looks_up_by_parts_where_no_parts_are_read_is_put_in_as_the_u_it_shows() {
    let mut t = Typist::new();
    t.typed("ab");
    let s = t.event(event::CHAR, CHAIZI_U.0);
    assert_eq!((text(&s.commit).as_str(), s.handled), ("ABU", true));
    // the mark inside the input is no key of a screen: it ends what is typed, and English never types it
    let mut t = Typist::new();
    t.typed("ab");
    assert_eq!(text(&t.event(event::CHAR, CHAIZI as i32).commit), "AB");
    let mut t = Typist::over(false, Told { english: true, ..Told::default() });
    assert!(!t.event(event::CHAR, CHAIZI as i32).handled);
    assert_eq!(t.session.told, [said(&Action::Reset)]);
}

#[test]
fn a_capital_under_caps_lock_is_the_apps_only_at_the_start_and_never_in_english() {
    let capital = Action::Key { char: 'A' as u16, glided: false, at: 0.0, touch: None, caps_lock: true };
    let told = |t: &mut Typist| {
        t.session.told.clear();
        t.carrying(event::CHAR, 'A' as i32, &capital);
        t.session.told.iter().any(|a| a.starts_with("Key"))
    };
    assert!(!told(&mut Typist::new()));
    let mut typing = Typist::new();
    typing.typed("ab");
    assert!(told(&mut typing));
    assert!(told(&mut Typist::over(false, Told { english: true, ..Told::default() })));
}

#[test]
fn what_is_written_on_the_keys_is_kept_as_the_input_ends_but_not_as_it_is_dropped() {
    for (reset, commit) in [(0, "ink"), (event::RESET_DROP, "")] {
        let mut t = Typist::over(false, Told { inked: true, ..Told::default() });
        assert_eq!(text(&t.event(event::RESET, reset).commit), commit);
    }
}

// Home, End and the arrows of the keys and of the keypad
#[test]
fn the_hardware_arrows_step_through_what_is_typed_and_do_nothing_where_there_is_nowhere_to_go() {
    let rows = [
        (0xff50, i32::MIN),
        (0xff95, i32::MIN),
        (0xff51, -1),
        (0xff96, -1),
        (0xff53, 1),
        (0xff98, 1),
        (0xff57, i32::MAX),
        (0xff9c, i32::MAX),
    ];
    for (key, step) in rows {
        let mut t = Typist::new();
        t.typed("ab");
        assert!(t.event(event::OTHER, key).handled);
        assert_eq!(t.session.last(), said(&Action::Step(step)), "{key:x}");
        let mut t = Typist::new();
        t.typed("a");
        let s = t.event(event::OTHER, key);
        assert!(s.handled && text(&s.preedit) == "a", "never the app's while typing: {key:x}");
    }
    let mut english = Typist::over(false, Told { english: true, ..Told::default() });
    english.typed("ab");
    assert_eq!(text(&english.event(event::OTHER, 0xff51).commit), "ab", "English ends its word, the app steps");
}

#[test]
fn a_nine_keys_letter_is_a_letter_there_alone_and_a_word_remembered_takes_nothing_else() {
    let mut t = Typist::nine();
    t.event(event::CHAR, letter_key('b' as u16, true));
    assert_eq!(t.session.last(), said(&Action::Letter { letter: 'b' as u16, again: true, glided: false }));
    let mut t = Typist::new();
    t.event(event::CHAR, letter_key('b' as u16, true));
    assert!(!t.session.last().starts_with("Letter"));

    let mut t = Typist::new();
    t.typed("ab");
    let s = t.carrying(event::CHAR, REMEMBER, &Action::Pick(0));
    assert!(s.handled && s.commit.is_empty() && text(&s.preedit) == "ab");
}
