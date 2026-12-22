//! A whole keyboard's touches and the ink written on it as Kotlin's ime-core reads them (parity/touch/): made-up touches of several fingers and a device's recorded ones, a line for each
//! script line with what the keyboard was told. Floats are their bits.

use youmo_board::board_touch::{Action, BoardTouch, Cell, Event, Ink, Out, Pointer, Port, Trace};
use youmo_board::glide::Ways;
use youmo_board::handwriting::{InkPad, Read, Stroke, Writes, offered};
use youmo_board::page_stroke::Draws;

use crate::golden::words;

fn bits(v: f32) -> String {
    format!("{:x}", v.to_bits())
}

fn place(xy: &str) -> (f32, f32) {
    let (x, y) = xy.split_once(',').unwrap();
    (x.parse().unwrap(), y.parse().unwrap())
}

/// A keyboard that writes down what it is told; its keys are BoardTouchParityTest's.
#[derive(Default)]
struct Board {
    said: Vec<String>,
    keys: String,
    top: i32,
    set: Vec<String>,
    log: TapLog,
    // 两指手势 on, and the swipes read: told nothing, the golden files having none
    gestures: bool,
    read: usize,
}

impl Board {
    fn on(&self, i: usize) -> bool {
        self.set[i] == "1"
    }

    fn say(&mut self, what: &str, v: &[f32]) {
        self.said
            .push(std::iter::once(what.to_string()).chain(v.iter().map(|&v| bits(v))).collect::<Vec<_>>().join(" "));
    }

    fn row(&self, letters: &str, row: i32, left: i32, width: i32) -> Vec<(u16, Cell)> {
        let top = self.top + row * 175;
        let cell = |i: i32| Cell { left: left + i * width, top, right: left + (i + 1) * width, bottom: top + 175 };
        letters.encode_utf16().zip(0..).map(|(c, i)| (c, cell(i))).collect()
    }

    fn nine(&self, k: i32) -> Cell {
        let (left, top) = (180 + k % 3 * 240, self.top + k / 3 * 216);
        Cell { left, top, right: left + 240, bottom: top + 216 }
    }
}

impl Port for Board {
    fn enabled(&self) -> bool {
        self.on(1)
    }

    fn letters(&self) -> Vec<(u16, Cell)> {
        match self.keys.as_str() {
            "q" => {
                [self.row("qwertyuiop", 0, 0, 108), self.row("asdfghjkl", 1, 54, 108), self.row("zxcvbnm", 2, 162, 108)]
                    .concat()
            }
            "s" => [
                self.row("qwert", 0, 0, 86),
                self.row("yuiop", 0, 650, 86),
                self.row("asdfg", 1, 0, 86),
                self.row("ghjkl", 1, 650, 86),
            ]
            .concat(),
            "n" => "abcdefghijklmno".encode_utf16().zip(0..).map(|(c, i)| (c, self.nine(i / 3 + 1))).collect(),
            "0" => vec![(u16::from(b'q'), Cell::default())],
            _ => Vec::new(),
        }
    }

    fn long_press_ms(&self) -> i64 {
        300
    }

    fn strokes(&self) -> bool {
        self.on(2)
    }

    fn stroked(&mut self, path: &[f32]) {
        self.say("stroked", path);
    }

    // the oracle's is one number whatever the key
    fn stroke_lift(&self, _key_height: f32) -> f32 {
        self.set[8].parse().unwrap()
    }

    fn tap_key(&mut self, x: f32, y: f32) {
        self.say("tap", &[x, y]);
    }

    fn stroke_keys(&self) -> Vec<Cell> {
        if self.keys == "n" { vec![self.nine(0)] } else { Vec::new() }
    }

    fn own_ways(&mut self, x: f32, y: f32) -> Ways {
        self.say("ways", &[x, y]);
        Ways::vertical(self.on(6), self.on(7))
    }

    // a 10th field: the scripts written before it have none
    fn key_holds(&self) -> bool {
        self.set.get(9).is_some_and(|s| s == "1")
    }

    fn writes(&self) -> bool {
        self.on(3)
    }

    fn ink_loadable(&mut self) -> bool {
        self.on(4) && self.on(5)
    }

    fn ink(&mut self, ink: Ink) {
        match ink {
            Ink::Down(x, y) => self.say("ink down", &[x, y]),
            Ink::Move(x, y) => self.say("ink move", &[x, y]),
            Ink::Up(time) => self.say(&format!("ink up {time}"), &[]),
            Ink::Cancel => self.say("ink cancel", &[]),
        }
    }

    fn writing_area(&self, _x: f32, y: f32) -> bool {
        matches!(self.keys.as_str(), "q" | "s" | "n") && y >= self.top as f32 && y < (self.top + 432) as f32
    }

    fn glided(&mut self, path: &[f32], centres: &[(u16, (f32, f32))]) {
        self.say("glided", path);
        for &(c, (x, y)) in centres {
            self.say(&String::from_utf16(&[c]).unwrap(), &[x, y]);
        }
    }

    fn trace(&mut self, trace: Trace) {
        if let Some(line) = self.log.told(trace) {
            self.say(&line, &[]);
        }
    }

    fn two_fingers(&self) -> bool {
        self.gestures
    }

    fn two_finger(&mut self, _way: youmo_board::swipe_slots::Way) {
        self.read += 1;
    }
}

/// `StrokeTapTrace`, which stays Kotlin's: its line holds all a touch told it. Density 1, touch slop 20.
#[derive(Default)]
struct TapLog {
    down: Option<(f32, f32, i64, Cell, bool, i64)>,
    last_up: Option<i64>,
    gap: i64,
    far: (f32, f32, f32),
    last: (f32, f32),
    outside: bool,
    multi: bool,
    started: Option<(i64, f32)>,
    read: Option<Option<char>>,
    tapped: bool,
}

impl TapLog {
    fn told(&mut self, trace: Trace) -> Option<String> {
        match trace {
            Trace::Down { x, y, time, cell, stroking, long_press_ms } => {
                *self = TapLog {
                    down: Some((x, y, time, cell, stroking, long_press_ms)),
                    last_up: self.last_up,
                    gap: self.last_up.map_or(-1, |up| time - up),
                    last: (x, y),
                    ..Default::default()
                };
            }
            Trace::Read(kind) => self.read = Some(kind),
            Trace::Tapped => self.tapped = true,
            Trace::Up { time, cancelled } => return self.up(time, cancelled),
            Trace::OtherFinger => self.multi |= self.down.is_some(),
            Trace::Started(time) => {
                if let (Some(down), None) = (self.down, self.started) {
                    self.started = Some((time - down.2, self.far.0));
                }
            }
            Trace::Move(x, y) => {
                let (x0, y0, _, c, ..) = self.down?;
                self.last = (x, y);
                let far = f64::from(x - x0).hypot(f64::from(y - y0)) as f32;
                if far > self.far.0 {
                    self.far = (far, x - x0, y - y0);
                }
                let within = |v: f32, from: i32, to: i32| v >= from as f32 - 20.0 && v < to as f32 + 20.0;
                self.outside |= !within(x, c.left, c.right) || !within(y, c.top, c.bottom);
            }
        }
        None
    }

    fn up(&mut self, time: i64, cancelled: bool) -> Option<String> {
        let (x0, y0, t0, c, stroking, long_press) = self.down.take()?;
        self.last_up = Some(time);
        let result = match (self.started, self.read) {
            _ if cancelled => "C".into(),
            (Some(_), _) if !stroking => "G".into(),
            _ if self.tapped => "T".into(),
            (Some(_), Some(Some(kind))) => format!("S{kind}"),
            (Some(_), _) => "U".into(),
            _ if time - t0 >= long_press => "P".into(),
            _ if self.outside => "O".into(),
            _ => "L".to_string(),
        };
        let (far, far_x, far_y) = self.far;
        let dir = if far == 0.0 { 0.0 } else { (f64::from(-far_y).atan2(f64::from(far_x)).to_degrees() + 0.5).floor() };
        Some(format!(
            "kb=kb mode={} lp={long_press} cell={:.1}x{:.1} at={:.1},{:.1} dur={} gap={} far={far:.1} dir={dir} \
             lift={:.1},{:.1} start={} out={} multi={} res={result}",
            i32::from(stroking),
            (c.right - c.left) as f32,
            (c.bottom - c.top) as f32,
            x0 - (c.left + c.right) as f32 / 2.0,
            y0 - (c.top + c.bottom) as f32 / 2.0,
            time - t0,
            self.gap,
            self.last.0 - x0,
            self.last.1 - y0,
            self.started.map_or("-".into(), |(at, far)| format!("{at}@{far:.1}")),
            i32::from(self.outside),
            i32::from(self.multi),
        ))
    }
}

pub(crate) fn board_touch(lines: &[&str]) -> Vec<String> {
    board_touch_with(lines, &mut Board::default())
}

/// The scripts' touches again with 两指手势 on: how many second fingers came down, and how many swipes were read.
#[cfg(test)]
pub(crate) fn two_fingers_read(lines: &[&str]) -> (usize, usize) {
    let mut board = Board { gestures: true, ..Board::default() };
    board_touch_with(lines, &mut board);
    (lines.iter().filter(|l| l.starts_with("POINTER_DOWN")).count(), board.read)
}

fn board_touch_with(lines: &[&str], board: &mut Board) -> Vec<String> {
    let mut touch = BoardTouch::new(0.0, 0.0, false);
    let mut now = 1000;
    words(lines, |f| {
        let n = |i: usize| f[i].parse::<f32>().unwrap();
        let out = match f[0] {
            "new" => {
                touch = BoardTouch::new(n(1), n(2), f[3] == "1");
                board.log = TapLog::default();
                "-".into()
            }
            "keys" => {
                board.keys = f[1].into();
                board.top = f[2].parse().unwrap();
                "-".into()
            }
            "set" => {
                board.set = f.iter().map(|s| s.to_string()).collect();
                "-".into()
            }
            "gap" => touch.in_gap(n(1), n(2), board).to_string(),
            "wake" => {
                let at = touch.wake_at();
                now += f[1].parse::<i64>().unwrap();
                touch.wake(now, board);
                at.to_string()
            }
            "forget" => {
                touch.forget();
                "-".into()
            }
            _ => {
                now += f[2].parse::<i64>().unwrap();
                let pointers: Vec<Pointer> = f[3]
                    .split(';')
                    .map(|p| {
                        let (id, at) = p.split_once(':').unwrap();
                        let (x, y) = place(at);
                        Pointer { id: id.parse().unwrap(), x, y }
                    })
                    .collect();
                let history: Vec<(f32, f32)> = f[4..].iter().flat_map(|h| h.split(';')).map(place).collect();
                let action = match f[0] {
                    "DOWN" => Action::Down,
                    "POINTER_DOWN" => Action::PointerDown,
                    "MOVE" => Action::Move,
                    "POINTER_UP" => Action::PointerUp,
                    "UP" => Action::Up,
                    "CANCEL" => Action::Cancel,
                    "OTHER" => Action::Other,
                    _ => panic!("{f:?}"),
                };
                let index = f[1].parse().unwrap();
                let event = Event { action, index, time: now, pointers: &pointers, history: &history };
                match touch.dispatch(&event, board) {
                    Out::Taken => "TAKEN",
                    Out::Redraw => "REDRAW",
                    Out::Keys => "KEYS",
                    Out::KeysKept => "KEYS_KEPT",
                    Out::CancelKeys => "CANCEL_KEYS",
                }
                .into()
            }
        };
        let said = std::mem::take(&mut board.said).join("; ");
        format!("{out}\t{said}\t{} {} {}", touch.shown(), touch.trail_drawn(), touch.points().len())
    })
}

fn strokes(all: &[Stroke]) -> String {
    let all: Vec<String> = all.iter().map(|s| s.iter().map(|&v| bits(v)).collect::<Vec<_>>().join(",")).collect();
    format!("[{}]", all.join("|"))
}

pub(crate) fn ink_pad(lines: &[&str]) -> Vec<String> {
    let mut pad = InkPad::default();
    let base = pad.piece();
    let mut now = 1000;
    words(lines, |f| {
        let n = |i: usize| f[i].parse::<f32>().unwrap();
        let long = |i: usize| f[i].parse::<i64>().unwrap();
        let read = |r: Option<Read>| {
            r.map_or("null".into(), |r| format!("{} {} {}", r.piece - base, r.id, strokes(&r.strokes)))
        };
        if matches!(f[0], "up" | "finish" | "later" | "tick" | "undo") {
            now += long(1);
        }
        let mut result = "-".to_string();
        match f[0] {
            "new" => pad = InkPad::default(),
            "pause" => pad.set_finish_ms(long(1)),
            "down" => pad.down(n(1), n(2)),
            "move" => pad.moved(n(1), n(2)),
            "up" => result = read(pad.up(now)),
            "cancel" => pad.cancel(),
            "finish" => result = pad.finish(now).to_string(),
            "later" => pad.finish_later(now),
            "off" => pad.finish_off(),
            "tick" => result = pad.tick(now).map_or("null".into(), |s| strokes(&s)),
            "next" => pad.next(),
            "ended" => result = pad.ended(pad.piece() + long(1) as i32).to_string(),
            "undo" => result = read(pad.undo(now)),
            _ => panic!("{f:?}"),
        }
        let pen = pad.under_pen().map_or("-".into(), |s| strokes(&[s.into()]));
        let (piece, edits, wake) = (pad.piece() - base, pad.edits(), pad.wake_at());
        format!("{result}\t{piece} {edits} {wake} {pen} {}", strokes(pad.finished()))
    })
}

pub(crate) fn draws(lines: &[&str]) -> Vec<String> {
    words(lines, |f| {
        let on = |i: usize| f[i] == "1";
        let writes = Writes {
            open: on(8),
            im: f[11],
            password: on(1),
            temp_mode: on(4),
            recognizer_loadable: on(7),
            touch_exploring: on(9),
        };
        let writing = writes.on();
        let draws = Draws { chosen: on(0), composing: on(3), filters: on(5), writes };
        format!("{} {} {writing}", draws.keys(), offered(f[11], on(1)))
    })
}

#[cfg(test)]
mod tests {
    use super::two_fingers_read;

    // made-up touches of several fingers and a phone's recorded ones: no second finger is a swipe of two
    // @Uat("KB-453")
    #[test]
    fn no_two_finger_swipe_is_read_in_the_board_scripts() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../parity/touch/board-touch-in.txt");
        let text = std::fs::read_to_string(path).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        let (downs, read) = two_fingers_read(&lines);
        eprintln!("board-touch-in.txt: {downs} second fingers down, {read} read as a two-finger swipe");
        assert!(downs > 600);
        assert_eq!(read, 0);
        // and one that is: e and o swiped a key left together
        let swipe = [
            "new 0.8 33.0 0",
            "keys q 0",
            "set 0 0 0 0 0 0 0 0 40.0",
            "DOWN 0 0 0:270.0,90.0",
            "POINTER_DOWN 1 50 0:270.0,90.0;1:918.0,90.0",
            "MOVE 0 16 0:220.0,90.0;1:868.0,90.0",
            "MOVE 0 16 0:170.0,92.0;1:818.0,90.0",
            "POINTER_UP 1 16 0:170.0,92.0;1:818.0,90.0",
            "UP 0 16 0:170.0,92.0",
        ];
        assert_eq!(two_fingers_read(&swipe), (1, 1));
    }
}
