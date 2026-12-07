//! The typist on this machine over a real pack, as the keyboard drives it: `cargo run --release -p youmo-typist
//! --example type -- <text.youmopack or dir> <keys>...`; each argument typed letter by letter, then space.

use std::path::Path;
use std::time::{Duration, Instant};
use youmo_typist::typist::{Key, Typist};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some((data, words)) = args.split_first() else {
        eprintln!("usage: type <text.youmopack | dir> <keys>...");
        std::process::exit(2);
    };
    let t0 = Instant::now();
    let mut t = Typist::open(Path::new(data), None, 8 * 3_600_000, Duration::ZERO).unwrap_or_else(|e| panic!("{e}"));
    println!("opened in {:?}", t0.elapsed());
    for w in words {
        let mut shown = None;
        let t1 = Instant::now();
        for c in w.chars() {
            shown = Some(t.key(Key::Char(c), true).unwrap());
        }
        let per_key = t1.elapsed() / w.chars().count().max(1) as u32;
        if let Some(s) = shown {
            println!("{w}: {} | {:?} ({per_key:?} a key)", s.preedit, s.candidates);
        }
        println!("  space commits {:?}", t.key(Key::Space, true).unwrap().commit);
    }
    for line in t.take_logs() {
        println!("log: {line}");
    }
}
