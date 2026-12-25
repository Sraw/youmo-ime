// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! `voice-post`: voice's post-processing measured on recorded stretches, no recognizer: CER on words and on written text, the
//! marks' P/R/F1. The sets are `seg_app.py`'s, a clip a line.

use crate::args::Options;
use crate::engine;
use crate::{Result, ensure, fail, read, usage};
use serde_json::Value;
use std::collections::HashSet;
use std::fmt::Write as _;
use std::path::Path;
use std::time::Instant;
use youmo_engine::pinyin::LatinWords;
use youmo_engine::runtime::assets::{EngineAssets, files};
use youmo_engine::runtime::dump::DumpBlobs;
use youmo_engine::runtime::voice::{voice_homophones, voice_pick};
use youmo_engine::runtime::{UserWord, UserWordKind};
use youmo_engine::text::{Text, lossy, u16s};
use youmo_engine::voice::homophones::{LEARNED_MIN, VoiceHomophones, Word};
use youmo_voice::choice::put_in;
use youmo_voice::polish::{self, Labels, NoTagger, Tagger, VoicePolishStream, VoicePolishTags, WINDOW};
use youmo_voice::post;
use youmo_voice::writing::{self, VoiceWriting};

/// The marks scored, by kind; any other (quotes, brackets, dashes) is left out of both texts.
const MARKS: [char; 3] = ['，', '。', '？'];

fn mark(c: char) -> Option<usize> {
    match c {
        '，' | ',' | '、' | '；' | ';' | '：' | ':' => Some(0),
        '。' | '.' | '！' | '!' | '…' => Some(1),
        '？' | '?' => Some(2),
        _ => None,
    }
}

fn is_latin(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, 'Ａ'..='Ｚ' | 'ａ'..='ｚ' | '０'..='９')
}

/// Of the basic plane: what a recognizer writes.
fn is_ideograph(c: char) -> bool {
    matches!(c, '\u{3006}' | '\u{3007}' | '\u{3021}'..='\u{3029}' | '\u{3038}'..='\u{303a}' | '\u{3400}'..='\u{4dbf}'
        | '\u{4e00}'..='\u{9fff}' | '\u{f900}'..='\u{fa6d}' | '\u{fa70}'..='\u{fad9}')
}

/// A text as words (a Han character, or a lower-cased run of Latin letters and digits), each with the mark after it.
#[derive(Default)]
struct Tokens {
    words: Vec<String>,
    after: Vec<Option<usize>>,
}

impl Tokens {
    fn of(text: &str) -> Tokens {
        let text: Vec<char> = text.chars().collect();
        // a point inside a number ("3.5") or a word ("e.g") is part of it, not a full stop
        let point = |i: usize| {
            text[i] == '.' && i > 0 && is_latin(text[i - 1]) && text.get(i + 1).is_some_and(|&c| is_latin(c))
        };
        let mut out = Tokens::default();
        let mut i = 0;
        while i < text.len() {
            let c = text[i];
            if is_latin(c) {
                let start = i;
                while i < text.len() && (is_latin(text[i]) || point(i)) {
                    i += 1;
                }
                out.push(text[start..i].iter().collect::<String>().to_lowercase());
                continue;
            }
            if is_ideograph(c) {
                out.push(c.into());
            } else if let (Some(m), Some(after @ None)) = (mark(c), out.after.last_mut()) {
                *after = Some(m);
            }
            i += 1;
        }
        out
    }

    fn push(&mut self, word: String) {
        self.words.push(word);
        self.after.push(None);
    }

    fn written(&self) -> Vec<String> {
        let each = self.words.iter().zip(&self.after);
        each.flat_map(|(w, m)| [Some(w.clone()), m.map(|m| MARKS[m].to_string())]).flatten().collect()
    }
}

/// The pairs of a least-cost alignment, a None on the side a word is missing from.
fn align(a: &[String], b: &[String]) -> Vec<(Option<usize>, Option<usize>)> {
    let mut d = vec![vec![0; b.len() + 1]; a.len() + 1];
    (0..=a.len()).for_each(|i| d[i][0] = i);
    (0..=b.len()).for_each(|j| d[0][j] = j);
    for i in 1..=a.len() {
        for j in 1..=b.len() {
            let swap = d[i - 1][j - 1] + (a[i - 1] != b[j - 1]) as usize;
            d[i][j] = swap.min(d[i - 1][j] + 1).min(d[i][j - 1] + 1);
        }
    }
    let (mut i, mut j) = (a.len(), b.len());
    let mut out = Vec::new();
    while i > 0 || j > 0 {
        if i > 0 && j > 0 && d[i][j] == d[i - 1][j - 1] + (a[i - 1] != b[j - 1]) as usize {
            (i, j) = (i - 1, j - 1);
            out.push((Some(i), Some(j)));
        } else if i > 0 && d[i][j] == d[i - 1][j] + 1 {
            i -= 1;
            out.push((Some(i), None));
        } else {
            j -= 1;
            out.push((None, Some(j)));
        }
    }
    out.reverse();
    out
}

fn errors(a: &[String], b: &[String]) -> usize {
    align(a, b).iter().filter(|(i, j)| i.map(|i| &a[i]) != j.map(|j| &b[j])).count()
}

#[derive(Default, Clone)]
struct Score {
    clips: usize,
    stretches: usize,
    ref_words: usize,
    word_errors: usize,
    ref_written: usize,
    written_errors: usize,
    tp: [usize; 3],
    fp: [usize; 3],
    missed: [usize; 3],
    ref_ends: usize,
    hyp_ends: usize,
    ends_same: usize,
    doubled: usize,
    /// Clips of a set with written references that have none: left out.
    unwritten: usize,
    /// `--source tagged`: clips with no labels, windows not found in the labelled text, clips longer than a window.
    untagged: usize,
    unfound: usize,
    long: usize,
}

impl Score {
    /// One clip: the reference and what was typed. Numbers are the tagger's (not run here): both left as written.
    fn clip(&mut self, reference: &str, hyp: &str) {
        let (r, h) = (Tokens::of(reference), Tokens::of(hyp));
        self.clips += 1;
        self.ref_words += r.words.len();
        let path = align(&r.words, &h.words);
        self.word_errors += path.iter().filter(|(i, j)| i.map(|i| &r.words[i]) != j.map(|j| &h.words[j])).count();
        let written = r.written();
        self.ref_written += written.len();
        self.written_errors += errors(&written, &h.written());
        // the marks inside the text: after each word but the last of either
        let inside = |t: &Tokens, at: Option<usize>| at.filter(|i| i + 1 < t.words.len()).and_then(|i| t.after[i]);
        for (i, j) in path {
            match (inside(&r, i), inside(&h, j)) {
                (Some(a), Some(b)) if a == b => self.tp[a] += 1,
                (a, b) => {
                    a.into_iter().for_each(|a| self.missed[a] += 1);
                    b.into_iter().for_each(|b| self.fp[b] += 1);
                }
            }
        }
        let (a, b) = (r.after.last().copied().flatten(), h.after.last().copied().flatten());
        self.ref_ends += a.is_some() as usize;
        self.hyp_ends += b.is_some() as usize;
        self.ends_same += (a == b) as usize;
        self.doubled += doubled(hyp);
    }

    fn add(&mut self, o: &Score) {
        for (a, b) in [
            (&mut self.clips, o.clips),
            (&mut self.stretches, o.stretches),
            (&mut self.ref_words, o.ref_words),
            (&mut self.word_errors, o.word_errors),
            (&mut self.ref_written, o.ref_written),
            (&mut self.written_errors, o.written_errors),
            (&mut self.ref_ends, o.ref_ends),
            (&mut self.hyp_ends, o.hyp_ends),
            (&mut self.ends_same, o.ends_same),
            (&mut self.doubled, o.doubled),
            (&mut self.unwritten, o.unwritten),
            (&mut self.untagged, o.untagged),
            (&mut self.unfound, o.unfound),
            (&mut self.long, o.long),
        ] {
            *a += b;
        }
        for k in 0..MARKS.len() {
            self.tp[k] += o.tp[k];
            self.fp[k] += o.fp[k];
            self.missed[k] += o.missed[k];
        }
    }

    fn row(&self, name: &str) -> String {
        let percent = |n, of| crate::metrics::percent(n, of, 2);
        let mut row = format!(
            "{name}\t{}\t{}\t{}\t{}",
            self.clips,
            self.stretches,
            percent(self.word_errors, self.ref_words),
            percent(self.written_errors, self.ref_written)
        );
        for k in 0..MARKS.len() {
            let text = prf(self.tp[k], self.fp[k], self.missed[k]).map(|(p, r, f)| format!("{p:.2}/{r:.2}/{f:.2}"));
            let _ = write!(row, "\t{}", text.unwrap_or("-".into()));
        }
        let [tp, fp, missed] = [self.tp, self.fp, self.missed].map(|n| n.iter().sum::<usize>());
        let f1 = prf(tp, fp, missed).filter(|_| tp + missed > 0).map_or("-".into(), |m| format!("{:.2}", m.2));
        let [a, b, same] = [self.ref_ends, self.hyp_ends, self.ends_same].map(|n| percent(n, self.clips));
        let _ = write!(row, "\t{f1}\t{a}/{b}/{same}\t{}\t{}", self.doubled, self.unwritten);
        row
    }
}

/// None with nothing to score: a set without written references.
fn prf(tp: usize, fp: usize, missed: usize) -> Option<(f64, f64, f64)> {
    let share = |of: usize| if of == 0 { 0.0 } else { tp as f64 / of as f64 };
    let (p, r) = (share(tp + fp), share(tp + missed));
    let f = if p + r == 0.0 { 0.0 } else { 2.0 * p * r / (p + r) };
    (tp + fp + missed > 0).then_some((p, r, f))
}

/// Marks right after another, spaces between or not; each counted in one pair.
fn doubled(text: &str) -> usize {
    let (mut count, mut open) = (0, false);
    for c in text.chars() {
        if "，。？！、；：,.?!;:".contains(c) {
            count += open as usize;
            open = !open;
        } else if !c.is_ascii_whitespace() {
            open = false;
        }
    }
    count
}

const HEADER: &str = "set\tclips\tstretches\tCER\twritten\t，P/R/F1\t。P/R/F1\t？P/R/F1\tmarks F1\tends ref/hyp/same\tdoubled\tunwritten";

/// The polish tagger's labels for a clip, run by voice-eval.
struct Tagged {
    text: Vec<u32>,
    labels: Labels,
}

struct Clip {
    wav: String,
    reference: String,
    written: bool,
    stretches: Vec<Text>,
    tagged: Option<Tagged>,
}

fn string(v: &Value, key: &str) -> std::result::Result<String, String> {
    v[key].as_str().map(Into::into).ok_or(format!("no {key}"))
}

fn array<'v>(v: &'v Value, key: &str) -> std::result::Result<&'v Vec<Value>, String> {
    v[key].as_array().ok_or(format!("no {key}"))
}

/// `tagged` is the rerank's text, as `app`, polished with the tagger's labels.
fn stretch(v: &Value, source: &str) -> std::result::Result<String, String> {
    match source {
        "top" => Ok(array(v, "nbest")?.first().and_then(Value::as_str).unwrap_or_default().into()),
        _ => string(v, "app"),
    }
}

impl Clip {
    fn parse(line: &str, source: &str) -> std::result::Result<Clip, String> {
        let o: Value = serde_json::from_str(line).map_err(|e| e.to_string())?;
        let wav = string(&o, "wav")?;
        let written = o["written"].as_str();
        let tagged = match &o["tagged"] {
            t @ Value::Object(_) => {
                let ints = |key: &str| {
                    let each = array(t, key)?.iter().map(|v| v.as_i64().map(|v| v as i32));
                    each.collect::<Option<Vec<i32>>>().ok_or(format!("{key} not numbers"))
                };
                let text: Vec<u32> = string(t, "text")?.chars().map(u32::from).collect();
                let labels = Labels { op: ints("op")?, after: ints("after")?, num: ints("num")? };
                // a label a character, or Replay would fail halfway through the run
                let [op, after, num] = [&labels.op, &labels.after, &labels.num].map(Vec::len);
                if [op, after, num] != [text.len(); 3] {
                    let n = text.len();
                    return Err(format!("{wav}: tagged has {n} characters and {op}/{after}/{num} op/after/num labels"));
                }
                Some(Tagged { text, labels })
            }
            _ => None,
        };
        let stretches = array(&o, "stretches")?.iter().map(|s| stretch(s, source).map(|t| u16s(&t)));
        Ok(Clip {
            reference: written.map_or_else(|| string(&o, "ref"), |w| Ok(w.into()))?,
            written: written.is_some(),
            stretches: stretches.collect::<std::result::Result<_, _>>()?,
            wav,
            tagged,
        })
    }
}

fn name_of(path: &str) -> String {
    Path::new(path).file_name().unwrap_or_default().to_string_lossy().into_owned()
}

/// Each line of [path] with something in it read by [parse], a bad one named by file and line.
fn lines<T>(path: &str, parse: impl Fn(&str) -> std::result::Result<T, String>) -> Result<Vec<T>> {
    let text = read(path)?;
    let all = text.lines().enumerate().filter(|l| !l.1.trim().is_empty());
    all.map(|(i, l)| parse(l).or_else(|e| fail(format!("voice-post: {}:{}: {e}", name_of(path), i + 1)))).collect()
}

/// A character put in for the one heard there.
type Swaps = HashSet<(u32, u32)>;

/// A clip's labels for each window the stream asks about; one not found is all kept and counted in [misses]. A character
/// [swaps] has for the one tagged (a user's word put in for what was heard) is taken for it, its labels the heard one's.
struct Replay<'c> {
    tagged: &'c Tagged,
    swaps: Swaps,
    from: usize,
    misses: usize,
}

impl Replay<'_> {
    fn find(&self, w: &[u32], start: usize) -> Option<usize> {
        let text = &self.tagged.text;
        let last = text.len().checked_sub(w.len())?;
        let same = |i: usize| w.iter().zip(&text[i..]).all(|(&c, &t)| c == t || self.swaps.contains(&(c, t)));
        (start..=last).find(|&i| same(i))
    }
}

impl Tagger for Replay<'_> {
    fn labels(&mut self, w: &[u32]) -> Option<Labels> {
        let Some(at) = self.find(w, self.from).or_else(|| self.find(w, 0)) else {
            self.misses += 1;
            return Some(Labels { op: vec![0; w.len()], after: vec![0; w.len()], num: vec![0; w.len()] });
        };
        self.from = at;
        let l = &self.tagged.labels;
        let part = |of: &[i32]| of[at..at + w.len()].to_vec();
        Some(Labels { op: part(&l.op), after: part(&l.after), num: part(&l.num) })
    }
}

/// The user's words of `--words` put in each stretch before the polish, as the app does: the engine's word model over
/// [homophones], each stretch after the one kept before it.
struct Words {
    assets: EngineAssets<'static>,
    homophones: VoiceHomophones,
    changed: usize,
    /// What each stretch's pick took, in ms.
    times: Vec<f64>,
}

impl Words {
    /// [list] a TSV of text, pinyin (spaced or with '), added|learned; [bonus] the added and the learned one, the app's without.
    fn read(dir: &str, list: &str, bonus: Option<(f32, f32)>) -> Result<Words> {
        let data = engine::data(&format!("{dir}/{}", files::PINYIN_DATA))?;
        let index = engine::index(data);
        let latin: &'static LatinWords = Box::leak(Box::new(LatinWords::of(&data.dictionary)));
        let blobs: &'static DumpBlobs = Box::leak(Box::new(DumpBlobs(Some(dir.into()))));
        let assets = EngineAssets::new(data, index, latin, blobs, Box::new(|_| {}));
        let words = lines(list, |line| {
            if line.starts_with('#') {
                return Ok(None);
            }
            let f: Vec<&str> = line.split('\t').collect();
            // a learned word counts once typed more than LEARNED_MIN times
            let (kind, count) = match f[..] {
                [_, _, "added", ..] => (UserWordKind::Added, 0.0),
                [_, _, "learned", ..] => (UserWordKind::Learned, LEARNED_MIN + 1.0),
                _ => return Err(format!("not text, pinyin, added or learned: {line}")),
            };
            Ok(Some(UserWord { count, ..UserWord::new(u16s(f[0]), u16s(&f[1].replace('\'', " ")), kind) }))
        })?;
        let words: Vec<UserWord> = words.into_iter().flatten().collect();
        let mut homophones = voice_homophones(&assets, &words);
        if let Some((added, learned)) = bonus {
            let each = homophones.words().iter().enumerate();
            let words =
                each.map(|(i, w)| Word { bonus: if i < homophones.added() { added } else { learned }, ..w.clone() });
            let (own, chars) = (homophones.own().clone(), homophones.char_table().cloned());
            homophones = VoiceHomophones::new(words.collect(), own, chars, homophones.added());
        }
        Ok(Words { assets, homophones, changed: 0, times: Vec::new() })
    }

    /// The stretches with the user's words in, and the words put in.
    fn picked(&mut self, stretches: &[Text]) -> (Vec<Text>, Vec<Text>) {
        let (mut before, mut put) = (Text::new(), Vec::new());
        let pick = |s: &Text| {
            let from = Instant::now();
            let text = voice_pick(&self.assets, &self.homophones, s, &before, &[]);
            self.times.push(from.elapsed().as_secs_f64() * 1000.0);
            put_in(&self.homophones, s, &text, &mut put);
            self.changed += (text != *s) as usize;
            // as the talk keeps it: a stretch of spaces is the next one's before too
            if !text.is_empty() {
                before = text.clone();
            }
            text
        };
        (stretches.iter().map(pick).collect(), put)
    }

    fn summary(&self) -> String {
        let (picks, most) = (self.times.len(), self.times.iter().copied().fold(0.0, f64::max));
        let mean = self.times.iter().sum::<f64>() / picks.max(1) as f64;
        format!("words: stretches changed={} picks={picks} pickMs mean={mean:.3} max={most:.1}", self.changed)
    }

    /// [path] again in [out], each stretch's `app` text with the user's words put in: for voice-eval's tag_segs.py to tag
    /// what the polish now sees.
    fn write_picked(&mut self, path: &str, out: &str) -> Result<()> {
        let to = format!("{out}/{}", name_of(path));
        if Path::new(&to).exists() {
            return fail(format!("{to}: is there already"));
        }
        std::fs::create_dir_all(out).or_else(|e| fail(format!("{out}: {e}")))?;
        let mut clips = lines(path, |l| serde_json::from_str::<Value>(l).map_err(|e| e.to_string()))?;
        for clip in &mut clips {
            let Some(stretches) = clip["stretches"].as_array_mut() else {
                return fail(format!("voice-post: {}: no stretches", name_of(path)));
            };
            let texts = stretches.iter().map(|s| stretch(s, "app").map(|t| u16s(&t)));
            let texts = texts.collect::<std::result::Result<Vec<_>, _>>();
            let (picked, _) = self.picked(&texts.or_else(|e| fail(format!("voice-post: {}: {e}", name_of(path))))?);
            stretches.iter_mut().zip(picked).for_each(|(s, p)| s["app"] = lossy(&p).into());
        }
        crate::write_lines(&to, clips.iter().map(Value::to_string))
    }
}

/// The tag tables of a polish tagger's json, as the app reads them.
fn tags(path: &str) -> Result<VoicePolishTags> {
    let o: Value =
        serde_json::from_str(&read(path)?).or_else(|e| fail(format!("voice-post: {}: {e}", name_of(path))))?;
    let strings = |key: &str| {
        let all = o[key].as_array().and_then(|a| a.iter().map(Value::as_str).collect::<Option<Vec<_>>>());
        all.map_or_else(|| fail(format!("voice-post: {}: no {key}", name_of(path))), Ok)
    };
    Ok(VoicePolishTags::new(&strings("ops")?, &strings("after")?, &strings("num")?))
}

/// `units`, a rules file (the app's format), or `units,<file>`.
fn writing(spec: &str) -> Result<VoiceWriting> {
    let (units, file) = match spec.split_once(',') {
        Some(("units", file)) => (true, Some(file)),
        _ => (spec == "units", Some(spec).filter(|s| *s != "units")),
    };
    let rules = match file {
        None => Vec::new(),
        Some(path) => {
            let read = writing::parse(&u16s(&read(path)?));
            if let Some(s) = read.skipped.first() {
                return fail(format!("voice-post: {}: line {} does not read ({:?})", name_of(path), s.line, s.problem));
            }
            ensure!(!read.newer, "voice-post: {}: of a newer app", name_of(path));
            read.rules
        }
    };
    Ok(VoiceWriting::new(units, &rules))
}

struct Polish {
    tags: VoicePolishTags,
    guard: bool,
    /// False: the stretches' own marks (Fun-ASR's, `--fun-marks keep`) written in place of the tagger's.
    add_marks: bool,
}

struct Run {
    source: String,
    polish: Option<Polish>,
    words: Option<Words>,
    fun_marks: Option<String>,
    writing: VoiceWriting,
    /// How many places the writing rewrote, and in how many clips.
    rewrites: (i32, usize),
    missed: Vec<String>,
    texts: Vec<String>,
}

impl Run {
    fn file(&mut self, path: &str, name: &str) -> Result<Score> {
        let clips = lines(path, |l| Clip::parse(l, &self.source))?;
        // with written references, a clip without one would be scored against no marks, so it is left out
        let with_written = clips.iter().any(|c| c.written);
        let mut score = Score::default();
        for clip in &clips {
            if with_written && !clip.written {
                score.unwritten += 1;
                continue;
            }
            score.stretches += clip.stretches.len();
            let hyp = self.typed(clip, &mut score)?;
            let before = score.written_errors;
            score.clip(&clip.reference, &hyp);
            let line = [name, &clip.wav, &clip.reference, &hyp].map(|f| f.replace(['\t', '\r', '\n'], " ")).join("\t");
            if score.written_errors > before {
                self.missed.push(line.clone());
            }
            self.texts.push(line);
        }
        Ok(score)
    }

    /// As the talk writes it, before the end's own mark.
    fn typed(&mut self, clip: &Clip, score: &mut Score) -> Result<String> {
        // as the app's Fun path hands them on
        let strip = self.fun_marks.as_deref() == Some("strip");
        let heard: Vec<Text> =
            clip.stretches.iter().map(|s| if strip { polish::unmarked(s) } else { s.clone() }).collect();
        let (put, words) = match &mut self.words {
            Some(w) => w.picked(&heard),
            None => (heard.clone(), Vec::new()),
        };
        let text = match (&self.polish, &clip.tagged) {
            (Some(p), Some(tagged)) => {
                score.long += (tagged.text.len() > WINDOW) as usize;
                let mut replay = Replay { tagged, swaps: swaps(&heard, &put), from: 0, misses: 0 };
                let mut stream = VoicePolishStream::new(p.tags.clone(), p.guard, p.add_marks);
                stream.words = words;
                let text = post::text(&put, Some(stream), &mut replay);
                score.unfound += replay.misses;
                text
            }
            // a clip voice-eval did not tag: as the app's with the tagger failing, and counted
            (polish, _) => {
                score.untagged += polish.is_some() as usize;
                post::text(&put, None, &mut NoTagger)
            }
        };
        let Some(text) = text else { return fail(format!("voice-post: {}: no labels", clip.wav)) };
        let (text, rewrites) = self.writing.written(&text, &[]);
        self.rewrites.0 += rewrites;
        self.rewrites.1 += (rewrites > 0) as usize;
        Ok(lossy(&text))
    }
}

fn swaps(heard: &[Text], put: &[Text]) -> Swaps {
    let same = heard.iter().zip(put).filter(|(h, p)| h.len() == p.len());
    let each = same.flat_map(|(h, p)| h.iter().zip(p)).filter(|(h, p)| h != p);
    each.map(|(&h, &p)| (u32::from(p), u32::from(h))).collect()
}

pub fn command(operands: &[String], o: &Options) -> Result<i32> {
    let source = o.one_of("source", &["app", "top", "tagged"])?.unwrap_or("app");
    let tagger = o.get("tagger");
    if (source == "tagged") != tagger.is_some() {
        return usage("voice-post: --tagger goes with --source tagged, and only with it".into());
    }
    // the guards come from the tagger's labels: without a tagger they would be ignored silently
    if o.has("guard") && tagger.is_none() {
        return usage("voice-post: --guard goes with --source tagged, and only with it".into());
    }
    let guard = o.on("guard", true)?;
    // Fun-ASR writes marks the tagger never saw in training: the A/B of dropping them or keeping them
    let fun_marks = o.one_of("fun-marks", &["strip", "keep"])?;
    let (list, dir) = (o.get("words"), o.get("data"));
    if list.is_some() != dir.is_some() || (list.is_none() && (o.has("bonus") || o.has("picked"))) {
        return usage("voice-post: --words and --data go together, --bonus and --picked with them".into());
    }
    let bonus = match o.get("bonus") {
        None => None,
        Some(b) => match b.split_once(',').and_then(|(a, l)| Some((a.parse().ok()?, l.parse().ok()?))) {
            None => return usage(format!("voice-post: --bonus <added>,<learned>, not {b}")),
            both => both,
        },
    };
    let mut words = match (dir, list) {
        (Some(dir), Some(list)) => Some(Words::read(dir, list, bonus)?),
        _ => None,
    };
    if let (Some(words), Some(out)) = (&mut words, o.get("picked")) {
        operands.iter().try_for_each(|path| words.write_picked(path, out))?;
        return Ok(0);
    }
    let polish = match tagger {
        Some(path) => Some(Polish { tags: tags(path)?, guard, add_marks: fun_marks != Some("keep") }),
        None => None,
    };
    let mut run = Run {
        source: source.into(),
        polish,
        words,
        fun_marks: fun_marks.map(Into::into),
        writing: o.get("writing").map_or(Ok(VoiceWriting::none()), writing)?,
        rewrites: (0, 0),
        missed: vec!["set\twav\tref\thyp".into()],
        texts: vec!["set\twav\tref\thyp".into()],
    };
    let mut all = Score::default();
    println!("{HEADER}");
    for path in operands {
        let file = name_of(path);
        let name = file.strip_prefix("seg-").unwrap_or(&file);
        let name = name.strip_suffix(".jsonl").unwrap_or(name);
        let score = run.file(path, name)?;
        println!("{}", score.row(name));
        all.add(&score);
    }
    if operands.len() > 1 {
        println!("{}", all.row("all"));
    }
    // after the table: its columns are what voice-eval reads
    if run.polish.is_some() {
        println!("tagged: guard={guard} untagged={} unfound={} long={}", all.untagged, all.unfound, all.long);
    }
    fun_marks.iter().for_each(|m| println!("fun marks: {m}"));
    run.words.iter().for_each(|w| println!("{}", w.summary()));
    if o.has("writing") {
        println!("writing: rewrites={} clips={}", run.rewrites.0, run.rewrites.1);
    }
    for (option, lines) in [("misses", run.missed), ("texts", run.texts)] {
        if let Some(path) = o.get(option) {
            crate::write_lines(path, lines)?;
        }
    }
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(pairs: &[(&str, &str)]) -> String {
        let mut s = Score::default();
        pairs.iter().for_each(|(r, h)| s.clip(r, h));
        s.row("x")
    }

    #[test]
    fn a_text_is_words_each_with_its_mark() {
        let t = Tokens::of("，我用 ABC3.5。e.g 好！？（啊）");
        assert_eq!(t.words, ["我", "用", "abc3.5", "e.g", "好", "啊"]);
        assert_eq!(t.after, [None, None, Some(1), None, Some(1), None]);
    }

    #[test]
    fn words_marks_and_ends_are_scored_apart() {
        assert_eq!(
            row(&[("你好，世界。", "你好，世界。")]),
            "x\t1\t0\t0.00%\t0.00%\t1.00/1.00/1.00\t-\t-\t1.00\t100.00%/100.00%/100.00%\t0\t0"
        );
        // a wrong word, a comma missed, a full stop for it, no end
        assert_eq!(
            row(&[("你好，世界。", "你好。世介")]),
            "x\t1\t0\t25.00%\t50.00%\t0.00/0.00/0.00\t0.00/0.00/0.00\t-\t0.00\t100.00%/0.00%/0.00%\t0\t0"
        );
        assert_eq!(doubled("好，。对"), 1);
        assert_eq!(doubled("好， 。，对？"), 1);
    }

    #[test]
    fn a_replay_finds_a_window_with_a_word_put_in() {
        let text: Vec<u32> = "他在家他在吗".chars().map(u32::from).collect();
        let labels = Labels { op: vec![0; 6], after: (0..6).collect(), num: vec![0; 6] };
        let tagged = Tagged { text, labels };
        let code = |s: &str| s.chars().map(u32::from).collect::<Vec<_>>();
        let swaps = HashSet::from([(u32::from('她'), u32::from('他'))]);
        let mut replay = Replay { tagged: &tagged, swaps, from: 1, misses: 0 };
        assert_eq!(replay.labels(&code("她在")).map(|l| l.after), Some(vec![3, 4]));
        assert_eq!(replay.labels(&code("他在家")).map(|l| l.after), Some(vec![0, 1, 2]));
        assert_eq!(replay.labels(&code("没有")).map(|l| (l.op, replay.misses)), Some((vec![0, 0], 1)));
    }

    #[test]
    fn labels_that_are_not_one_a_character_are_refused() {
        let clip = |op: &str| {
            format!(
                r#"{{"wav":"a.wav","ref":"你好","written":null,"stretches":[{{"app":"你好","nbest":[]}}],"tagged":{{"text":"你好","op":{op},"after":[0,0],"num":[0,0]}}}}"#
            )
        };
        let read = Clip::parse(&clip("[0,0]"), "top").unwrap();
        assert!(read.tagged.is_some() && !read.written && read.stretches == [Text::new()]);
        let wrong = Clip::parse(&clip("[0]"), "app").err();
        assert_eq!(wrong.as_deref(), Some("a.wav: tagged has 2 characters and 1/2/2 op/after/num labels"));
    }
}
