use super::*;
use std::path::PathBuf;
use std::time::Duration;
use youmo_pack::testing::{scratch, stored_zip};

const NOW: u64 = 1_000;

fn typist(name: &str) -> Typist {
    let p = scratch(name).join("text.youmopack");
    let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../parity/fixture.data");
    let data = std::fs::read(fixture).unwrap();
    std::fs::write(&p, stored_zip(&[("manifest.json", b"{}"), ("engine/pinyin.data", &data)])).unwrap();
    let t = Typist::open(&p, None, 8 * 3_600_000, Duration::ZERO).unwrap();
    t.set_options("LOW", &[("PageSize".into(), "5".into())]).unwrap();
    t
}

// a desk and the connections talking to it
struct Room {
    desk: Desk,
    seq: u64,
    time: i64,
}

impl Room {
    fn new(name: &str) -> Room {
        let desk = Desk::new(typist(name), "0.8.0", false, Shortcuts::Shift).unwrap();
        let mut room = Room { desk, seq: 0, time: 0 };
        room.hello(1, 11);
        room
    }

    fn hello(&mut self, connection: u32, client: u64) {
        let request = Request::Hello { proto: PROTO, client, version: String::new() };
        assert!(matches!(self.say(connection, request), Some(Answer::Welcome { .. })));
    }

    fn say(&mut self, connection: u32, request: Request) -> Option<Answer> {
        self.seq += 1;
        self.desk.hear(connection, &Envelope { seq: self.seq, expires_ms: NOW, request }, NOW)
    }

    fn shown(&mut self, connection: u32, request: Request) -> Shown {
        match self.say(connection, request) {
            Some(Answer::Shown(s)) => s,
            other => panic!("{other:?}"),
        }
    }

    // as a text service has it: asked first, then given or told
    fn press(&mut self, context: u32, sym: i32, states: i32, up: bool) -> Shown {
        self.time += 20;
        let key = Key { sym, states, up, repeat: false, time_ms: self.time };
        match self.say(1, Request::WouldTake { context, key }) {
            Some(Answer::Would(true)) => self.shown(1, Request::Key { context, key }),
            Some(Answer::Would(false)) => {
                assert_eq!(self.say(1, Request::Seen { context, key }), None);
                Shown { chinese: self.desk.chinese(), ..Shown::default() }
            }
            other => panic!("{other:?}"),
        }
    }

    fn tap(&mut self, context: u32, sym: i32) -> Shown {
        let down = self.press(context, sym, 0, false);
        self.press(context, sym, 0, true);
        down
    }

    fn typed(&mut self, context: u32, keys: &str) -> Shown {
        keys.chars().map(|c| self.tap(context, c as i32)).last().unwrap()
    }

    fn shift(&mut self, context: u32) -> Shown {
        self.press(context, SHIFTS[0], 0, false);
        self.press(context, SHIFTS[0], KeyStates::SHIFT, true)
    }
}

fn panel(s: &Shown) -> Shown {
    Shown { taken: false, commit: String::new(), cursor_back: 0, chinese: false, ..s.clone() }
}

// Android's order over the same keys, never asked what it would take
struct Android {
    typist: Typist,
    keys: HardwareKeys,
    switching: Switching,
    methods: Vec<String>,
}

impl Android {
    fn new(name: &str) -> Android {
        let mut typist = typist(name);
        typist.hardware_paging(true).unwrap();
        typist.set_word_hints(false);
        typist.field("", true, LEARNS).unwrap();
        let keys = HardwareKeys::default();
        let mut switching = keys.switching();
        let methods = vec![im::PINYIN.to_owned(), im::ENGLISH.to_owned()];
        switching.input_method_changed(im::PINYIN, im::PINYIN, &methods);
        Android { typist, keys, switching, methods }
    }

    fn press(&mut self, which: shortcuts::Key, key: &Key) -> Shown {
        let held = |s: i32| key.states & s != 0;
        let decision = if key.up {
            self.keys.up(which, key.time_ms, true)
        } else {
            let (ctrl, shift, others) = (held(KeyStates::CTRL), held(KeyStates::SHIFT), held(KeyStates::ALT));
            let press = Press { key: which, ctrl, shift, others, repeat: key.repeat, time_ms: key.time_ms };
            self.keys.down(press, true)
        };
        let mut commit = String::new();
        if let Some(to) = decision
            .action
            .and_then(|a| self.switching.switch(a, self.typist.method(), &self.methods))
            .map(str::to_owned)
        {
            commit = self.typist.set_method(&to, LEARNS).unwrap().unwrap_or_default().commit;
            self.switching.input_method_changed(&to, &to, &self.methods);
            self.typist.field("", false, LEARNS).unwrap();
        }
        let mut out = if decision.consumed {
            Shown { taken: true, ..panel(&shown(self.typist.shown_now(), false)) }
        } else {
            let (reply, taken) = self.typist.hardware_key(key.sym, key.states, key.up, LEARNS).unwrap();
            shown(reply, taken)
        };
        out.commit.insert_str(0, &commit);
        out.chinese = self.typist.method() != im::ENGLISH;
        typed_after(out, key)
    }
}

// Every key asked about, then given or told by the answer: the answer is yes exactly where the key is taken, commits,
// switches, or changes what is shown; asking changes nothing; and the whole is as Android has the same keys.
struct Walk {
    room: Room,
    android: Android,
    before: Shown,
    taken: usize,
    left: usize,
}

impl Walk {
    fn new(name: &str) -> Walk {
        let mut room = Room::new(&format!("{name}-desk"));
        room.desk.which = Shortcuts::All;
        Walk { room, android: Android::new(&format!("{name}-android")), before: Shown::default(), taken: 0, left: 0 }
    }

    fn step(&mut self, which: shortcuts::Key, key: Key) {
        let ask = || Request::WouldTake { context: 7, key };
        let would = self.room.say(1, ask());
        assert_eq!(self.room.say(1, ask()), would, "asked again, the same answer");
        let Some(Answer::Would(would)) = would else { panic!("{would:?}") };
        let was_chinese = self.room.desk.chinese();
        let android = self.android.press(which, &key);
        let changes = android.taken
            || !android.commit.is_empty()
            || android.chinese != was_chinese
            || panel(&android) != panel(&self.before);
        // quick input and Unicode input decide on every press as it comes: yes is safe, no would lose one
        let temporary = !self.before.aux.is_empty() && !key.up;
        assert_eq!(would, changes || temporary, "{key:?}\nbefore {:?}\nafter {android:?}", self.before);
        if would {
            assert_eq!(self.room.shown(1, Request::Key { context: 7, key }), android, "{key:?}");
            self.taken += 1;
        } else {
            // told again, as a program that asks twice has it
            for _ in 0..2 {
                assert_eq!(self.room.say(1, Request::Seen { context: 7, key }), None);
            }
            self.left += 1;
        }
        self.before = android;
    }
}

fn others() -> Vec<i32> {
    let keys = [
        KeySyms::SPACE,
        KeySyms::BACKSPACE,
        KeySyms::RETURN,
        KeySyms::ESCAPE,
        KeySyms::TAB,
        KeySyms::LEFT,
        KeySyms::RIGHT,
        KeySyms::PAGE_DOWN,
        KeySyms::PAGE_UP,
        KeySyms::DELETE,
        KeySyms::KP_0 + 1,
        KeySyms::KP_ENTER,
        0xff52,
        0xff54,
        0xff57,
        0xffbe,
    ];
    "nihaoshi3nihao shi=-2zhong,ni*ZHong.3.5xian'an;w0/[]\"v`".chars().map(|c| c as i32).chain(keys).collect()
}

#[test]
fn it_would_take_what_it_takes_as_androids_hardware_keys_go() {
    let script = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../parity/keys/hardware-keys-in.txt");
    let script = std::fs::read_to_string(script).unwrap();
    let mut walk = Walk::new("script");
    let mut others = others().into_iter().cycle();
    let (mut now, mut last, mut steps) = (0, 0, 0);
    for line in script.lines() {
        let f: Vec<&str> = line.split(' ').collect();
        if !matches!(f[0], "down" | "up") {
            continue;
        }
        let n = |i: usize| f[i].parse::<i64>().unwrap();
        let up = f[0] == "up";
        let (which, sym) = match f[1] {
            "SHIFT" => (shortcuts::Key::Shift, SHIFTS[0]),
            "CTRL" => (shortcuts::Key::Ctrl, CTRLS[0]),
            "SPACE" => (shortcuts::Key::Space, KeySyms::SPACE),
            // one key's down, its repeats and its up are the same key
            _ => {
                if !up && f[5] == "0" {
                    last = others.next().unwrap();
                }
                let which = if last == KeySyms::SPACE { shortcuts::Key::Space } else { shortcuts::Key::Other };
                (which, last)
            }
        };
        now += n(f.len() - 1);
        let state = |i: usize, s: i32| if !up && f[i] == "1" { s } else { 0 };
        let states = state(2, KeyStates::CTRL) | state(3, KeyStates::SHIFT) | state(4, KeyStates::ALT);
        walk.step(which, Key { sym, states, up, repeat: !up && f[5] == "1", time_ms: now });
        steps += 1;
    }
    assert!(steps > 8_000 && walk.taken > 500 && walk.left > 2_000, "{steps} {} {}", walk.taken, walk.left);
}

// the script's keys are mostly shortcuts; typing proper, in no order
#[test]
fn it_would_take_what_it_takes_whatever_is_typed() {
    let mut walk = Walk::new("typing");
    let others = others();
    let (mut random, mut now) = (0x2545_f491_u32, 0);
    let mut next = move |below: usize| {
        random ^= random << 13;
        random ^= random >> 17;
        random ^= random << 5;
        random as usize % below
    };
    for _ in 0..6_000 {
        let sym = if next(3) == 0 { others[next(others.len())] } else { "nihaosgue".as_bytes()[next(9)].into() };
        let states = match next(40) {
            0 => KeyStates::CTRL,
            1 => KeyStates::ALT,
            2 | 3 => KeyStates::SHIFT,
            4 => KeyStates::CTRL | KeyStates::SHIFT,
            5 => KeyStates::SUPER,
            _ => 0,
        };
        let which = if sym == KeySyms::SPACE { shortcuts::Key::Space } else { shortcuts::Key::Other };
        for up in [false, true] {
            now += 30;
            walk.step(which, Key { sym, states, up, repeat: false, time_ms: now });
        }
        if next(150) == 0 {
            for (up, states) in [(false, 0), (true, KeyStates::SHIFT)] {
                now += 30;
                walk.step(shortcuts::Key::Shift, Key { sym: SHIFTS[0], states, up, repeat: false, time_ms: now });
            }
        }
    }
    assert!(walk.taken > 2_000 && walk.left > 2_000, "{} {}", walk.taken, walk.left);
}

#[test]
fn a_word_is_typed_picked_and_paged() {
    let mut r = Room::new("word");
    let s = r.typed(1, "nihao");
    let word = s.candidates[0].text.clone();
    assert_eq!((s.preedit.as_str(), word.chars().count()), ("ni hao", 2));
    assert!(s.candidates.len() <= 5 && s.candidates[1].label == "2");
    let s = r.tap(1, KeySyms::SPACE);
    assert_eq!((s.commit.as_str(), s.preedit.as_str(), s.taken), (word.as_str(), "", true));
    r.tap(1, KeySyms::ESCAPE);
    let first = r.typed(1, "shi");
    assert!(first.has_next);
    let next = r.tap(1, '=' as i32);
    assert!(next.has_previous && next.candidates != first.candidates);
    assert_eq!(r.tap(1, '-' as i32).candidates, first.candidates);
    assert_eq!(r.tap(1, '3' as i32).commit, first.candidates[2].text);
    r.tap(1, KeySyms::ESCAPE);
    let s = r.typed(1, "shi");
    let picked = r.shown(1, Request::Pick { context: 1, index: 1, text: s.candidates[1].text.clone() });
    assert_eq!(picked.commit, s.candidates[1].text);
}

#[test]
fn a_mark_that_stays_the_programs_goes_in_after_the_word_before_it() {
    let mut r = Room::new("mark");
    r.typed(1, "ni");
    let s = r.press(1, '*' as i32, 0, false);
    assert!(s.taken && s.commit.ends_with('*') && s.commit.chars().count() > 1, "{s:?}");
}

#[test]
fn shift_tapped_goes_to_english_and_back_and_the_letters_go_in() {
    let mut r = Room::new("shift");
    r.typed(1, "ni");
    let s = r.shift(1);
    assert_eq!((s.commit.as_str(), s.chinese, s.taken), ("ni", false, false));
    let s = r.typed(1, "hi");
    assert_eq!((s.taken, s.commit.as_str()), (false, ""));
    assert!(r.shift(1).chinese);
    assert_eq!(r.typed(1, "ni").preedit, "ni");
    // another key between: no tap, though the program had it
    r.tap(1, KeySyms::ESCAPE);
    r.press(1, SHIFTS[0], 0, false);
    r.tap(1, 0xffbe);
    assert!(r.press(1, SHIFTS[0], KeyStates::SHIFT, true).chinese);
}

#[test]
fn the_systems_own_shortcuts_are_left_to_it() {
    let mut r = Room::new("system");
    r.press(1, CTRLS[0], 0, false);
    let space = r.press(1, KeySyms::SPACE, KeyStates::CTRL, false);
    assert!(!space.taken && space.chinese);
    r.press(1, SHIFTS[0], KeyStates::CTRL, false);
    assert!(r.press(1, SHIFTS[0], KeyStates::CTRL | KeyStates::SHIFT, true).chinese);
}

#[test]
fn each_field_starts_clean_and_one_not_typed_in_cannot_disturb_it() {
    let mut r = Room::new("fields");
    r.hello(2, 22);
    r.typed(1, "ni");
    assert_eq!(r.typed(2, "hao").preedit, "hao", "another field of the same program");
    // another program's news of its own fields
    let other = r.shown(2, Request::Focus { context: None });
    assert_eq!(other.preedit, "");
    r.shown(2, Request::Reset { context: 2 });
    r.shown(2, Request::Pick { context: 2, index: 0, text: "好".into() });
    r.desk.gone(2);
    assert_eq!(r.typed(2, "n").preedit, "hao n");
    r.shown(1, Request::Reset { context: 2 });
    assert_eq!(r.typed(2, "n").preedit, "n");
    r.shown(1, Request::Focus { context: None });
    assert_eq!(r.typed(2, "h").preedit, "h");
}

#[test]
fn a_key_too_late_or_heard_before_is_not_typed() {
    let mut r = Room::new("late");
    r.typed(1, "ni");
    let key = Request::Key { context: 1, key: Key { sym: 'h' as i32, ..Key::default() } };
    let late = Envelope { seq: 1_000, expires_ms: NOW - 1, request: key.clone() };
    assert_eq!(r.desk.hear(1, &late, NOW), None);
    let again = Envelope { seq: r.seq, expires_ms: NOW, request: key.clone() };
    assert_eq!(r.desk.hear(1, &again, NOW), None);
    assert_eq!(r.desk.hear(9, &Envelope { seq: 5_000, ..again }, NOW), None, "no greeting");
    assert_eq!(r.typed(1, "a").preedit, "ni a");
}

#[test]
fn a_client_back_after_a_break_starts_clean_and_its_old_connection_is_heard_no_more() {
    let mut r = Room::new("back");
    r.typed(1, "ni");
    r.hello(3, 11);
    let key = Key { sym: 'a' as i32, ..Key::default() };
    let old = r.seq + 1;
    assert_eq!(
        r.desk.hear(1, &Envelope { seq: old, expires_ms: NOW, request: Request::Key { context: 1, key } }, NOW),
        None
    );
    r.desk.gone(1);
    assert_eq!(r.shown(3, Request::Key { context: 1, key }).preedit, "a");
}

#[test]
fn a_caller_of_a_version_not_spoken_is_told_so() {
    let mut r = Room::new("version");
    let hello = Request::Hello { proto: PROTO + 1, client: 5, version: String::new() };
    assert_eq!(r.say(4, hello), Some(Answer::Refused { proto: PROTO }));
    assert_eq!(r.say(4, Request::Focus { context: None }), None);
}
