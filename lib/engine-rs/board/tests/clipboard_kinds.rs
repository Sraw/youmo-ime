//! 号码 链接 地址 told on made-up entries (data/clipboard_kinds*.tsv: the kinds, the text, why it is hard).

use youmo_board::clipboard_kinds::kinds;

/// Of a kind: told and right, told, should be told.
type Counts = [[u32; 3]; 3];

fn counted(set: &str) -> Counts {
    let mut counts = Counts::default();
    for line in set.lines() {
        let fields: Vec<&str> = line.split('\t').collect();
        let (kind, why) = (fields[0], fields[fields.len() - 1]);
        let text = fields[1..fields.len() - 1].join("\t").replace("\\n", "\n").replace("\\t", "\t");
        let k = kinds(&text.encode_utf16().collect::<Vec<_>>());
        for (i, (name, told)) in [('N', k.number), ('L', k.link), ('A', k.address)].into_iter().enumerate() {
            let should = kind.contains(name);
            counts[i][0] += u32::from(told && should);
            counts[i][1] += u32::from(told);
            counts[i][2] += u32::from(should);
            if told != should {
                println!("{} {name} {text:?} ({why})", if told { "wrong " } else { "missed" });
            }
        }
    }
    counts
}

/// One missed is what hurts, so that is what fails: percent of those that should be told, 号码, 链接, 地址.
fn holds(set: &str) {
    let counts = counted(set);
    println!("{counts:?}");
    for ([right, _, should], all) in counts.into_iter().zip([99, 98, 96]) {
        assert!(right * 100 >= should * all, "{right} told of {should}");
    }
}

#[test]
fn the_set_worked_on() {
    holds(include_str!("data/clipboard_kinds.tsv"));
}

/// Written before the rules and not worked on: a rule changed for one of these makes it no measure.
#[test]
fn the_set_kept_apart() {
    holds(include_str!("data/clipboard_kinds_held.tsv"));
}

/// Written before the rules that tell whatever is in doubt.
#[test]
fn the_set_written_for_these_rules() {
    holds(include_str!("data/clipboard_kinds_new.tsv"));
}

/// Keys, hashes, colours and files' names beside the numbers most like them: each one as it should be.
// @Uat("TB-489")
#[test]
fn what_is_made_for_machines_is_no_number() {
    let [[right, told, should], ..] = counted(include_str!("data/clipboard_kinds_machine.tsv"));
    assert_eq!((right, told), (should, should));
}

/// A kind that holds everything is not worth opening.
#[test]
fn ordinary_text_is_seldom_told() {
    for set in ["chat", "dialog", "web"] {
        let file = format!("{}/../../ime-eval/data/pinyin-{set}.tsv", env!("CARGO_MANIFEST_DIR"));
        let file = std::fs::read_to_string(file).unwrap();
        let lines = file.lines().filter(|l| !l.starts_with('#')).map(|l| l.split('\t').collect::<Vec<_>>());
        // the sentence, and what was said before it
        let texts: Vec<&str> = lines.flat_map(|f| [Some(f[1]), f.get(3).copied()]).flatten().collect();
        let mut told = [0; 3];
        for text in &texts {
            let k = kinds(&text.encode_utf16().collect::<Vec<_>>());
            for (i, (name, is)) in [("N", k.number), ("L", k.link), ("A", k.address)].into_iter().enumerate() {
                told[i] += usize::from(is);
                if is {
                    println!("{set} {name} {text}");
                }
            }
        }
        println!("{set}: {told:?} of {}", texts.len());
        assert!(told.iter().all(|n| n * 100 < texts.len() * 5), "{set}: {told:?} of {}", texts.len());
    }
}

#[test]
fn only_the_first_5000_are_looked_at() {
    let at = |n: usize| kinds(&format!("{}，13800000001", "好".repeat(n)).encode_utf16().collect::<Vec<_>>()).number;
    assert!(at(4900) && !at(4995));
}

#[test]
fn an_entry_may_end_anywhere() {
    let sets = [
        include_str!("data/clipboard_kinds.tsv"),
        include_str!("data/clipboard_kinds_held.tsv"),
        include_str!("data/clipboard_kinds_new.tsv"),
        include_str!("data/clipboard_kinds_machine.tsv"),
    ];
    for text in sets.iter().flat_map(|s| s.lines()) {
        let text: Vec<u16> = text.encode_utf16().collect();
        for end in 0..=text.len() {
            kinds(&text[..end]);
            kinds(&text[end..]);
        }
    }
}

/// `cargo test --release -p youmo-board --test clipboard_kinds -- --ignored --nocapture`
#[test]
#[ignore = "a measure"]
fn how_long_it_takes() {
    let set = include_str!("data/clipboard_kinds.tsv").replace('\t', " ");
    let of = |s: &str, n: usize| s.encode_utf16().collect::<Vec<_>>().into_iter().cycle().take(n).collect::<Vec<u16>>();
    let lines: Vec<&str> = set.lines().collect();
    let usual = (0..lines.len()).map(|i| of(&format!("{} {}", lines[i], lines[(i * 7 + 3) % lines.len()]), 50));
    let mut sets = vec![("50 long", usual.collect::<Vec<_>>())];
    let long = [
        ("mixed", &*set),
        ("digits", "1234567890"),
        ("spaced", "12 345 6 "),
        ("chat", "今天我们在这里说话"),
        ("roads", "小熊路口三"),
        ("marks", "a."),
        ("dashes", "a-"),
        ("chained", "ab1/"),
        ("dots", "ab.c."),
        ("numerals", "一二"),
        ("all roads", "海通路 3 "),
    ];
    sets.extend(long.map(|(name, s)| (name, vec![of(s, 5000)])));
    for (name, texts) in sets {
        // the best of many for each text: what else the machine does is left out
        let best = |t: &Vec<u16>| {
            let once = || {
                let from = std::time::Instant::now();
                std::hint::black_box(kinds(t));
                from.elapsed()
            };
            (0..200).map(|_| once()).min().unwrap()
        };
        let one = texts.iter().map(best).sum::<std::time::Duration>() / texts.len() as u32;
        println!("{name}: {one:?}, 1000 {:?}, 5000 {:?}", one * 1000, one * 5000);
    }
}
