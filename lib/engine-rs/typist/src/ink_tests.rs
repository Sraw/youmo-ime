//! Handwriting over the keys held to the Kotlin host and engines: parity/keys/typist-ink, which ime-eval's
//! TypistInkParityTest writes. A line's fields are apart by tabs; a line break typed is written `\n`.

use crate::tests::{NOW, ZONE};
use crate::typist::{Key, Reply, Typist, nine_key};
use std::path::Path;
use youmo_engine::handwriting::InkReading;
use youmo_engine::runtime::im;
use youmo_engine::text::u16s;
use youmo_pack::testing::{scratch, stored_zip};

/// The field as the keyboard fills it.
#[derive(Default)]
struct Field {
    text: String,
    shown: Reply,
}

impl Field {
    fn does(&mut self, r: Reply, key: Option<Key>) {
        for _ in 0..r.delete_before {
            self.text.pop();
        }
        self.text.push_str(&r.commit);
        match key {
            Some(Key::Backspace) if r.handed_back => drop(self.text.pop()),
            Some(Key::Enter) if r.handed_back => self.text.push('\n'),
            _ => assert!(!r.handed_back),
        }
        self.shown = r;
    }
}

fn reading(f: &[&str]) -> InkReading {
    let (texts, scores) = f.chunks(2).map(|c| (u16s(c[0]), c[1].parse::<f64>().unwrap())).unzip();
    InkReading::new(texts, scores)
}

// the keys of a step but `ink`, `pick` and the field's
fn key_of(f: &[&str]) -> Option<Key> {
    Some(match f[0] {
        "key" => Key::Char(f[1].chars().next().unwrap()),
        "nine" => Key::Char(nine_key(f[1].parse().unwrap()).unwrap()),
        "space" => Key::Space,
        "mark" => Key::Char(','),
        "enter" => Key::Enter,
        "backspace" => Key::Backspace,
        "down" => Key::PageDown,
        "up" => Key::PageUp,
        _ => return None,
    })
}

fn run(t: &mut Typist, field: &mut Field, f: &[&str]) {
    let learning = f[2] == "learn";
    if let Some(key) = key_of(f) {
        return field.does(t.key(key, learning).unwrap(), Some(key));
    }
    let reply = match f[0] {
        "ink" => match t.ink(f[1].parse().unwrap(), reading(&f[3..]), learning).unwrap() {
            Some(r) => r,
            None => return assert_eq!(t.method(), im::ENGLISH),
        },
        // what it lists is each side's own: only what the ink typed meanwhile comes to once it is left
        "quick" => {
            let opened = t.quick_phrase(learning).unwrap();
            let read = t.ink(f[1].parse().unwrap(), reading(&f[3..]), learning).unwrap();
            let read = read.map(|r| r.commit).unwrap_or_default();
            let left = t.key(Key::Backspace, learning).unwrap();
            Reply { commit: opened.commit + &read + &left.commit, ..left }
        }
        "pick" => t.pick_nth(f[1].parse().unwrap(), learning).unwrap(),
        "at" => t.pick_nth_of_all(f[1].parse().unwrap(), learning).unwrap(),
        "moved" | "field" => {
            let r = t.reset().unwrap();
            let started = f[0] == "field";
            for _ in 0..if started { field.text.chars().count() } else { f[1].parse().unwrap() } {
                field.text.pop();
            }
            t.field(&field.text, started, learning).unwrap();
            r
        }
        "im" => match t.set_method(f[1], learning).unwrap() {
            Some(r) => r,
            None => return,
        },
        step => panic!("{step}"),
    };
    field.does(reply, None);
}

#[test]
fn ink_types_as_the_kotlin_host() {
    let keys = Path::new(env!("CARGO_MANIFEST_DIR")).join("../parity/keys");
    let input = std::fs::read_to_string(keys.join("typist-ink-in.txt")).unwrap();
    let expected = std::fs::read_to_string(keys.join("typist-ink.tsv")).unwrap();
    assert_eq!(input.lines().count(), expected.lines().count());
    let file = |name: &str| std::fs::read(keys.join("..").join(name)).unwrap();
    let (pinyin, stroke) = (file("fixture.data"), file("engine/files/engine/stroke.data"));
    let wubi = file("engine/files/engine/table/wbx.data");
    let data = scratch("typist-ink").join("text.youmopack");
    let files = [("engine/pinyin.data", &pinyin), ("engine/stroke.data", &stroke), ("engine/table/wbx.data", &wubi)];
    let files: Vec<(&str, &[u8])> = files.iter().map(|(n, b)| (*n, b.as_slice())).collect();
    std::fs::write(&data, stored_zip(&[&[("manifest.json", b"{}".as_slice())], files.as_slice()].concat())).unwrap();
    let mut t = Typist::open(&data, None, ZONE, NOW).unwrap();
    let mut field = Field::default();
    // the cursor moved: what is written goes in, what is typed does not
    let first =
        input.lines().map(|l| l.split('\t').collect::<Vec<_>>()).find(|f| f[0] == "ink" && f.len() > 4).unwrap();
    let written = t.ink(1, reading(&first[3..]), true).unwrap().unwrap().preedit;
    assert_eq!((t.end_input().unwrap().commit, written.is_empty()), (written, false));
    t.key(Key::Char('a'), true).unwrap();
    assert_eq!(t.end_input().unwrap().commit, "");
    t = Typist::open(&data, None, ZONE, NOW).unwrap();
    for (n, (line, want)) in input.split_terminator('\n').zip(expected.split_terminator('\n')).enumerate() {
        let f: Vec<&str> = line.split('\t').collect();
        let said = match f[0] {
            "words" => {
                let mut words: Vec<String> =
                    t.learned_words().unwrap().iter().map(|w| format!("{} {}", w.text, w.pinyin)).collect();
                words.sort();
                words.join("\t")
            }
            step => {
                if step == "new" {
                    t = Typist::open(&data, None, ZONE, NOW).unwrap();
                    field = Field::default();
                } else {
                    run(&mut t, &mut field, &f);
                }
                let (text, shown) = (field.text.replace('\n', "\\n"), &field.shown);
                format!("{text}\t{}\t{}\t{}", shown.preedit, t.ink_ended().unwrap(), shown.candidates.join(" "))
            }
        };
        assert_eq!(said, want, "typist-ink line {}: {line}", n + 1);
    }
}
