//! The keys' touches as Kotlin's ime-core takes them (parity/touch/, written by ime-eval's TouchParityTest): made-up
//! scripts and a device's recorded touches through `KeyGesture` on a virtual clock, everything the key was told in
//! order. Floats are their bits.

use youmo_board::hold::BackspaceHold;
use youmo_board::key_gesture::{Action, Event, Key, KeyGesture};
use youmo_board::posted::NEVER;

struct TestKey {
    told: Vec<String>,
    now: i64,
    timer: i64,
    size: (i32, i32),
    delay: i64,
    enabled: bool,
    takes: i32,
    long_now: bool,
    long_takes: bool,
    long_cancels: bool,
    swipes_off: bool,
    repeat_stops: bool,
}

fn bit(on: bool) -> &'static str {
    if on { "1" } else { "0" }
}

fn bits(v: f32) -> String {
    if v.is_nan() { "nan".into() } else { format!("{:x}", v.to_bits()) }
}

fn places(g: &KeyGesture) -> String {
    let (c, f) = (g.click_at(), g.fell_at());
    format!("{},{},{},{},{}", bits(c.across), bits(c.down), bits(f.across), bits(f.down), g.touch_pointer())
}

impl TestKey {
    fn tell(&mut self, what: impl Into<String>) {
        self.told.push(what.into());
    }

    fn time(&self, at: i64) -> String {
        if at == NEVER { "never".into() } else { format!("+{}", at - self.now) }
    }

    fn answer(&mut self, f: &[&str]) {
        let on = |i: usize| f[i] == "1";
        self.enabled = on(1);
        self.takes = f[2].parse().unwrap();
        self.long_now = on(3);
        self.long_takes = on(4);
        self.long_cancels = on(5);
        self.swipes_off = on(6);
        self.repeat_stops = on(7);
    }

    fn wake(&mut self, g: &mut KeyGesture) {
        let now = self.now;
        self.timer = g.wake(self, now);
        self.tell(format!("woken {}", self.time(self.timer)));
    }

    fn pass(&mut self, g: &mut KeyGesture, ms: i64) {
        let end = self.now + ms;
        while self.timer <= end {
            self.now = self.timer;
            self.wake(g);
        }
        self.now = end;
    }

    fn hold(&mut self, hold: &BackspaceHold, what: &str, composing: bool) {
        match what {
            "press" => hold.press(composing),
            "repeat" => self.tell(format!("goes {}", bit(hold.repeat(composing)))),
            _ => hold.taken(),
        }
        self.tell(format!("stopped {}", bit(hold.stopped())));
    }
}

impl Key for TestKey {
    fn size(&self) -> (i32, i32) {
        self.size
    }
    fn enabled(&self) -> bool {
        self.enabled
    }
    fn uptime_ms(&self) -> i64 {
        self.now
    }
    fn long_press_delay_ms(&self) -> i64 {
        self.delay
    }
    fn wake_at(&mut self, at_ms: i64) {
        self.timer = at_ms;
        self.tell(format!("wakeAt {}", self.time(at_ms)));
    }
    fn buzz(&mut self, long_press: bool) {
        self.tell(format!("buzz {}", bit(long_press)));
    }
    fn sound(&mut self) {
        self.tell("sound");
    }
    fn show_pressed(&mut self, pressed: bool) {
        self.tell(format!("pressed {}", bit(pressed)));
    }
    fn hotspot(&mut self, _x: f32, _y: f32) {
        self.tell("hotspot");
    }
    fn click(&mut self, g: &mut KeyGesture) {
        self.tell(format!("click {}", places(g)));
    }
    fn long_click(&mut self, g: &mut KeyGesture) -> bool {
        self.tell(format!("long {}", places(g)));
        if self.long_cancels {
            g.cancel_gestures(self);
        }
        self.long_takes
    }
    fn double_tap(&mut self, g: &mut KeyGesture) {
        self.tell(format!("double {}", places(g)));
    }
    fn repeat(&mut self, g: &mut KeyGesture) {
        self.tell("repeat");
        if self.repeat_stops {
            g.cancel_gestures(self);
        }
    }
    fn on_gesture(&mut self, g: &mut KeyGesture, e: &Event) -> bool {
        self.tell(format!(
            "{:?} {} {},{} {},{},{} {},{} {}{}{}{} {}",
            e.kind,
            bit(e.consumed),
            bits(e.x),
            bits(e.y),
            e.count_x,
            e.count_y,
            e.count_cross_y,
            e.total_x,
            e.total_y,
            bit(e.cancelled),
            bit(e.swiped_y),
            bit(e.tap_gone),
            bit(e.last_finger),
            places(g)
        ));
        self.takes >> (e.kind as i32) & 1 == 1
    }
    fn long_press_now(&self) -> bool {
        self.long_now
    }
    fn swipes_off(&self) -> bool {
        self.swipes_off
    }
    fn hold_began(&mut self, gesture: &mut KeyGesture) {
        self.tell(format!("began {}", bit(gesture.hold().stopped())));
    }
}

fn set(g: &mut KeyGesture, f: &[&str]) {
    let on = |i: usize| f[i] == "1";
    let number = |i: usize| f[i].parse::<f32>().unwrap();
    g.long_press_feedback = on(11);
    let s = g.settings();
    s.long_press = on(1);
    s.repeat = on(2);
    s.swipe = on(3);
    s.swipe_repeat = on(4);
    s.double_tap = on(5);
    s.axis_lock = on(6);
    s.swipe_threshold_x = number(7);
    s.swipe_threshold_y = number(8);
    s.cross_step_y = number(9);
    s.cancel_distance_keys = number(10);
}

fn line(key: &mut TestKey, g: &mut KeyGesture, line: &str) -> String {
    key.told.clear();
    let f: Vec<&str> = line.split(' ').collect();
    let number = |i: usize| f[i].parse::<f32>().unwrap();
    match f[0] {
        "new" => {
            key.timer = NEVER;
            *g = KeyGesture::new(number(1));
            key.size = (f[2].parse().unwrap(), f[3].parse().unwrap());
            key.delay = f[4].parse().unwrap();
            key.answer(&["answer", "1", "0", "1", "1", "0", "0", "0"]);
        }
        "set" => set(g, &f),
        "answer" => key.answer(&f),
        "hold" => key.hold(&g.hold().clone(), f[1], f[2] == "1"),
        word => {
            key.pass(g, f[f.len() - 1].parse().unwrap());
            let action = match word {
                "down" => Some(Action::Down),
                "move" => Some(Action::Move),
                "up" => Some(Action::Up),
                "cancel" => Some(Action::Cancel),
                _ => None,
            };
            match (word, action) {
                (_, Some(action)) => {
                    let now = key.now;
                    let took = g.on_touch(key, action, number(1), number(2), f[3].parse().unwrap(), now);
                    key.tell(format!("= {}", bit(took)));
                }
                ("stop", _) => g.cancel_gestures(key),
                ("tap", _) => g.tap(key, number(1), number(2)),
                ("wake", _) => key.wake(g),
                _ => panic!("{line}"),
            }
        }
    }
    if key.told.is_empty() { "-".into() } else { key.told.join("; ") }
}

fn same(name: &str) {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../parity/touch");
    let input = std::fs::read_to_string(format!("{dir}/{name}-in.txt")).unwrap();
    let expected = std::fs::read_to_string(format!("{dir}/{name}.tsv")).unwrap();
    assert_eq!(input.lines().count(), expected.lines().count(), "{name}: line count");
    let mut key = TestKey {
        told: Vec::new(),
        now: 1000,
        timer: NEVER,
        size: (0, 0),
        delay: 0,
        enabled: true,
        takes: 0,
        long_now: true,
        long_takes: true,
        long_cancels: false,
        swipes_off: false,
        repeat_stops: false,
    };
    let mut g = KeyGesture::new(0.0);
    for (i, (l, e)) in input.lines().zip(expected.lines()).enumerate() {
        assert_eq!(line(&mut key, &mut g, l), e, "{name}.tsv line {}: {l}", i + 1);
    }
}

#[test]
fn key_gesture_as_kotlin() {
    same("key-gesture");
}

#[test]
fn recorded_touches_as_kotlin() {
    same("key-gesture-recorded");
}
