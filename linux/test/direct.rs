//! The keys of a script told to the engine with no fcitx5 between, for the tests to hold what comes through it to.
//! `direct <run> <data>`: a line of standard input is `sym states code up repeat time`, a line written what came of it:
//! taken, commit, composition and candidates, parted by tabs.

use std::path::PathBuf;
use std::time::{Duration, Instant};
use youmo_desk_socket::dial::{Dialler, to_engine};
use youmo_desk_ui::codes;
use youmo_wire::link::Link;
use youmo_wire::message::{Answer, Field, Key, Program, Request};

fn main() {
    let mut paths = std::env::args_os().skip(1).map(PathBuf::from);
    let (run, data) = (paths.next().unwrap(), paths.next().unwrap());
    let mut link = Link::new(Dialler::new(7, "direct", to_engine(run, data, || {})));
    let began = Instant::now();
    while link.settle().is_none() {
        assert!(began.elapsed() < Duration::from_secs(20), "no engine");
        std::thread::sleep(Duration::from_millis(10));
    }
    let field = Field { program: Program::Ordinary, ..Field::default() };
    link.call(Request::Focus { context: Some(1), field }).unwrap();
    for line in std::io::stdin().lines().map(Result::unwrap) {
        let n: Vec<i64> = line.split(' ').map(|n| n.parse().unwrap()).collect();
        let vk = codes::linux(n[2] as u16 - 8).unwrap().0;
        let (up, repeat, time_ms) = (n[3] == 1, n[4] == 1, n[5]);
        let key = Key { sym: n[0] as i32, states: n[1] as i32, vk, up, repeat, time_ms, ..Key::default() };
        let Answer::Shown(s) = link.call(Request::Key { context: 1, key }).unwrap().answer else { panic!() };
        let candidates: Vec<String> = s.candidates.iter().map(|c| format!("{}{}", c.label, c.text)).collect();
        println!("{}\t{}\t{}\t{}", i32::from(s.taken), s.commit, s.preedit, candidates.join(" "));
    }
}
