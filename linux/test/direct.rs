//! The keys of a script told to the engine with no fcitx5 between, for the tests to hold what comes through it to.
//! `direct <run> <data>`: a line of standard input is `sym states code up repeat time`, a line written what came of it:
//! taken, commit, composition and candidates, parted by tabs. `copy` has the first candidate's report copied, and is
//! answered by what is said of that and the composition, or by `late` as where the addon would wait no longer.

use std::path::PathBuf;
use std::time::{Duration, Instant};
use youmo_desk_socket::dial::{Dialler, to_engine};
use youmo_desk_ui::codes;
use youmo_wire::link::{Link, Ports};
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
    let mut page = 0;
    for line in std::io::stdin().lines().map(Result::unwrap) {
        if line == "copy" {
            println!("{}", copied(&mut link, page).unwrap_or_else(|| "late".into()));
            continue;
        }
        let n: Vec<i64> = line.split(' ').map(|n| n.parse().unwrap()).collect();
        let vk = codes::linux(n[2] as u16 - 8).unwrap().0;
        let (up, repeat, time_ms) = (n[3] == 1, n[4] == 1, n[5]);
        let key = Key { sym: n[0] as i32, states: n[1] as i32, vk, up, repeat, time_ms, ..Key::default() };
        let Answer::Shown(s) = link.call(Request::Key { context: 1, key }).unwrap().answer else { panic!() };
        page = s.page;
        let candidates: Vec<String> = s.candidates.iter().map(|c| format!("{}{}", c.label, c.text)).collect();
        println!("{}\t{}\t{}\t{}", i32::from(s.taken), s.commit, s.preedit, candidates.join(" "));
    }
}

fn copied(link: &mut Link<impl Ports>, page: u32) -> Option<String> {
    let mut shown = |request| match link.call(request)?.answer {
        Answer::Shown(s) => Some(s),
        other => panic!("{other:?}"),
    };
    let mut s = shown(Request::Hold { context: 1, page, index: 0 })?;
    for line in ["为什么排在这", "复制给开发者"] {
        let rows = s.card.unwrap().rows;
        let row = rows.iter().find(|r| r.text == line).and_then(|r| r.id).expect(line);
        s = shown(Request::Choose { context: 1, page: s.page, row })?;
    }
    Some(format!("{}\t{}", s.tip, s.preedit))
}
