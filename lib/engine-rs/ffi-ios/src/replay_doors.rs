//! iOS's doors played youmo-replay's scripts (`youmo_replay::doors`): the editing and pairs the keyboard calls on the
//! proxy's field ([edits]), and its keys' touches through [KeyTouches], as SceneTouches drives them. The bar is not this
//! binding's to play: UIKit lays it out (xplat.md §8).

use std::sync::Arc;

use youmo_board::key_touches::Live;
use youmo_replay::doors::Doors;

use crate::touch_door::{KeyTouches, TouchAct, TouchBox, TouchKey, TouchKind, TouchLive};

mod edits;

pub struct IosDoors;

impl Doors for IosDoors {
    fn play(&self, door: &str, script: &str) -> Option<String> {
        match door {
            "editing" | "pairs" => Some(edits::edited(script)),
            "touch" => Some(touched(script)),
            _ => None,
        }
    }
}

/// [Live::default], Android's settings, as Swift tells them.
fn live(composing: bool) -> TouchLive {
    let l = Live::default();
    TouchLive {
        clock: l.clock,
        long_press_ms: l.long_press_ms,
        up: l.up,
        down: l.down,
        space_moves: l.space_moves,
        glide: l.glide,
        stroke_lift: l.strokes.then(|| format!("{:?}", l.stroke_lift)),
        tones: l.tones,
        gestures: None,
        plain_keys: l.plain_keys,
        left: l.left,
        right: l.right,
        glide_setting: l.glide_setting,
        guard: l.guard,
        nine: l.nine,
        composing,
        password: l.password,
        multi_line: l.multi_line,
        in_field: l.in_field,
    }
}

/// The keys as SceneTouches tells them, and what their touches did since the last one.
struct Keys {
    touches: Arc<KeyTouches>,
    names: Vec<String>,
    now: i64,
    wake_at: i64,
    did: Vec<String>,
    /// What ⌫ has selected: lifted with none, nothing goes.
    chosen: bool,
    cursor: i32,
    select: i32,
}

impl Keys {
    fn new(density: f32, specs: Vec<TouchKey>) -> Self {
        let touches = KeyTouches::new(density);
        let names = specs.iter().map(|k| k.def.clone()).collect();
        touches.keys(specs);
        touches.set_live(live(false));
        Keys { touches, names, now: 0, wake_at: -1, did: vec![], chosen: false, cursor: 0, select: 0 }
    }

    fn composing(&mut self, on: bool) {
        self.touches.set_live(live(on));
        self.touches.typed(on);
    }

    fn pass(&mut self, to: i64) {
        while self.wake_at >= 0 && self.wake_at <= to {
            self.now = self.wake_at;
            self.touches.wake(self.now);
            self.note();
        }
        self.now = to;
    }

    fn note(&mut self) {
        let told = self.touches.acts();
        self.wake_at = told.wake_at;
        for t in told.acts {
            let key = t.key.checked_sub(1).map_or("", |at| &self.names[at as usize]);
            match t.act {
                TouchAct::Click { .. } => self.did.push(format!("click {key}")),
                TouchAct::First | TouchAct::PopupUp { cancelled: false } => self.did.push(format!("other {key}")),
                TouchAct::Repeat => self.did.push(format!("repeat {key}")),
                TouchAct::Cursor { steps } => self.cursor += steps,
                TouchAct::DeleteMove { steps } => {
                    self.select += steps;
                    self.chosen = true;
                }
                TouchAct::DeleteEnd if std::mem::take(&mut self.chosen) => self.did.push("delete".into()),
                TouchAct::Reset => self.did.push("drop".into()),
                TouchAct::Pressed { .. }
                | TouchAct::Feel { .. }
                | TouchAct::Reached
                | TouchAct::Bubble
                | TouchAct::BubbleFirst
                | TouchAct::BubbleGone
                | TouchAct::Long
                | TouchAct::PopupMove { .. }
                | TouchAct::DeleteBegin => {}
                other => self.did.push(format!("{key} {other:?}")),
            }
        }
    }

    fn touch(&mut self, action: &str, x: f32, y: f32) {
        let now = self.now;
        match action {
            "down" => self.touches.down(0, x, y, vec![0], now, now),
            "move" => self.touches.moved(0, x, y, now, now),
            _ => self.touches.up(0, x, y, now, now),
        };
        self.note();
    }

    fn answers(&mut self, lifted: bool) -> String {
        if lifted {
            for (what, n) in [("cursor", &mut self.cursor), ("select", &mut self.select)] {
                if *n != 0 {
                    self.did.push(format!("{what} {}", std::mem::take(n)));
                }
            }
        }
        self.did.drain(..).map(|d| format!("= {d}\n")).collect()
    }
}

fn key(name: &str, cell: [f32; 4]) -> TouchKey {
    let letter = name.len() == 1;
    let b = || TouchBox { left: cell[0], top: cell[1], right: cell[2], bottom: cell[3] };
    TouchKey {
        def: name.into(),
        hit: b(),
        cell: b(),
        kind: match name {
            "space" => TouchKind::Space,
            "backspace" => TouchKind::Backspace,
            _ => TouchKind::Plain,
        },
        shortcut: Some(if letter { format!("full/{name}") } else { format!("fn/{name}") }),
        first: letter,
        long: letter,
        picks: false,
        double_tap: false,
        bubble: letter,
        letters: if letter { name.into() } else { String::new() },
        stroked: false,
        disabled: false,
    }
}

fn touched(script: &str) -> String {
    let (mut density, mut specs) = (0.0, vec![]);
    let (mut keys, mut lifted) = (Keys::new(0.0, vec![]), false);
    let mut out = String::new();
    for line in script.lines() {
        let f: Vec<&str> = line.split(' ').collect();
        let n = |i: usize| f[i].parse::<f32>().expect("a number");
        if let Ok(t) = f[0].parse() {
            if !specs.is_empty() {
                keys = Keys::new(density, std::mem::take(&mut specs));
            }
            keys.pass(t);
        }
        match f[..] {
            ["#", _] => out += &keys.answers(lifted),
            ["density", _] => density = n(1),
            ["key", name, ..] => specs.push(key(name, [n(2), n(3), n(4), n(5)])),
            [_, "composing", on] => keys.composing(on == "1"),
            [_, action, ..] => {
                out += &keys.answers(lifted);
                lifted = action == "up";
                keys.touch(action, n(2), n(3));
            }
            _ => panic!("{line}"),
        }
        out += line;
        out.push('\n');
    }
    out + &keys.answers(lifted)
}

#[cfg(test)]
mod tests {
    use super::IosDoors;
    use std::path::Path;

    /// The same doors as ios/tools/replay.sh finds through the Swift binding, after every case.
    #[test]
    fn the_doors_connected_answer_as_android() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
        let report = youmo_replay::check_doors(&root, &IosDoors);
        assert!(report.ends_with("0 failed, not connected: bar"), "{report}");
    }
}
