//! The `editing` and `pairs` doors: [Editing] on a field that takes each write at once, as the proxy shows it. Each line
//! comes 100 ms after the last, inside the while an app's news may still be of an edit ([crate::editing::TOLD_WITHIN_MS]);
//! a tap a second after, as a person's comes once the app has told, and so the first key after a field's start.
use std::cell::Cell;
use std::rc::Rc;

use youmo_board::context::Context;

use crate::editing::{Editing, News, Ready, Told, Write};

/// A field's text and selection, in UTF-16 units.
#[derive(Default)]
struct Field {
    text: Vec<u16>,
    start: usize,
    end: usize,
    /// Its action (`enter <action>`): a single-line field takes Return as that, as UITextField does.
    action: Option<i32>,
}

impl Field {
    /// `ab|c`, its cursor at the bar.
    fn of(shown: &str) -> Self {
        let (before, after) = shown.split_once('|').expect("a field's cursor");
        let at = before.encode_utf16().count();
        Field { text: before.encode_utf16().chain(after.encode_utf16()).collect(), start: at, end: at, action: None }
    }

    fn seen(&self) -> Context {
        let part = |r: std::ops::Range<usize>| self.text[r].to_vec();
        Context {
            before: part(0..self.start),
            selected: part(self.start..self.end),
            after: part(self.end..self.text.len()),
        }
    }

    fn replace(&mut self, from: usize, with: &[u16]) {
        self.text.splice(from..self.end, with.iter().copied());
        self.start = from + with.len();
        self.end = self.start;
    }

    /// The action it did, if any.
    fn make(&mut self, writes: Vec<Write>) -> Option<i32> {
        let mut action = None;
        for w in writes {
            match w {
                Write::Insert(t) if t == "\n" && self.action.is_some() => action = self.action,
                Write::Insert(t) => self.replace(self.start, &t.encode_utf16().collect::<Vec<_>>()),
                Write::Delete if self.start < self.end => self.replace(self.start, &[]),
                Write::Delete => {
                    let before = String::from_utf16_lossy(&self.text[..self.start]);
                    let last = unicode_segmentation::UnicodeSegmentation::graphemes(&before[..], true).next_back();
                    self.replace(self.start - last.map_or(0, |g| g.encode_utf16().count()), &[]);
                }
                Write::Move(by) => {
                    self.start = (self.start as i32 + by).clamp(0, self.text.len() as i32) as usize;
                    self.end = self.start;
                }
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

pub(super) fn edited(script: &str) -> String {
    let now = Rc::new(Cell::new(0));
    let clock = now.clone();
    let mut editing = Editing::clocked(Box::new(move || clock.get()));
    editing.pairs(true);
    let mut field = Field::default();
    let mut out = String::new();
    for line in script.lines() {
        out += line;
        out.push('\n');
        let (op, rest) = line.split_once(' ').unwrap_or((line, ""));
        if op == "#" {
            continue;
        }
        now.set(now.get() + if op == "tap" { 1000 } else { 100 });
        let mut told = String::new();
        let mut tell = |field: &Field, editing: &mut Editing, news| {
            told = match editing.told(&field.seen(), news) {
                Told::Moved => "user ",
                Told::Own | Told::Later(_) => "own ",
            }
            .into();
        };
        match op {
            "field" => {
                field = Field::of(rest);
                editing.start(&field.seen());
                now.set(now.get() + 1000);
            }
            "reply" => {
                let (back, text) = rest.split_once(' ').unwrap_or((rest, ""));
                let back: i32 = back.parse().expect("how much goes back");
                // as the keyboard before a deletion; the app here tells at once
                if editing.sure(Some(back.max(0) as usize), &field.seen()) == Ready::Look {
                    let moved = editing.look(&field.seen());
                    field.make(moved);
                    let ended = editing.looked(Some(&field.seen())).expect("told at once");
                    field.make(ended);
                }
                match editing.reply_to(text, "", back, &[], &field.seen(), None, 0) {
                    Some(writes) => _ = field.make(writes),
                    // the engine is reset, nothing written
                    None => told = "refused ".into(),
                }
            }
            "type" => _ = field.make(editing.type_text(rest, &field.seen())),
            "back" => _ = field.make(editing.backspace(&field.seen())),
            "tap" => {
                let mut at = rest.split(' ').map(|n| n.parse().expect("a place"));
                field.start = at.next().expect("a place");
                field.end = at.next().unwrap_or(field.start);
                tell(&field, &mut editing, News::Selection);
            }
            "tell" => tell(&field, &mut editing, News::Text),
            "enter" => {
                field.action = rest.parse().ok();
                if let Some(action) = field.make(editing.enter("\n", &field.seen())) {
                    told = format!("action {action} ");
                }
            }
            _ => panic!("{line}"),
        }
        out += &format!("= {told}{}\n", field.shown());
    }
    out
}
