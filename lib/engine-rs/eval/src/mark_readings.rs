// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! A sentence typed, each syllable its first candidate got wrong tapped, and where the character meant is listed
//! (`mark-readings`). Rows, by keyboard, set and sentence: S its length, whether it came out right, it, the first
//! candidate and the last key's nanoseconds; U a character whose keys are cut otherwise; X a syllable not listed; P a character meant, the one shown,
//! its syllable, whether the shown one reads so, its place in the list, by its first stroke and by its tone, the tone,
//! how many are listed and the tap's nanoseconds; K the character picked: whether it stands, how many neighbours read
//! otherwise, how many others were and are right, and the code line.

use crate::args::Options;
use crate::engine::{self, Data, Models};
use crate::sets::{self, Sample, exact_reading};
use crate::typed::{press, shuangpin, shuangpin_keys, t9_letters, zhuyin_keys};
use crate::{Result, ensure, fail, read, write_lines};
use std::time::Instant;
use youmo_engine::pinyin::{
    GroupedShuangpinSegmenter, LatinSource, LatinWords, NineKeyLetters, ShuangpinSegmenter, T9Segmenter, Zhuyin,
    syllables,
};
use youmo_engine::reading::ReadingTable;
use youmo_engine::session::{Action, Context, Keys, PinyinParts, PinyinSession, Session, Snapshot, SyllableShown};
use youmo_engine::stroke::{FilterAct, StrokeFilter, StrokeFilterSession, StrokeMode, Strokes};
use youmo_engine::text::{Text, u16s};

const KEYBOARDS: [&str; 6] = ["t9", "g14", "g18", "luan17", "zy9", "sp9"];
const LISTED: i32 = 3000;
const LOOK_AHEAD: usize = 2000;
const SINGLES: usize = 2;

/// What [keyboard] types for [syllable].
fn code(keyboard: &str, syllable: i32) -> Option<String> {
    let char_of = |c: u16| char::from_u32(c as u32);
    let encoded = |scheme| shuangpin(scheme)?.encode(syllable);
    match keyboard {
        "zy9" => {
            let keys = zhuyin_keys("nine")?;
            Zhuyin::of(syllable)?.iter().map(|&c| char_of(*keys.keys_of(c).first()?)).collect()
        }
        "luan17" => encoded("luan17"),
        "sp9" => {
            let keys = shuangpin_keys("nine")?;
            encoded("xiaohe")?.chars().map(|c| char_of(keys.key(c as u16))).collect()
        }
        keys => press(syllables().spelling(syllable), false, t9_letters(keys)?),
    }
}

/// [keyboard]'s segmenter as the app makes it: neighbouring keys read, no fuzzy sounds.
fn keys(keyboard: &str, data: Data) -> Keys<'static> {
    let latin = || -> Vec<&'static dyn LatinSource> { vec![Box::leak(Box::new(LatinWords::of(&data.dictionary)))] };
    let t9 = |letters: &'static NineKeyLetters| T9Segmenter::new(&[], false, letters, true);
    match keyboard {
        "zy9" => Keys::Keyed(Box::new(t9(zhuyin_keys("nine").expect("keys")))),
        "luan17" => {
            let scheme = shuangpin("luan17").expect("a scheme");
            let seg = ShuangpinSegmenter::new(scheme, &[], true, true).with_neighbours(true).with_latin(latin());
            Keys::Pinned(Box::new(seg))
        }
        "sp9" => {
            let (scheme, keys) = (shuangpin("xiaohe").expect("a scheme"), shuangpin_keys("nine").expect("keys"));
            let seg = GroupedShuangpinSegmenter::new(scheme, keys, &[], true).with_neighbours(true);
            Keys::Keyed(Box::new(seg.with_latin(latin())))
        }
        keys => Keys::Keyed(Box::new(t9(t9_letters(keys).expect("keys")).with_latin(latin()))),
    }
}

/// A sentence as typed: each character, its syllable and where its keys end.
struct Typed<'s> {
    set: &'s str,
    sample: Sample,
    each: Vec<(Text, i32, usize)>,
}

fn typed<'s>(set: &'s str, sample: &Sample, keyboard: &str) -> Option<Typed<'s>> {
    let read = exact_reading(sample, |s| code(keyboard, s).is_some())?;
    let mut input = String::new();
    let mut each = Vec::new();
    for (c, r) in sample.expected.chars().zip(&read) {
        input += &code(keyboard, r.syllable)?;
        each.push((u16s(&c.to_string()), r.syllable, input.chars().count()));
    }
    Some(Typed { set, sample: sample.typed(input), each })
}

type Filtered<'m> = StrokeFilterSession<'static, 'static, PinyinSession<'m>>;

struct Run<'m> {
    s: Filtered<'m>,
    strokes: &'static Strokes<'static>,
    data: Data,
    keyboard: &'static str,
}

/// Where the character meant is: with nothing filtered, by its first stroke, by its tone; 0 where it is not.
struct Places {
    plain: usize,
    stroke: usize,
    tone: usize,
    all: usize,
}

impl Run<'_> {
    fn act(&mut self, a: Action) -> Snapshot {
        self.s.apply(&a)
    }

    /// [t]'s keys typed; the nanoseconds the last took.
    fn type_in(&mut self, t: &Typed) -> u128 {
        self.act(Action::Reset);
        let context = Context { started: true, said: true, host: true, ..Context::of(u16s(&t.sample.context)) };
        self.act(Action::Context(context));
        let mut took = 0;
        for c in u16s(&t.sample.input) {
            let from = Instant::now();
            self.act(Action::key(c));
            took = from.elapsed().as_nanos();
        }
        took
    }

    fn place(&mut self, c: &Text) -> (usize, usize) {
        let all = self.s.candidates(0, LISTED);
        (all.iter().position(|x| x.text == *c).map_or(0, |i| i + 1), all.len())
    }

    fn places(&mut self, c: &Text, syllable: i32) -> Places {
        let (plain, all) = self.place(c);
        let mut stroke = 0;
        let point = char::decode_utf16(c.iter().copied()).next().and_then(|c| c.ok()).map_or(0, |c| c as i32);
        if let Some(&k) = self.strokes.orders_of(point).first().and_then(|o| o.first()) {
            self.act(Action::Stroke(k));
            stroke = self.place(c).0;
            self.s.filter_act(FilterAct::Clear);
        }
        let mut tone = 0;
        let t = self.tone(c, syllable);
        if (1..=4).contains(&t) {
            self.s.filter_act(FilterAct::Tone(t));
            tone = self.place(c).0;
            self.s.filter_act(FilterAct::Clear);
        }
        Places { plain, stroke, tone, all }
    }

    fn tone(&self, c: &Text, syllable: i32) -> i32 {
        let text = String::from_utf16_lossy(c);
        self.data.tones.tones(&text, &[syllable], -1).map_or(0, |t| t[0])
    }

    fn shown(&self) -> Vec<SyllableShown> {
        self.s.session.syllables_shown()
    }

    /// The rows of one sentence.
    fn sentence(&mut self, n: usize, t: &Typed) -> Vec<String> {
        let key = self.type_in(t);
        let head = format!("{}\t{}\t{n}", self.keyboard, t.set);
        let first = self.s.candidates(0, 1).first().map(|c| c.text.clone()).unwrap_or_default();
        let mut out = vec![format!(
            "S\t{head}\t{}\t{}\t{}\t{}\t{key}",
            t.each.len(),
            (first == u16s(&t.sample.expected)) as u8,
            t.sample.expected,
            String::from_utf16_lossy(&first)
        )];
        let shown = self.shown();
        let mut from = 0;
        for (i, (c, syllable, end)) in t.each.iter().enumerate() {
            let at = std::mem::replace(&mut from, *end);
            let Some(k) = shown.iter().position(|s| s.at == at && s.end == *end) else {
                out.push(format!("U\t{head}\t{i}\t{}", String::from_utf16_lossy(c)));
                continue;
            };
            if shown[k].text == *c {
                continue;
            }
            let same = shown[k].read.contains(syllable);
            let head = format!(
                "{head}\t{i}\t{}\t{}\t{}\t{}",
                String::from_utf16_lossy(c),
                String::from_utf16_lossy(&shown[k].text),
                syllables().spelling(*syllable),
                same as u8
            );
            let from = Instant::now();
            let s = self.act(Action::Tap(shown[k].place as i32));
            let took = from.elapsed().as_nanos();
            if s.syllable_listed < 0 {
                out.push(format!("X\t{head}"));
                continue;
            }
            let p = self.places(c, *syllable);
            let tone = self.tone(c, *syllable);
            out.push(format!("P\t{head}\t{}\t{}\t{}\t{tone}\t{}\t{took}", p.plain, p.stroke, p.tone, p.all));
            if p.plain > 0 {
                out.push(format!("K\t{head}\t{}", self.picked(&shown, k, p.plain, t)));
            } else {
                self.act(Action::Tap(shown[k].place as i32));
            }
            self.as_before(&shown, t);
        }
        out
    }

    // the character listed at [place] picked: whether it stands there, how many neighbours read otherwise, and the
    // other characters right before and after
    fn picked(&mut self, was: &[SyllableShown], k: usize, place: usize, t: &Typed) -> String {
        let after = self.act(Action::Pick(place as i32 - 1));
        let now = self.shown();
        let right = |all: &[SyllableShown]| {
            let mut from = 0;
            let each = t.each.iter().filter(|(c, _, end)| {
                let at = std::mem::replace(&mut from, *end);
                at != was[k].at && all.iter().any(|s| s.at == at && s.end == *end && s.text == *c)
            });
            each.count()
        };
        let stands = now.iter().any(|s| s.at == was[k].at && t.each.iter().any(|e| e.2 == s.end && e.0 == s.text));
        let read = was.iter().zip(&now).enumerate();
        let moved = read.filter(|(i, (a, b))| *i != k && (a.at, a.end, &a.read) != (b.at, b.end, &b.read)).count();
        let line = String::from_utf16_lossy(&after.preedit);
        let other = moved + was.len().abs_diff(now.len());
        let out = format!("{}\t{other}\t{}\t{}\t{line}", stands as u8, right(was), right(&now));
        self.act(Action::Backspace);
        out
    }

    // the sentence typed again unless it stands as it did
    fn as_before(&mut self, was: &[SyllableShown], t: &Typed) {
        let now = self.shown();
        let same = |(a, b): (&SyllableShown, &SyllableShown)| (a.at, a.end, &a.text) == (b.at, b.end, &b.text);
        if now.len() != was.len() || !was.iter().zip(&now).all(same) {
            self.type_in(t);
        }
    }
}

/// `mark-readings <pinyin.data> <stroke.data> <out.tsv> <set.tsv>...`.
pub fn command(operands: &[String], o: &Options) -> Result<i32> {
    let [data, strokes, out, set_paths @ ..] = operands else { return Ok(2) };
    let keyboards = o.list("keys", &KEYBOARDS.join(","), |k: &String| KEYBOARDS.contains(&k.as_str()))?;
    let models = Models::new(o);
    models.check()?;
    let limit = o.count("limit", usize::MAX)?;
    let mut samples: Vec<(String, Sample)> = Vec::new();
    for path in set_paths {
        let name = path.rsplit('/').next().unwrap_or(path).trim_end_matches(".tsv").to_string();
        let set = sets::of_half(sets::parse(&read(path)?)?, o.get("half"));
        samples.extend(set.into_iter().take(limit).map(|s| (name.clone(), s)));
    }
    let mut lines = Vec::new();
    for name in KEYBOARDS.into_iter().filter(|k| keyboards.iter().any(|x| x == k)) {
        let cases: Vec<(usize, Typed)> =
            samples.iter().filter_map(|(set, s)| typed(set, s, name)).enumerate().collect();
        ensure!(!cases.is_empty(), "no sample types on {name}");
        let rows = engine::dealt(&cases, o.threads()?, |hand| {
            let data = engine::data(data)?;
            let index = engine::index(data);
            let strokes: &'static Strokes = Box::leak(Box::new(engine::strokes(strokes, data, index)?));
            let mut parts: PinyinParts = engine::pinyin_parts(data, index, keys(name, data));
            parts.spell = true;
            parts.prediction = false;
            parts.built_in_phrases = false;
            parts.reranker = models.picker(name != "luan17" && name != "sp9").map(|p| Box::new(p) as _);
            let filter = StrokeFilter::new(Some(strokes), LOOK_AHEAD, SINGLES)
                .with_tones(Some(&data.tones), StrokeMode::PerChar);
            let s = StrokeFilterSession::new(PinyinSession::new(parts, None), Some(filter), 7);
            let mut run = Run { s, strokes, data, keyboard: name };
            Ok(hand.into_iter().map(|(n, t)| run.sentence(*n, t)).collect())
        })?;
        lines.extend(rows.into_iter().flatten());
        eprintln!("{name}: {} sentences", cases.len());
    }
    if lines.is_empty() {
        return fail("nothing typed".to_string());
    }
    write_lines(out, lines)?;
    Ok(0)
}
