//! Ink being read and the keys typed beside it as the Android app's `HandwritingRecognition` and `InkKeys` order them
//! (parity/touch/ink-keys*, written by the app's InkKeysParityTest): a line for each script line, what the recognizer,
//! the engine and the keys were told.

use youmo_board::handwriting::{InkPad, Stroke};
use youmo_board::hold::BackspaceHold;
use youmo_board::ink_keys::{InkAction, InkKeys, Step};
use youmo_board::posted::NEVER;
use youmo_engine::handwriting::InkReading;

struct Run {
    pad: InkPad,
    keys: InkKeys<String>,
    base: i32,
    now: i64,
    echo: bool,
    told: Vec<String>,
}

fn names(strokes: &[Stroke]) -> String {
    format!("[{}]", strokes.iter().map(|s| s[0].to_string()).collect::<Vec<_>>().join(","))
}

impl Run {
    fn new() -> Self {
        let pad = InkPad::default();
        let base = pad.piece();
        let mut keys = InkKeys::new(&pad);
        keys.ended = base - 1;
        Run { pad, keys, base, now: 1000, echo: false, told: vec![] }
    }

    fn press(&mut self, key: &str) {
        if let Some(key) = self.keys.press(key.into(), &self.pad) {
            self.act(&key);
        }
    }

    fn act(&mut self, key: &str) {
        let hold = BackspaceHold::default();
        let action = match key {
            "backspace" | "two" => InkAction::Backspace(None),
            "repeat" => InkAction::Backspace(Some(&hold)),
            "down" => InkAction::BackspaceDown(&hold),
            "other" | "leave" => InkAction::Other,
            _ => InkAction::Engine,
        };
        let took = self.keys.took(action, &mut self.pad, self.now);
        self.told.push(format!("{key} took={took} taken={} busy={}", !hold.repeat(false), self.keys.busy()));
        if key == "two" {
            self.press("engine");
        }
        if key == "leave" {
            self.keys.restart(&mut self.pad);
        }
    }

    fn turns(&mut self) {
        while let Some(step) = self.keys.turn() {
            match step {
                Step::Run(strokes) => self.told.push(format!("run {}", names(&strokes))),
                Step::Reading { reading, piece } => {
                    let texts: Vec<String> = reading.texts.iter().map(|t| String::from_utf16(t).unwrap()).collect();
                    self.told.push(format!("reading [{}] {}", texts.join(", "), piece - self.base));
                    if std::mem::take(&mut self.echo) {
                        self.press("engine");
                    }
                }
                Step::Key(key) => self.act(&key),
            }
        }
    }

    fn line(&mut self, line: &str) -> String {
        let f: Vec<&str> = line.split(' ').collect();
        if matches!(f[0], "up" | "tick" | "press") {
            self.now += f.last().unwrap().parse::<i64>().unwrap();
        }
        let (pad, now) = (&mut self.pad, self.now);
        match f[0] {
            "down" => {
                pad.finish_off();
                pad.down(f[1].parse().unwrap(), 0.0);
            }
            "move" => pad.moved(f[1].parse().unwrap(), 0.0),
            "up" => {
                if let Some(read) = pad.up(now) {
                    self.keys.read(read);
                }
                pad.finish_later(now);
            }
            "cancel" => pad.cancel(),
            "tick" => drop(pad.tick(now)),
            "next" => {
                pad.finish_off();
                pad.next();
            }
            "restart" => self.keys.restart(pad),
            "ended" => self.keys.ended = pad.piece() + f[1].parse::<i32>().unwrap(),
            "wipe" => {
                if pad.ended(self.keys.ended) {
                    pad.finish_off();
                }
            }
            "loadable" => self.keys.loadable = f[1] == "1",
            "echo" => self.echo = true,
            "press" => self.press(f[1]),
            "ran" => {
                let reading = || InkReading::new(vec![f[1].encode_utf16().collect()], vec![0.0]);
                self.keys.ran((f[1] != "-").then(reading));
            }
            _ => panic!("{line}"),
        }
        self.turns();
        let told = std::mem::take(&mut self.told).join("; ");
        let pad = &self.pad;
        let wake = if pad.wake_at() == NEVER { "never".into() } else { format!("+{}", pad.wake_at() - self.now) };
        let (busy, piece, drawing) = (self.keys.busy(), pad.piece() - self.base, pad.under_pen().is_some());
        let told = if told.is_empty() { "-" } else { &told };
        format!("{told}\t{busy} {piece} {} {drawing} {wake}", names(pad.finished()))
    }
}

#[test]
fn ink_keys_as_kotlin() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../parity/touch");
    let input = std::fs::read_to_string(format!("{dir}/ink-keys-in.txt")).unwrap();
    let expected = std::fs::read_to_string(format!("{dir}/ink-keys.tsv")).unwrap();
    assert_eq!(input.lines().count(), expected.lines().count());
    let mut run = Run::new();
    for (i, (line, expected)) in input.lines().zip(expected.lines()).enumerate() {
        assert_eq!(run.line(line), expected, "ink-keys.tsv line {}: {line}", i + 1);
    }
}
