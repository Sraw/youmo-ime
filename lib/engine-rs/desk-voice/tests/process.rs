//! The process itself: its microphone closes, and it ends, whatever becomes of the engine.

use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};
use youmo_desk_voice::line::{Order, Said};

struct Voice {
    child: Child,
    to: Option<ChildStdin>,
    said: Receiver<(Instant, u32, Said)>,
}

impl Voice {
    fn start(keep_ms: u64) -> Voice {
        let mut child = Command::new(env!("CARGO_BIN_EXE_youmo-voice"))
            .args(["--fake", &format!("--keep-ms={keep_ms}")])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let (tx, said) = mpsc::channel();
        let out = BufReader::new(child.stdout.take().unwrap());
        std::thread::spawn(move || {
            for line in out.lines().map_while(Result::ok) {
                let (talk, said) = Said::read(&line).expect("a line of its own");
                let _ = tx.send((Instant::now(), talk, said));
            }
        });
        Voice { to: child.stdin.take(), child, said }
    }

    fn order(&mut self, order: Order) {
        let _ = writeln!(self.to.as_mut().unwrap(), "{}", order.line());
    }

    // asking every 100 ms where `asks`, until `is` is said
    fn until(&mut self, asks: bool, is: impl Fn(&Said) -> bool) -> Instant {
        let end = Instant::now() + Duration::from_secs(8);
        while Instant::now() < end {
            if asks {
                self.order(Order::Asked);
            }
            let wait = Instant::now() + Duration::from_millis(100);
            while let Ok((at, _, said)) = self.said.recv_timeout(wait.saturating_duration_since(Instant::now())) {
                if is(&said) {
                    return at;
                }
            }
        }
        panic!("not said in time")
    }

    fn ended_within(&mut self, most: Duration) -> bool {
        let end = Instant::now() + most;
        while Instant::now() < end {
            if self.child.try_wait().unwrap().is_some() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        false
    }
}

impl Drop for Voice {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[test]
fn nobody_asking_closes_the_microphone_in_about_a_second_and_what_was_said_is_still_told() {
    let mut v = Voice::start(60_000);
    v.order(Order::Begin(1));
    // three seconds of asking: it stays open
    let piece = |s: &Said| matches!(s, Said::Piece(_));
    v.until(true, piece);
    let last = Instant::now();
    let closed = v.until(false, |s| *s == Said::Mic(false));
    let took = closed.duration_since(last);
    assert!((500..2_500).contains(&took.as_millis()), "{took:?}");
    v.until(false, |s| matches!(s, Said::Over(_)));
}

#[test]
fn the_engine_gone_ends_it_at_once_with_the_microphone_open() {
    let mut v = Voice::start(60_000);
    v.order(Order::Begin(1));
    v.until(true, |s| *s == Said::Mic(true));
    v.to = None;
    assert!(v.ended_within(Duration::from_millis(900)), "it runs on with nobody there");
}

#[test]
fn it_ends_itself_some_time_after_the_last_talk() {
    let mut v = Voice::start(300);
    v.order(Order::Begin(1));
    v.until(true, |s| *s == Said::Mic(true));
    v.order(Order::Stop);
    v.until(false, |s| *s == Said::Mic(false));
    assert!(v.ended_within(Duration::from_secs(5)), "it keeps the models' memory");
}
