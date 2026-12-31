//! The engine's hold on the process: words come through it, and one that dies or hangs is ended and started anew.

use std::path::PathBuf;
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};
use youmo_desk::voice::{Limits, Listener, Process, Speech, run_once};
use youmo_desk_voice::ask::Ask;
use youmo_desk_voice::line::{Manner, Order, Said};

fn real() -> Listener {
    Listener::new(PathBuf::from(env!("CARGO_BIN_EXE_youmo-voice")), vec!["--fake".into()], channel().0)
}

// asked every 50 ms until it says what `is`
fn until(p: &mut Process, is: impl Fn(&Said) -> bool) -> Vec<(u32, Said)> {
    let (began, mut all) = (Instant::now(), Vec::new());
    while began.elapsed() < Duration::from_secs(8) {
        let now = began.elapsed().as_millis() as u64;
        p.order(Order::Asked, now);
        std::thread::sleep(Duration::from_millis(50));
        all.extend(p.said(now + 50));
        if all.iter().any(|(_, said)| is(said)) {
            return all;
        }
    }
    panic!("not said: {all:?}")
}

const FAILED: &str = "语音识别出错";

#[test]
fn words_come_and_a_talk_after_another_has_the_same_process() {
    let mut p = Process::new(real(), Limits::default());
    for talk in [4, 5] {
        p.order(Order::Begin(talk, Manner::default()), 0);
        until(&mut p, |s| matches!(s, Said::Tail(_)));
        p.order(Order::Lift, 0);
        let all = until(&mut p, |s| matches!(s, Said::Over(_)));
        assert!(all.iter().any(|(t, said)| *t == talk && matches!(said, Said::Piece(_))), "{all:?}");
        assert!(all.contains(&(talk, Said::Over(String::new()))), "{all:?}");
    }
}

#[test]
fn run_once_it_ends_by_itself_whatever_a_talk_would_run_it_with() {
    let began = Instant::now();
    run_once(&real(), Duration::from_secs(20));
    assert!(began.elapsed() < Duration::from_secs(10), "{:?}", began.elapsed());
}

#[test]
#[cfg(unix)]
fn run_once_one_that_hangs_is_ended() {
    let hangs = Listener::new("/usr/bin/yes".into(), Vec::new(), channel().0);
    let began = Instant::now();
    run_once(&hangs, Duration::from_millis(300));
    near(began.elapsed(), Duration::from_millis(300));
}

#[test]
#[cfg(unix)]
fn one_that_dies_in_a_talk_is_told_of_and_the_next_talk_has_another() {
    // dies at the second line it reads, once: where the file is there it goes on as the real one
    let mark = std::env::temp_dir().join(format!("youmo-voice-died-{}", std::process::id()));
    let _ = std::fs::remove_file(&mark);
    let script = format!(
        "[ -e '{0}' ] && exec '{1}' --fake; read a; read b; : > '{0}'; exit 1",
        mark.display(),
        env!("CARGO_BIN_EXE_youmo-voice")
    );
    let mut p =
        Process::new(Listener::new("/bin/sh".into(), vec!["-c".into(), script], channel().0), Limits::default());
    p.order(Order::Begin(1, Manner::default()), 0);
    let all = until(&mut p, |s| matches!(s, Said::Over(_)));
    assert_eq!(all, [(1, Said::Over(FAILED.into()))]);
    p.order(Order::Begin(2, Manner::default()), 0);
    until(&mut p, |s| matches!(s, Said::Tail(_)));
    let _ = std::fs::remove_file(&mark);
}

// a process of a shell's that writes its number down, and then does what `script` says
#[cfg(unix)]
struct Script(PathBuf, String);

#[cfg(unix)]
impl Script {
    fn new(name: &str, script: &str, limits: Limits) -> (Script, Process) {
        let mark = std::env::temp_dir().join(format!("youmo-voice-{name}-{}", std::process::id()));
        let _ = std::fs::remove_file(&mark);
        let script = format!("echo $$ > '{}'; {script}", mark.display());
        let args = vec!["-c".into(), script];
        (Script(mark, String::new()), Process::new(Listener::new("/bin/sh".into(), args, channel().0), limits))
    }

    fn lives(&mut self) -> bool {
        while !self.1.ends_with('\n') {
            self.1 = std::fs::read_to_string(&self.0).unwrap_or_default();
            std::thread::sleep(Duration::from_millis(5));
        }
        std::process::Command::new("/bin/kill").args(["-0", self.1.trim()]).output().unwrap().status.success()
    }

    // how long it lived on, nothing being asked or read of it
    fn outlives(&mut self, most: Duration) -> Duration {
        let began = Instant::now();
        while self.lives() {
            assert!(began.elapsed() < most, "it lives on after {most:?}");
            std::thread::sleep(Duration::from_millis(10));
        }
        began.elapsed()
    }
}

#[cfg(unix)]
impl Drop for Script {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

#[cfg(unix)]
const OPENS: &str = r#"read l; echo '{"talk":1,"mic":true}'"#;
#[cfg(unix)]
const HANGS: &str = "exec sleep 60";

#[cfg(unix)]
fn near(took: Duration, want: Duration) {
    let around = want.saturating_sub(Duration::from_millis(400))..want + Duration::from_millis(900);
    assert!(around.contains(&took), "{took:?}, not about {want:?}");
}

#[test]
#[cfg(unix)]
fn one_that_answers_nothing_is_ended_with_no_word_from_anybody_and_told_of() {
    let (mut it, mut p) = Script::new("hangs", &format!("{OPENS}; {HANGS}"), Limits::default());
    p.order(Order::Begin(1, Manner::default()), 0);
    assert!(it.lives());
    p.order(Order::Asked, 0);
    near(it.outlives(Duration::from_secs(8)), Duration::from_secs(3));
    assert_eq!(p.said(0).last(), Some(&(1, Said::Over(FAILED.into()))));
}

#[test]
#[cfg(unix)]
fn one_that_hangs_as_the_talk_is_put_away_or_asked_for_no_more_is_ended_too() {
    let limits = Limits { hangs: Duration::from_millis(500), ..Limits::default() };
    for (how, most) in [("stop", 500), ("unasked", 1_500)] {
        let (mut it, mut p) = Script::new(how, &format!("{OPENS}; {HANGS}"), limits);
        p.order(Order::Begin(1, Manner::default()), 0);
        assert!(it.lives());
        if how == "stop" {
            p.order(Order::Stop, 0);
        }
        near(it.outlives(Duration::from_secs(5)), Duration::from_millis(most));
        assert_eq!(p.said(0).iter().any(|(_, s)| matches!(s, Said::Over(_))), how != "stop");
    }
}

#[test]
#[cfg(unix)]
fn last_words_that_never_come_are_waited_for_only_so_long() {
    assert_eq!(Limits::default().finish, Duration::from_secs(15));
    let limits = Limits { finish: Duration::from_millis(1_500), ..Limits::default() };
    let shuts = r#"read l; echo '{"talk":1,"mic":false}'; while read l; do echo '{"talk":1,"here":true}'; done"#;
    let (mut it, mut p) = Script::new("finish", &format!("{OPENS}; {shuts}"), limits);
    p.order(Order::Begin(1, Manner::default()), 0);
    assert!(it.lives());
    let lifted = Instant::now();
    p.order(Order::Lift, 0);
    // it answers every asking, and is ended all the same
    let all = until(&mut p, |s| matches!(s, Said::Over(_)));
    near(lifted.elapsed(), limits.finish);
    assert_eq!(all.last(), Some(&(1, Said::Over(FAILED.into()))));
    it.outlives(Duration::from_secs(1));
}

#[test]
#[cfg(unix)]
fn one_asked_once_more_after_its_talk_is_over_is_left_running() {
    let limits = Limits { hangs: Duration::from_millis(300), ..Limits::default() };
    let ends = r#"echo '{"talk":1,"mic":false}'; echo '{"talk":1,"over":""}'; exec sleep 60"#;
    let (mut it, mut p) = Script::new("over", &format!("{OPENS}; {ends}"), limits);
    p.order(Order::Begin(1, Manner::default()), 0);
    assert!(it.lives());
    std::thread::sleep(Duration::from_millis(200));
    p.order(Order::Asked, 0);
    std::thread::sleep(Duration::from_millis(900));
    assert!(it.lives());
    assert_eq!(p.said(0).last(), Some(&(1, Said::Over(String::new()))));
}

#[test]
#[cfg(unix)]
fn one_whose_line_never_ends_is_ended_and_told_of() {
    let endless = r#"printf '{"talk":1,"tail":"'; exec tr '\0' a < /dev/zero"#;
    let (mut it, mut p) = Script::new("endless", &format!("{OPENS}; {endless}"), Limits::default());
    p.order(Order::Begin(1, Manner::default()), 0);
    let began = Instant::now();
    let all = until(&mut p, |s| matches!(s, Said::Over(_)));
    assert_eq!(all.last(), Some(&(1, Said::Over(FAILED.into()))));
    assert!(began.elapsed() < Duration::from_secs(2), "long before it is late");
    it.outlives(Duration::from_secs(1));
}

#[test]
#[cfg(unix)]
fn one_put_away_in_order_is_left_running() {
    let limits = Limits { hangs: Duration::from_millis(300), finish: Duration::from_millis(1_500) };
    let real = format!("exec '{}' --fake", env!("CARGO_BIN_EXE_youmo-voice"));
    let (mut it, mut p) = Script::new("kept", &real, limits);
    p.order(Order::Begin(1, Manner::default()), 0);
    until(&mut p, |s| matches!(s, Said::Tail(_)));
    p.order(Order::Stop, 0);
    std::thread::sleep(Duration::from_millis(2_000));
    assert!(p.said(0).is_empty() && it.lives());
}

#[test]
fn no_such_program_is_told_of() {
    let mut p = Process::new(Listener::new("/nowhere/youmo-voice".into(), Vec::new(), channel().0), Limits::default());
    p.order(Order::Begin(9, Manner::default()), 0);
    assert_eq!(until(&mut p, |s| matches!(s, Said::Over(_))), [(9, Said::Over(FAILED.into()))]);
}

#[test]
#[cfg(unix)]
fn what_it_asks_is_answered_whoever_it_is_that_talks() {
    let asking = r#"{"ask":7,"of":{"alike":"公式"}}"#;
    // the answer it was given, as its last words
    let script = format!(
        r#"read a; echo '{asking}'; while read b; do case $b in answer*) break;; esac; done; echo "{{\"talk\":1,\"over\":\"${{b#answer }}\"}}"; sleep 9"#
    );
    let listener = Listener::new("/bin/sh".into(), vec!["-c".into(), script], channel().0);
    let mut p = Process::new(listener, Limits::default());
    p.order(Order::Begin(1, Manner::default()), 0);
    let (began, mut all) = (Instant::now(), Vec::new());
    while all.is_empty() && began.elapsed() < Duration::from_secs(8) {
        std::thread::sleep(Duration::from_millis(5));
        p.answer(&mut |ask| match ask {
            Ask::Alike(text) => (text.len() as u32).into(),
            _ => serde_json::Value::Null,
        });
        all = p.said(0);
    }
    assert_eq!(all, [(1, Said::Over("7 2".into()))]);
}
