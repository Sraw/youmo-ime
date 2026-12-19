//! HarmonyOS's doors played youmo-replay's scripts (`youmo_replay::doors`): the editing the keyboard calls, on a field
//! that makes its writes as IME Kit does, its keys' touches and the
//! bar's row.

use std::sync::LazyLock;

use youmo_board::bar_layout::{Bar, Cell, List, Row};
use youmo_board::board_touch::Pointer;
use youmo_replay::bar_frames::frames;
use youmo_replay::doors::Doors;

use crate::bar;
use crate::editing::{Editing, FieldEdit, Read};
use youmo_board::key_touches::{Act, KeySpec, Kind, Live, Touches};

pub struct HarmonyDoors;

impl Doors for HarmonyDoors {
    fn play(&self, door: &str, script: &str) -> Option<String> {
        match door {
            "editing" | "pairs" => Some(edited(script)),
            "touch" => Some(touched(script)),
            "bar" => Some(laid_out(script)),
            _ => None,
        }
    }
}

static PIXEL: LazyLock<bar::SceneBarLook> = LazyLock::new(|| {
    let pixel = youmo_scene::built_in::THEMES.iter().find(|t| t.0 == "pixel").expect("pixel").1;
    let theme = crate::scene::theme(pixel.into(), false, Default::default(), Default::default(), None);
    bar::look(&theme, vec![], false).expect("pixel's bar")
});

/// As ArkTS asks and is told it: the bar of a theme's look and the list of the engine's numbers, but for the pet's and
/// handwriting's room, text size and readings (no setting here) and the room English's slots are of, which are the script's.
fn laid_out(script: &str) -> String {
    let lines: Vec<&str> = script.lines().collect();
    frames(&lines, |b, list, widths| {
        let look = bar::SceneBarLook {
            height_percent: b.height_percent,
            padding: b.padding.map(|p| vec![p.0, p.1]),
            gap_dp: b.gap_dp,
            ..PIXEL.clone()
        };
        let own = bar::bar(b.width, f64::from(b.density), &look, &bar::BarText::default(), b.predicting, false);
        let b = &Bar {
            text_sp: b.text_sp,
            reading: b.reading,
            handwriting: b.handwriting,
            pet: b.pet,
            most: b.most,
            ..own
        };
        let lead = list.lead.map_or(-1, |l| l as i32);
        let asked = bar::list(b, list.words, list.total as i32, lead, list.slots_of.is_some());
        let told = bar::row(b, &List { slots_of: list.slots_of, ..asked }, widths);
        let room = b.room();
        assert_eq!((told.height, told.words), (room.height, room.words.1));
        assert_eq!(told.button, room.expand.1 - room.expand.0);
        let cell = |c: &bar::BarCell| Cell {
            cell: (c.left - b.pet.0, c.left - b.pet.0 + c.width),
            text: (c.text_left, c.text_left + c.text_width),
            cut: usize::try_from(c.cut).ok(),
        };
        Row { cells: told.cells.iter().map(cell).collect(), more: told.more }
    })
    .iter()
    .map(|l| format!("{l}\n"))
    .collect()
}

/// A field's text and selection, in UTF-16 units.
#[derive(Default)]
struct Field {
    text: Vec<u16>,
    start: usize,
    end: usize,
    /// Where each write left the cursor, not told yet.
    untold: Vec<usize>,
}

impl Field {
    /// `ab|c`, its cursor at the bar.
    fn of(shown: &str) -> Self {
        let (before, after) = shown.split_once('|').expect("a field's cursor");
        let at = before.encode_utf16().count();
        Field { text: before.encode_utf16().chain(after.encode_utf16()).collect(), start: at, end: at, untold: vec![] }
    }

    fn before(&self) -> String {
        String::from_utf16_lossy(&self.text[..self.start])
    }

    fn after(&self) -> String {
        String::from_utf16_lossy(&self.text[self.end..])
    }

    fn replace(&mut self, from: usize, with: &str) {
        self.text.splice(from..self.end, with.encode_utf16());
        self.start = from + with.encode_utf16().count();
        self.end = self.start;
    }

    /// The action it was told to do, if any.
    fn make(&mut self, edits: Vec<FieldEdit>) -> Option<i32> {
        let mut action = None;
        for e in edits {
            let was = self.start;
            match e.kind.as_str() {
                "insert" => self.replace(self.start, &e.text),
                "delete" if self.start < self.end => self.replace(self.start, ""),
                "delete" => {
                    for _ in 0..e.count {
                        let last = self.before().chars().next_back();
                        self.replace(self.start - last.map_or(0, char::len_utf16), "");
                        // deleteForwardSync takes a variation selector with what it follows
                        if last == Some('\u{fe0f}') {
                            let emoji = self.before().chars().next_back();
                            self.replace(self.start - emoji.map_or(0, char::len_utf16), "");
                        }
                    }
                }
                "delete-after" => {
                    self.text.drain(self.end..self.end + e.count as usize);
                }
                "move" => {
                    self.start = (self.start as i32 + e.count) as usize;
                    self.end = self.start;
                }
                "action" => action = Some(e.count),
                other => panic!("a write of no kind known: {other}"),
            }
            if was != self.start {
                self.untold.push(self.start);
            }
        }
        action
    }

    fn shown(&self) -> String {
        let part = |r: std::ops::Range<usize>| String::from_utf16_lossy(&self.text[r]);
        let selected = part(self.start..self.end);
        let at = if selected.is_empty() { "|".into() } else { format!("[{selected}]") };
        format!("{}{at}{}", part(0..self.start), part(self.end..self.text.len())).replace('\n', "\\n")
    }
}

// the field shows a pair at once
fn step(field: &mut Field, editing: &mut Editing) {
    let before = field.before();
    field.make(editing.step(Read { before: Some(&before), cursor: Some(field.end as i32) }, false));
}

fn edited(script: &str) -> String {
    let (mut field, mut editing) = (Field::default(), Editing::default());
    let mut out = String::new();
    for line in script.lines() {
        out += line;
        out.push('\n');
        let (op, rest) = line.split_once(' ').unwrap_or((line, ""));
        let mut told = String::new();
        let mut tell = |field: &mut Field, editing: &mut Editing| {
            let passed = std::mem::take(&mut field.untold);
            let passed = if rest == "last" { &[] } else { passed.split_last().map_or(&[][..], |(_, p)| p) };
            let mut user = passed.iter().any(|at| editing.moved(*at as i32, *at as i32));
            user |= editing.moved(field.start as i32, field.end as i32);
            told = if user { "user " } else { "own " }.into();
        };
        match op {
            "#" => continue,
            "field" => {
                field = Field::of(rest);
                editing.start();
                editing.place(field.start as i32);
            }
            "reply" => {
                let (back, text) = rest.split_once(' ').unwrap_or((rest, ""));
                let back = back.parse().expect("how much goes back");
                // as Typing.run: the field is read only where something goes
                let before = (editing.deletes(text, back, "") > 0).then(|| field.before());
                let cursor = before.is_some().then_some(field.end as i32);
                field.make(editing.reply(text, back, "", text, Read { before: before.as_deref(), cursor }));
            }
            // as Typing.text and its ⌫
            "type" => {
                let (before, after) = (field.before(), field.after());
                let read = Read { before: Some(&before), cursor: Some(field.end as i32) };
                field.make(editing.type_text(rest, true, read, Some(&after)));
                step(&mut field, &mut editing);
            }
            "back" => {
                let (before, after) = (field.before(), field.after());
                let read = Read { before: Some(&before), cursor: Some(field.end as i32) };
                field.make(editing.erase(true, read, Some(&after)));
            }
            "tap" => {
                let mut at = rest.split(' ').map(|n| n.parse().expect("a place"));
                field.start = at.next().expect("a place");
                field.end = at.next().unwrap_or(field.start);
                field.untold.clear();
                tell(&mut field, &mut editing);
            }
            "tell" => tell(&mut field, &mut editing),
            "enter" => {
                if let Some(action) = field.make(editing.enter(rest.parse().ok())) {
                    told = format!("action {action} ");
                }
            }
            _ => panic!("{line}"),
        }
        out += &format!("= {told}{}\n", field.shown());
    }
    out
}

/// The keys as KeyboardPage tells them, and what their touches did since the last one.
struct Keys {
    touches: Touches,
    names: Vec<String>,
    live: Live,
    did: Vec<String>,
    /// What ⌫ has selected: lifted with none, nothing goes.
    chosen: bool,
    cursor: i32,
    select: i32,
}

impl Keys {
    fn new(density: f32, specs: Vec<KeySpec>) -> Self {
        let mut touches = Touches::new(density, &crate::scene::DONE);
        let names = specs.iter().map(|k| k.def.clone()).collect();
        touches.keys(specs);
        Keys { touches, names, live: Live::default(), did: vec![], chosen: false, cursor: 0, select: 0 }
    }

    fn pass(&mut self, to: i64) {
        while self.touches.wake_at() <= to {
            self.live.now = self.touches.wake_at();
            let acts = self.touches.wake(&self.live);
            self.note(acts);
        }
        self.live.now = to;
    }

    fn note(&mut self, acts: Vec<(u32, Act)>) {
        for (key, act) in acts {
            let key = key.checked_sub(1).map_or("", |at| &self.names[at as usize]);
            match act {
                Act::Click(..) => self.did.push(format!("click {key}")),
                Act::First | Act::PopupUp { cancelled: false } => self.did.push(format!("other {key}")),
                Act::Repeat => self.did.push(format!("repeat {key}")),
                Act::Cursor(n) => self.cursor += n,
                Act::DeleteMove(n) => {
                    self.select += n;
                    self.chosen = true;
                }
                Act::DeleteEnd if std::mem::take(&mut self.chosen) => self.did.push("delete".into()),
                Act::Reset => self.did.push("drop".into()),
                Act::Pressed(_)
                | Act::Feel { .. }
                | Act::Reached
                | Act::Bubble
                | Act::BubbleFirst
                | Act::BubbleGone
                | Act::Long
                | Act::PopupMove(..)
                | Act::DeleteBegin => {}
                other => self.did.push(format!("{key} {other:?}")),
            }
        }
    }

    fn touch(&mut self, action: &str, x: f32, y: f32) {
        let now = self.live.now;
        let acts = match action {
            "down" => self.touches.down(0, x, y, now, &[0], &self.live),
            "move" => self.touches.moved(&[Pointer { id: 0, x, y }], &[], now, &self.live),
            _ => self.touches.up(0, x, y, now, &self.live),
        };
        self.note(acts);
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

fn key(name: &str, cell: [f32; 4]) -> KeySpec {
    let letter = name.len() == 1;
    KeySpec {
        def: name.into(),
        hit: cell,
        cell,
        kind: match name {
            "space" => Kind::Space,
            "backspace" => Kind::Backspace,
            _ => Kind::Plain,
        },
        shortcut: Some(if letter { format!("full/{name}") } else { format!("fn/{name}") }),
        first: letter,
        long: letter,
        bubble: letter,
        letters: if letter { name.into() } else { String::new() },
        ..KeySpec::default()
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
            [_, "composing", on] => {
                keys.live.composing = on == "1";
                keys.touches.typed(on == "1");
            }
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
    use super::HarmonyDoors;
    use std::path::Path;

    /// The same doors as harmony/entry/src/ohosTest's Replay.test.ets finds on a device, after every case.
    #[test]
    fn the_doors_connected_answer_as_android() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
        let report = youmo_replay::check_doors(&root, &HarmonyDoors);
        assert!(report.ends_with("replay 4 cases, 0 failed"), "{report}");
    }
}
