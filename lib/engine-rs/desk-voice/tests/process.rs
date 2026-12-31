//! The process itself: its microphone closes, and it ends, whatever becomes of the engine.

use std::ffi::OsString;
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};
use youmo_desk_voice::ask::Ask;
use youmo_desk_voice::line::{Manner, Order, Said};

// YOUMO_VOICE: a package's own, where the test is run on another machine than it was built on
fn program() -> OsString {
    std::env::var_os("YOUMO_VOICE").unwrap_or_else(|| env!("CARGO_BIN_EXE_youmo-voice").into())
}

struct Voice {
    child: Child,
    to: Option<ChildStdin>,
    said: Receiver<(Instant, u32, Said)>,
}

impl Voice {
    fn start(keep_ms: u64) -> Voice {
        Voice::with(&[&format!("--keep-ms={keep_ms}")])
    }

    fn with(args: &[&str]) -> Voice {
        Voice::run(&[&["--fake"], args].concat())
    }

    fn run(args: &[&str]) -> Voice {
        let mut child =
            Command::new(program()).args(args).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
        let (tx, said) = mpsc::channel();
        let out = BufReader::new(child.stdout.take().unwrap());
        std::thread::spawn(move || {
            for line in out.lines().map_while(Result::ok) {
                // a real recognizer's question of the user's words, which goes on without an answer
                if Ask::read(&line).is_some() {
                    continue;
                }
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

// what was said and the user's words are in its memory
#[cfg(windows)]
#[test]
fn a_crash_report_of_it_has_no_heap() {
    use std::os::windows::io::AsRawHandle;
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::System::ErrorReporting::{WER_FAULT_REPORTING_FLAG_NOHEAP, WerGetFlags};
    let mut v = Voice::start(60_000);
    v.order(Order::Begin(1, Manner::default()));
    v.until(true, |s| *s == Said::Mic(true));
    // SAFETY: the child is held here
    let flags = unsafe { WerGetFlags(HANDLE(v.child.as_raw_handle())) }.unwrap();
    assert_eq!(flags.0 & WER_FAULT_REPORTING_FLAG_NOHEAP.0, WER_FAULT_REPORTING_FLAG_NOHEAP.0);
}

#[test]
fn nobody_asking_closes_the_microphone_in_about_a_second_and_what_was_said_is_still_told() {
    let mut v = Voice::start(60_000);
    v.order(Order::Begin(1, Manner::default()));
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
    v.order(Order::Begin(1, Manner::default()));
    v.until(true, |s| *s == Said::Mic(true));
    v.to = None;
    assert!(v.ended_within(Duration::from_millis(900)), "it runs on with nobody there");
}

#[test]
fn it_ends_itself_some_time_after_the_last_talk() {
    let mut v = Voice::start(300);
    v.order(Order::Begin(1, Manner::default()));
    v.until(true, |s| *s == Said::Mic(true));
    v.order(Order::Stop);
    v.until(false, |s| *s == Said::Mic(false));
    assert!(v.ended_within(Duration::from_secs(5)), "it keeps the models' memory");
}

fn is_words(said: &Said) -> bool {
    matches!(said, Said::Tail(_))
}

// how long the microphone was open, asked after all the while
fn open_for(v: &mut Voice) -> Duration {
    v.order(Order::Begin(1, Manner::default()));
    let opened = v.until(true, |s| *s == Said::Mic(true));
    v.until(true, |s| *s == Said::Mic(false)).duration_since(opened)
}

#[test]
fn a_quiet_while_closes_it_and_words_put_that_off() {
    // the made-up sentences are 0.6 s apart, their characters 0.15 s
    let took = open_for(&mut Voice::with(&["--quiet-ms=500"]));
    assert!((1_200..2_600).contains(&took.as_millis()), "{took:?}");
}

#[test]
fn the_longest_talk_ends_and_the_user_is_told() {
    let mut v = Voice::with(&["--longest-ms=1500"]);
    let took = open_for(&mut v);
    assert!((1_400..2_300).contains(&took.as_millis()), "{took:?}");
    v.until(true, |s| matches!(s, Said::Over(why) if why.contains("10 分钟")));
}

#[test]
#[cfg(unix)]
fn stopped_for_a_while_as_by_the_computers_sleep_it_closes_on_waking() {
    let mut v = Voice::with(&[]);
    v.order(Order::Begin(1, Manner::default()));
    v.until(true, is_words);
    let signal = |name: &str| {
        assert!(Command::new("/bin/kill").args([name, &v.child.id().to_string()]).status().unwrap().success())
    };
    signal("-STOP");
    std::thread::sleep(Duration::from_millis(3_300));
    signal("-CONT");
    let woke = Instant::now();
    assert!(v.until(true, |s| *s == Said::Mic(false)).duration_since(woke) < Duration::from_millis(900));
}

#[test]
fn a_recognizer_that_hangs_keeps_no_microphone_open() {
    for how in ["unasked", "lift", "stop", "gone"] {
        let mut v = Voice::with(&["--stuck"]);
        v.order(Order::Begin(1, Manner::default()));
        v.until(true, is_words);
        match how {
            "lift" => v.order(Order::Lift),
            "stop" => v.order(Order::Stop),
            "gone" => v.to = None,
            _ => {}
        }
        if how == "gone" {
            assert!(v.ended_within(Duration::from_millis(900)), "{how}");
        } else {
            v.until(false, |s| *s == Said::Mic(false));
        }
    }
}

#[test]
fn a_microphone_that_never_opens_holds_up_neither_the_orders_nor_the_end() {
    let mut v = Voice::with(&["--stuck-mic"]);
    v.order(Order::Begin(1, Manner::default()));
    v.until(true, is_words);
    v.order(Order::Lift);
    // wanted no more and not known to be closed: no answer, by which the engine ends the process
    std::thread::sleep(Duration::from_millis(1_300));
    v.said.try_iter().for_each(drop);
    for _ in 0..5 {
        v.order(Order::Asked);
    }
    let said: Vec<Said> =
        std::iter::from_fn(|| v.said.recv_timeout(Duration::from_millis(300)).ok()).map(|s| s.2).collect();
    assert!(!said.iter().any(|s| matches!(s, Said::Here | Said::Mic(_) | Said::Over(_))), "{said:?}");
    v.to = None;
    assert!(v.ended_within(Duration::from_millis(900)));
}

#[test]
fn where_nothing_can_recognize_the_microphone_stays_closed_and_the_user_is_told_why() {
    let mut v = Voice::with(&["--refuses"]);
    v.order(Order::Begin(1, Manner::default()));
    let mut said = Vec::new();
    while !matches!(said.last(), Some(Said::Over(_))) {
        said.push(v.said.recv_timeout(Duration::from_secs(5)).expect("nothing is said").2);
    }
    assert_eq!(said, [Said::Over("还没有语音包".into())]);
}

#[test]
fn a_microphone_whose_driver_says_it_is_gone_closes_at_once_with_the_reason() {
    let mut v = Voice::with(&["--lost-mic"]);
    v.order(Order::Begin(1, Manner::default()));
    let opened = v.until(true, |s| *s == Said::Mic(true));
    let took = v.until(true, |s| *s == Said::Mic(false)).duration_since(opened);
    // the driver says so after 0.5 s; one that says nothing is waited for longer
    assert!(took < Duration::from_millis(1_900), "{took:?}");
    v.until(true, |s| *s == Said::Over("麦克风没有了".into()));
}

#[test]
fn a_microphone_unplugged_in_a_talk_closes_and_what_was_heard_is_still_told() {
    let mut v = Voice::with(&["--gone-mic"]);
    v.order(Order::Begin(1, Manner::default()));
    let opened = v.until(true, |s| *s == Said::Mic(true));
    let mut said = Vec::new();
    let over = Said::Over("没有找到麦克风".into());
    while said.last().is_none_or(|(_, s)| *s != over) {
        v.order(Order::Asked);
        said.extend(v.said.recv_timeout(Duration::from_millis(100)).ok().map(|(at, _, s)| (at, s)));
        assert!(opened.elapsed() < Duration::from_secs(8), "{said:?}");
    }
    let closed = said.iter().find(|(_, s)| *s == Said::Mic(false)).expect("told to be closed").0;
    let took = closed.duration_since(opened);
    assert!((1_900..2_800).contains(&took.as_millis()), "{took:?}");
    assert!(said.iter().any(|(_, s)| matches!(s, Said::Piece(_))), "{said:?}");
}

/// What a real recognizer built with `recordings` makes of each .wav of the folder YOUMO_SAY, by the pack YOUMO_PACK, on
/// standard output as `<name><tab><text>`: to compare two builds of it. YOUMO_VOICE says which.
#[test]
#[ignore = "takes a voice pack, recordings and a program with recognizers"]
fn recordings_written_down() {
    let set = |name: &str| std::env::var(name).unwrap_or_else(|_| panic!("{name} is not set"));
    let packs = tempfile::tempdir().unwrap();
    let packs = format!("--packs={}", packs.path().display());
    let put = Command::new(program()).arg(format!("--import={}", set("YOUMO_PACK"))).arg(&packs).output().unwrap();
    assert!(put.status.success(), "{put:?}");
    let mut files: Vec<_> = std::fs::read_dir(set("YOUMO_SAY")).unwrap().map(|f| f.unwrap().path()).collect();
    files.retain(|f| f.extension().is_some_and(|e| e == "wav"));
    files.sort();
    assert!(!files.is_empty());
    for file in files {
        // 16 kHz, 16 bits, one channel
        let long = Duration::from_millis(file.metadata().unwrap().len() / 32);
        let mut v = Voice::run(&[&packs, &format!("--wav={}", file.display())]);
        v.order(Order::Begin(1, Manner::default()));
        let (mut text, mut stops, mut end) = (String::new(), None, Instant::now() + Duration::from_secs(60) + long);
        loop {
            assert!(Instant::now() < end, "{} takes too long", file.display());
            v.order(Order::Asked);
            if stops.is_some_and(|at| Instant::now() >= at) {
                v.order(Order::Lift);
                (stops, end) = (None, Instant::now() + Duration::from_secs(30));
            }
            match v.said.recv_timeout(Duration::from_millis(100)) {
                Ok((at, _, Said::Mic(true))) => stops = Some(at + long + Duration::from_millis(500)),
                Ok((_, _, Said::Piece(piece))) => text += &piece,
                Ok((_, _, Said::Over(why))) => {
                    println!("{}\t{text}{why}", file.file_name().unwrap().to_string_lossy());
                    break;
                }
                _ => {}
            }
        }
    }
}
