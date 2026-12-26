// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Where two stretches join: whatever marks the recognizer and the tagger put there, never two of them side by side, in
//! the field, on the card or in what a tap types, at any moment of the talk.

mod common;

use common::{golden, tags};
use std::collections::BTreeSet;
use youmo_voice::jtext::{Text, lossy, u16s};
use youmo_voice::live::{Heard, VoiceLive};
use youmo_voice::polish::{Labels, NoTagger, Tagger, VoicePolishStream, VoicePolishTags};
use youmo_voice::talk::VoiceTalk;
use youmo_voice::writing::VoiceWriting;

const MARKS: [&str; 9] = ["", "，", "。", "？", "…", "！", "、", "：", "；"];
// with the tagger's too, a kind of each
const KINDS: usize = 5;
const FIRST: &str = "明天我们一起去公园";
const SECOND: &str = "嗯然后再到河边看一看花草树木还有许多小鸟和鱼";
const DEL: i32 = 1;

/// The mark [end] after the first stretch's last character, [sound] after the deleted 嗯 the second begins with.
struct Marking {
    end: i32,
    sound: i32,
    deletes: bool,
}

impl Tagger for Marking {
    fn labels(&mut self, w: &[u32]) -> Option<Labels> {
        let is = |c: u32, k: char| c == k as u32;
        let op = w.iter().map(|&c| if self.deletes && is(c, '嗯') { DEL } else { 0 }).collect();
        let after = w.iter().map(|&c| {
            if is(c, '园') {
                self.end
            } else if is(c, '嗯') {
                self.sound
            } else {
                0
            }
        });
        Some(Labels { op, after: after.collect(), num: vec![0; w.len()] })
    }
}

fn two_marks(s: &str) -> bool {
    let all: Vec<char> = s.chars().collect();
    let mark = |c: &char| "，。？！、：；…".contains(*c);
    // 「真的？！」 and 「……」 are written so
    all.windows(2).any(|w| w.iter().all(mark) && !w.iter().all(|c| "？！…".contains(*c)))
}

struct Case {
    name: String,
    live: VoiceLive,
    talk: VoiceTalk,
    typed: Text,
    // the text left in the field as the app took it
    left: Text,
    bad: BTreeSet<String>,
}

impl Case {
    fn told(&mut self, h: Option<Heard>) {
        let mut h = h.expect("labels at once");
        if !self.left.is_empty() {
            // as VoiceRun::show
            let whole = self.live.behind(&self.left, &h.whole);
            let settled = if h.settled > 0 { h.settled + whole.len() - h.whole.len() } else { 0 };
            h = Heard::new(whole, settled, h.fallback, h.utterance, h.up_to);
        }
        let step = self.talk.heard(&h, true);
        self.typed.extend(&step.typed);
        let field = [&self.typed[..], &step.composing].concat();
        self.see("field", &field);
        let card = self.talk.shown(&h);
        self.see("card", &card);
        let tap = [&self.typed[..], &self.talk.rest_shown().unwrap_or_default()].concat();
        self.see("tap", &tap);
    }

    fn see(&mut self, at: &str, text: &[u16]) {
        let text = lossy(text);
        if two_marks(&text) {
            self.bad.insert(format!("{} {at}: {text}", self.name));
        }
    }

    // the app left what shows in the field as text
    fn leave(&mut self, step: &Heard) {
        let up_to = self.live.mark();
        self.typed = self.talk.shown(step);
        self.talk.kept();
        self.left = self.talk.last().to_vec();
        self.live.restart(self.live.utterance + 1, Some(&up_to));
    }
}

/// [end] and [start]: the recognizer's marks at the first stretch's end and the second's start.
fn talk(
    tags: Option<&VoicePolishTags>,
    t: &mut dyn Tagger,
    name: &str,
    end: &str,
    start: &str,
    how: How,
) -> BTreeSet<String> {
    let polish = tags.map(|t| VoicePolishStream::new(t.clone(), true, true));
    let mut c = Case {
        name: name.into(),
        live: VoiceLive::new(polish),
        talk: VoiceTalk::new(how.as_it_goes, VoiceWriting::none()),
        typed: Text::new(),
        left: Text::new(),
        bad: BTreeSet::new(),
    };
    let first = u16s(&format!("{FIRST}{end}"));
    for n in [4, first.len() - 1, first.len()] {
        let h = c.live.heard(&first[..n], t);
        c.told(h);
    }
    let h = c.live.closed(&first, false, t);
    c.told(h.clone());
    if how.left {
        c.leave(&h.expect("labels"));
    }
    let second = u16s(&format!("{start}{SECOND}。"));
    for n in (1..=second.len()).filter(|n| *n < 5 || n % 7 == 0) {
        let h = c.live.heard(&second[..n], t);
        c.told(h);
    }
    let h = c.live.closed(&second, false, t);
    c.told(h);
    let said = c.live.finish(t).expect("labels").expect("said");
    let said = if c.left.is_empty() { said } else { c.live.behind(&c.left, &said) };
    let all = [&c.typed[..], &c.talk.rest(Some(&said), false).unwrap_or_default()].concat();
    c.see("end", &all);
    c.bad
}

#[derive(Clone, Copy)]
struct How {
    as_it_goes: bool,
    left: bool,
}

const HOWS: [How; 4] = [
    How { as_it_goes: true, left: false },
    How { as_it_goes: false, left: false },
    How { as_it_goes: true, left: true },
    How { as_it_goes: false, left: true },
];

fn none(bad: &BTreeSet<String>) {
    let some: Vec<&str> = bad.iter().map(String::as_str).step_by(bad.len().div_ceil(40).max(1)).collect();
    assert!(bad.is_empty(), "{} places with two marks, some:\n{}", bad.len(), some.join("\n"));
}

#[test]
fn no_two_marks_meet_where_the_recognizers_and_the_taggers_do() {
    let tags = tags(&golden());
    let label = |m: &str| tags.afters.iter().position(|a| *a == u16s(m));
    let mut bad = BTreeSet::new();
    for end in &MARKS[..KINDS] {
        for start in &MARKS[..KINDS] {
            for (l, sound) in MARKS[..KINDS].iter().flat_map(|l| MARKS[..KINDS].iter().map(|s| (*l, *s))) {
                let (Some(e), Some(s)) = (label(l), label(sound)) else { continue };
                for deletes in [true, false] {
                    for how in HOWS {
                        let mut t = Marking { end: e as i32, sound: s as i32, deletes };
                        let name = format!(
                            "[{end}|{start}] labels [{l}|{sound}]{}{}{}",
                            if deletes { " del" } else { "" },
                            if how.as_it_goes { " live" } else { "" },
                            if how.left { " left" } else { "" }
                        );
                        bad.extend(talk(Some(&tags), &mut t, &name, end, start, how));
                    }
                }
            }
        }
    }
    none(&bad);
}

#[test]
fn no_two_marks_meet_with_no_polish() {
    let mut bad = BTreeSet::new();
    for end in MARKS {
        for start in MARKS {
            for how in HOWS {
                let left = if how.left { " left" } else { "" };
                bad.extend(talk(None, &mut NoTagger, &format!("[{end}|{start}]{left}"), end, start, how));
            }
        }
    }
    none(&bad);
}
