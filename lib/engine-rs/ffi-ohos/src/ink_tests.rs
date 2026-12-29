//! Handwriting over a typist on the parity fixture: the recognizer's thread with made-up recognizers, its edges (a
//! run outlasting its field, its pack or the keyboard), the runtime's C door with a library made here, and what is
//! written and pressed held to the Kotlin keyboard's order and host (parity/touch/ink-typed*, by the app's
//! InkKeysParityTest).

use crate::ink::{Handwriting, Library, Recognizer, Turn, recognizer};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use youmo_board::handwriting::{Stroke, Writes};
use youmo_board::ink_keys::InkAction;
use youmo_engine::handwriting::InkReading;
use youmo_engine::runtime::im;
use youmo_engine::text::u16s;
use youmo_pack::DataSource;
use youmo_pack::testing::{scratch, stored_zip};
use youmo_typist::typist::{Key, Reply, Typist};

fn pack(name: &str, more: &[(&str, &[u8])]) -> PathBuf {
    let p = scratch(name).join("text.youmopack");
    let data = std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("../parity/fixture.data")).unwrap();
    let mut files = vec![("manifest.json", b"{}".as_slice()), ("engine/pinyin.data", &data)];
    files.extend(more);
    std::fs::write(&p, stored_zip(&files)).unwrap();
    p
}

fn typist(pack: &Path) -> Typist {
    Typist::open(pack, None, 0, Duration::ZERO).unwrap()
}

/// What a made-up recognizer does, and what it tells.
#[derive(Default)]
struct Plan {
    log: Mutex<Vec<String>>,
    // a run waits for one of these
    gate: Mutex<Option<Receiver<()>>>,
    refuses: Mutex<bool>,
}

impl Plan {
    fn say(&self, what: String) {
        self.log.lock().unwrap().push(what);
    }

    fn log(&self) -> Vec<String> {
        self.log.lock().unwrap().clone()
    }
}

struct Fake(Arc<Plan>);

impl Drop for Fake {
    fn drop(&mut self) {
        self.0.say("closed".to_string());
    }
}

impl Recognizer for Fake {
    fn read(&mut self, strokes: &[Stroke]) -> Result<InkReading, String> {
        self.0.say(format!("read {}", strokes.len()));
        if let Some(gate) = &*self.0.gate.lock().unwrap() {
            gate.recv().unwrap();
        }
        match strokes.len() {
            7 => Err("not read".to_string()),
            8 => panic!("made up"),
            n => Ok(InkReading::new(vec![u16s(["一", "二", "三"][n - 1])], vec![-0.5])),
        }
    }
}

struct Desk {
    ink: Handwriting,
    typist: Typist,
    plan: Arc<Plan>,
    // the recognizer's thread's notices, and those from the keyboard's
    noticed: Receiver<()>,
    asked_again: Receiver<()>,
    field: String,
    told: usize,
    learning: bool,
    done: Vec<u32>,
}

impl Desk {
    fn new(name: &str) -> Desk {
        let plan = Arc::new(Plan::default());
        let (notice, noticed) = channel();
        let (again, asked_again) = channel();
        let p = plan.clone();
        let load = move |_: &DataSource| -> Result<Box<dyn Recognizer>, String> {
            p.say("load".to_string());
            if *p.refuses.lock().unwrap() { Err("refused".to_string()) } else { Ok(Box::new(Fake(p.clone()))) }
        };
        let mut ink = Handwriting::new(load, move || {
            let reader = std::thread::current().name() == Some("handwriting");
            let _ = if reader { &notice } else { &again }.send(());
        });
        let typist = typist(&pack(name, &[]));
        ink.engine(Some(&typist));
        Desk {
            ink,
            typist,
            plan,
            noticed,
            asked_again,
            field: String::new(),
            told: 0,
            learning: true,
            done: Vec::new(),
        }
    }

    fn gate(&self) -> Sender<()> {
        let (open, gate) = channel();
        *self.plan.gate.lock().unwrap() = Some(gate);
        open
    }

    fn stroke(&mut self, at: i64) {
        self.ink.down(Some(&self.typist), 1.0, 2.0);
        self.ink.moved(30.0, 2.0);
        self.ink.up(at);
        self.turns();
    }

    /// The keyboard's loop; key 1 is ⌫, 2 space, 3 text past the engine, 4 a switch to 双拼, 5 one to English.
    fn turns(&mut self) {
        while let Some(turn) = self.ink.turn() {
            match turn {
                Turn::Reading => {
                    let reply = self.ink.deliver(&mut self.typist, self.learning);
                    self.field.extend(reply.map(|r| r.commit));
                    self.ink.followed(&self.typist);
                }
                Turn::Key(key) => self.act(key),
                Turn::Unloadable => self.told += 1,
            }
        }
    }

    fn act(&mut self, key: u32) {
        self.done.push(key);
        let (action, key) = match key {
            1 => (InkAction::Backspace(None), Key::Backspace),
            2 => (InkAction::Engine, Key::Space),
            _ => {
                assert!(!self.ink.took(Some(&self.typist), InkAction::Other, 0));
                return match key {
                    4 => self.switch(im::SHUANGPIN),
                    5 => self.switch(im::ENGLISH),
                    _ => {}
                };
            }
        };
        if !self.ink.took(Some(&self.typist), action, 0) {
            let r = self.typist.key(key, self.learning).unwrap();
            if r.handed_back {
                self.field.pop();
            }
            self.field.push_str(&r.commit);
            self.ink.followed(&self.typist);
        }
    }

    fn switch(&mut self, method: &str) {
        let r = self.typist.set_method(method, self.learning).unwrap();
        self.field.extend(r.map(|r| r.commit));
        self.ink.followed(&self.typist);
    }

    fn press(&mut self, key: u32) {
        if self.ink.press(Some(&self.typist), key) {
            self.act(key);
        }
        self.turns();
    }

    fn notice(&mut self) {
        self.noticed.recv_timeout(Duration::from_secs(10)).unwrap();
        self.turns();
    }

    fn shown(&mut self) -> Vec<String> {
        self.typist.candidates(0, 3).unwrap()
    }
}

#[test]
fn strokes_are_read_shown_and_put_in_by_space() {
    let mut d = Desk::new("ink-read");
    assert!(d.plan.log().is_empty(), "nothing loaded before the first stroke");
    d.stroke(0);
    d.notice();
    assert_eq!(d.shown(), ["一"]);
    d.stroke(100);
    d.notice();
    assert_eq!((d.shown(), d.ink.strokes().len(), d.ink.wake_at()), (vec!["二".to_string()], 2, 800));
    d.press(2);
    assert_eq!((d.field.as_str(), d.ink.written(), d.ink.wake_at()), ("二", false, i64::MAX));
    assert_eq!(d.plan.log(), ["load", "read 1", "read 2"]);
}

// what the engine is not closed under
#[test]
fn busy_from_the_pen_down_till_the_pause_is_over_and_all_is_read() {
    let mut d = Desk::new("ink-busy");
    assert!(!d.ink.busy());
    d.ink.down(Some(&d.typist), 1.0, 2.0);
    assert!(d.ink.busy());
    let open = d.gate();
    d.ink.up(0);
    d.turns();
    assert!(d.ink.tick(700).is_some() && d.ink.strokes().is_empty() && d.ink.busy(), "still read");
    open.send(()).unwrap();
    d.notice();
    assert_eq!((d.shown(), d.ink.busy()), (vec!["一".to_string()], false));
    open.send(()).unwrap();
    d.stroke(1000);
    d.notice();
    assert!(d.ink.busy(), "another stroke may come");
    d.ink.tick(1700);
    assert!(!d.ink.busy());
}

#[test]
fn the_pens_pause_ends_a_character_and_keeps_its_reading() {
    let mut d = Desk::new("ink-pause");
    d.ink.set_pause(300);
    d.stroke(0);
    d.notice();
    assert_eq!((d.ink.tick(299), d.ink.wake_at()), (None, 300));
    assert_eq!(d.ink.tick(300).unwrap().len(), 1);
    d.stroke(400);
    d.notice();
    d.press(2);
    assert_eq!(d.field, "一一");
}

#[test]
fn keys_pressed_while_a_stroke_is_read_come_after_it() {
    let mut d = Desk::new("ink-keys");
    let open = d.gate();
    d.stroke(0);
    d.press(2);
    d.press(3);
    assert!(d.done.is_empty() && d.field.is_empty());
    open.send(()).unwrap();
    d.notice();
    assert_eq!((d.field.as_str(), d.done.as_slice()), ("一", [2, 3].as_slice()));
}

#[test]
fn backspace_takes_the_strokes_back_one_by_one() {
    let mut d = Desk::new("ink-undo");
    for at in [0, 100] {
        d.stroke(at);
        d.notice();
    }
    d.press(1);
    d.notice();
    assert_eq!(d.shown(), ["一"]);
    d.press(1);
    assert!(d.shown().is_empty() && !d.ink.written() && d.plan.log().len() == 4, "no strokes are not recognized");
}

#[test]
fn a_run_outlasting_its_field_types_nothing_in_the_next() {
    let mut d = Desk::new("ink-field");
    let open = d.gate();
    d.stroke(0);
    d.press(2);
    d.ink.restart();
    d.typist.reset().unwrap();
    d.learning = false;
    open.send(()).unwrap();
    d.notice();
    assert!(d.shown().is_empty() && d.done.is_empty() && d.field.is_empty());
    // a reading taken but not yet delivered is the old field's too
    d.ink.down(Some(&d.typist), 0.0, 0.0);
    d.ink.up(0);
    // the turn sends the run, held at the gate: nothing to do till its notice
    assert_eq!(d.ink.turn(), None);
    open.send(()).unwrap();
    d.noticed.recv_timeout(Duration::from_secs(10)).unwrap();
    assert_eq!(d.ink.turn(), Some(Turn::Reading));
    d.ink.restart();
    assert_eq!(d.ink.deliver(&mut d.typist, true), None);
    assert_eq!(d.ink.turn(), None);
}

// @Uat("LC-54")
#[test]
fn the_same_field_restarted_keeps_the_ink_and_what_it_reads() {
    let mut d = Desk::new("ink-restart");
    // the engine's input ends between the two, as the shell ends it
    fn restart(d: &mut Desk) {
        let back = d.ink.go_on(&mut d.typist, true);
        d.field.extend(back.map(|r| r.commit));
        let ended = d.typist.end_input().unwrap();
        d.field.push_str(&ended.commit);
        d.ink.followed(&d.typist);
        d.typist.reset().unwrap();
        let again = d.ink.told_again(&mut d.typist, true);
        d.field.extend(again.map(|r| r.commit));
        d.ink.followed(&d.typist);
    }
    d.stroke(0);
    d.notice();
    let read = d.shown();
    assert!(!read.is_empty());
    for _ in 0..2 {
        restart(&mut d);
        assert!(d.ink.written() && d.field.is_empty(), "typed {}", d.field);
        assert_eq!(d.shown(), read);
    }
    // a read still going, and a key behind it, are the field's still
    let open = d.gate();
    d.stroke(100);
    d.press(2);
    restart(&mut d);
    open.send(()).unwrap();
    d.notice();
    assert_eq!((d.done.len(), d.field.chars().count()), (1, 1), "typed {}", d.field);
    assert!(!d.ink.written());
}

#[test]
fn what_cannot_load_is_told_once_and_tried_again_with_another_pack() {
    let mut d = Desk::new("ink-broken");
    *d.plan.refuses.lock().unwrap() = true;
    d.ink.warm_up();
    d.notice();
    let on = |d: &Desk| d.ink.writes(Writes { open: true, im: im::PINYIN, ..Default::default() });
    assert_eq!((d.told, d.ink.loadable(), on(&d)), (1, false, false));
    d.stroke(0);
    d.press(2);
    assert_eq!((d.done.len(), d.told), (1, 1), "no key waits on it");
    // the engine opened anew over the same pack, or closed between
    d.ink.engine(None);
    d.ink.engine(Some(&d.typist));
    d.ink.warm_up();
    assert!(!d.ink.loadable() && d.plan.log() == ["load"]);
    *d.plan.refuses.lock().unwrap() = false;
    d.typist = typist(&pack("ink-mended", &[]));
    d.ink.engine(Some(&d.typist));
    assert!(on(&d));
    d.stroke(0);
    d.notice();
    assert_eq!((d.shown(), d.told), (vec!["一".to_string()], 1));
}

#[test]
fn a_read_of_the_broken_pack_waiting_lets_its_keys_go() {
    let mut d = Desk::new("ink-broken-read");
    *d.plan.refuses.lock().unwrap() = true;
    d.stroke(0);
    d.press(3);
    d.notice();
    d.notice();
    assert_eq!((d.told, d.done.as_slice()), (1, [3].as_slice()));
}

#[test]
fn a_pack_replaced_while_a_run_goes_on_is_let_go_after_it() {
    let mut d = Desk::new("ink-replaced");
    let open = d.gate();
    d.stroke(0);
    std::fs::remove_dir_all(scratch("ink-replaced")).unwrap();
    d.typist = typist(&pack("ink-replacing", &[]));
    d.ink.engine(Some(&d.typist));
    d.stroke(0);
    // one run at a time, each let through once the last is looked at: with both open, the new pack's run may end
    // before the keyboard's loop is done with the old one's, and that loop then shows it at the first notice
    open.send(()).unwrap();
    d.notice();
    assert!(d.shown().is_empty(), "the old pack's reading");
    open.send(()).unwrap();
    d.notice();
    assert_eq!(d.shown(), ["一"]);
    assert_eq!(d.plan.log(), ["load", "read 1", "closed", "load", "read 1"]);
}

#[test]
fn without_a_pack_nothing_is_given_up() {
    let mut d = Desk::new("ink-none");
    d.ink.engine(None);
    d.stroke(0);
    d.press(3);
    d.notice();
    assert_eq!((d.told, d.done.as_slice(), d.ink.loadable(), d.plan.log().len()), (0, [3].as_slice(), true, 0));
}

#[test]
fn a_read_that_fails_or_panics_is_lost_alone() {
    let mut d = Desk::new("ink-fails");
    for at in 0..9 {
        d.ink.down(Some(&d.typist), 0.0, 0.0);
        d.ink.up(at);
        // two to eight strokes: none read till the seventh
        if at >= 6 {
            d.turns();
            d.press(3);
            d.notice();
        }
        if at == 7 {
            break;
        }
    }
    assert_eq!((d.plan.log(), d.done.len()), (vec!["load".into(), "read 7".into(), "read 8".to_string()], 2));
    d.ink.wipe();
    d.stroke(0);
    d.notice();
    assert_eq!((d.shown(), d.told), (vec!["一".to_string()], 0));
}

#[test]
fn a_keyboard_gone_while_a_run_goes_on_hears_nothing_and_the_models_close() {
    let mut d = Desk::new("ink-gone");
    let open = d.gate();
    d.stroke(0);
    while d.plan.log().len() < 2 {
        std::thread::yield_now();
    }
    // asked for, and not done once it is gone
    d.typist = typist(&pack("ink-gone-next", &[]));
    d.ink.engine(Some(&d.typist));
    d.ink.warm_up();
    d.ink.close();
    open.send(()).unwrap();
    // the thread's end drops the notice's sender, kept by nothing else
    assert!(d.noticed.recv_timeout(Duration::from_secs(10)).is_err());
    assert_eq!(d.plan.log(), ["load", "read 1", "closed"]);
    d.stroke(0);
    d.press(3);
    assert_eq!((d.ink.loadable(), d.done.as_slice()), (false, [3].as_slice()));
}

#[test]
fn turned_on_again_over_a_broken_pack_the_user_is_told_again() {
    let mut d = Desk::new("ink-told");
    *d.plan.refuses.lock().unwrap() = true;
    d.ink.warm_up();
    d.notice();
    while d.asked_again.try_recv().is_ok() {}
    d.ink.warm_up();
    // the keyboard's own loop: nothing from the recognizer's thread comes
    d.asked_again.try_recv().unwrap();
    d.turns();
    assert_eq!((d.told, d.ink.loadable(), d.plan.log()), (2, false, vec!["load".to_string()]));
    // turned on while no engine was open, then the same pack
    d.ink.engine(None);
    d.ink.warm_up();
    d.turns();
    d.ink.engine(Some(&d.typist));
    d.turns();
    assert_eq!(d.told, 2);
    d.ink.warm_up();
    d.turns();
    assert_eq!((d.told, d.plan.log().len()), (3, 1));
    // another pack before the keyboard's turn: nothing to tell
    d.ink.warm_up();
    d.typist = typist(&pack("ink-told-mended", &[]));
    d.ink.engine(Some(&d.typist));
    d.turns();
    assert_eq!(d.told, 3);
    d.ink.close();
    d.ink.warm_up();
    d.turns();
    assert_eq!(d.told, 3);
}

#[test]
fn a_step_that_throws_does_not_hold_the_keys_behind_it() {
    let mut d = Desk::new("ink-throws");
    let open = d.gate();
    d.stroke(0);
    d.press(3);
    d.press(3);
    open.send(()).unwrap();
    d.noticed.recv_timeout(Duration::from_secs(10)).unwrap();
    for step in [Turn::Reading, Turn::Key(3), Turn::Key(3)] {
        // each thrown out of: the loop ends, and what it is told to do next is in the notice asked for
        assert_eq!(d.ink.turn(), Some(step));
        d.asked_again.try_recv().unwrap();
    }
    assert_eq!(d.ink.turn(), None);
    assert!(d.asked_again.try_recv().is_err(), "no notice without a step");
    assert!(d.ink.press(Some(&d.typist), 3));
}

#[test]
fn switched_to_english_backspace_is_the_fields() {
    let mut d = Desk::new("ink-to-english");
    d.stroke(0);
    d.notice();
    d.press(5);
    assert_eq!((d.field.as_str(), d.ink.written()), ("一", true), "till the pen's pause");
    d.press(1);
    assert_eq!((d.field.as_str(), d.ink.written()), ("", true));
    assert_eq!(d.ink.tick(700).map(|s| s.len()), Some(1));
    // a run going: the switch waits for it, what is pressed after the switch for neither
    d.typist.set_method(im::PINYIN, true).unwrap();
    d.ink.followed(&d.typist);
    let open = d.gate();
    d.stroke(1000);
    d.press(5);
    assert_eq!(d.typist.method(), im::PINYIN);
    open.send(()).unwrap();
    d.notice();
    assert_eq!((d.field.as_str(), d.typist.method()), ("一", im::ENGLISH));
    d.done.clear();
    d.press(1);
    assert_eq!((d.field.as_str(), d.done.as_slice()), ("", [1].as_slice()));
    // and without an engine no key waits
    assert!(d.ink.press(None, 3) && !d.ink.took(None, InkAction::Backspace(None), 0));
}

#[test]
fn an_input_method_switched_to_past_the_keys_drops_what_is_being_read() {
    // told by followed, by the next key or stroke, or by the reading's delivery
    for told in 0..4 {
        let mut d = Desk::new(&format!("ink-to-shuangpin-{told}"));
        let open = d.gate();
        d.stroke(0);
        d.press(3);
        d.typist.set_method(im::SHUANGPIN, true).unwrap();
        match told {
            0 => assert_eq!(d.ink.followed(&d.typist).map(|s| s.len()), Some(1), "to fade"),
            1 => d.press(2),
            2 => d.stroke(10),
            _ => {}
        }
        open.send(()).unwrap();
        d.notice();
        assert_eq!((d.shown(), d.ink.strokes().len()), (vec![], (told == 2) as usize), "{told}");
        assert_eq!(d.done, if told == 1 { vec![2] } else { vec![] }, "{told}");
        // the next is 双拼's
        if told != 2 {
            d.stroke(20);
        }
        open.send(()).unwrap();
        d.notice();
        assert_eq!(d.shown(), ["一"], "{told}");
    }
}

#[test]
fn a_switch_in_its_turn_keeps_what_was_written_after_it() {
    let mut d = Desk::new("ink-switch-held");
    let open = d.gate();
    d.stroke(0);
    d.press(4);
    d.ink.wipe();
    d.stroke(10);
    d.press(2);
    // the second run let through only once the first is looked at, else its reading may come in the same loop
    open.send(()).unwrap();
    d.notice();
    assert_eq!((d.field.as_str(), d.typist.method()), ("一", im::SHUANGPIN));
    open.send(()).unwrap();
    d.notice();
    assert_eq!((d.field.as_str(), d.done.as_slice()), ("一一", [4, 2].as_slice()));
}

#[test]
fn a_new_pause_is_the_next_strokes() {
    let mut d = Desk::new("ink-new-pause");
    for at in [0, 100] {
        d.stroke(at);
        d.notice();
    }
    d.ink.set_pause(1500);
    d.press(3);
    assert_eq!((d.ink.wake_at(), d.ink.tick(800).map(|s| s.len())), (800, Some(2)));
    for at in [1000, 1100] {
        d.stroke(at);
        d.notice();
    }
    d.ink.set_pause(300);
    assert!(d.ink.took(Some(&d.typist), InkAction::Backspace(None), 1200));
    assert_eq!(d.ink.wake_at(), 1500, "a stroke taken back times the rest anew");
}

#[test]
fn english_keys_take_no_ink() {
    let mut d = Desk::new("ink-english");
    d.typist.set_method(im::ENGLISH, true).unwrap();
    d.stroke(0);
    d.notice();
    assert!(d.shown().is_empty() && d.ink.written());
    assert!(!d.ink.writes(Writes { open: true, im: im::ENGLISH, ..Default::default() }));
    assert!(!d.ink.writes(Writes { open: true, im: im::PINYIN, password: true, ..Default::default() }));
}

// the model's first byte is the class it scores best; one of "x" is refused
const STUB: &str = r#"
#include "ink.h"
#include <stdio.h>
#include <stdlib.h>
#include <unistd.h>
struct youmo_ink_model { char best; };
youmo_ink_model *youmo_ink_open(int fd, uint64_t offset, uint64_t length, char *why, size_t size) {
    char b[8];
    if (pread(fd, b, length, offset) != (ssize_t) length || b[0] == 'x') { snprintf(why, size, "refused"); return NULL; }
    youmo_ink_model *m = malloc(sizeof *m);
    m->best = b[0] - '0';
    return m;
}
int youmo_ink_run(youmo_ink_model *m, const float *x, const int64_t *shape, size_t rank, float *scores, size_t count,
                  char *why, size_t size) {
    size_t n = 1;
    for (size_t i = 0; i < rank; i++) n *= shape[i];
    float sum = 0;
    for (size_t i = 0; i < n; i++) sum += x[i];
    if (sum == 0 || count != 3) { snprintf(why, size, "%zu scores", count); return -1; }
    for (size_t i = 0; i < count; i++) scores[i] = i == (size_t) m->best ? 9 : 0;
    return 0;
}
void youmo_ink_close(youmo_ink_model *m) { free(m); }
"#;

#[test]
fn the_packs_models_run_through_the_librarys_c_door() {
    let dir = scratch("ink-library");
    let (c, so) = (dir.join("stub.c"), dir.join("libstub.so"));
    std::fs::write(&c, STUB).unwrap();
    let include = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../harmony/ink");
    let made = Command::new("cc").args(["-shared", "-fPIC", "-I"]).arg(include).arg("-o").arg(&so).arg(&c).status();
    assert!(made.unwrap().success());
    let library: &'static Library = Box::leak(Box::new(Library::load(so.to_str().unwrap()).unwrap()));
    let prior = [0f32; 3].map(f32::to_le_bytes).concat();
    let read = |name: &str, path: &[u8], prior: &[u8], chars: &str| {
        let p = pack(
            name,
            &[
                ("handwriting/char_image.ort", b"1"),
                ("handwriting/char_path.ort", path),
                ("handwriting/chars.txt", chars.as_bytes()),
                ("handwriting/prior.data", prior),
            ],
        );
        recognizer(library, &DataSource::open(&p).unwrap())
    };
    let stroke: Stroke = vec![0.0, 0.0, 40.0, 3.0].into();
    let best = read("ink-models", b"1", &prior, "一二三\n").ok().unwrap().read(std::slice::from_ref(&stroke)).unwrap();
    assert_eq!(best.texts, [u16s("二"), u16s("一"), u16s("三")]);
    let why = |r: Result<Box<dyn Recognizer>, String>| r.err().unwrap();
    assert_eq!(why(read("ink-refused", b"x", &prior, "一二三")), "handwriting/char_path.ort: refused");
    assert!(why(read("ink-prior", b"1", &prior[..8], "一二三")).contains("frequency"));
    let mut other = read("ink-classes", b"1", &prior[..8], "一二").ok().unwrap();
    assert_eq!(other.read(&[stroke]), Err("2 scores".to_string()));
    let bare = DataSource::open(&pack("ink-bare", &[])).unwrap();
    assert!(why(recognizer(library, &bare)).contains("not in the pack"));
    assert!(Library::load("libno-such-ink.so").is_err());
}

/// Reads what the script says, when it says.
struct Scripted {
    began: Sender<String>,
    read: Receiver<Option<String>>,
}

impl Recognizer for Scripted {
    fn read(&mut self, strokes: &[Stroke]) -> Result<InkReading, String> {
        let names: Vec<String> = strokes.iter().map(|s| s[0].to_string()).collect();
        self.began.send(format!("[{}]", names.join(","))).unwrap();
        let text = self.read.recv().unwrap().ok_or("none")?;
        Ok(InkReading::new(vec![u16s(&text)], vec![0.0]))
    }
}

struct Typed {
    ink: Handwriting,
    typist: Typist,
    noticed: Receiver<()>,
    began: Receiver<String>,
    read: Sender<Option<String>>,
    running: bool,
    now: i64,
    learning: bool,
    field: String,
    shown: Reply,
    keys: Vec<String>,
    told: Vec<String>,
}

impl Typed {
    fn new() -> Typed {
        let ((starts, began), (read, reads)) = (channel(), channel());
        let recognizer = Mutex::new(Some(Scripted { began: starts, read: reads }));
        let (notice, noticed) = channel();
        let load = move |_: &DataSource| -> Result<Box<dyn Recognizer>, String> {
            Ok(Box::new(recognizer.lock().unwrap().take().unwrap()))
        };
        let mut ink = Handwriting::new(load, move || {
            if std::thread::current().name() == Some("handwriting") {
                let _ = notice.send(());
            }
        });
        let files = Path::new(env!("CARGO_MANIFEST_DIR")).join("../parity/engine/files/engine");
        let stroke = std::fs::read(files.join("stroke.data")).unwrap();
        let typist = typist(&pack("ink-typed", &[("engine/stroke.data", &stroke)]));
        ink.engine(Some(&typist));
        let (field, shown, keys, told) = Default::default();
        Typed { ink, typist, noticed, began, read, running: false, now: 1000, learning: true, field, shown, keys, told }
    }

    fn does(&mut self, r: Reply, key: Option<Key>) {
        for _ in 0..r.delete_before {
            self.field.pop();
        }
        self.field.push_str(&r.commit);
        match key {
            Some(Key::Backspace) if r.handed_back => drop(self.field.pop()),
            Some(Key::Enter) if r.handed_back => self.field.push('\n'),
            _ => assert!(!r.handed_back),
        }
        self.shown = r;
        self.ink.followed(&self.typist);
    }

    fn press(&mut self, key: &str) {
        self.keys.push(key.to_string());
        if self.ink.press(Some(&self.typist), self.keys.len() as u32 - 1) {
            self.act(key);
        }
    }

    fn act(&mut self, key: &str) {
        let method = self.typist.methods().iter().any(|m| m == key);
        let action = match key {
            "backspace" => InkAction::Backspace(None),
            "other" => InkAction::Other,
            _ if method => InkAction::Other,
            _ => InkAction::Engine,
        };
        if self.ink.took(Some(&self.typist), action, self.now) {
            return self.told.push("a stroke back".to_string());
        }
        self.told.push(key.to_string());
        let key = match key {
            "other" => return,
            _ if method => {
                if let Some(r) = self.typist.set_method(key, self.learning).unwrap() {
                    self.does(r, None);
                }
                return;
            }
            "space" => Key::Space,
            "enter" => Key::Enter,
            "backspace" => Key::Backspace,
            _ => Key::Char(key.chars().next().unwrap()),
        };
        let r = self.typist.key(key, self.learning).unwrap();
        self.does(r, Some(key));
    }

    /// What [line] comes to; [runs]: Kotlin's recognizer begins a run by its end, waited for.
    fn line(&mut self, line: &str, runs: bool) -> String {
        let f: Vec<&str> = line.split(' ').collect();
        if matches!(f[0], "up" | "tick" | "press") {
            self.now += f.last().unwrap().parse::<i64>().unwrap();
        }
        match f[0] {
            "down" if !im::writes_on_keys(self.typist.method()) => {}
            "down" => self.ink.down(Some(&self.typist), f[1].parse().unwrap(), 0.0),
            "up" => self.ink.up(self.now),
            "cancel" => self.ink.cancel(self.now),
            "tick" => drop(self.ink.tick(self.now)),
            "press" => self.press(f[1]),
            "field" => {
                self.ink.restart();
                let r = self.typist.reset().unwrap();
                self.field.clear();
                self.typist.field("", None, false, true, self.learning).unwrap();
                self.does(r, None);
            }
            "learn" => self.learning = f[1] == "1",
            "words" => {
                let words = self.typist.learned_words().unwrap();
                let mut words: Vec<String> = words.iter().map(|w| format!("{} {}", w.text, w.pinyin)).collect();
                words.sort();
                self.told.extend(words);
            }
            "ran" if !self.running => {}
            "ran" => {
                self.running = false;
                self.read.send((f[1] != "-").then(|| f[1].to_string())).unwrap();
                self.noticed.recv_timeout(Duration::from_secs(10)).unwrap();
            }
            _ => panic!("{line}"),
        }
        while let Some(turn) = self.ink.turn() {
            match turn {
                Turn::Reading => {
                    if let Some(r) = self.ink.deliver(&mut self.typist, self.learning) {
                        self.does(r, None);
                    }
                }
                Turn::Key(key) => self.act(&self.keys[key as usize].clone()),
                Turn::Unloadable => panic!("{line}"),
            }
        }
        if runs {
            let strokes = self.began.recv_timeout(Duration::from_secs(10)).unwrap();
            self.running = true;
            self.told.push(format!("run {strokes}"));
        }
        let told = std::mem::take(&mut self.told).join("; ");
        let told = if told.is_empty() { "-" } else { &told };
        let wake = match self.ink.wake_at() {
            i64::MAX => "never".to_string(),
            at => format!("+{}", at - self.now),
        };
        let (field, r) = (self.field.replace('\n', "\\n"), &self.shown);
        let (method, strokes) = (self.typist.method(), self.ink.strokes().len());
        format!("{told}\t{field}\t{}\t{}\t{method}\t{strokes} {wake}", r.preedit, r.candidates.join(" "))
    }
}

#[test]
fn ink_and_keys_type_in_the_kotlin_keyboards_order() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../parity/touch");
    let input = std::fs::read_to_string(dir.join("ink-typed-in.txt")).unwrap();
    let expected = std::fs::read_to_string(dir.join("ink-typed.tsv")).unwrap();
    assert_eq!(input.lines().count(), expected.lines().count());
    let mut typed = Typed::new();
    for (i, (line, want)) in input.lines().zip(expected.lines()).enumerate() {
        let runs = want.split('\t').next().unwrap().contains("run [");
        assert_eq!(typed.line(line, runs), want, "ink-typed.tsv line {}: {line}", i + 1);
    }
    assert!(typed.began.try_recv().is_err(), "a run Kotlin has not");
}
