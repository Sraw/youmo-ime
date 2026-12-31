use super::*;
use std::path::{Path, PathBuf};
use std::time::Duration;
use youmo_engine::learn::testing::{firsts_in, record_of_073};
use youmo_pack::testing::{scratch, stored_zip};
use youmo_wire::message::Card;

const NOW: u64 = 1_000;

const CODED: [&str; 7] = [
    "engine/english.data",
    "engine/stroke.data",
    "engine/table/wbx.data",
    "engine/table/wbpy.data",
    "engine/table/cj.data",
    "engine/table/erbi.data",
    "engine/table/zrm.data",
];

pub(crate) fn typist(name: &str) -> Typist {
    let t = opened(&scratch(name));
    t.set_options("HIGH", &[("PageSize".into(), "5".into())]).unwrap();
    t
}

fn opened(dir: &Path) -> Typist {
    let p = dir.join("text.youmopack");
    let parity = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../parity");
    let mut files = vec![("manifest.json", b"{}".to_vec())];
    files.push(("engine/pinyin.data", std::fs::read(parity.join("fixture.data")).unwrap()));
    if dir.to_string_lossy().contains("by-name") {
        let names = parity.join("../../../app/src/main/host-assets/pkgdata/unicode/charselectdata");
        files.push(("unicode/charselectdata", std::fs::read(names).unwrap()));
    }
    // a pack with no 仓颉, whose keys then fail
    let lacks = dir.to_string_lossy().contains("lacking");
    for name in CODED.into_iter().filter(|n| !lacks || !n.contains("cj")) {
        files.push((name, std::fs::read(parity.join("engine/files").join(name)).unwrap()));
    }
    let files: Vec<(&str, &[u8])> = files.iter().map(|(n, b)| (*n, b.as_slice())).collect();
    std::fs::write(&p, stored_zip(&files)).unwrap();
    Typist::open(&p, Some(&dir.join("user")), 8 * 3_600_000, Duration::ZERO).unwrap()
}

fn settings(json: &str) -> Settings {
    Settings::read(json.as_bytes()).unwrap()
}

fn told(context: u32, secret: bool, private: bool) -> Request {
    Request::Focus { context: Some(context), field: Kind { secret, private, ..Kind::default() } }
}

// a desk and the connections talking to it
struct Room {
    desk: Desk,
    seq: u64,
    time: i64,
    // the connection whose program the user is in; None: any may be
    front: Option<u32>,
    // that of a program in a sandbox
    sandboxed: Option<u32>,
    // what connection 1 has on show
    page: u32,
    // the text service cannot show the candidates: [Key::unseen]
    unseen: bool,
}

impl Room {
    fn new(name: &str) -> Room {
        let mut desk = Desk::new(typist(name), "0.8.0", false, Shortcuts::Shift).unwrap();
        // next words and English's words on, as on a phone, for the tests of them
        let phones = r#"{"PageSize": 5, "Prediction": true, "EnglishSuggest": true}"#;
        assert!(desk.set(settings(phones)).unwrap().is_empty());
        let mut room = Room { desk, seq: 0, time: 0, front: None, sandboxed: None, page: 0, unseen: false };
        room.hello(1, 11);
        room
    }

    // the mode it is greeted with
    fn hello(&mut self, connection: u32, client: u64) -> bool {
        let request = Request::Hello { proto: PROTO, client, version: String::new() };
        let chinese = match self.say(connection, request) {
            Some(Answer::Welcome { proto: PROTO, version, chinese, notes: false }) if version == "0.8.0" => chinese,
            other => panic!("{other:?}"),
        };
        self.desk.told_program(connection, Program::Ordinary);
        chinese
    }

    fn say(&mut self, connection: u32, request: Request) -> Option<Answer> {
        self.seq += 1;
        let sandboxed = self.sandboxed == Some(connection);
        self.desk.hear(connection, sandboxed, &Envelope { seq: self.seq, expires_ms: NOW, request }, NOW, |c| {
            self.front.is_none_or(|f| f == c)
        })
    }

    fn shown(&mut self, connection: u32, request: Request) -> Shown {
        match self.say(connection, request) {
            Some(Answer::Shown(s)) => {
                if connection == 1 {
                    self.page = s.page;
                }
                s
            }
            other => panic!("{other:?}"),
        }
    }

    fn choose(&mut self, row: u32) -> Shown {
        self.shown(1, Request::Choose { context: 7, page: self.page, row })
    }

    // as a text service has it: asked first, then given or told
    fn press(&mut self, context: u32, sym: i32, states: i32, up: bool) -> Shown {
        self.time += 20;
        let key = Key { sym, states, up, repeat: false, time_ms: self.time, unseen: self.unseen, ..Key::default() };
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
    Shown {
        taken: false,
        commit: String::new(),
        cursor_back: 0,
        chinese: false,
        tip: String::new(),
        look: None,
        ..s.clone()
    }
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
        typist.set_desk_english(Some(false)).unwrap();
        typist.field("", None, false, true, false).unwrap();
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
            commit = self.typist.set_method(&to, false).unwrap().unwrap_or_default().commit;
            self.switching.input_method_changed(&to, &to, &self.methods);
            self.typist.field("", None, false, false, false).unwrap();
        }
        let mut out = if decision.consumed {
            Shown { taken: true, ..panel(&shown(self.typist.shown_now(), false)) }
        } else {
            let (reply, taken) = self.typist.hardware_key(key.sym, key.states, key.up, false).unwrap();
            shown(reply, taken)
        };
        out.commit.insert_str(0, &commit);
        out.chinese = self.typist.method() != im::ENGLISH;
        out
    }
}

// Every key asked about, then given or told by the answer: the answer is yes exactly where the key is taken, commits,
// switches, or changes what is shown; asking changes nothing; and the whole is as Android has the same keys.
struct Walk {
    room: Room,
    android: Android,
    before: Shown,
    // quick input was left: a code may still be typed with nothing of it shown, which the next key may end unseen
    left: bool,
    taken: usize,
    passed: usize,
}

impl Walk {
    fn new(name: &str) -> Walk {
        let mut room = Room::new(&format!("{name}-desk"));
        room.desk.which = Shortcuts::All;
        Walk {
            room,
            android: Android::new(&format!("{name}-android")),
            before: Shown::default(),
            left: false,
            taken: 0,
            passed: 0,
        }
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
        let temporary = |s: &Shown| !["", youmo_host::key_router::LOOKING_UP].contains(&s.aux.as_str());
        let open = temporary(&self.before) && !key.up;
        assert!(
            would == (changes || open) || would && self.left,
            "{key:?}: {would}\nbefore {:?}\nafter {android:?}",
            self.before
        );
        self.left = !would && self.left || temporary(&self.before) && panel(&android) == Shown::default();
        let android = if would { typed_after(android, &key) } else { android };
        if would {
            let mut shown = Shown { look: None, page: 0, ..self.room.shown(1, Request::Key { context: 7, key }) };
            if key.up || key.repeat {
                // a notice stays then
                shown.tip.clone_from(&android.tip);
            }
            assert_eq!(shown, android, "{key:?}");
            self.taken += 1;
        } else {
            // told again, as a program that asks twice has it
            for _ in 0..2 {
                assert_eq!(self.room.say(1, Request::Seen { context: 7, key }), None);
            }
            self.passed += 1;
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
        walk.step(which, Key { sym, states, up, repeat: !up && f[5] == "1", time_ms: now, ..Key::default() });
        steps += 1;
    }
    assert!(steps > 8_000 && walk.taken > 500 && walk.passed > 2_000, "{steps} {} {}", walk.taken, walk.passed);
}

// the script's keys are mostly shortcuts; typing proper, in no order
#[test]
fn it_would_take_what_it_takes_whatever_is_typed() {
    let mut walk = Walk::new("typing");
    let others = others();
    let (mut next, mut now) = (random(0), 0);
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
            walk.step(which, Key { sym, states, up, repeat: false, time_ms: now, ..Key::default() });
        }
        if next(150) == 0 {
            for (up, states) in [(false, 0), (true, KeyStates::SHIFT)] {
                now += 30;
                walk.step(
                    shortcuts::Key::Shift,
                    Key { sym: SHIFTS[0], states, up, repeat: false, time_ms: now, ..Key::default() },
                );
            }
        }
    }
    assert!(walk.taken > 2_000 && walk.passed > 2_000, "{} {}", walk.taken, walk.passed);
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
    let picked = r.shown(1, Request::Pick { context: 1, page: s.page, index: 1 });
    assert_eq!(picked.commit, s.candidates[1].text);
}

#[test]
fn warming_leaves_nothing_behind() {
    let mut room = Room::new("warm");
    room.desk.warm(Duration::from_secs(60)).unwrap();
    assert!(room.desk.rests());
    assert_eq!(room.typed(1, "ni").preedit, "ni");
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
    assert_eq!((s.taken, s.commit.as_str(), s.preedit.as_str()), (true, "", "hi"), "English's word");
    let s = r.shift(1);
    assert_eq!((s.commit.as_str(), s.chinese), ("hi", true));
    assert_eq!(r.typed(1, "ni").preedit, "ni");
    // another key between: no tap, though the program had it
    r.tap(1, KeySyms::ESCAPE);
    r.press(1, SHIFTS[0], 0, false);
    r.tap(1, 0xffbe);
    assert!(r.press(1, SHIFTS[0], KeyStates::SHIFT, true).chinese);
}

#[test]
fn the_mode_is_set_as_by_a_shift_and_only_by_the_program_in_front() {
    let mut r = Room::new("mode");
    let mode = |context, chinese| Request::Mode { context, chinese };
    r.typed(1, "ni");
    let s = r.shown(1, mode(Some(1), true));
    assert_eq!((s.commit.as_str(), s.preedit.as_str(), s.chinese), ("", "ni", true), "it is already");
    let s = r.shown(1, mode(Some(1), false));
    assert_eq!((s.commit.as_str(), s.preedit.as_str(), s.chinese), ("ni", "", false));
    assert!(r.shift(1).chinese);
    r.hello(2, 22);
    r.front = Some(1);
    r.typed(1, "ni");
    for context in [Some(4), None] {
        assert!(r.shown(2, mode(context, false)).chinese);
    }
    assert_eq!(r.typed(1, "h").preedit, "ni h");
    r.front = Some(2);
    assert!(!r.shown(2, mode(None, false)).chinese, "with no field in it");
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
    let other = r.shown(2, Request::Focus { context: None, field: Kind::default() });
    assert_eq!(other.preedit, "");
    r.shown(2, Request::Reset { context: 2 });
    r.shown(2, Request::Pick { context: 2, page: 0, index: 0 });
    r.desk.gone(2);
    assert_eq!(r.typed(2, "n").preedit, "hao n");
    r.shown(1, Request::Reset { context: 2 });
    assert_eq!(r.typed(2, "n").preedit, "n");
    r.shown(1, Request::Focus { context: None, field: Kind::default() });
    assert_eq!(r.typed(2, "h").preedit, "h");
}

#[test]
fn a_key_too_late_or_heard_before_is_not_typed() {
    let mut r = Room::new("late");
    r.typed(1, "ni");
    let key = Request::Key { context: 1, key: Key { sym: 'h' as i32, ..Key::default() } };
    let late = Envelope { seq: 1_000, expires_ms: NOW - 1, request: key.clone() };
    assert_eq!(r.desk.hear(1, false, &late, NOW, |_| true), None);
    let again = Envelope { seq: r.seq, expires_ms: NOW, request: key.clone() };
    assert_eq!(r.desk.hear(1, false, &again, NOW, |_| true), None);
    assert_eq!(r.desk.hear(9, false, &Envelope { seq: 5_000, ..again }, NOW, |_| true), None, "no greeting");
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
        r.desk.hear(
            1,
            false,
            &Envelope { seq: old, expires_ms: NOW, request: Request::Key { context: 1, key } },
            NOW,
            |_| true
        ),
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
    assert_eq!(r.say(4, Request::Focus { context: None, field: Kind::default() }), None);
}

#[test]
fn a_page_is_turned_in_every_list_and_picked_from() {
    let mut r = Room::new("turns");
    let turn = |r: &mut Room, next| r.shown(1, Request::Turn { context: 1, page: r.page, next });
    let lists: [fn(&mut Room) -> Shown; 4] = [
        |r| r.typed(1, "shi"),
        // quick input's pages and the marks' have other keys than an input method's, or none
        |r| {
            r.press(1, '|' as i32, KeyStates::CTRL | KeyStates::SHIFT, false);
            r.typed(1, "a")
        },
        |r| r.press(1, '[' as i32, 0, false),
        |r| {
            r.shift(1);
            r.typed(1, "th")
        },
    ];
    for open in lists {
        let first = open(&mut r);
        assert!(first.has_next && !first.has_previous, "{first:?}");
        let next = turn(&mut r, true);
        assert!(next.taken && next.has_previous && next.commit.is_empty() && next.preedit == first.preedit, "{next:?}");
        assert_ne!(next.candidates, first.candidates);
        // a click on a page no more on show turns nothing
        assert_eq!(r.shown(1, Request::Turn { context: 1, page: first.page, next: true }).candidates, next.candidates);
        let back = turn(&mut r, false);
        assert_eq!((&back.candidates, back.has_previous), (&first.candidates, false));
        assert_eq!(turn(&mut r, false).candidates, first.candidates, "nothing before the first");
        let next = turn(&mut r, true);
        let word = next.candidates[0].text.clone();
        let picked = r.shown(1, Request::Pick { context: 1, page: next.page, index: 0 });
        assert!(picked.commit == word, "{picked:?}");
        r.tap(1, KeySyms::ESCAPE);
        r.shown(1, told(2, false, false));
    }
}

// every input method with its tables, the toggles each on and off, quick input and Unicode input opened and left over
// what is typed, the keypad, and settings changed in the middle, which makes the sessions anew
#[test]
fn it_would_take_what_it_takes_in_every_input_method() {
    let methods = typist("every-list").methods();
    assert!(methods.len() > 9, "{methods:?}");
    let schemes = ["Xiaohe", "MS"].map(|s| ("ShuangpinProfile".to_owned(), s.to_owned()));
    for (n, (method, toggled)) in
        methods.iter().flat_map(|m| [vec![], vec![0], vec![1], vec![2], vec![0, 1, 2]].map(|t| (m, t))).enumerate()
    {
        let mut walk = Walk::new(&format!("every-{n}"));
        let list = vec![method.to_owned(), im::ENGLISH.to_owned()];
        for t in [&mut walk.room.desk.typist, &mut walk.android.typist] {
            t.set_method(method, false).unwrap();
            t.field("", None, false, false, false).unwrap();
            let all = t.toggles().unwrap();
            for toggle in toggled.iter().filter_map(|&i| all.get(i)) {
                t.toggle(toggle.id).unwrap();
            }
        }
        (walk.room.desk.methods, walk.android.methods) = (list.clone(), list);
        let mut next = random(n as u32);
        let mut now = 0;
        for _ in 0..1_500 {
            let mark = |next: &mut dyn FnMut(usize) -> usize| {
                let marks = others();
                match next(3) {
                    0 => 0xffaa + next(16) as i32,
                    1 => [0xffbd, KeySyms::KP_ENTER, KeySyms::ESCAPE, KeySyms::BACKSPACE][next(4)],
                    _ => marks[next(marks.len())],
                }
            };
            let (sym, states) = match next(60) {
                0 | 1 => ([';', '`'][next(2)] as i32, KeyStates::SUPER),
                2 => ('u' as i32, KeyStates::CTRL | KeyStates::SHIFT),
                3 => (mark(&mut next), [KeyStates::CTRL, KeyStates::ALT, KeyStates::SUPER][next(3)]),
                4..=20 => (mark(&mut next), if next(8) == 0 { KeyStates::SHIFT } else { 0 }),
                _ => ((b'a' + next(26) as u8).into(), if next(20) == 0 { KeyStates::SHIFT } else { 0 }),
            };
            for up in [false, true] {
                now += 30;
                let which = if sym == KeySyms::SPACE { shortcuts::Key::Space } else { shortcuts::Key::Other };
                walk.step(which, Key { sym, states, up, repeat: false, time_ms: now, ..Key::default() });
            }
            if next(200) == 0 {
                let mut options = vec![("PageSize".to_owned(), "5".to_owned()), schemes[next(2)].clone()];
                let more = [
                    "Fuzzy/KEY_TWICE",
                    "Fuzzy/KEY_MISSED",
                    "Fuzzy/KEYS_SWAPPED",
                    "Wubi/Sentence",
                    "WubiPinyin/Sentence",
                    "AuxCodeDirect",
                ];
                options.extend(more.into_iter().filter(|_| next(2) == 0).map(|k| (k.to_owned(), "True".to_owned())));
                for t in [&walk.room.desk.typist, &walk.android.typist] {
                    t.set_options("HIGH", &options).unwrap();
                }
                walk.before = panel(&shown(walk.android.typist.shown_now(), false));
            }
        }
    }
}

// numbers below what is asked for, the same each run
fn random(seed: u32) -> impl FnMut(usize) -> usize {
    let mut random = 0x2545_f491_u32 ^ seed.wrapping_mul(0x9e37_79b9);
    move |below| {
        random ^= random << 13;
        random ^= random >> 17;
        random ^= random << 5;
        random as usize % below
    }
}

#[test]
fn a_code_stops_at_a_length_and_can_still_be_picked() {
    let mut r = Room::new("length");
    let long = r.typed(1, &"shi".repeat(200));
    assert!((CODE_MOST..CODE_MOST + 8).contains(&long.preedit.chars().count()), "{}", long.preedit.len());
    let more = r.press(1, 'a' as i32, 0, false);
    assert!(more.taken && more.preedit == long.preedit);
    let mark = r.press(1, ',' as i32, 0, false);
    assert!(mark.commit.ends_with('，') && mark.commit.chars().count() > 1 && mark.preedit.is_empty(), "{mark:?}");
    let long = r.typed(1, &"shi".repeat(200));
    assert!(r.tap(1, KeySyms::BACKSPACE).preedit.len() < long.preedit.len());
    assert!(!r.tap(1, KeySyms::SPACE).commit.is_empty() || r.desk.now().preedit != long.preedit);
}

#[test]
fn a_keypad_mark_goes_in_after_the_word_before_it() {
    let mut r = Room::new("keypad");
    r.typed(1, "ni");
    let s = r.press(1, 0xffab, 0, false);
    assert!(s.taken && s.commit.ends_with('+') && s.commit.chars().count() > 1, "{s:?}");
}

#[test]
fn a_program_behind_takes_no_field_from_the_one_in_front() {
    let mut r = Room::new("front");
    r.hello(2, 22);
    r.front = Some(1);
    r.typed(1, "ni");
    let key = Key { sym: 'x' as i32, ..Key::default() };
    assert_eq!(r.shown(2, Request::Focus { context: Some(9), field: Kind::default() }).preedit, "");
    assert_eq!(r.say(2, Request::WouldTake { context: 9, key }), Some(Answer::Would(false)));
    assert!(!r.shown(2, Request::Key { context: 9, key }).taken);
    for (up, states) in [(false, 0), (true, KeyStates::SHIFT)] {
        let key = Key { sym: SHIFTS[0], states, up, ..Key::default() };
        assert_eq!(r.say(2, Request::Seen { context: 9, key }), None);
    }
    assert_eq!(r.typed(1, "h").preedit, "ni h");
    r.front = Some(2);
    assert_eq!(r.typed(1, "a").preedit, "ni ha", "still its own");
    assert_eq!(r.shown(2, Request::Key { context: 9, key }).preedit, "x");
}

#[test]
fn a_sandboxed_program_types_only_while_the_user_is_in_it() {
    let mut r = Room::new("sandboxed");
    for c in [2, 3] {
        r.hello(c, 11 * u64::from(c));
    }
    r.sandboxed = Some(2);
    let key = |c: char| Key { sym: c as i32, ..Key::default() };
    let nothing = |r: &mut Room| {
        let focus = r.shown(2, Request::Focus { context: Some(9), field: Kind::default() });
        assert_eq!((focus.preedit.as_str(), focus.taken), ("", false));
        assert_eq!(r.say(2, Request::WouldTake { context: 9, key: key('n') }), Some(Answer::Would(false)));
        let typed = r.shown(2, Request::Key { context: 9, key: key('n') });
        assert!(!typed.taken && typed.candidates.is_empty() && typed.preedit.is_empty(), "{typed:?}");
        let mode = r.shown(2, Request::Mode { context: None, chinese: false });
        assert!(mode.chinese, "nor changes the mode");
    };
    // no program has a field, as on the desktop or in a game
    r.front = Some(9);
    nothing(&mut r);
    // one behind has
    assert_eq!(r.typed(1, "ni").preedit, "ni", "an ordinary program is heard as it was");
    nothing(&mut r);
    // the user goes to it, types, and goes on to a program that takes no text
    r.front = Some(2);
    r.shown(2, Request::Focus { context: Some(9), field: Kind::default() });
    let page = r.shown(2, Request::Key { context: 9, key: key('n') });
    assert!(page.taken && !page.candidates.is_empty(), "{page:?}");
    r.front = Some(9);
    nothing(&mut r);
    let pick = r.shown(2, Request::Pick { context: 9, page: page.page, index: 0 });
    assert_eq!(pick.commit, "");
    // back in it
    r.front = Some(2);
    assert!(r.shown(2, Request::Key { context: 9, key: key('i') }).preedit.ends_with('i'));
    // 「中」 clicked in the task bar, which is in front then, while this program still has the field
    r.front = Some(9);
    for chinese in [false, true] {
        let turned = r.shown(2, Request::Mode { context: Some(9), chinese });
        assert_eq!(turned.chinese, chinese);
    }
    r.shown(2, Request::Focus { context: None, field: Kind::default() });
    assert!(r.shown(2, Request::Mode { context: None, chinese: false }).chinese, "it holds no field now");
}

#[test]
fn a_secret_field_has_its_keys_itself_and_the_next_one_types_again() {
    let mut r = Room::new("secret");
    r.typed(1, "ni");
    let now = r.shown(1, told(1, true, false));
    assert!(now.preedit.is_empty() && !now.chinese, "what was typed is dropped as the field turns secret: {now:?}");
    assert_eq!(r.typed(1, "hao"), Shown::default());
    assert!(!r.shift(1).chinese);
    assert!(!r.press(1, '.' as i32, KeyStates::CTRL, false).taken);
    // a program that gives the key all the same
    let key = Key { sym: 'a' as i32, ..Key::default() };
    assert_eq!(r.shown(1, Request::Key { context: 1, key }), Shown::default());
    let next = r.shown(1, told(2, false, false));
    assert!(next.chinese, "Shift switched nothing there");
    assert_eq!(r.typed(2, "ni").preedit, "ni");
}

#[test]
fn only_a_field_told_to_be_like_any_other_teaches() {
    let mut r = Room::new("teaches");
    r.shown(1, told(9, false, false));
    r.shown(1, told(2, false, true));
    r.shown(1, told(4, false, false));
    // what Shift+Delete has to say where a word was picked in the field before
    let learned = |r: &mut Room, context: u32| {
        assert!(!r.typed(context, "ni ").commit.is_empty());
        r.shown(1, told(4, false, false));
        r.typed(4, "ni");
        let said = r.press(4, KeySyms::DELETE, KeyStates::SHIFT, false).tip;
        r.press(4, KeySyms::DELETE, KeyStates::SHIFT, true);
        said
    };
    assert_eq!(learned(&mut r, 1), "", "never told of");
    r.shown(1, told(2, false, true));
    assert_eq!(learned(&mut r, 2), "", "private");
    r.shown(1, told(3, false, false));
    assert_ne!(learned(&mut r, 3), "");
}

#[test]
fn shift_delete_forgets_the_highlighted_word_once_and_never_reaches_the_program() {
    let mut r = Room::new("forget");
    r.shown(1, told(1, false, false));
    let word = r.typed(1, "ni ").commit;
    r.typed(1, "ni");
    r.press(1, SHIFTS[0], 0, false);
    let done = r.press(1, KeySyms::DELETE, KeyStates::SHIFT, false);
    assert!(done.taken && done.preedit == "ni", "{done:?}");
    assert_eq!(done.tip, format!("已忘掉「{word}」学到的"));
    let held = Key { sym: KeySyms::DELETE, states: KeyStates::SHIFT, repeat: true, ..Key::default() };
    assert_eq!(r.say(1, Request::WouldTake { context: 1, key: held }), Some(Answer::Would(true)));
    assert_eq!(r.shown(1, Request::Key { context: 1, key: held }).tip, done.tip, "stays while held");
    let let_go = r.press(1, KeySyms::DELETE, KeyStates::SHIFT, true);
    assert!(let_go.taken && let_go.tip == done.tip, "{let_go:?}");
    assert!(r.press(1, SHIFTS[0], KeyStates::SHIFT, true).chinese, "no tap of Shift");
    // nothing learned of it any more: nothing is said, and the program does not cut
    let none = r.press(1, KeySyms::DELETE, KeyStates::SHIFT, false);
    assert!(none.taken && none.tip.is_empty() && none.preedit == "ni", "{none:?}");
    r.press(1, KeySyms::DELETE, KeyStates::SHIFT, true);
    r.tap(1, KeySyms::ESCAPE);
    assert!(!r.press(1, KeySyms::DELETE, KeyStates::SHIFT, false).taken, "nothing on show: the program's");
}

#[test]
fn settings_change_the_input_methods_and_shift() {
    let mut r = Room::new("methods");
    r.shown(1, told(1, false, false));
    let wrong = r.desk.set(settings(
        r#"{"input_methods": ["engine-wubi", "engine-stroke", "engine-none", "engine-pinyin", "keyboard-us"], "WubiVersion": "98"}"#,
    ));
    assert_eq!(wrong.unwrap().len(), 3);
    assert_eq!(r.desk.typist().method(), im::WUBI);
    assert!(!r.shift(1).chinese);
    assert!(r.shift(1).chinese);
    assert_eq!(r.desk.typist().method(), im::WUBI, "back to the one left");
    r.desk
        .set(settings(r#"{"input_methods": ["engine-shuangpin", "keyboard-us"], "ShuangpinProfile": "Xiaohe"}"#))
        .unwrap();
    assert_eq!(r.typed(1, "nihc").preedit, "ni hao");
    r.tap(1, KeySyms::ESCAPE);
    r.desk.set(settings(r#"{"hardware_switch_shortcuts": false}"#)).unwrap();
    assert_eq!(r.desk.typist().method(), im::PINYIN);
    assert!(r.shift(1).chinese);
    r.desk.set(settings(r#"{"input_methods": []}"#)).unwrap();
    assert!(!r.shift(1).chinese);
}

#[test]
fn a_phones_old_firsts_wait_for_the_users_own_settings() {
    let dir = scratch("desk-old-order");
    let user = dir.join("user");
    std::fs::create_dir_all(&user).unwrap();
    record_of_073(&user);
    // what the record has first after an engine that settings.json was read for as [read] has it
    let run = |read: Option<&str>| {
        let mut desk = Desk::new(opened(&dir), "0.8.0", false, Shortcuts::Shift).unwrap();
        desk.typist().user_words(youmo_typist::typist::WordKind::Learned).unwrap();
        desk.set(read.map(settings).unwrap_or_default()).unwrap();
        desk.close();
        firsts_in(&user)
    };
    let first = || Some("云".to_owned());
    assert_eq!(run(None), (first(), None, false), "settings.json does not read");
    assert_eq!(run(Some(r#"{"Wubi/OrderPolicy": "Freq"}"#)), (None, first(), true));
}

#[test]
fn another_engine_types_on_for_the_same_programs() {
    let mut r = Room::new("reopen");
    r.shown(1, told(1, false, false));
    r.desk.set(settings(r#"{"input_methods": ["engine-pinyin", "engine-wubi", "keyboard-us"]}"#)).unwrap();
    r.shift(1);
    r.typed(1, "a");
    r.desk.reopen(|| Ok(typist("reopen-next"))).unwrap();
    assert!(!r.desk.chinese() && r.desk.rests());
    assert!(r.shift(1).chinese);
    assert_eq!(r.typed(1, "ni").preedit, "ni");
    assert!(r.desk.reopen(|| Err("none".into())).is_err());
    assert!(!r.press(1, 'a' as i32, 0, false).taken, "with no engine the key is the program's");
    r.desk.reopen(|| Ok(typist("reopen-last"))).unwrap();
    assert_eq!(r.typed(1, "ni").preedit, "ni");
}

#[test]
fn quick_input_and_full_width_have_keys_of_their_own() {
    let mut r = Room::new("opens");
    let both = KeyStates::CTRL | KeyStates::SHIFT;
    let open = r.press(1, '|' as i32, both, false);
    assert!(open.taken && open.aux.contains("快速输入"), "{open:?}");
    r.tap(1, KeySyms::ESCAPE);
    let wide = r.press(1, KeySyms::SPACE, KeyStates::SHIFT, false);
    assert!(wide.taken && wide.tip == "全角" && wide.commit.is_empty(), "{wide:?}");
    assert_eq!(r.typed(1, "1").commit, "１");
    assert_eq!(r.press(1, KeySyms::SPACE, KeyStates::SHIFT, false).tip, "半角");
    assert!(!r.press(1, '1' as i32, 0, false).taken);
    r.typed(1, "ni");
    assert_eq!(r.press(1, KeySyms::SPACE, KeyStates::SHIFT, false).tip, "", "what is typed goes in");
}

#[test]
fn ctrl_shift_quote_goes_to_the_users_next_input_method_and_says_which() {
    let mut r = Room::new("next");
    r.desk
        .set(settings(r#"{"input_methods": ["engine-pinyin", "engine-wubi", "keyboard-us"], "Prediction": true}"#))
        .unwrap();
    let both = KeyStates::CTRL | KeyStates::SHIFT;
    r.typed(1, "ni");
    let next = r.press(1, '"' as i32, both, false);
    assert!(next.taken && next.tip == "五笔" && next.commit == "ni", "what is typed goes in: {next:?}");
    assert_eq!(r.desk.typist.method(), "engine-wubi");
    assert_eq!(r.press(1, '\'' as i32, both, false).tip, "英文", "{:?}", r.desk.typist.method());
    assert_eq!(r.press(1, '\'' as i32, both, false).tip, "拼音", "round to the first");
    // the system's Ctrl+Shift stays the system's, and a ' alone types
    assert!(!r.press(1, '\'' as i32, KeyStates::CTRL, false).taken || r.desk.typist.method() == "engine-pinyin");
    assert_eq!(r.desk.typist.method(), "engine-pinyin");
    // as the keys come: Ctrl, Shift, the key, and their releases, which are no tap of Shift
    let (ctrl, shift) = (crate::CTRLS[0], SHIFTS[0]);
    r.press(1, ctrl, 0, false);
    r.press(1, shift, KeyStates::CTRL, false);
    assert_eq!(r.press(1, '"' as i32, both, false).tip, "五笔");
    r.press(1, '"' as i32, both, true);
    r.press(1, shift, both, true);
    r.press(1, ctrl, KeyStates::CTRL, true);
    assert_eq!(r.desk.typist.method(), "engine-wubi");
}

#[test]
fn the_shortcuts_are_where_the_user_set_them() {
    let mut r = Room::new("shortcuts-set");
    let set = r#"{"input_methods": ["engine-pinyin", "engine-wubi"], "desk_shortcuts": "next=Ctrl+Alt+78;marks=Ctrl+Shift+190"}"#;
    assert!(r.desk.set(settings(set)).unwrap().is_empty());
    let (both, ctrl_alt) = (KeyStates::CTRL | KeyStates::SHIFT, KeyStates::CTRL | KeyStates::ALT);
    // Ctrl+Shift+' is the program's now, and the key set is the shortcut, on any layout
    assert!(!r.press(1, '"' as i32, both, false).taken);
    assert_eq!(r.desk.typist.method(), "engine-pinyin");
    let next = r.press(1, 'n' as i32, ctrl_alt, false);
    assert!(next.taken && next.tip == "五笔", "{next:?}");
    // Ctrl+. no longer turns the marks, Ctrl+Shift+. does
    r.press(1, 'n' as i32, ctrl_alt, false);
    let before = r.desk.typist.toggles().unwrap().into_iter().find(|t| t.name == "punctuation").unwrap().on;
    assert!(!r.press(1, '.' as i32, KeyStates::CTRL, false).taken);
    assert!(r.press(1, '>' as i32, both, false).taken);
    let after = r.desk.typist.toggles().unwrap().into_iter().find(|t| t.name == "punctuation").unwrap().on;
    assert_ne!(before, after);
}

#[test]
fn another_level_waits_for_the_word_being_typed() {
    let mut r = Room::new("level");
    r.typed(1, "ni");
    r.desk.set_level("MEDIUM").unwrap();
    r.desk.settle().unwrap();
    assert!(r.desk.level_waits);
    assert_eq!(r.typed(1, "hao").preedit, "ni hao");
    r.desk.settle().unwrap();
    assert_eq!(r.typed(1, " ").commit.chars().count(), 2, "both syllables");
    r.desk.settle().unwrap();
    assert!(!r.desk.level_waits);
    r.desk.set_level("HIGH").unwrap();
    assert!(!r.desk.level_waits, "at once with nothing typed");
    assert!(r.desk.set_level("OTHER").is_err());
    r.desk.set_level("HIGH").unwrap();
    r.shown(1, told(1, false, false));
    let offered = r.typed(1, "ni hao ni hao ");
    let text = offered.candidates[0].text.clone();
    r.desk.set_level("MEDIUM").unwrap();
    assert_eq!(r.shown(1, Request::Pick { context: 1, page: offered.page, index: 0 }).commit, text);
    r.typed(1, ",");
    r.desk.settle().unwrap();
    assert!(!r.desk.level_waits, "a mark ends the predictions");
}

#[test]
fn the_mode_turned_in_a_secret_field_changes_nothing_anywhere() {
    let mut r = Room::new("secret-mode");
    r.shown(1, told(1, true, false));
    // the text service names no field there, and one that does is no different
    for (context, chinese) in [(None, true), (Some(1), true), (None, false), (Some(1), false)] {
        assert!(!r.shown(1, Request::Mode { context, chinese }).chinese);
        assert_eq!(r.desk.typist().method(), im::PINYIN, "{context:?} {chinese}");
    }
    assert!(r.shown(1, told(2, false, false)).chinese);
}

#[test]
fn a_program_the_user_is_not_in_teaches_nothing() {
    let mut r = Room::new("behind");
    let word = |r: &mut Room, front: u32| {
        r.front = Some(front);
        r.shown(1, told(1, false, false));
        assert!(!r.typed(1, "ni ").commit.is_empty(), "with no field held any program may type");
        r.shown(1, Request::Focus { context: None, field: Kind::default() });
        r.front = Some(1);
    };
    let said = |r: &mut Room| {
        r.shown(1, told(1, false, false));
        r.typed(1, "ni");
        let tip = r.press(1, KeySyms::DELETE, KeyStates::SHIFT, false).tip;
        r.press(1, KeySyms::DELETE, KeyStates::SHIFT, true);
        r.shown(1, Request::Focus { context: None, field: Kind::default() });
        tip
    };
    word(&mut r, 2);
    assert_eq!(said(&mut r), "");
    word(&mut r, 1);
    assert_ne!(said(&mut r), "");
}

#[test]
fn a_shortcut_held_is_one_press_and_goes_no_further() {
    let mut r = Room::new("repeats");
    r.shown(1, told(1, false, false));
    let both = KeyStates::CTRL | KeyStates::SHIFT;
    for (sym, states) in [(KeySyms::SPACE, KeyStates::SHIFT), ('|' as i32, both)] {
        let first = r.press(1, sym, states, false);
        assert!(first.taken, "{first:?}");
        // Shift let go before the key is, whose character is then another
        let later = if sym == KeySyms::SPACE { (sym, 0) } else { ('\\' as i32, KeyStates::CTRL) };
        for (sym, states) in [(sym, states), (sym, states), later] {
            let key = Key { sym, states, repeat: true, ..Key::default() };
            assert_eq!(r.say(1, Request::WouldTake { context: 1, key }), Some(Answer::Would(true)));
            assert_eq!(r.shown(1, Request::Key { context: 1, key }), first, "as it was");
        }
        assert!(r.press(1, later.0, later.1, true).taken, "its release too");
        r.tap(1, KeySyms::ESCAPE);
    }
    // pressed again with its release lost
    r.press(1, KeySyms::SPACE, KeyStates::SHIFT, false);
    assert!(!r.press(1, KeySyms::SPACE, 0, false).taken);
    let key = Key { sym: KeySyms::SPACE, repeat: true, ..Key::default() };
    assert_eq!(r.say(1, Request::WouldTake { context: 1, key }), Some(Answer::Would(false)));
    r.press(1, KeySyms::SPACE, 0, true);
    // one that was the program's stays so while it is held
    r.shift(1);
    assert!(!r.press(1, KeySyms::SPACE, KeyStates::SHIFT, false).taken);
    let key = Key { sym: KeySyms::SPACE, states: KeyStates::SHIFT, repeat: true, ..Key::default() };
    assert_eq!(r.say(1, Request::WouldTake { context: 1, key }), Some(Answer::Would(false)));
}

#[test]
fn only_candidates_a_digit_picks_have_numbers() {
    let mut r = Room::new("numbers");
    r.shown(1, told(1, false, false));
    let labels = |s: &Shown| s.candidates.iter().map(|c| c.label.clone()).collect::<Vec<_>>();
    assert_eq!(labels(&r.typed(1, "ni"))[..2], ["1", "2"]);
    r.typed(1, " hao ni ");
    let follow = r.typed(1, "hao ");
    assert!(!follow.candidates.is_empty() && labels(&follow).iter().all(String::is_empty), "{follow:?}");
    assert_eq!(r.typed(1, "1").commit, "1");
    let quick = r.press(1, '\\' as i32, KeyStates::CTRL | KeyStates::SHIFT, false);
    assert_eq!(labels(&quick), [""], "{quick:?}");
    let some = r.typed(1, "yawn");
    assert_eq!(labels(&some)[0], "1", "{some:?}");
    let picked = r.typed(1, "1");
    assert!(!picked.commit.is_empty() && picked.commit != "1", "{picked:?}");
    r.press(1, '\\' as i32, KeyStates::CTRL | KeyStates::SHIFT, false);
    assert_eq!(r.typed(1, "1").preedit, "1");
}

fn held(r: &mut Room, index: u32, text: &str) -> Card {
    let now = r.shown(1, told(7, false, false));
    assert_eq!(now.candidates[index as usize].text, text);
    r.shown(1, Request::Hold { context: 7, page: now.page, index }).card.map(|c| *c).unwrap()
}

fn row(c: &Card, text: &str) -> u32 {
    let found = c.rows.iter().find(|r| r.text == text).and_then(|r| r.id);
    found.unwrap_or_else(|| panic!("no {text} in {c:?}"))
}

#[test]
fn a_candidate_held_shows_its_card_and_a_row_acts() {
    let mut r = Room::new("desk-card");
    r.shown(1, told(7, false, false));
    let typed = r.typed(7, "nihao");
    let word = typed.candidates[0].text.clone();
    let card = held(&mut r, 0, &word);
    assert_eq!(card.title, word);
    // the report goes to the clipboard, which this has none of
    let why = r.choose(row(&card, "为什么排在这")).card.unwrap();
    assert!(!why.rows.is_empty() && why.rows.iter().all(|r| r.id.is_none()), "{why:?}");
    // Esc shuts the card alone
    let shut = r.tap(7, 0xff1b);
    assert_eq!((shut.taken, shut.card, &*shut.preedit), (true, None, &*typed.preedit));
    assert_eq!(shut.candidates, typed.candidates);
    let card = held(&mut r, 0, &word);
    let done = r.choose(row(&card, "固定首位"));
    assert_eq!((done.card, &*done.tip), (None, &*format!("已固定「{word}」")));
    assert!(row(&held(&mut r, 0, &word), "取消固定") > 0 || !word.is_empty());
    // a key shuts it, and is typed
    let more = r.typed(7, "a");
    assert!(more.card.is_none() && more.preedit.len() > typed.preedit.len());
}

#[test]
fn a_menu_alone_has_no_word_card_and_no_line_but_its_acts() {
    let mut r = Room::new("desk-menu-alone");
    r.desk.menus_alone();
    r.shown(1, told(7, false, false));
    let word = r.typed(7, "nihao").candidates[0].text.clone();
    let card = held(&mut r, 0, &word);
    assert_eq!((&*card.title, card.lines.len()), (&*word, 0));
    let rows: Vec<_> = card.rows.iter().map(|r| &*r.text).collect();
    assert_eq!(rows, ["屏蔽", "固定首位", "往后排", "为什么排在这"]);
}

#[test]
fn a_card_goes_with_the_list_as_the_mode_is_switched() {
    let mut r = Room::new("desk-card-mode");
    r.shown(1, told(7, false, false));
    let ways: [fn(&mut Room) -> Shown; 3] = [
        |r| r.shift(7),
        |r| r.shown(1, Request::Mode { context: Some(7), chinese: false }),
        |r| r.press(7, '\'' as i32, KeyStates::CTRL | KeyStates::SHIFT, false),
    ];
    for way in ways {
        let word = r.typed(7, "nihao").candidates[0].text.clone();
        held(&mut r, 0, &word);
        let after = way(&mut r);
        assert_eq!((after.card, after.commit.is_empty(), &*after.preedit), (None, false, ""));
        r.shown(1, Request::Mode { context: Some(7), chinese: true });
        r.shown(1, told(8, false, false));
        r.shown(1, told(7, false, false));
    }
}

#[test]
fn a_card_is_of_the_field_typed_in_and_of_what_is_still_shown() {
    let mut r = Room::new("desk-card-gone");
    r.shown(1, told(7, false, false));
    let word = r.typed(7, "ni").candidates[0].text.clone();
    let hold = |context, page, index| Request::Hold { context, page, index };
    let page = r.page;
    assert_eq!(r.shown(1, hold(8, page, 0)), Shown { chinese: true, ..Shown::default() });
    assert_eq!(r.shown(1, hold(7, page + 1, 0)).card, None);
    assert_eq!(r.shown(1, hold(7, page, u32::MAX)).card, None);
    let rows = held(&mut r, 0, &word).rows.len() as u32;
    // a row it has not changes nothing, and the one past all shuts it
    assert!(r.choose(rows + 9).card.is_some());
    assert_eq!(r.choose(u32::MAX).card, None);
    assert!(!r.choose(0).candidates.is_empty());
    held(&mut r, 0, &word);
    r.shown(1, Request::Reset { context: 7 });
    assert_eq!(r.typed(7, "n").card, None);
    let letter = r.desk.typist.shown_now().candidates[0].clone();
    held(&mut r, 0, &letter);
    r.shown(1, told(8, false, false));
    assert_eq!(r.shown(1, told(7, false, false)).card, None);
}

#[test]
fn the_modes_menu_has_the_input_methods_and_the_toggles() {
    let mut r = Room::new("desk-menu");
    let methods = r#"{"input_methods": ["engine-pinyin", "engine-wubi", "keyboard-us"]}"#;
    r.desk.set(settings(methods)).unwrap();
    r.shown(1, told(7, false, false));
    let menu = |r: &mut Room| match r.say(1, Request::Menu) {
        Some(Answer::Menu(lines)) => lines,
        other => panic!("{other:?}"),
    };
    let on =
        |lines: &[MenuLine]| lines.iter().filter(|l| l.checked).map(|l| l.label.clone()).collect::<Vec<_>>().join(" ");
    let all = menu(&mut r);
    let labels: Vec<_> = all.iter().map(|l| (&*l.label, l.one_of)).collect();
    assert_eq!(
        labels,
        [
            ("拼音", true),
            ("五笔", true),
            ("", false),
            ("全角", false),
            ("繁體", false),
            ("中文标点", false),
            ("", false),
            ("不用我的输入习惯", false),
            ("加词…", false),
            ("设置…", false)
        ]
    );
    assert_eq!(r.desk.opens_settings(), None);
    assert_eq!(on(&all), "拼音 中文标点");
    let pick = |r: &mut Room, id: &str| r.shown(1, Request::MenuPick { context: Some(7), id: id.into() });
    r.typed(7, "ni");
    // what is typed goes in, as at any switch
    assert_eq!(pick(&mut r, "engine-wubi").commit, "ni");
    assert_eq!(on(&menu(&mut r)), "五笔 中文标点");
    r.shift(7);
    let english = menu(&mut r);
    assert_eq!((english.len(), &*on(&english)), (6, "五笔"));
    assert!(pick(&mut r, "engine-pinyin").chinese);
    pick(&mut r, "fullwidth");
    pick(&mut r, "chttrans");
    assert_eq!(on(&menu(&mut r)), "拼音 全角 繁體 中文标点");
    // one not enabled, and no line at all
    for id in ["engine-cangjie", "", "nonsense"] {
        pick(&mut r, id);
    }
    assert_eq!(on(&menu(&mut r)), "拼音 全角 繁體 中文标点");
    pick(&mut r, SETTINGS);
    assert_eq!((r.desk.opens_settings(), r.desk.opens_settings()), (Some("home"), None));
}

#[test]
fn the_look_goes_with_whatever_has_a_window() {
    let mut r = Room::new("desk-look");
    let look = Look { paper: 7, ..Look::default() };
    r.desk.set_look(look.clone());
    assert_eq!(r.shown(1, told(7, false, false)).look, None);
    assert_eq!(r.typed(7, "ni").look.as_deref(), Some(&look));
    let vertical = |r: &mut Room, json: &str| {
        r.shown(1, Request::Reset { context: 7 });
        r.desk.set(settings(json)).unwrap();
        r.typed(7, "ni").vertical
    };
    assert!(!vertical(&mut r, "{}"));
    assert!(vertical(&mut r, r#"{"candidates_window_orientation": "Vertical"}"#));
    assert!(!vertical(&mut r, r#"{"candidates_window_orientation": "Horizontal"}"#));
}

// The toggles in the menu of a program, none of its fields told: Chinese marks, full width, traditional.
fn menu_of(r: &mut Room, connection: u32) -> [bool; 3] {
    let Some(Answer::Menu(lines)) = r.say(connection, Request::Menu) else { panic!("a menu") };
    ["punctuation", FullWidth::ACTION, "chttrans"].map(|id| lines.iter().find(|l| l.id == id).unwrap().checked)
}

#[test]
fn a_menu_with_no_field_has_the_toggles_of_the_program_that_asks_and_not_of_the_last_one_typed_in() {
    let pick = |id: &str| Request::MenuPick { context: None, id: id.into() };
    // (the one typed in last, the one that asks, the program of each, the asker's own marks before)
    for (name, last, asks, marks) in [("terminal-last", 2, 1, true), ("terminal-asks", 1, 2, false)] {
        for left in [false, true] {
            let mut r = Room::new(&format!("menu-{name}-{left}"));
            r.hello(2, 22);
            r.desk.told_program(2, Program::Terminal);
            r.shown(last, told(7, false, false));
            if left {
                r.shown(last, Request::Focus { context: None, field: Kind::default() });
            }
            assert_eq!(menu_of(&mut r, asks), [marks, false, false], "{name}, left {left}");
            r.shown(last, told(7, false, false));
            r.shown(asks, pick("punctuation"));
            assert_eq!(menu_of(&mut r, asks), [!marks, false, false], "{name}, left {left}");
            assert_eq!(menu_of(&mut r, last), [!marks, false, false], "the other's as it was");
            // one for all programs
            r.shown(asks, pick(FullWidth::ACTION));
            r.shown(last, told(7, false, false));
            r.shown(asks, pick("chttrans"));
            r.shown(asks, pick(im::ENGLISH));
            r.shown(last, told(7, false, false));
            assert!(!r.desk.mode());
            r.shown(last, pick(im::PINYIN));
            assert_eq!(menu_of(&mut r, last), [!marks, true, true]);
            assert_eq!(menu_of(&mut r, asks), [!marks, true, true]);
        }
    }
}

#[test]
fn a_menu_asked_for_behind_leaves_what_is_typed_in_front() {
    let mut r = Room::new("menu-behind");
    r.hello(2, 22);
    r.desk.told_program(2, Program::Terminal);
    r.front = Some(1);
    r.shown(1, told(7, false, false));
    r.typed(7, "ni");
    menu_of(&mut r, 2);
    assert_eq!(r.typed(7, "h").preedit, "ni h");
    r.tap(7, KeySyms::ESCAPE);
    assert_eq!(r.press(7, ',' as i32, 0, false).commit, "，");
}

// what a connection that holds no field is told: the mode, and nothing of who does
#[test]
fn a_program_behind_is_told_nothing_of_the_one_in_front() {
    let mut r = Room::new("desk-spy");
    r.desk.set_look(Look { paper: 7, ..Look::default() });
    r.hello(2, 22);
    r.front = Some(1);
    r.shown(1, told(7, false, false));
    let nothing = Shown { chinese: true, ..Shown::default() };
    let field = Kind::default();
    let asks = |context: u32| {
        let key = Key { sym: 'a' as i32, time_ms: 1, ..Key::default() };
        let up = Key { up: true, ..key };
        let id = |id: &str| id.to_owned();
        vec![
            Request::Key { context, key },
            Request::Key { context, key: up },
            Request::Pick { context, page: 1, index: 0 },
            Request::Turn { context, page: 1, next: true },
            Request::Hold { context, page: 1, index: 0 },
            Request::Choose { context, page: 1, row: 0 },
            Request::Choose { context, page: 1, row: u32::MAX },
            Request::MenuPick { context: None, id: id("x") },
            Request::MenuPick { context: None, id: id("engine-pinyin") },
            Request::MenuPick { context: None, id: id("chttrans") },
            Request::MenuPick { context: Some(context), id: id("x") },
            Request::Mode { context: None, chinese: true },
            Request::Mode { context: None, chinese: false },
            Request::Mode { context: Some(context), chinese: true },
            Request::Focus { context: None, field },
            Request::Focus { context: Some(context), field },
            Request::Reset { context },
        ]
    };
    let spy = |r: &mut Room, state: &str| {
        for context in [7, 8] {
            for ask in asks(context) {
                assert_eq!(r.shown(2, ask.clone()), nothing, "{state}: {ask:?}");
            }
            let key = Key { sym: ' ' as i32, time_ms: 2, ..Key::default() };
            assert_eq!(r.say(2, Request::WouldTake { context, key }), Some(Answer::Would(false)), "{state}");
            assert_eq!(r.say(2, Request::Seen { context, key }), None, "{state}");
        }
        let Some(Answer::Menu(lines)) = r.say(2, Request::Menu) else { panic!() };
        assert!(lines.iter().all(|l| !l.label.contains('你')), "{lines:?}");
    };
    let typed = r.typed(7, "nihao");
    spy(&mut r, "a code");
    let word = typed.candidates[0].text.clone();
    let card = held(&mut r, 0, &word);
    spy(&mut r, "a card");
    // and the one in front has it all still
    let pinned = r.choose(row(&card, "固定首位"));
    assert_eq!(&*pinned.tip, format!("已固定「{word}」"));
    spy(&mut r, "a notice");
    let up = Key { sym: 'a' as i32, up: true, time_ms: 1, ..Key::default() };
    assert_eq!(
        r.shown(1, Request::Key { context: 7, key: up }).tip,
        pinned.tip,
        "the notice is not the other's to end"
    );
    // the user goes to the other program, which says nothing of a field: what was typed does not go there
    r.typed(7, "ni");
    r.front = Some(2);
    for ask in
        [Request::MenuPick { context: None, id: im::ENGLISH.into() }, Request::Mode { context: None, chinese: true }]
    {
        assert_eq!(r.shown(2, ask.clone()).commit, "", "{ask:?}");
        r.front = Some(1);
        r.shown(1, told(7, false, false));
        r.typed(7, "ni");
        r.front = Some(2);
    }
    // nor a notice, by a key let go as the first word of it
    r.front = Some(1);
    r.shown(1, told(7, false, false));
    r.shown(1, Request::Reset { context: 7 });
    assert_eq!(&*r.press(7, KeySyms::SPACE, KeyStates::SHIFT, false).tip, "全角");
    r.front = Some(2);
    assert_eq!(&*r.shown(2, Request::Key { context: 7, key: up }).tip, "");
}

#[test]
fn a_secret_field_in_front_is_not_told_of_behind() {
    let mut r = Room::new("desk-secret-spy");
    r.hello(2, 22);
    r.front = Some(1);
    let menu = r.say(2, Request::Menu);
    r.shown(1, told(7, true, false));
    assert_eq!(r.say(2, Request::Menu), menu);
    assert!(r.shown(2, Request::Mode { context: None, chinese: true }).chinese);
    assert!(r.shown(2, told(3, false, false)).chinese);
    assert!(r.hello(2, 22), "on the same connection");
    assert!(r.hello(3, 33), "and on another");
    // nor is English told of as anything else
    r.shown(1, told(7, false, false));
    r.press(7, '\\' as i32, KeyStates::CTRL | KeyStates::SHIFT, false);
    assert_eq!(r.say(2, Request::Menu), menu);
    r.shift(7);
    r.shown(1, told(7, true, false));
    assert!(!r.hello(2, 22));
}

// taking the field tells nothing of what was typed in the one before, not even how much
#[test]
fn a_program_gets_the_same_answers_whatever_another_typed_before() {
    let mut r = Room::new("desk-after");
    r.hello(2, 22);
    let ask = |r: &mut Room| {
        let key = |c: char| Key { sym: c as i32, time_ms: 1, ..Key::default() };
        let mut all = vec![r.shown(2, told(1, false, true))];
        all.extend("nihao".chars().map(|c| r.shown(2, Request::Key { context: 1, key: key(c) })));
        all.push(r.shown(2, Request::Hold { context: 1, page: all[5].page, index: 0 }));
        all.push(r.shown(2, Request::Choose { context: 1, page: all[6].page, row: u32::MAX }));
        all.push(r.shown(2, Request::Key { context: 1, key: key(' ') }));
        all.extend(".\"'1.\x08".chars().map(|c| r.shown(2, Request::Key { context: 1, key: key(c) })));
        all.push(r.shown(2, Request::Focus { context: None, field: Kind::default() }));
        assert!(all[6].card.is_some() && !all[8].commit.is_empty());
        all
    };
    // its own number goes on from one time to the next, as much whatever is between
    let on = ask(&mut r)[1].page.abs_diff(ask(&mut r)[1].page);
    for typed in ["n ", "nihao ", "shi=", "\"", "'", "shi", "ni h", "12", "ni\u{ff08}"] {
        let before = ask(&mut r);
        r.shown(1, told(7, false, true));
        r.press(7, SHIFTS[0], 0, false);
        r.typed(7, typed);
        r.typed(7, "nihao");
        let mut after = ask(&mut r);
        for (a, b) in after.iter_mut().zip(&before).filter(|(a, _)| a.page > 0) {
            assert_eq!(a.page - b.page, on, "{typed}");
            a.page = b.page;
        }
        assert_eq!(after, before, "{typed}");
    }
}

#[test]
fn a_page_of_before_a_break_is_none_of_after_it() {
    let mut r = Room::new("desk-page-break");
    r.shown(1, told(7, false, false));
    let old: Vec<_> = "shi".chars().map(|c| r.tap(7, c as i32).page).collect();
    r.hello(1, 11);
    r.shown(1, told(7, false, false));
    for c in "nihao".chars() {
        assert!(!old.contains(&r.tap(7, c as i32).page));
    }
}

// a program the user is in has what another typed neither put in nor kept
#[test]
fn turning_the_mode_or_the_menu_lets_go_of_anothers_field() {
    let asks =
        [Request::Mode { context: None, chinese: true }, Request::MenuPick { context: None, id: "engine-x".into() }];
    for ask in asks {
        let mut r = Room::new("desk-turned");
        r.hello(2, 22);
        r.front = Some(1);
        r.shown(1, told(7, false, false));
        r.typed(7, "nihao");
        r.front = Some(2);
        r.shown(2, ask.clone());
        assert!(r.desk.focus.is_none() && r.desk.rests(), "{ask:?}");
    }
}

#[test]
fn the_menu_is_only_for_the_program_the_user_is_in() {
    let mut r = Room::new("desk-menu-behind");
    r.front = Some(2);
    let on = |r: &mut Room| match r.say(1, Request::Menu) {
        Some(Answer::Menu(l)) => l.iter().any(|l| l.label == "繁體" && l.checked),
        other => panic!("{other:?}"),
    };
    let turn = |r: &mut Room, context| r.shown(1, Request::MenuPick { context, id: "chttrans".into() });
    for context in [None, Some(7)] {
        r.front = Some(2);
        turn(&mut r, context);
        assert!(!on(&mut r), "{context:?}");
        // nor with a field of its own, whose code stays
        r.shown(1, told(7, false, false));
        r.typed(7, "ni");
        assert_eq!(turn(&mut r, context).preedit, "ni");
        assert!(!on(&mut r), "{context:?}");
        r.shown(1, Request::Focus { context: None, field: Kind::default() });
        r.front = Some(1);
        turn(&mut r, context);
        assert!(on(&mut r), "{context:?}");
        turn(&mut r, context);
        r.shown(1, Request::Focus { context: None, field: Kind::default() });
    }
}

#[test]
fn a_cards_row_teaches_nothing_once_the_program_is_behind() {
    let mut r = Room::new("desk-card-behind");
    r.shown(1, told(7, false, false));
    let word = r.typed(7, "nihao").candidates[0].text.clone();
    let card = held(&mut r, 0, &word);
    r.front = Some(9);
    let done = r.choose(row(&card, "固定首位"));
    assert_eq!((&*done.tip, done.card), ("", None));
    r.front = Some(1);
    row(&held(&mut r, 0, &word), "固定首位");
}

#[test]
fn a_click_on_what_is_shown_no_more_does_nothing() {
    let mut r = Room::new("desk-stale");
    r.shown(1, told(7, false, false));
    let first = r.typed(7, "shi");
    let second = r.tap(7, '=' as i32);
    assert_ne!(first.page, second.page);
    let pick = |page, index| Request::Pick { context: 7, page, index };
    let late = r.shown(1, pick(first.page, 1));
    assert_eq!((&*late.commit, &late.candidates), ("", &second.candidates));
    assert_eq!(r.shown(1, Request::Hold { context: 7, page: first.page, index: 1 }).card, None);
    let card = held(&mut r, 0, &second.candidates[0].text);
    let (pin, page) = (row(&card, "固定首位"), r.page);
    // the candidates' number is not the card's, nor one card's another's
    let late = r.shown(1, Request::Choose { context: 7, page: second.page, row: pin });
    assert!(late.card.is_some() && late.tip.is_empty());
    assert_eq!(r.shown(1, pick(page, 0)).commit, "", "a row is no candidate");
    let why = r.choose(row(&card, "为什么排在这"));
    assert_ne!(why.page, page);
    assert!(r.shown(1, Request::Choose { context: 7, page, row: pin }).card.is_some());
    r.tap(7, 0xff1b);
    let now = r.shown(1, told(7, false, false));
    assert_eq!(r.shown(1, pick(now.page, 1)).commit, second.candidates[1].text);
}

#[test]
fn quick_inputs_adding_opens_the_settings() {
    let mut r = Room::new("desk-quick-add");
    r.shown(1, told(7, false, false));
    let held = KeyStates::CTRL | KeyStates::SHIFT;
    let open = r.press(7, '\\' as i32, held, false);
    let at = open.candidates.iter().position(|c| c.text == "＋添加").unwrap();
    assert_eq!(r.desk.opens_settings(), None);
    r.shown(1, Request::Pick { context: 7, page: open.page, index: at as u32 });
    assert_eq!(r.desk.opens_settings(), Some("quick"));
}

#[test]
fn english_is_the_programs_key_by_key_until_its_words_are_turned_on() {
    let mut r = Room::new("english-default");
    r.shown(1, told(1, false, false));
    r.shift(1);
    let nothing = Shown { chinese: false, ..Shown::default() };
    // 自动纠错 has no word to correct where none is held
    for of in ["{}", r#"{"desk_english_autocorrect": true}"#] {
        assert!(r.desk.set(settings(of)).unwrap().is_empty());
        for word in ["hello", "becuase", "user"] {
            for after in [KeySyms::SPACE, KeySyms::RETURN, KeySyms::TAB, KeySyms::ESCAPE, 0xff54, 0xff08]
                .into_iter()
                .chain(",.;)1290".chars().map(|c| c as i32))
            {
                assert_eq!(r.typed(1, word), nothing, "{word}");
                assert_eq!(r.tap(1, after), nothing, "{word}, then {after:x}");
            }
            r.typed(1, word);
            assert_eq!(r.press(1, 's' as i32, KeyStates::CTRL, false), nothing);
            r.press(1, 's' as i32, KeyStates::CTRL, true);
        }
    }
    let on = r#"{"EnglishSuggest": true, "desk_english_autocorrect": true}"#;
    assert!(r.desk.set(settings(on)).unwrap().is_empty());
    r.typed(1, "becuase");
    assert_eq!(r.tap(1, KeySyms::SPACE).commit, "because ", "both on, as chosen before");
}

#[test]
fn a_digit_picks_from_english_words_only_where_they_are_on_show() {
    let mut r = Room::new("english-unseen");
    r.shown(1, told(1, false, false));
    assert!(!r.shift(1).chinese);
    r.typed(1, "teh");
    r.unseen = true;
    let s = r.tap(1, '1' as i32);
    assert_eq!((s.commit.as_str(), s.taken, s.preedit.as_str()), ("teh1", true, ""), "typed, not picked");
    r.typed(1, "teh");
    r.unseen = false;
    let s = r.tap(1, '2' as i32);
    assert!(s.taken && !s.commit.is_empty() && !s.commit.contains('2'), "the second word, on show: {s:?}");
}

#[test]
fn english_offers_words_with_what_was_typed_first_and_puts_it_in_as_it_is() {
    let mut r = Room::new("english-words");
    r.shown(1, told(1, false, false));
    assert!(!r.shift(1).chinese);
    let s = r.typed(1, "teh");
    assert_eq!(
        (s.preedit.as_str(), s.candidates[0].text.as_str(), s.candidates[1].label.as_str()),
        ("teh", "teh", "2")
    );
    let second = s.candidates[1].text.clone();
    let s = r.tap(1, KeySyms::SPACE);
    // the key typed after the word here, so it cannot go in before it
    assert_eq!((s.commit.as_str(), s.taken, s.candidates.len()), ("teh ", true, 0), "the space as it is");
    assert_eq!(
        r.tap(1, KeySyms::SPACE),
        Shown { chinese: false, ..Shown::default() },
        "a space after it, no full stop"
    );
    r.typed(1, "teh");
    let s = r.tap(1, ',' as i32);
    assert_eq!((s.commit.as_str(), s.taken), ("teh,", true));
    r.typed(1, "teh");
    let s = r.tap(1, KeySyms::ESCAPE);
    assert_eq!((s.commit.as_str(), s.taken, s.candidates.len()), ("teh", true, 0), "Esc keeps the letters");
    assert!(!r.tap(1, '3' as i32).taken, "a digit then is a digit");
    r.typed(1, "teh");
    let s = r.tap(1, '2' as i32);
    assert_eq!((s.commit.as_str(), s.taken, s.candidates.len()), (second.as_str(), true, 0), "no space, no next words");
    r.typed(1, "teh");
    assert_eq!(r.tap(1, KeySyms::TAB).commit, second, "Tab: the first other than what was typed");
    r.typed(1, "teh");
    let s = r.tap(1, KeySyms::RETURN);
    assert_eq!((s.commit.as_str(), s.taken), ("teh", false), "Return puts it in and is the program's");
}

#[test]
fn a_shortcut_puts_in_the_english_typed_first_and_is_the_programs() {
    let mut r = Room::new("english-shortcut");
    r.shown(1, told(1, false, false));
    r.shift(1);
    for (sym, states) in
        [(KeySyms::RETURN, KeyStates::CTRL), ('a' as i32, KeyStates::CTRL), ('f' as i32, KeyStates::ALT)]
    {
        r.typed(1, "teh");
        let s = r.press(1, sym, states, false);
        assert_eq!(
            (s.commit.as_str(), s.taken, s.preedit.as_str(), s.candidates.len()),
            ("teh", false, "", 0),
            "{sym}"
        );
        r.press(1, sym, states, true);
    }
}

#[test]
fn a_key_the_shortcuts_give_the_program_puts_in_the_english_typed_first() {
    let mut r = Room::new("english-program-key");
    assert!(r.desk.set(settings(r#"{"EnglishSuggest": true, "desk_shortcuts": "chttrans="}"#)).unwrap().is_empty());
    r.shown(1, told(1, false, false));
    r.shift(1);
    r.typed(1, "teh");
    let s = r.press(1, 'F' as i32, KeyStates::CTRL | KeyStates::SHIFT, false);
    assert_eq!((s.commit.as_str(), s.taken, s.preedit.as_str()), ("teh", false, ""), "{s:?}");
    r.press(1, 'F' as i32, KeyStates::CTRL | KeyStates::SHIFT, true);
    assert!(!r.press(1, 'F' as i32, KeyStates::CTRL | KeyStates::SHIFT, false).taken, "nothing typed: the program's");
}

#[test]
fn english_offers_nothing_in_a_web_address_and_its_digits_go_in() {
    let mut r = Room::new("english-address");
    r.shown(1, Request::Focus { context: Some(1), field: Kind { address: true, ..Kind::default() } });
    r.shift(1);
    let s = r.typed(1, "user");
    assert_eq!((s.preedit.as_str(), s.candidates.len()), ("", 0), "{s:?}");
    assert!(!r.tap(1, '1' as i32).taken, "a digit is the program's");
}

#[test]
fn english_learns_what_goes_in_and_corrects_only_when_asked() {
    let mut r = Room::new("english-learns");
    r.shown(1, told(1, false, false));
    r.shift(1);
    r.typed(1, "qzxv");
    r.tap(1, KeySyms::SPACE);
    let s = r.typed(1, "qzx");
    assert!(s.candidates.iter().any(|c| c.text == "qzxv"), "{s:?}");
    r.tap(1, KeySyms::ESCAPE);
    let corrects = r#"{"PageSize": 5, "EnglishSuggest": true, "desk_english_autocorrect": true}"#;
    assert!(r.desk.set(settings(corrects)).unwrap().is_empty());
    let s = r.typed(1, "becuase");
    assert_eq!(s.candidates[0].text, "because");
    assert_eq!(r.tap(1, KeySyms::SPACE).commit, "because ");
}

#[test]
fn english_offers_nothing_in_a_terminal_or_a_password_box() {
    let mut r = Room::new("english-terminal");
    r.desk.told_program(1, Program::Terminal);
    r.shift(1);
    let s = r.typed(1, "hi");
    assert_eq!((s.taken, s.preedit.as_str(), s.candidates.len()), (false, "", 0));
    let mut r = Room::new("english-password");
    r.shown(1, told(1, true, false));
    r.shift(1);
    assert_eq!(r.typed(1, "hi"), Shown::default());
}

#[test]
fn an_arrow_puts_in_the_english_typed_and_moves_no_highlight() {
    let mut r = Room::new("english-arrow");
    r.shown(1, told(1, false, false));
    r.shift(1);
    r.typed(1, "teh");
    let s = r.tap(1, 0xff54);
    assert_eq!((s.commit.as_str(), s.taken, s.preedit.as_str(), s.candidates.len()), ("teh", false, "", 0));
    assert!(!r.tap(1, KeySyms::SPACE).taken, "nothing is left for Space to pick");
}

#[test]
fn a_terminals_marks_are_half_width_and_another_programs_are_not() {
    let mut r = Room::new("terminal-marks");
    r.shown(1, told(1, false, false));
    assert_eq!(r.press(1, ',' as i32, 0, false).commit, "，");
    r.desk.told_program(1, Program::Terminal);
    let typed = r.typed(1, "ni");
    let mark = r.press(1, '.' as i32, 0, false);
    assert!(typed.taken && mark.commit.chars().count() > 1 && mark.commit.ends_with('.'), "{mark:?}");
    let bare = r.press(1, ',' as i32, 0, false);
    assert!(bare.commit == "," || (!bare.taken && bare.commit.is_empty()), "{bare:?}");
}

#[test]
fn a_word_picked_in_a_terminal_stays_where_it_was() {
    let mut r = Room::new("terminal-picks");
    r.shown(1, told(1, false, false));
    r.desk.told_program(1, Program::Terminal);
    let before = r.typed(1, "ni").candidates;
    let third = before[2].clone();
    r.press(1, '3' as i32, 0, false);
    assert_eq!(r.typed(1, "ni").candidates[2], third);
}

#[test]
fn nothing_is_learned_in_a_terminal() {
    let mut r = Room::new("terminal-learns");
    r.shown(1, told(1, false, false));
    let notepad = r.desk.learns();
    r.desk.told_program(1, Program::Terminal);
    assert!(notepad && !r.desk.learns());
}

#[test]
fn nothing_is_learned_in_a_program_whose_file_is_not_known() {
    let mut r = Room::new("unknown-learns");
    // greeted anew, and its file not told this time
    let hello = Request::Hello { proto: PROTO, client: 11, version: String::new() };
    assert!(matches!(r.say(1, hello), Some(Answer::Welcome { .. })));
    r.shown(1, told(1, false, false));
    assert!(!r.desk.learns());
    assert_eq!(r.press(1, ',' as i32, 0, false).commit, "，", "but it types as in any other");
    r.desk.told_program(1, Program::Ordinary);
    assert!(r.desk.learns());
}

#[test]
fn a_terminal_there_before_the_first_text_pack_is_known_as_one_after_it() {
    let mut blank = Blank::default();
    // the last one's file could not be read
    let programs = [(1, Some(Program::Terminal)), (2, Some(Program::Ordinary)), (3, None)];
    let mut said = |connection, seq, request| {
        blank.hear(connection, &Envelope { seq, expires_ms: NOW, request }, "", "", &Look::default(), |_| true)
    };
    for (c, _) in programs {
        said(c, 1, Request::Hello { proto: PROTO, client: u64::from(c) + 10, version: String::new() });
        said(c, 2, told(7, false, false));
    }
    for (c, program) in programs.into_iter().filter_map(|(c, p)| Some((c, p?))) {
        blank.told_program(c, program);
    }
    let mut desk = Desk::new(typist("terminal-before"), "0.8.0", false, Shortcuts::Shift).unwrap();
    desk.take_over(&mut blank);
    let mut r = Room { desk, seq: 9, time: 0, front: None, sandboxed: None, page: 0, unseen: false };
    let comma = Key { sym: ',' as i32, time_ms: 20, ..Key::default() };
    let mark = r.shown(1, Request::Key { context: 7, key: comma }).commit;
    assert!(!r.desk.learns() && mark != "，", "{mark}");
    let mark = r.shown(2, Request::Key { context: 7, key: comma }).commit;
    assert!(r.desk.learns() && mark == "，", "{mark}");
    let mark = r.shown(3, Request::Key { context: 7, key: comma }).commit;
    assert!(!r.desk.learns() && mark == "，", "{mark}");
}

// what a letter on `dir`'s engine has over the word it begins, a field entered first
fn said_over_a_word(r: &mut Room) -> String {
    let field = r.seq as u32 + 100;
    r.shown(1, told(field, false, false));
    let tip = r.typed(field, "n").tip;
    r.shown(1, Request::Reset { context: field });
    tip
}

#[test]
fn learning_the_disk_refused_is_said_once_over_the_next_word_and_for_a_while() {
    let dir = scratch("desk-unkept");
    let mut r = Room::new("desk-unkept-room");
    r.desk.reopen(|| Ok(opened(&dir))).unwrap();
    assert_eq!(said_over_a_word(&mut r), "");
    // the list cannot be written: its new file's name is a folder's
    let refuse = |r: &Room| {
        std::fs::create_dir_all(dir.join("user/words.blocked.new/x")).unwrap();
        r.desk.typist().put_word("泥你", "ni ni", true).unwrap();
    };
    refuse(&r);
    r.shown(1, told(7, true, true));
    assert!(!r.press(7, 'n' as i32, 0, false).taken, "a password's keys are its own, and nothing is said over them");
    r.shown(1, told(8, false, false));
    let first = r.tap(8, 'n' as i32);
    assert_eq!((first.tip.as_str(), first.preedit.as_str()), (super::UNKEPT, "n"));
    let word = r.typed(8, "i ");
    assert_eq!((word.tip.as_str(), word.commit.is_empty()), (super::UNKEPT, false), "still there to be read");
    // the window has then to begin its time: nothing it draws has changed (tsf-win's window.rs)
    let letter = r.tap(8, 'u' as i32);
    let alone = r.tap(8, KeySyms::ESCAPE);
    assert!(letter.candidates.is_empty() && letter.aux.is_empty() && letter.preedit == "u", "{letter:?}");
    assert_eq!((alone.tip.as_str(), alone.preedit.as_str()), (super::UNKEPT, ""), "a notice alone");
    r.time += super::TELLS_MS;
    assert_eq!(r.typed(8, "ni").tip, "");
    r.shown(1, Request::Reset { context: 8 });
    refuse(&r);
    assert_eq!(said_over_a_word(&mut r), "", "once");
    // another engine's own
    std::fs::remove_dir_all(dir.join("user/words.blocked.new")).unwrap();
    r.desk.reopen(|| Ok(opened(&dir))).unwrap();
    assert_eq!(said_over_a_word(&mut r), "");
    refuse(&r);
    assert_eq!(said_over_a_word(&mut r), super::UNKEPT);
}

#[test]
fn a_toggle_no_file_takes_is_said_once_until_one_did() {
    let mut r = Room::new("desk-toggle-unkept");
    for _ in 0..2 {
        r.desk.set_toggle_unkept(true);
        assert_eq!(said_over_a_word(&mut r), super::TOGGLE_UNKEPT);
        r.time += super::TELLS_MS;
        r.desk.set_toggle_unkept(true);
        assert_eq!(said_over_a_word(&mut r), "");
        r.desk.set_toggle_unkept(false);
    }
    assert_eq!(said_over_a_word(&mut r), "");
}

#[test]
fn an_engine_on_memory_alone_never_says_that_nothing_is_kept() {
    let dir = scratch("desk-memory");
    opened(&dir).close(1_000).unwrap();
    let mut r = Room::new("desk-memory-room");
    // a folder that cannot be written: a file is in its place
    std::fs::remove_dir_all(dir.join("user")).unwrap();
    std::fs::write(dir.join("user"), "").unwrap();
    r.desk.reopen(|| Ok(opened(&dir))).unwrap();
    assert!(!r.desk.typist().keeps());
    r.shown(1, told(1, false, false));
    r.typed(1, "ni ");
    r.desk.typist().put_word("泥你", "ni ni", true).unwrap();
    assert_eq!(said_over_a_word(&mut r), "");
}

#[test]
fn whom_the_order_changed_for_is_told_once_where_a_table_is_typed() {
    let told_in = |name: &str, old: bool, stored: &str| {
        let dir = scratch(name);
        std::fs::create_dir_all(dir.join("user")).unwrap();
        if old {
            record_of_073(&dir.join("user"));
        }
        let mut r = Room::new(&format!("{name}-room"));
        // as a start has it: the first settings it is told stand in for the user's
        r.desk.settings = Settings::default();
        r.desk.reopen(|| Ok(opened(&dir))).unwrap();
        let methods = r#""input_methods": ["engine-pinyin", "engine-wubi", "keyboard-us"]"#;
        r.desk.set(settings(&format!("{{{methods}{stored}}}"))).unwrap();
        assert_eq!(said_over_a_word(&mut r), "", "pinyin always ordered so");
        assert_eq!(r.press(1, '"' as i32, KeyStates::CTRL | KeyStates::SHIFT, false).tip, "五笔");
        r.shown(1, told(1, false, true));
        assert_eq!(r.typed(1, "a").tip, "", "in a private field");
        let said = said_over_a_word(&mut r);
        r.time += super::TELLS_MS;
        assert_eq!(said_over_a_word(&mut r), "", "told again");
        said
    };
    assert_eq!(told_in("desk-order", true, ""), super::ORDER_CHANGED);
    assert_eq!(told_in("desk-order-on", true, r#", "Wubi/OrderPolicy": "Freq""#), "");
    assert_eq!(told_in("desk-order-new", false, ""), "");
}

#[test]
fn quick_inputs_list_is_turned_through_its_folders_by_the_arrows() {
    let mut r = Room::new("desk-quick-folders");
    let line = |key: &str, content: &str, folder: &str| youmo_kept::phrases::QuickPhrase {
        key: key.into(),
        content: content.into(),
        note: String::new(),
        folder: folder.into(),
        variables: false,
    };
    let tell = |r: &Room, all: &[youmo_kept::phrases::QuickPhrase]| {
        let kept = youmo_kept::phrases::Phrases::new(&scratch("desk-quick-folders-kept").to_string_lossy());
        all.iter().for_each(|e| assert!(kept.put(None, e.clone(), 0).unwrap()));
        r.desk.typist().set_files(&kept.files().unwrap()).unwrap();
    };
    tell(&r, &[line("dz", "地址", "工作"), line("yx", "邮箱", ""), line("gs", "公司", "工作")]);
    let open = |r: &mut Room| r.press(1, '|' as i32, KeyStates::CTRL | KeyStates::SHIFT, false);
    r.shown(1, told(1, false, false));
    assert_eq!(open(&mut r).aux, "快速输入: ［全部］　未分类　工作　← → 换目录");
    let texts = |s: &Shown| s.candidates.iter().map(|c| c.text.clone()).collect::<Vec<_>>().join(" ");
    let unfiled = r.tap(1, KeySyms::RIGHT);
    assert_eq!(
        (unfiled.aux.as_str(), texts(&unfiled).as_str()),
        ("快速输入: 全部　［未分类］　工作　← → 换目录", "邮箱 ＋添加")
    );
    r.tap(1, KeySyms::LEFT);
    let work = r.tap(1, KeySyms::LEFT);
    assert!(work.taken && work.aux.contains("［工作］") && !texts(&work).contains("邮箱"), "{work:?}");
    let second = work.candidates[1].text.clone();
    let page = r.page;
    assert_eq!(r.shown(1, Request::Pick { context: 1, page, index: 1 }).commit, second);
    // with a key typed the arrows go through it, and no folder is told of
    open(&mut r);
    let typed = r.typed(1, "dz");
    assert_eq!((typed.aux.as_str(), typed.preedit_cursor), ("快速输入: ", 2));
    assert_eq!(r.tap(1, KeySyms::LEFT).preedit_cursor, 1);
    r.tap(1, KeySyms::ESCAPE);
    // one folder of all has no others to go to
    tell(&r, &[line("dz", "地址", "工作")]);
    assert_eq!(open(&mut r).aux, "快速输入: ");
    assert!(r.tap(1, KeySyms::RIGHT).taken);
}

// everything the engine keeps below `dir`, byte for byte
fn kept(dir: &Path) -> std::collections::BTreeMap<PathBuf, Vec<u8>> {
    let mut all = std::collections::BTreeMap::new();
    for e in std::fs::read_dir(dir).unwrap().map(Result::unwrap) {
        if e.path().is_dir() {
            all.extend(kept(&e.path()));
        } else {
            all.insert(e.path(), std::fs::read(e.path()).unwrap());
        }
    }
    all
}

// the third word for `ni` picked four times in `field` and the engine closed: whether a byte it keeps changed, and
// whether the word stands higher where the engine opens again
fn taught(name: &str, field: Kind, front: bool) -> (bool, bool) {
    taught_where(name, field, front, false)
}

fn taught_where(name: &str, field: Kind, front: bool, in_settings: bool) -> (bool, bool) {
    let dir = scratch(name);
    let desk = || {
        let desk = Desk::new(opened(&dir), "0.8.0", false, Shortcuts::Shift).unwrap();
        let mut r = Room { desk, seq: 0, time: 0, front: None, sandboxed: None, page: 0, unseen: false };
        r.hello(1, 11);
        r
    };
    let mut r = desk();
    r.shown(1, told(1, false, false));
    let word = r.typed(1, "ni").candidates[2].text.clone();
    r.desk.close();
    let before = kept(&dir.join("user"));
    let mut r = desk();
    r.front = (!front).then_some(2);
    r.shown(1, Request::Focus { context: Some(1), field });
    // told over another door, a little after
    r.desk.set_in_settings(in_settings);
    for _ in 0..4 {
        let at = r.typed(1, "ni").candidates.iter().position(|c| c.text == word);
        r.press(1, '1' as i32 + at.unwrap_or(2) as i32, 0, false);
    }
    r.desk.close();
    let changed = kept(&dir.join("user")) != before;
    let mut r = desk();
    r.shown(1, told(1, false, false));
    (changed, r.typed(1, "ni").candidates[..2].iter().any(|c| c.text == word))
}

#[test]
fn an_ordinary_programs_field_teaches_and_the_others_leave_every_byte_as_it_was() {
    let field = Kind { program: Program::Ordinary, ..Kind::default() };
    assert_eq!(taught("teaches", field, true), (true, true));
    assert_eq!(taught("teaches-untold", Kind::default(), true), (true, true), "the connection's program");
    let not = [
        ("secret", Kind { secret: true, ..field }, true),
        ("private", Kind { private: true, ..field }, true),
        ("terminal", Kind { program: Program::Terminal, ..field }, true),
        ("unknown", Kind { program: Program::Unknown, ..field }, true),
        ("behind", field, false),
    ];
    for (name, field, front) in not {
        assert_eq!(taught(&format!("teaches-not-{name}"), field, front), (false, false), "{name}");
    }
    let shell = "our own window by another's name";
    assert_eq!(taught_where("teaches-not-settings", field, true, true), (false, false), "{shell}");
}

#[test]
fn one_connection_is_a_terminal_in_one_field_and_not_in_another() {
    let mut r = Room::new("programs-of-one");
    let of = |program| Kind { program, ..Kind::default() };
    let fields = [(1, Program::Ordinary), (2, Program::Terminal), (3, Program::Unknown), (4, Program::Untold)];
    for (context, program) in fields.into_iter().chain(fields) {
        r.shown(1, Request::Focus { context: Some(context), field: of(program) });
        let mark = r.press(context, ',' as i32, 0, false).commit;
        let learns = matches!(program, Program::Ordinary | Program::Untold);
        assert_eq!((r.desk.learns(), mark == "，"), (learns, program != Program::Terminal), "{context}");
    }
    let secret = Kind { secret: true, ..of(Program::Ordinary) };
    r.shown(1, Request::Focus { context: Some(5), field: secret });
    assert!(!r.desk.learns(), "though no key of it comes here");
    // the same field told anew, as a terminal inside an editor is
    r.shown(1, Request::Focus { context: Some(1), field: of(Program::Terminal) });
    assert!(!r.desk.learns());
    r.shown(1, Request::Focus { context: Some(1), field: of(Program::Ordinary) });
    assert!(r.desk.learns());
}

fn before(context: u32, text: &str) -> Request {
    Request::Before { context, text: text.into() }
}

// The first word for `a`: in the fixture's model 丄 after 专, and else 丑.
fn first(r: &mut Room, context: u32) -> String {
    let first = r.typed(context, "a").candidates[0].text.clone();
    r.tap(context, KeySyms::ESCAPE);
    first
}

#[test]
fn the_text_before_the_cursor_ranks_the_next_word_and_goes_with_the_field() {
    let mut r = Room::new("before-ranks");
    r.shown(1, told(7, false, false));
    assert_eq!(first(&mut r, 7), "丑");
    let long = format!("{}专", "😀".repeat(400));
    for (text, word) in [("专", "丄"), ("", "丑"), (&long, "丄"), ("专。", "丑"), ("专", "丄"), ("专", "丄")]
    {
        assert_eq!(r.say(1, before(7, text)), None);
        assert_eq!(first(&mut r, 7), word, "{text}");
    }
    // told, and the field left before anything is typed
    for left in [told(8, false, false), Request::Focus { context: None, field: Kind::default() }] {
        r.say(1, before(7, "专"));
        r.shown(1, left);
        r.shown(1, told(7, false, false));
        assert_eq!(first(&mut r, 7), "丑");
    }
}

#[test]
fn a_text_told_of_a_field_where_nothing_is_learned_is_not_read_whatever_the_shell_sends() {
    let of = |program| Kind { program, ..Kind::default() };
    let fields = [
        Kind { secret: true, ..of(Program::Ordinary) },
        Kind { private: true, ..of(Program::Ordinary) },
        of(Program::Terminal),
        of(Program::Unknown),
    ];
    let mut r = Room::new("before-private");
    for field in fields {
        r.shown(1, Request::Focus { context: Some(7), field });
        r.say(1, before(7, "专"));
        assert!(r.desk.stands.told(&"专".into()), "{field:?}");
        r.desk.stands = Stands::default();
        if !field.secret {
            assert_eq!(first(&mut r, 7), "丑", "{field:?}");
        }
    }
    r.say(1, before(9, "专"));
    assert_eq!(first(&mut r, 9), "丑", "a field never told of");
    r.front = Some(2);
    r.shown(1, told(7, false, false));
    r.say(1, before(7, "专"));
    assert_eq!(first(&mut r, 7), "丑", "a program behind");
}

#[test]
fn a_text_told_late_is_nobodys_and_takes_no_field() {
    let mut r = Room::new("before-late");
    r.hello(2, 22);
    r.shown(2, told(7, false, false));
    r.shown(1, told(8, false, false));
    r.shown(1, told(7, false, false));
    for (connection, context) in [(1, 8), (2, 7), (2, 8)] {
        assert_eq!(r.say(connection, before(context, "专")), None);
        assert_eq!(first(&mut r, 7), "丑", "nothing composed, told by {connection} of {context}");
    }
    r.typed(7, "n");
    // of a field left, of another program's field, and of this one read before the letter
    for (connection, context) in [(1, 8), (2, 7), (1, 7)] {
        assert_eq!(r.say(connection, before(context, "专")), None);
        assert_eq!(r.desk.typist.shown_now().preedit, "n");
    }
    assert_eq!(r.typed(7, "i").preedit, "ni");
    r.tap(7, KeySyms::ESCAPE);
    assert_eq!(first(&mut r, 7), "丑");
}

#[test]
fn a_text_told_over_the_words_that_may_follow_ends_them() {
    let mut r = Room::new("before-follows");
    r.shown(1, told(7, false, false));
    r.say(1, before(7, ""));
    r.typed(7, "a");
    let after = r.tap(7, KeySyms::SPACE);
    assert!(!after.candidates.is_empty() && after.preedit.is_empty(), "{after:?}");
    r.say(1, before(7, &after.commit));
    assert!(!r.desk.rests(), "what the engine put in itself");
    r.say(1, before(7, "专"));
    assert!(r.desk.rests());
    assert_eq!(first(&mut r, 7), "丄");
}

// what the engine keeps after 专 is told, 丄 is typed after it and one more word after that; `again`: with the text told
// before the second too
fn kept_after(name: &str, again: bool) -> std::collections::BTreeMap<PathBuf, Vec<u8>> {
    let dir = scratch(name);
    let desk = Desk::new(opened(&dir), "0.8.0", false, Shortcuts::Shift).unwrap();
    let mut r = Room { desk, seq: 0, time: 0, front: None, sandboxed: None, page: 0, unseen: false };
    r.hello(1, 11);
    r.shown(1, told(7, false, false));
    r.say(1, before(7, "专"));
    r.typed(7, "a");
    assert_eq!(r.tap(7, KeySyms::SPACE).commit, "丄");
    if again {
        r.say(1, before(7, "专丄"));
    }
    r.typed(7, "xin");
    r.tap(7, KeySyms::SPACE);
    r.desk.close();
    kept(&dir.join("user"))
}

// what the engine keeps after words typed by `method`, picked and followed by what may follow, each with `marker` standing
// before the cursor: told by the program, or (`written`) as text the engine may learn after
fn kept_beside(n: usize, method: &str, marker: &str, written: bool) -> (Vec<u8>, String) {
    let dir = scratch(&format!("before-beside-{n}"));
    let desk = Desk::new(opened(&dir), "0.8.0", false, Shortcuts::Shift).unwrap();
    let mut r = Room { desk, seq: 0, time: 0, front: None, sandboxed: None, page: 0, unseen: false };
    let on = r#"{"PageSize": 5, "Prediction": true, "EnglishSuggest": true, "desk_english_autocorrect": true}"#;
    assert!(r.desk.set(settings(on)).unwrap().is_empty());
    r.hello(1, 11);
    r.shown(1, told(7, false, false));
    r.desk.switch_to(method.to_owned()).unwrap();
    assert_eq!(r.desk.typist.method(), method);
    let (mut out, mut logs) = (String::new(), Vec::new());
    let keys = ('a'..='z').map(String::from).chain(["the", "teh", "nihao", "uhs", "za", "zni", ";a"].map(String::from));
    for keys in keys {
        for row in [0, 1] {
            if written {
                r.desk.typist.field(marker, None, false, false, true).unwrap();
            } else {
                assert_eq!(r.say(1, before(7, marker)), None);
            }
            r.typed(7, &keys);
            let mut now = r.choose(row);
            out += &now.commit;
            // what may follow, then a word after it
            if now.preedit.is_empty() && !now.candidates.is_empty() {
                now = r.choose(0);
                out += &now.commit;
            }
            out += &r.typed(7, &keys[..1]).commit;
            out += &r.tap(7, KeySyms::SPACE).commit;
            r.tap(7, KeySyms::ESCAPE);
            logs.extend(r.desk.typist.take_logs());
        }
    }
    r.desk.close();
    assert!(written || !logs.concat().contains(marker), "{method}: {logs:?}");
    (kept(&dir.join("user")).into_values().flatten().collect(), out)
}

#[test]
fn no_input_method_keeps_a_word_that_was_read_before_the_cursor() {
    let methods = [
        im::PINYIN,
        im::SHUANGPIN,
        im::T9,
        im::WUBI,
        im::WUBI_PINYIN,
        im::CANGJIE,
        im::ZIRANMA,
        im::ERBI,
        im::STROKE,
        im::ENGLISH,
    ];
    let has = |kept: &[u8], word: &str| kept.windows(word.len()).any(|w| w == word.as_bytes());
    let mut wrong = Vec::new();
    for (n, method) in methods.into_iter().enumerate() {
        let word = match method {
            im::ENGLISH => "Wilhelmina",
            // it types 专 itself
            im::ZIRANMA => "京",
            _ => "专",
        };
        for (i, text) in [word.to_owned(), format!("my name is {word} "), format!("Done. {word}, ")].iter().enumerate()
        {
            let (kept, out) = kept_beside(n * 10 + i, method, text, false);
            assert!(!out.is_empty() && !out.contains(word) && !kept.is_empty(), "{method}: {out}");
            if has(&kept, word) {
                wrong.push(format!("{method} after {text:?}"));
            }
        }
        // or the words above would show nothing
        let there = if method == im::ENGLISH { "my name is Wilhelmina " } else { word };
        assert!(has(&kept_beside(n * 10 + 9, method, there, true).0, word), "{method} learns after what it may");
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn what_was_read_before_the_cursor_is_in_nothing_the_engine_keeps() {
    let count = |bytes: &[u8], text: &str| bytes.windows(text.len()).filter(|w| *w == text.as_bytes()).count();
    let (once, again) = (kept_after("before-kept", false), kept_after("before-kept-again", true));
    for (path, bytes) in once.iter().chain(&again) {
        assert_eq!(count(bytes, "专"), 0, "{path:?}");
    }
    // told again of its own word, the engine still has it as the word the next one is after; in the learning record
    // alone, as the first day's backup, made beside the typing, has the second word or not
    let learned = |kept: &std::collections::BTreeMap<PathBuf, Vec<u8>>| {
        let log = kept.iter().find(|(path, _)| path.ends_with("learn.log")).expect("a learning record").1;
        count(log, "丄")
    };
    assert_eq!((learned(&once), learned(&again)), (3, 3));
}

const HARD: i32 = KeyStates::CTRL | KeyStates::ALT;
const TAB: (i32, i32) = (KeySyms::TAB, 0);
const SHIFT_TAB: (i32, i32) = (KeySyms::TAB, KeyStates::SHIFT);

// as a keyboard sends one held with Shift too
fn plain(r: &mut Room, (sym, states): (i32, i32)) -> Shown {
    if states == KeyStates::SHIFT {
        r.press(1, SHIFTS[0], 0, false);
    }
    let s = r.press(1, sym, states, false);
    if states == KeyStates::SHIFT {
        r.press(1, SHIFTS[0], KeyStates::SHIFT, true);
    }
    r.press(1, sym, 0, true);
    s
}

#[test]
fn arrows_and_tab_move_the_highlight_through_the_pages_and_space_picks_it() {
    let (up, down) = ((KeySyms::UP, 0), (KeySyms::DOWN, 0));
    let mut r = Room::new("highlight");
    r.shown(1, told(1, false, false));
    let first = r.typed(1, "shi");
    assert_eq!((first.highlighted, first.candidates.len()), (Some(0), 5));
    let at = |r: &mut Room, key| {
        let s = plain(r, key);
        assert!(s.taken && s.commit.is_empty() && s.preedit == "shi", "{s:?}");
        s.highlighted.unwrap()
    };
    assert_eq!(at(&mut r, up), 0, "nothing before the first");
    assert_eq!([down, TAB, up, down, SHIFT_TAB].map(|k| at(&mut r, k)), [1, 2, 1, 2, 1]);
    assert!(r.desk.chinese(), "Shift+Tab is no tap of Shift");
    assert_eq!([down; 3].map(|k| at(&mut r, k)), [2, 3, 4]);
    // past the last is the next page's first, and back
    let next = plain(&mut r, down);
    assert!(next.has_previous && next.highlighted == Some(0) && next.candidates != first.candidates, "{next:?}");
    let back = plain(&mut r, up);
    assert_eq!((&back.candidates, back.highlighted), (&first.candidates, Some(4)));
    assert_eq!(r.tap(1, KeySyms::SPACE).commit, first.candidates[4].text);
    // a list told anew begins at its first
    r.typed(1, "sh");
    plain(&mut r, down);
    assert_eq!(r.typed(1, "i").highlighted, Some(0));
    r.tap(1, KeySyms::ESCAPE);
    r.tap(1, KeySyms::ESCAPE);
    // with nothing typed they are the program's
    for key in [up, down, TAB, SHIFT_TAB] {
        assert!(!plain(&mut r, key).taken, "{key:?}");
    }
}

#[test]
fn what_ends_the_word_puts_in_the_highlighted_one() {
    let mut r = Room::new("highlight-ends");
    r.shown(1, told(1, false, false));
    let third = |r: &mut Room, method: &str, code: &str| {
        r.desk.typist.set_method(method, false).unwrap();
        let word = r.typed(1, code).candidates[2].text.clone();
        plain(r, TAB);
        plain(r, TAB);
        word
    };
    for key in [',', '*'] {
        let word = third(&mut r, im::PINYIN, "shi");
        let s = r.tap(1, key as i32);
        let mark = if key == ',' { "，" } else { "*" };
        assert_eq!((s.commit, s.taken), (format!("{word}{mark}"), true));
    }
    // on a later page too, turned to or come to, whose first is not the list's
    r.desk.set(settings(r#"{"PageSize": 3, "input_methods": ["shuangpin", "engine-wubi", "pinyin"]}"#)).unwrap();
    for (method, code) in [(im::PINYIN, "shi"), (im::SHUANGPIN, "ui"), (im::WUBI, "y")] {
        for turns in [&['=' as i32][..], &[KeySyms::DOWN; 3]] {
            r.desk.typist.set_method(method, false).unwrap();
            let first = r.typed(1, code).candidates[0].text.clone();
            let on = turns.iter().map(|k| plain(&mut r, (*k, 0))).last().unwrap();
            let word = on.candidates[0].text.clone();
            assert!(on.has_previous && on.highlighted == Some(0) && word != first, "{method} {on:?}");
            assert_eq!(r.tap(1, ',' as i32).commit, format!("{word}，"), "{method} {turns:?}");
        }
    }
    r.desk.typist.set_method(im::PINYIN, false).unwrap();
    // and 加词, which ends it by itself
    r.typed(1, "shi");
    let on = plain(&mut r, ('=' as i32, 0));
    let s = r.press(1, 'A' as i32, HARD | KeyStates::SHIFT, false);
    r.press(1, 'A' as i32, HARD | KeyStates::SHIFT, true);
    assert_eq!((s.commit, r.desk.take_to_add()), (on.candidates[0].text.clone(), on.candidates[0].text.clone()));
    // a digit and the letters as typed are as before
    let first = r.typed(1, "shi").candidates[0].text.clone();
    plain(&mut r, TAB);
    assert_eq!(r.tap(1, '1' as i32).commit, first);
    r.typed(1, "shi");
    plain(&mut r, TAB);
    assert_eq!(r.tap(1, KeySyms::RETURN).commit, "shi");
}

#[test]
fn shift_delete_forgets_the_candidate_the_highlight_was_moved_to() {
    let mut r = Room::new("highlight-forget");
    r.shown(1, told(1, false, false));
    let word = r.typed(1, "shi").candidates[1].text.clone();
    r.tap(1, '2' as i32);
    let s = r.typed(1, "shi");
    let at = s.candidates.iter().position(|c| c.text == word).unwrap();
    // what was picked last may be first
    let moved = if at == 0 {
        plain(&mut r, TAB);
        let none = r.press(1, KeySyms::DELETE, KeyStates::SHIFT, false);
        assert!(none.taken && none.tip.is_empty(), "the first is not the one highlighted: {none:?}");
        r.press(1, KeySyms::DELETE, KeyStates::SHIFT, true);
        plain(&mut r, SHIFT_TAB)
    } else {
        (0..at).map(|_| plain(&mut r, TAB)).last().unwrap()
    };
    assert_eq!(moved.highlighted, Some(at as u32));
    let done = r.press(1, KeySyms::DELETE, KeyStates::SHIFT, false);
    assert_eq!(done.tip, format!("已忘掉「{word}」学到的"));
}

#[test]
fn semicolon_and_quote_pick_the_second_and_third_where_they_are_no_code() {
    let mut r = Room::new("second-third");
    r.shown(1, told(1, false, false));
    let picks = |r: &mut Room, code: &str, key: char| {
        let all = r.typed(1, code).candidates;
        let s = r.tap(1, key as i32);
        let at = all.iter().position(|c| c.text == s.commit);
        r.tap(1, KeySyms::ESCAPE);
        (at, s.commit, s.preedit)
    };
    let methods = |r: &mut Room, method: &str, options: &[(&str, &str)]| {
        let mut all: Vec<_> = options.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        all.push(("PageSize".into(), "5".into()));
        r.desk.typist.set_options("HIGH", &all).unwrap();
        r.desk.typist.set_method(method, false).unwrap();
    };
    methods(&mut r, im::PINYIN, &[]);
    assert_eq!(picks(&mut r, "shi", ';').0, Some(1));
    // between two syllables
    assert_eq!(picks(&mut r, "xi", '\'').2, "xi'");
    methods(&mut r, im::SHUANGPIN, &[("ShuangpinProfile", "Xiaohe")]);
    assert_eq!(picks(&mut r, "ui", ';').0, Some(1));
    // 微软: `y;` is ying, and after a whole syllable it is a mark, as before
    methods(&mut r, im::SHUANGPIN, &[("ShuangpinProfile", "MS")]);
    assert_eq!(picks(&mut r, "y", ';').2, "y;");
    let (at, commit, _) = picks(&mut r, "ui", ';');
    assert!(at.is_none() && commit.ends_with('；'), "{commit}");
    // tables have neither in their codes
    methods(&mut r, "engine-wubi", &[]);
    let lists = |r: &mut Room, code: char| {
        let all = r.typed(1, &code.to_string()).candidates.len();
        r.tap(1, KeySyms::ESCAPE);
        all
    };
    let code = ('a'..='y').find(|c| lists(&mut r, *c) >= 3).unwrap().to_string();
    assert_eq!([';', '\''].map(|k| picks(&mut r, &code, k).0), [Some(1), Some(2)]);
}

#[test]
fn the_pair_of_keys_set_turns_the_page_and_none_does_until_then() {
    let mut r = Room::new("page-keys");
    for (set, back, on, marks) in
        [("None", '[', ']', true), ("Brackets", '[', ']', false), ("CommaPeriod", ',', '.', false)]
    {
        r.desk.set(settings(&format!(r#"{{"PageSize": 5, "desk_page_keys": "{set}"}}"#))).unwrap();
        r.tap(1, KeySyms::ESCAPE);
        let first = r.typed(1, "shi");
        let next = r.tap(1, on as i32);
        if marks {
            assert!(next.preedit.is_empty() || !next.commit.is_empty(), "{next:?}");
            continue;
        }
        assert!(next.taken && next.has_previous && next.commit.is_empty(), "{set}: {next:?}");
        assert_eq!(r.tap(1, back as i32).candidates, first.candidates);
        let same = r.tap(1, back as i32);
        assert_eq!((same.candidates, same.commit.as_str(), same.taken), (first.candidates, "", true));
        r.tap(1, KeySyms::ESCAPE);
        // with nothing typed they are marks
        assert!(!r.tap(1, back as i32).commit.contains(back), "{set}");
        r.tap(1, KeySyms::ESCAPE);
    }
}

#[test]
fn a_phones_hardware_keyboard_has_none_of_a_desktops_keys_over_the_candidates() {
    let mut r = Room::new("phones-keys");
    r.desk.which = Shortcuts::All;
    r.desk.set(settings(r#"{"desk_page_keys": "Brackets"}"#)).unwrap();
    // `]` leaves its marks to pick from
    for (key, ends) in [(KeySyms::DOWN, false), (KeySyms::TAB, false), (';' as i32, true), (']' as i32, true)] {
        let first = r.typed(1, "shi");
        let s = r.tap(1, key);
        let went = s.commit.starts_with(first.candidates[0].text.as_str());
        assert_eq!((went, s.commit.is_empty()), (ends, !ends), "{key:#x}: {s:?}");
        assert!(s.highlighted.unwrap_or(0) == 0 && !s.has_previous, "{key:#x}: {s:?}");
        r.tap(1, KeySyms::ESCAPE);
        r.tap(1, KeySyms::ESCAPE);
    }
}

#[test]
fn characters_found_by_name_have_no_numbers_as_a_digit_is_typed_there() {
    let mut r = Room::new("by-name");
    r.shown(1, told(1, false, false));
    assert!(r.press(1, 'U' as i32, KeyStates::CTRL | KeyStates::ALT | KeyStates::SHIFT, false).taken);
    let found = r.typed(1, "arrow");
    assert!(found.candidates.len() > 1, "{found:?}");
    assert!(found.candidates.iter().all(|c| c.label.is_empty()), "{found:?}");
    assert!(r.tap(1, '1' as i32).commit.is_empty());
}

#[test]
fn a_word_is_added_from_the_characters_just_typed() {
    let mut r = Room::new("add-word");
    r.shown(1, told(1, false, false));
    let asked_in = |r: &mut Room, context: u32| {
        let all = HARD | KeyStates::SHIFT;
        let s = r.press(context, 'A' as i32, all, false);
        r.press(context, 'A' as i32, all, true);
        assert!(s.taken);
        assert_eq!(r.desk.opens_settings(), Some(ADD_WORD));
        (s.commit, r.desk.take_to_add())
    };
    let asked = |r: &mut Room| asked_in(r, 1);
    let word_in = |r: &mut Room, context: u32, code: &str| {
        let s = r.typed(context, code);
        assert_eq!(s.preedit, "");
        s.commit
    };
    let word = |r: &mut Room, code: &str| word_in(r, 1, code);
    assert_eq!(asked(&mut r).1, "", "nothing typed yet");
    let two = word(&mut r, "ni ") + &word(&mut r, "shi ");
    assert_eq!(asked(&mut r).1, two);
    assert_eq!(r.desk.take_to_add(), "", "given once");
    // a character deleted in the program is none of it, and what is still typed goes in
    r.tap(1, KeySyms::BACKSPACE);
    r.typed(1, "hao");
    let (went, all) = asked(&mut r);
    assert!(!went.is_empty() && all == format!("{}{went}", two.chars().next().unwrap()), "{went} {all}");
    // from the menu, which takes the program's field away
    let last = word(&mut r, ", ni ");
    let last = last.trim_start_matches('，').to_owned();
    r.shown(1, Request::Focus { context: None, field: Kind::default() });
    r.shown(1, Request::MenuPick { context: None, id: ADD_WORD.into() });
    assert_eq!((r.desk.opens_settings(), r.desk.take_to_add()), (Some(ADD_WORD), last));
    // the program made its field anew as it had it back from the menu, as Windows 11's Notepad does; once, and not for keys
    r.shown(1, told(2, false, false));
    let last = word_in(&mut r, 2, "ni ");
    let from_menu = |r: &mut Room, context: u32| {
        r.shown(1, Request::Focus { context: None, field: Kind::default() });
        r.shown(1, told(context, false, false));
        r.shown(1, Request::MenuPick { context: Some(context), id: ADD_WORD.into() });
        assert_eq!(r.desk.opens_settings(), Some(ADD_WORD));
        r.desk.take_to_add()
    };
    assert_eq!(from_menu(&mut r, 3), last);
    assert!(r.hello(2, 2));
    r.shown(2, told(1, false, true));
    assert_eq!(from_menu(&mut r, 4), "", "the settings had the focus since");
    word_in(&mut r, 4, "ni ");
    r.shown(2, told(2, false, false));
    r.shown(2, Request::MenuPick { context: Some(2), id: ADD_WORD.into() });
    assert_eq!(
        (r.desk.opens_settings(), r.desk.take_to_add().as_str()),
        (Some(ADD_WORD), ""),
        "typed in another program"
    );
    r.shown(1, told(4, false, false));
    word_in(&mut r, 4, "ni ");
    r.shown(1, told(5, false, false));
    assert_eq!(asked_in(&mut r, 5).1, "");
    // another key of the program's, a long text, another field and one that is not to be learned from
    r.shown(1, told(1, false, false));
    word(&mut r, "ni ");
    r.tap(1, 0xff51);
    assert_eq!(asked(&mut r).1, "");
    let long: String = (0..6).map(|_| word(&mut r, "nihao ")).collect();
    assert_eq!(asked(&mut r).1, long.chars().skip(4).collect::<String>());
    r.shown(1, told(2, false, false));
    assert_eq!(asked_in(&mut r, 2).1, "");
    r.shown(1, told(3, false, true));
    word_in(&mut r, 3, "ni ");
    assert_eq!(asked_in(&mut r, 3).1, "");
}

#[test]
fn of_one_connection_for_all_programs_the_characters_just_typed_stay_in_the_one_they_were_typed_in() {
    let mut r = Room::new("add-word-of");
    let enter = |r: &mut Room, context: u32, of: u64| {
        let field = Kind { program: Program::Ordinary, of, ..Kind::default() };
        r.shown(1, Request::Focus { context: None, field: Kind::default() });
        r.shown(1, Request::Focus { context: Some(context), field });
    };
    let from_menu = |r: &mut Room, context: u32| {
        r.shown(1, Request::MenuPick { context: Some(context), id: ADD_WORD.into() });
        assert_eq!(r.desk.opens_settings(), Some(ADD_WORD));
        r.desk.take_to_add()
    };
    // (what each field says of its program, whether the second is to have what was typed in the first)
    for (n, (first, second, has)) in
        [(7, 7, true), (7, 8, false), (0, 0, false), (7, 0, false), (0, 7, false)].into_iter().enumerate()
    {
        let context = 10 * (n as u32 + 1);
        enter(&mut r, context, first);
        let typed = r.typed(context, "ni ").commit;
        enter(&mut r, context, first);
        // one that is not known may be another behind the same field, as GNOME has one for all
        let same = if first == 0 { "" } else { &typed };
        assert_eq!(from_menu(&mut r, context), same, "the same field: {first}");
        r.tap(context, KeySyms::RETURN);
        let typed = r.typed(context, "ni ").commit;
        enter(&mut r, context + 1, second);
        assert_eq!(from_menu(&mut r, context + 1), if has { &typed } else { "" }, "{first} {second}");
    }
    // by way of another
    enter(&mut r, 1, 7);
    r.typed(1, "ni ");
    enter(&mut r, 2, 8);
    enter(&mut r, 3, 7);
    assert_eq!(from_menu(&mut r, 3), "");
}

#[test]
fn of_a_connection_a_program_the_characters_just_typed_are_its_own_with_no_field_too() {
    let mut r = Room::new("add-word-no-field");
    assert!(r.hello(2, 2));
    let from_menu = |r: &mut Room, connection: u32, context: Option<u32>| {
        r.shown(connection, Request::MenuPick { context, id: ADD_WORD.into() });
        assert_eq!(r.desk.opens_settings(), Some(ADD_WORD));
        r.desk.take_to_add()
    };
    let no_field = || Request::Focus { context: None, field: Kind::default() };
    r.shown(1, told(1, false, false));
    let typed = r.typed(1, "ni ").commit;
    // the menu has the focus; the field is the same as it comes back
    r.shown(1, no_field());
    assert_eq!(from_menu(&mut r, 1, None), typed);
    r.shown(1, told(1, false, false));
    assert_eq!(from_menu(&mut r, 1, Some(1)), typed, "the same connection and field");
    // a program with no field in front, whether or not the first has said that it lost its own
    assert_eq!(from_menu(&mut r, 2, None), "", "typed in another program");
    r.shown(1, told(1, false, false));
    r.shown(1, no_field());
    assert_eq!(from_menu(&mut r, 2, None), "", "typed in another program, none held");
    assert_eq!(from_menu(&mut r, 1, None), typed, "the first asks again");
    // the program made its field anew before the menu took the focus
    r.shown(1, told(1, false, false));
    r.tap(1, KeySyms::RETURN);
    let typed = r.typed(1, "ni ").commit;
    r.shown(1, told(2, false, false));
    r.shown(1, no_field());
    assert_eq!(from_menu(&mut r, 2, None), "", "typed in another program, in a field made anew");
    assert_eq!(from_menu(&mut r, 1, None), typed, "a field made anew");
    assert_eq!(from_menu(&mut r, 2, None), "", "and still not another's");
}

#[test]
fn the_characters_just_typed_are_kept_no_longer_than_a_word_can_be_made_of_them() {
    let mut r = Room::new("add-word-kept");
    let types = |r: &mut Room, context: u32| {
        r.shown(1, told(context, false, false));
        let last = r.typed(context, "ni ").commit;
        assert!(kept(r));
        last
    };
    fn kept(r: &mut Room) -> bool {
        r.desk.typed_left(Instant::now()).is_some()
    }
    r.shown(1, told(1, false, false));
    // the program ended what was typed, and the cursor may be anywhere
    types(&mut r, 1);
    r.shown(1, Request::Reset { context: 1 });
    assert!(!kept(&mut r), "reset");
    // another text before the cursor, and the same
    let last = types(&mut r, 1);
    let before = |r: &mut Room, text: String| r.say(1, Request::Before { context: 1, text: text.into() });
    before(&mut r, format!("说{last}"));
    assert!(kept(&mut r), "the same");
    before(&mut r, "别处".into());
    assert!(!kept(&mut r), "elsewhere");
    // no field held, as while the menu is open; then another, or the same turned into one not to be learned from
    types(&mut r, 1);
    r.shown(1, Request::Focus { context: None, field: Kind::default() });
    assert!(kept(&mut r));
    r.shown(1, told(2, false, false));
    assert!(kept(&mut r), "another field, which may be the same made anew");
    r.tap(2, 0xff51);
    assert!(!kept(&mut r), "a key there");
    types(&mut r, 1);
    r.shown(1, told(1, true, false));
    assert!(!kept(&mut r), "a password");
    types(&mut r, 1);
    r.desk.gone(1);
    assert!(!kept(&mut r), "the program gone");
    // after a while
    let mut r = Room::new("add-word-old");
    types(&mut r, 1);
    assert_eq!(r.desk.typed_left(Instant::now() + crate::before::JUST_FOR), None);
    assert!(!kept(&mut r), "old");
    // 不用我的输入习惯
    types(&mut r, 1);
    r.desk.set(settings(r#"{"learning.use_habits": false}"#)).unwrap();
    assert!(!kept(&mut r), "habits put aside");
    r.typed(1, "ni ");
    assert!(!kept(&mut r), "none meanwhile");
}

#[test]
fn a_click_told_of_as_a_key_of_no_name_parts_two_words() {
    let mut r = Room::new("clicked");
    r.shown(1, told(1, false, false));
    r.typed(1, "ni ");
    let key = Key { sym: 0xff_ffff, ..Key::default() };
    assert_eq!(r.say(1, Request::Seen { context: 1, key }), None);
    let last = r.typed(1, "shi ").commit;
    r.press(1, 'A' as i32, HARD | KeyStates::SHIFT, false);
    assert_eq!(r.desk.take_to_add(), last);
}

#[test]
fn the_characters_a_word_is_asked_for_of_wait_for_the_page_alone() {
    let ask = |name: &str| {
        let mut r = Room::new(name);
        r.shown(1, told(1, false, false));
        let last = r.typed(1, "ni ").commit;
        r.press(1, 'A' as i32, HARD | KeyStates::SHIFT, false);
        r.press(1, 'A' as i32, HARD | KeyStates::SHIFT, true);
        assert_eq!(r.desk.opens_settings(), Some(ADD_WORD));
        (r, last)
    };
    // the page's own field has the focus as it comes to the front, before it asks
    let (mut r, last) = ask("asked-page");
    r.shown(1, told(2, false, false));
    assert_eq!(r.desk.take_to_add(), last);
    let (mut r, _) = ask("asked-typed-elsewhere");
    r.shown(1, told(2, false, false));
    r.tap(2, KeySyms::BACKSPACE);
    assert_eq!(r.desk.take_to_add(), "", "another field is typed in");
    let (mut r, _) = ask("asked-put-elsewhere");
    r.shown(1, told(2, false, false));
    r.typed(2, "shi ");
    assert_eq!(r.desk.take_to_add(), "", "a word went into another field");
    let (mut r, _) = ask("asked-secret");
    r.shown(1, told(2, true, false));
    assert_eq!(r.desk.take_to_add(), "");
    // on Windows the page's own field says it is a private window's
    let (mut r, last) = ask("asked-page-private");
    r.shown(1, told(2, false, true));
    r.press(2, 'A' as i32, HARD | KeyStates::SHIFT, true);
    r.press(2, 0xffe3, 0, true);
    assert_eq!(r.desk.take_to_add(), last);
    for code in ["n", ",", "ni "] {
        let (mut r, _) = ask("asked-private");
        r.shown(1, told(2, false, true));
        r.typed(2, code);
        assert_eq!(r.desk.take_to_add(), "", "{code} was typed in a private field");
    }
    let (mut r, _) = ask("asked-gone");
    r.desk.gone(1);
    assert_eq!(r.desk.take_to_add(), "", "the program gone");
    // five minutes of its own, whatever is typed on in the field
    let (mut r, last) = ask("asked-old");
    std::thread::sleep(Duration::from_millis(60));
    r.typed(1, "shi ");
    let end = Instant::now() + crate::before::JUST_FOR;
    assert!(r.desk.typed_left(end - Duration::from_millis(30)).is_some(), "what was typed since is kept");
    assert_eq!(r.desk.take_to_add(), "", "{last} is older");
}

// `word` picked by its number on the page it is on, as the user finds it
fn pick_by_number(r: &mut Room, word: &str) -> Shown {
    for _ in 0..40 {
        let page = r.shown(1, told(1, false, false));
        if let Some(at) = page.candidates.iter().position(|c| c.text == word) {
            return r.tap(1, '1' as i32 + at as i32);
        }
        assert!(page.has_next, "{word} is not offered");
        r.tap(1, '=' as i32);
    }
    panic!("{word} is not offered");
}

#[test]
fn a_word_picked_in_two_pieces_twice_comes_whole_the_third_time() {
    let mut r = Room::new("two-pieces");
    r.shown(1, told(1, false, false));
    let pieces = ["shi", "ren"].map(|code| {
        let c = r.typed(1, code).candidates[2].text.clone();
        r.tap(1, KeySyms::ESCAPE);
        c
    });
    let word = pieces.concat();
    let typed = |r: &mut Room| r.typed(1, "shiren");
    let learned = |r: &Room| -> Vec<String> {
        r.desk.typist.user_words(youmo_typist::typist::WordKind::Learned).unwrap().into_iter().map(|w| w.text).collect()
    };
    for time in 0..2 {
        assert!(!learned(&r).contains(&word), "before it is typed twice: {time}");
        typed(&mut r);
        assert_eq!(pick_by_number(&mut r, &pieces[0]).commit, "");
        assert_eq!(pick_by_number(&mut r, &pieces[1]).commit, word);
        r.tap(1, ',' as i32);
    }
    assert!(learned(&r).contains(&word));
    assert_eq!(typed(&mut r).candidates[0].text, word);
    assert_eq!(r.tap(1, KeySyms::SPACE).commit, word);
}

#[test]
fn what_was_done_to_a_candidate_is_taken_back_from_the_next_card() {
    let mut r = Room::new("card-undo");
    r.shown(1, told(7, false, false));
    let word = r.typed(7, "shi").candidates[1].text.clone();
    let blocks = held(&mut r, 1, &word);
    assert!(blocks.rows.iter().all(|r| r.text != "撤销"), "nothing done yet: {blocks:?}");
    let sure = r.choose(row(&blocks, "屏蔽")).card.unwrap();
    let done = r.choose(row(&sure, "确定屏蔽"));
    assert_eq!(done.tip, format!("已屏蔽「{word}」"));
    assert!(done.candidates.iter().all(|c| c.text != word));
    // from any candidate's, and of another word typed
    r.tap(7, KeySyms::ESCAPE);
    let other = r.typed(7, "ni").candidates[0].text.clone();
    let card = held(&mut r, 0, &other);
    let undo = card.rows.last().unwrap();
    assert_eq!((undo.text.as_str(), undo.comment.clone()), ("撤销", done.tip));
    r.choose(undo.id.unwrap());
    r.tap(7, KeySyms::ESCAPE);
    assert!(r.typed(7, "shi").candidates.iter().any(|c| c.text == word));
    let first = r.shown(1, told(7, false, false)).candidates[0].text.clone();
    assert!(held(&mut r, 0, &first).rows.iter().all(|r| r.text != "撤销"), "once");
}

#[test]
fn what_was_done_to_a_candidate_is_taken_back_after_its_word_was_typed_again() {
    use youmo_typist::typist::ItemList;
    for (name, asks) in [("固定首位", None), ("往后排", None), ("屏蔽", Some("确定屏蔽"))] {
        let mut r = Room::new("card-undo-typed");
        r.shown(1, told(7, false, false));
        let index = if name == "往后排" { 0 } else { 1 };
        let word = r.typed(7, "shi").candidates[index].text.clone();
        let mut card = held(&mut r, index as u32, &word);
        if asks.is_some() {
            let line = row(&card, name);
            card = *r.choose(line).card.unwrap();
        }
        let done = r.choose(row(&card, asks.unwrap_or(name))).tip;
        let kept = |r: &Room| {
            let of = |what| r.desk.typist.list_items(what).unwrap().len();
            (
                of(ItemList::Pins),
                of(ItemList::Demoted),
                r.desk.typist.user_words(youmo_typist::typist::WordKind::Blocked).unwrap().len(),
            )
        };
        assert_ne!(kept(&r), (0, 0, 0), "{name}");
        // what is first now, the word itself where it is pinned, and a word more
        assert_ne!(r.tap(7, KeySyms::SPACE).commit, "", "{name}");
        r.typed(7, "ni");
        assert_ne!(r.tap(7, KeySyms::SPACE).commit, "", "{name}");
        let other = r.typed(7, "hao").candidates[0].text.clone();
        let card = held(&mut r, 0, &other);
        let undo = card.rows.last().unwrap();
        assert_eq!((undo.text.as_str(), &undo.comment), ("撤销", &done), "{name}");
        assert_eq!(r.choose(undo.id.unwrap()).tip, "", "{name}");
        assert_eq!(kept(&r), (0, 0, 0), "{name}");
        r.tap(7, KeySyms::ESCAPE);
        assert!(r.typed(7, "shi").candidates.iter().any(|c| c.text == word), "{name}");
    }
}

#[test]
fn a_word_deleted_from_its_card_comes_back_after_more_was_typed() {
    let mut r = Room::new("card-undo-deleted");
    r.shown(1, told(7, false, false));
    let word = "诗狮";
    r.desk.typist.put_word(word, "shi shi", false).unwrap();
    let at = |r: &mut Room| {
        r.tap(7, KeySyms::ESCAPE);
        r.typed(7, "shishi").candidates.iter().position(|c| c.text == word)
    };
    let index = at(&mut r).unwrap() as u32;
    let card = held(&mut r, index, word);
    r.choose(row(&card, "删除"));
    assert_eq!(at(&mut r), None);
    assert_ne!(r.tap(7, KeySyms::SPACE).commit, "");
    let first = r.typed(7, "ni").candidates[0].text.clone();
    let card = held(&mut r, 0, &first);
    assert_eq!(r.choose(row(&card, "撤销")).tip, "");
    assert!(at(&mut r).is_some());
}

#[test]
fn what_can_no_longer_be_taken_back_is_not_offered() {
    use youmo_typist::typist::ItemList;
    let mut r = Room::new("card-undo-gone");
    r.shown(1, told(7, false, false));
    let word = r.typed(7, "shi").candidates[1].text.clone();
    let card = held(&mut r, 1, &word);
    r.choose(row(&card, "固定首位"));
    let pins = r.desk.typist.list_items(ItemList::Pins).unwrap();
    assert_eq!(r.desk.typist.remove_items(ItemList::Pins, &pins).unwrap(), 1);
    r.tap(7, KeySyms::ESCAPE);
    let first = r.typed(7, "ni").candidates[0].text.clone();
    assert!(held(&mut r, 0, &first).rows.iter().all(|r| r.text != "撤销"), "unpinned in the settings since");
}

#[test]
fn the_report_of_a_candidate_is_copied_where_there_is_a_clipboard() {
    static PUT: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());
    let mut r = Room::new("card-copy");
    r.shown(1, told(7, false, false));
    let word = r.typed(7, "ni").candidates[0].text.clone();
    let copies = |r: &mut Room| {
        let why = row(&held(r, 0, &word), "为什么排在这");
        r.choose(why).card.unwrap().rows.into_iter().find(|r| r.text == "复制给开发者").and_then(|r| r.id)
    };
    assert_eq!(copies(&mut r), None, "a shell with no clipboard");
    r.choose(u32::MAX);
    r.desk.set_clipboard(Some(|text| {
        text.clone_into(&mut PUT.lock().unwrap());
        true
    }));
    let copy = copies(&mut r).unwrap();
    let done = r.choose(copy);
    assert_eq!((done.tip.as_str(), done.preedit.as_str()), ("已复制：这串键的候选和次数，不含你打的别的内容", "ni"));
    assert!(PUT.lock().unwrap().contains(&word));
    r.desk.set_clipboard(Some(|_| false));
    let copy = copies(&mut r).unwrap();
    assert_eq!(r.choose(copy).tip, "没复制成，再试一次");
}

impl Room {
    // a key told to be the engine's, at which it then fails
    fn fails_at(&mut self, sym: i32) -> Shown {
        self.desk.typist.host_types_with("engine-cangjie");
        self.time += 20;
        let key = Key { sym, time_ms: self.time, ..Key::default() };
        let failures = self.desk.typist.failed_calls();
        let shown = self.shown(1, Request::Key { context: 1, key });
        assert_ne!(self.desk.typist.failed_calls(), failures);
        self.desk.typist.host_types_with("engine-pinyin");
        shown
    }
}

#[test]
fn a_key_the_engine_fails_at_leaves_the_letters_and_itself_once_and_the_next_word_is_right() {
    for (key, left) in [('h', "nihaoh"), (' ', "nihao "), (',', "nihao，")] {
        let mut r = Room::new(&format!("lacking-{}", key as i32));
        assert_eq!(r.typed(1, "nihao").preedit, "ni hao");
        let shown = r.fails_at(key as i32);
        // taken: a program that types what is not would put the key in a second time
        assert_eq!((shown.commit.as_str(), shown.taken, shown.preedit.as_str()), (left, true, ""), "{key:?}");
        assert_eq!(r.typed(1, "nihao").preedit, "ni hao");
        assert_eq!(r.typed(1, " ").commit.chars().count(), 2);
    }
}

#[test]
fn a_key_that_types_nothing_does_not_reach_the_program_with_the_letters_it_was_meant_for() {
    for sym in [KeySyms::RETURN, KeySyms::BACKSPACE, KeySyms::ESCAPE, KeySyms::LEFT] {
        let mut r = Room::new(&format!("lacking-{sym}"));
        r.typed(1, "nihao");
        let shown = r.fails_at(sym);
        assert_eq!((shown.commit.as_str(), shown.taken), ("nihao", true), "{sym:#x}");
    }
    // with nothing typed it is the program's
    let shown = Room::new("lacking-nothing").fails_at(KeySyms::RETURN);
    assert_eq!((shown.commit.as_str(), shown.taken), ("", false));
}

#[test]
fn what_went_in_before_the_failure_wins_over_the_letters() {
    let key = |sym, up| Request::Key { context: 1, key: Key { sym, up, ..Key::default() } };
    let ctrl = Request::Key { context: 1, key: Key { sym: 's' as i32, states: KeyStates::CTRL, ..Key::default() } };
    let went = |commit: &str, done| Went { commit: commit.into(), done, ..Went::default() };
    let next = |preedit: &str| Went { preedit: preedit.into(), ..went("工", true) };
    let comma = ',' as i32;
    for (went, request, commit, taken) in [
        // the mark is in it, and after a word picked before it, not yet
        (went("你好，", true), key(comma, false), "你好，", true),
        (went("你好", false), key(comma, false), "你好,", true),
        (went("", false), key(comma, false), "nihao,", true),
        // a mark with no Chinese one, left to be typed after the word
        (went("你好", false), key('@' as i32, false), "你好@", true),
        // turned by its release, which stays the program's
        (went("nihao", false), key(SHIFTS[0], true), "nihao", false),
        // the mark or the digit alone went in
        (went("，", true), key(comma, false), "nihao，", true),
        (went("1", true), key('1' as i32, false), "nihao1", true),
        (Went { preedit: "ni hao".into(), ..went("，", true) }, key(comma, false), "nihao，", true),
        // a table's code that ended the one before
        (next("a"), key('a' as i32, false), "工a", true),
        // these stay the program's
        (went("", false), key(comma, true), "nihao", false),
        (went("", false), key(SHIFTS[0], false), "nihao", false),
        (went("", false), ctrl, "nihao", false),
        (went("你好", true), Request::Pick { context: 1, page: 1, index: 0 }, "你好", false),
        (went("😀", true), Request::Pick { context: 1, page: 1, index: 0 }, "😀", false),
    ] {
        let shown = left("ni hao", went, &request);
        assert_eq!((shown.commit.as_str(), shown.taken), (commit, taken), "{request:?}");
    }
    // a mark's candidates open, a letter ends them
    let shown = left("", went("，", false), &key('n' as i32, false));
    assert_eq!((shown.commit.as_str(), shown.taken), ("，n", true));
}

#[test]
fn a_session_that_fails_itself_leaves_the_letters_types_on_and_its_error_has_none_of_them() {
    crate::errors::listen();
    let last = Key { sym: 'k' as i32, time_ms: 1_000, ..Key::default() };
    // another test's engine in this process may take the lines first
    let told = (0..20).any(|n| {
        let mut r = Room::new(&format!("fails-{n}"));
        r.typed(1, "u");
        crate::errors::take();
        // the characters by their parts are read at the second letter
        r.desk.typist.fails_opening(true);
        let shown = r.shown(1, Request::Key { context: 1, key: last });
        assert_eq!((shown.commit.as_str(), shown.taken, shown.preedit.as_str()), ("uk", true, ""));
        let lines = crate::errors::take();
        assert!(!lines.iter().any(|l| l.contains("uk")), "{lines:?}");
        r.desk.typist.fails_opening(false);
        assert_eq!(r.typed(1, "nihao").preedit, "ni hao");
        assert_eq!(r.typed(1, " ").commit.chars().count(), 2);
        lines.iter().any(|l| l.starts_with("Error: a request failed: Panic, onEvent engine-pinyin"))
    });
    assert!(told);
}

#[test]
fn a_pick_or_a_turned_mode_that_fails_leaves_the_letters_and_a_reset_none() {
    let of = |what: &str| {
        let mut r = Room::new(&format!("lost-{what}"));
        r.typed(1, "nihao");
        r.desk.typist.loses_the_engine();
        r
    };
    let mut r = of("pick");
    let page = r.page;
    assert_eq!(r.shown(1, Request::Pick { context: 1, page, index: 0 }).commit, "nihao");
    let mode = Request::Mode { context: Some(1), chinese: false };
    assert_eq!(of("mode").shown(1, mode).commit, "nihao");
    assert_eq!(of("reset").shown(1, Request::Reset { context: 1 }).commit, "");
}

#[test]
fn a_failure_with_no_key_costs_the_next_key_nothing() {
    let mut r = Room::new("lacking-between");
    // in the field already, the word before being over
    r.typed(1, "ni ");
    r.desk.typist.fails_between_keys("engine-cangjie");
    assert_eq!(r.typed(1, "nihao").preedit, "ni hao");
    assert_eq!(r.typed(1, " ").commit.chars().count(), 2);
}

#[test]
fn a_talk_is_told_the_users_words_and_what_is_likely_said() {
    use youmo_desk_voice::ask::{Ask, read_boundaries, read_log_probs, read_pick, read_words};
    let t = |s: &str| s.encode_utf16().collect::<Vec<u16>>();
    let typist = typist("voice-answers");
    typist.put_word("亭乩", "wo men", false).unwrap();
    let mut alike = crate::voice::Alike::default();
    let mut ask = |ask: &Ask| alike.answer(&typist.voice(), ask);
    let words = ask(&Ask::Words { chars: vec![t("亭")], habits: true });
    assert_eq!(read_words(&words).unwrap().hotwords, "亭 乩 :5.0");
    // the made-up pack reads no single character, so nothing sounds like the word
    let pick = Ask::Pick { text: t("我们"), before: Vec::new(), blocked: Vec::new() };
    assert_eq!(read_pick(&ask(&pick)), Some(t("我们")));
    assert!(read_log_probs(&ask(&Ask::LogProbs(vec![t("我们"), t("你好")]))).is_some_and(|l| l.len() == 2));
    assert!(read_boundaries(&ask(&Ask::Boundaries(vec![t("我们你好")]))).is_some_and(|b| b.len() == 1));
}

#[test]
fn how_speech_is_written_is_read_from_the_settings() {
    use youmo_desk_voice::line::Manner;
    use youmo_voice::{end::Mode, quiet::Sensitivity};
    let read = |json: &str| crate::settings::Settings::read(json.as_bytes()).unwrap();
    assert_eq!(read("{}").voice, Manner::default());
    let set = read(
        r#"{"voice_end_mark":"Drop","voice_marks_as_spaces":true,"voice_unit_symbols":true,"voice_sensitivity":"High"}"#,
    );
    let sensitivity = Sensitivity::High;
    let wanted = Manner { end: Mode::Drop, marks_as_spaces: true, units: true, sensitivity, ..Manner::default() };
    assert_eq!((set.voice, set.wrong), (wanted, Vec::<String>::new()));
}
