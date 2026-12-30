//! The engine's hold on the process: words come through it, and one that dies or hangs is ended and started anew.

use std::path::PathBuf;
use std::time::{Duration, Instant};
use youmo_desk::voice::{Listener, Process, Speech};
use youmo_desk_voice::line::{Order, Said};

fn real() -> Listener {
    Listener { program: PathBuf::from(env!("CARGO_BIN_EXE_youmo-voice")), args: vec!["--fake".into()] }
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
    let mut p = Process::new(real());
    for talk in [4, 5] {
        p.order(Order::Begin(talk), 0);
        until(&mut p, |s| matches!(s, Said::Tail(_)));
        p.order(Order::Lift, 0);
        let all = until(&mut p, |s| matches!(s, Said::Over(_)));
        assert!(all.iter().any(|(t, said)| *t == talk && matches!(said, Said::Piece(_))), "{all:?}");
        assert!(all.contains(&(talk, Said::Over(String::new()))), "{all:?}");
    }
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
    let mut p = Process::new(Listener { program: "/bin/sh".into(), args: vec!["-c".into(), script] });
    p.order(Order::Begin(1), 0);
    let all = until(&mut p, |s| matches!(s, Said::Over(_)));
    assert_eq!(all, [(1, Said::Over(FAILED.into()))]);
    p.order(Order::Begin(2), 0);
    until(&mut p, |s| matches!(s, Said::Tail(_)));
    let _ = std::fs::remove_file(&mark);
}

#[test]
#[cfg(unix)]
fn one_that_answers_nothing_is_ended_as_its_microphone_may_be_open() {
    let mark = std::env::temp_dir().join(format!("youmo-voice-hangs-{}", std::process::id()));
    let script = format!("echo $$ > '{}'; while read l; do :; done", mark.display());
    let mut p = Process::new(Listener { program: "/bin/sh".into(), args: vec!["-c".into(), script] });
    p.order(Order::Begin(1), 0);
    p.order(Order::Asked, 100);
    let pid = loop {
        let pid = std::fs::read_to_string(&mark).unwrap_or_default();
        if pid.ends_with('\n') {
            break pid.trim().to_owned();
        }
        std::thread::sleep(Duration::from_millis(10));
    };
    let _ = std::fs::remove_file(&mark);
    let lives = || std::process::Command::new("/bin/kill").args(["-0", &pid]).output().unwrap().status.success();
    p.order(Order::Asked, 3_000);
    assert_eq!((p.said(3_000), lives()), (Vec::new(), true));
    assert_eq!((p.said(3_100), lives()), (vec![(1, Said::Over(FAILED.into()))], false));
}

#[test]
fn no_such_program_is_told_of() {
    let mut p = Process::new(Listener { program: "/nowhere/youmo-voice".into(), args: Vec::new() });
    p.order(Order::Begin(9), 0);
    assert_eq!(p.said(0), [(9, Said::Over(FAILED.into()))]);
}
