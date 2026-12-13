//! The typist on this machine over a real pack, as the keyboard drives it: `cargo run --release -p youmo-typist
//! --example type -- <text.youmopack or dir> <keys>...`; each argument typed letter by letter, then space; `im=<name>`
//! switches the input method, `<schema key>=<value>` sets that one setting, `toggle=<name>`
//! turns a toggle over (`chttrans`), `quick` and `unicode` open those inputs for the next keys, `mem` prints this process's footprint (macOS);
//! `~<keys>` types them and no space, `filter:…` is 展开候选's bar's key (`filter:tone:4`, `filter:singles:on`), timed.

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
    println!("methods {:?}, 98 {}", t.methods(), t.has_wubi98());
    for w in words {
        if let Some(key) = Key::named(w).filter(|_| w.starts_with("filter:")) {
            let t1 = Instant::now();
            let r = t.key(key, true).unwrap();
            let shown = &r.candidates[..r.candidates.len().min(8)];
            println!("{w}: {} | {} shown {shown:?} in {:?}", r.preedit, r.candidates.len(), t1.elapsed());
            let t1 = Instant::now();
            let all = t.candidates(0, 100_000).unwrap().len();
            println!("  all {all} kept in {:?}", t1.elapsed());
            continue;
        }
        let (w, space) = w.strip_prefix('~').map_or((w.as_str(), true), |k| (k, false));
        if let Some((key, value)) = w.split_once('=') {
            match key {
                "toggle" => {
                    let id = t.toggles().unwrap().into_iter().find(|s| s.name == value).expect(value).id;
                    t.toggle(id).unwrap();
                }
                "im" => println!("{w}: {:?}", t.set_method(value, true).unwrap().map(|r| r.commit)),
                _ => t.set_options("HIGH", &[(key.to_string(), value.to_string())]).unwrap(),
            }
            continue;
        }
        if w == "mem" {
            let out = std::process::Command::new("footprint").arg(std::process::id().to_string()).output().unwrap();
            let said = String::from_utf8_lossy(&out.stdout);
            println!("{}", said.lines().find(|l| l.contains("Footprint:")).unwrap_or("no footprint"));
            continue;
        }
        if w == "unicode" || w == "quick" {
            let t1 = Instant::now();
            let r = if w == "quick" { t.quick_phrase(true) } else { t.unicode(true) }.unwrap();
            println!("{w}: {} {:?} in {:?}", r.aux, r.candidates, t1.elapsed());
            continue;
        }
        let mut shown = None;
        let t1 = Instant::now();
        for c in w.chars() {
            shown = Some(t.key(Key::Char(c), true).unwrap());
        }
        let per_key = t1.elapsed() / w.chars().count().max(1) as u32;
        if let Some(s) = shown {
            println!("{w}: {} | {:?} ({per_key:?} a key)", s.preedit, s.candidates);
            if !space {
                let all = t.candidates(0, 100_000).unwrap();
                let lone: Vec<usize> = (0..all.len()).filter(|&i| all[i].chars().count() == 1).collect();
                println!("  {} listed, {} lone, the last lone at {:?}", all.len(), lone.len(), lone.last());
            }
        }
        if space {
            println!("  space commits {:?}", t.key(Key::Space, true).unwrap().commit);
        }
    }
    for line in t.take_logs() {
        println!("log: {line}");
    }
}
