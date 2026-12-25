// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! What the engine reads and offers besides typed pinyin: 候选词注音 (`readings`), single characters (`chars`), handwriting
//! (`handwriting`), 联想 (`predict`, `predict-learn`, `predict-set`) and a sentence model's scores (`lm`).

use crate::args::Options;
use crate::engine::{self, Data, Models, Words, dealt, text_words};
use crate::learner::{EvalUser, type_out};
use crate::metrics::percent;
use crate::sets::{self, HALVES, Sample, of_half};
use crate::{Result, ensure, fail, read, write_lines};
use std::collections::BTreeMap;
use std::rc::Rc;
use youmo_engine::data::{ModelScorer, NO_WORD, WordIndex};
use youmo_engine::handwriting::{ALTERNATIVES, BEAM, Decoding, HandwritingDecoder, INK_WEIGHT, InkReading};
use youmo_engine::lattice::{
    CharReadings, DEFAULT_SENTENCES, DEFAULT_WORDS, Decoder, DecoderParts, PREDICTOR_LIMIT, PREDICTOR_USER_WEIGHT,
    Predictor, char_readings_of, previous, spaces_as_commas,
};
use youmo_engine::learn::record::kinds;
use youmo_engine::pinyin::{PinyinSegmenter, Segmenter, syllables};
use youmo_engine::reading::{CandidateReadings, ReadingStyle, ToneMark, WordReading};
use youmo_engine::rerank::SentencePicker;
use youmo_engine::rerank::model::{KEPT_FLOATS, ROOM};
use youmo_engine::rerank::reranker::{LIMIT, Reranker, WEIGHT};
use youmo_engine::session::{Keys, PinyinSession, prediction_order};
use youmo_engine::text::{Text, code_point_count, lossy, u16s};
use youmo_engine::user::UserModel;
use youmo_engine::user::continuations::{Found, tail};

/// A share of the words read right a release must reach.
const READINGS_GATE: f64 = 98.0;

/// `readings <pinyin.data> <readings.tsv>`: 候选词注音 against a hand-checked list; a neutral syllable is right in any tone.
pub fn readings(operands: &[String], o: &Options) -> Result<i32> {
    let data = engine::data(&operands[0])?;
    let index = engine::index(data);
    let readings = CandidateReadings::new(data, index, &data.tones, Box::new(str::to_string));
    let list = read(&operands[1])?;
    let (mut words, mut misses) = (0, Vec::new());
    for line in list.lines().filter(|l| !l.trim().is_empty() && !l.starts_with('#')) {
        let Some((word, rest)) = line.split_once('\t') else {
            return fail(format!("expected word<TAB>reading: {line}"));
        };
        let expected = rest.split('\t').next().unwrap_or_default().trim();
        let typed = if o.has("typed") { typed_as(word, expected, index) } else { None };
        let got = readings.of(word, ReadingStyle::Pinyin, typed.as_slice().first().map(std::slice::from_ref)).join(" ");
        words += 1;
        if !agrees(expected, &got) {
            misses.push(format!("{word}\t{expected}\t{got}"));
        }
    }
    let right = words - misses.len();
    let accuracy = if words == 0 { 0.0 } else { right as f64 * 100.0 / words as f64 };
    println!("words: {words}, read right: {right} ({accuracy:.2}%), gate {READINGS_GATE:.1}%");
    if let Some(path) = o.get("misses") {
        write_lines(path, misses)?;
    }
    Ok((o.has("gate") && accuracy < READINGS_GATE) as i32)
}

fn typed_as(word: &str, expected: &str, index: &WordIndex) -> Option<WordReading> {
    let id = |s: &str| ToneMark::parse(s).map(|(s, _)| syllables().id(&s)).filter(|&id| id >= 0);
    let ids: Vec<i32> = expected.split(' ').map(id).collect::<Option<_>>()?;
    let word_id = index.find(&u16s(word));
    (ids.len() == word.chars().count()).then(|| WordReading { text: word.into(), word: word_id, syllables: ids })
}

/// [got] reads as [expected] does, a syllable [expected] reads neutral in any tone of it.
fn agrees(expected: &str, got: &str) -> bool {
    let (e, g): (Vec<&str>, Vec<&str>) = (expected.split(' ').collect(), got.split(' ').collect());
    let same = |(e, g): (&&str, &&str)| {
        let neutral = ToneMark::parse(e).filter(|e| e.1 == ToneMark::NEUTRAL);
        e == g || neutral.is_some_and(|e| ToneMark::parse(g).is_some_and(|g| g.0 == e.0))
    };
    e.len() == g.len() && e.iter().zip(&g).all(same)
}

/// `chars <pinyin.data>`: where each character shows when typed alone by each of its readings, with no context.
pub fn chars(operands: &[String], _: &Options) -> Result<i32> {
    // the first page, two, four, and where the words were cut
    const BOUNDS: [usize; 4] = [5, 10, 20, DEFAULT_WORDS];
    let data = engine::data(&operands[0])?;
    let index = engine::index(data);
    let scorer = ModelScorer(&data.model);
    let mut decoder = Decoder::new(DecoderParts::new(&data.dictionary, &data.vocabulary, &scorer));
    let segmenter = PinyinSegmenter::with_typos(false);
    let mut by_reading: BTreeMap<i32, Vec<String>> = BTreeMap::new();
    for (c, readings) in char_readings_of(&data.dictionary, &data.vocabulary).to_map() {
        let readings: std::collections::BTreeSet<i32> = readings.into_iter().collect();
        for r in readings {
            by_reading.entry(r).or_default().extend(char::from_u32(c).map(String::from));
        }
    }
    let (mut within, mut past, mut missed) = ([0; BOUNDS.len()], 0, Vec::new());
    for (reading, chars) in by_reading {
        let graph = segmenter.segment(syllables().spelling(reading));
        let decoding = decoder.decode_with(&graph, NO_WORD, NO_WORD, DEFAULT_SENTENCES, usize::MAX);
        let mut listed: Vec<&str> = Vec::new();
        let mut seen = std::collections::HashSet::new();
        let all = decoding.sentences.iter().take(DEFAULT_SENTENCES).chain(&decoding.words);
        listed.extend(all.map(|c| c.text.as_str()).filter(|t| seen.insert(*t)));
        for c in chars {
            match listed.iter().position(|l| *l == c) {
                None => missed.push(c),
                Some(rank) if rank >= DEFAULT_WORDS => past += 1,
                Some(rank) => within.iter_mut().zip(BOUNDS).for_each(|(n, b)| *n += (rank < b) as usize),
            }
        }
    }
    println!("characters by reading typed alone: {}", within[BOUNDS.len() - 1] + past + missed.len());
    println!("{}  {:>8}  {:>8}", BOUNDS.map(|b| format!("{:>8}", format!("top{b}"))).join("  "), "past", "missing");
    println!("{}  {past:>8}  {:>8}", within.map(|n| format!("{n:>8}")).join("  "), missed.len());
    // the commonest by the model's score alone, as an unlisted one has no decoder score
    let score = |c: &String| data.model.score1(index.find(&u16s(c)));
    missed.sort_by(|a, b| score(b).total_cmp(&score(a)).then_with(|| a.cmp(b)));
    missed.truncate(20);
    if !missed.is_empty() {
        println!("missing: {}", missed.join(" "));
    }
    Ok(0)
}

/// Characters written one at a time: what was before, the text, and each position's readings.
struct Written {
    before: Text,
    characters: Vec<Text>,
    positions: Vec<Rc<InkReading>>,
}

fn characters(text: &str) -> Vec<Text> {
    text.chars().map(|c| u16s(&c.to_string())).collect()
}

fn written(path: &str) -> Result<Vec<Written>> {
    let mut out = Vec::new();
    for line in read(path)?.lines() {
        let f: Vec<&str> = line.split('\t').collect();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if f.len() < 4 {
            return fail(format!("{path}: fewer than 4 columns: {line}"));
        }
        let position = |cell: &&str| {
            let pair = |p: &str| p.rsplit_once(':').and_then(|(t, s)| Some((u16s(t), s.parse::<f64>().ok()?)));
            let pairs: Option<Vec<(Text, f64)>> = cell.split(' ').filter(|p| !p.is_empty()).map(pair).collect();
            pairs.map(|p| {
                Rc::new(InkReading {
                    texts: p.iter().map(|p| p.0.clone()).collect(),
                    scores: p.iter().map(|p| p.1).collect(),
                })
            })
        };
        let positions: Option<Vec<_>> = f[3..].iter().map(position).collect();
        let Some(positions) = positions else { return fail(format!("{path}: no character:score pairs: {line}")) };
        let characters = characters(f[2]);
        if characters.len() != positions.len() {
            return fail(format!("{path}: {} characters, {} written: {line}", characters.len(), positions.len()));
        }
        out.push(Written { before: u16s(f[1]), characters, positions });
    }
    Ok(out)
}

#[derive(Default)]
struct Ink {
    chars: usize,
    last: usize,
    as_written: usize,
    in_ten: usize,
}

impl std::fmt::Display for Ink {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let [last, as_written, in_ten] =
            [self.last, self.as_written, self.in_ten].map(|n| percent(n, self.chars.max(1), 2));
        write!(f, "final {last:>7}  as written {as_written:>7}  last in ten {in_ten:>7}  ({} characters)", self.chars)
    }
}

/// How many of the last character's candidates count as offered.
const IN_TEN: usize = 10;

struct Reader {
    data: Data,
    index: &'static WordIndex<'static, 'static>,
    words: Words,
    readings: CharReadings,
}

impl Reader {
    /// Each position's decoding so far; [pick] says which of its best to put first, as a sentence model does.
    fn read(
        &self,
        rows: &[Written],
        weight: f64,
        alternatives: usize,
        pick: &mut dyn FnMut(&[u16], &Decoding) -> usize,
    ) -> Result<Ink> {
        let coarse = engine::coarse(self.index);
        let scorer = ModelScorer(&self.data.model);
        let d = self.data;
        let decoder = HandwritingDecoder::new(
            &d.dictionary,
            &d.vocabulary,
            self.index,
            &scorer,
            &self.readings,
            None,
            &coarse,
            Box::new(|_| false),
        );
        let Some(mut decoder) = decoder.with(weight, alternatives, BEAM) else {
            return fail("no such ink weight".into());
        };
        let mut ink = Ink::default();
        for row in rows {
            let (prev2, prev) = previous(&self.words.last_two(&spaces_as_commas(&row.before)));
            let mut text = Text::new();
            for (i, c) in row.characters.iter().enumerate() {
                let decoding = decoder.decode(&row.positions[..=i], prev2, prev);
                text = decoding.best().get(pick(&row.before, &decoding)).cloned().unwrap_or_else(|| decoding.text());
                ink.as_written += text.ends_with(c) as usize;
                ink.in_ten += decoding.sentences().iter().take(IN_TEN).any(|s| s.ends_with(c)) as usize;
            }
            let read = characters(&lossy(&text));
            ink.chars += row.characters.len();
            ink.last += row.characters.iter().zip(&read).filter(|(a, b)| a == b).count();
        }
        Ok(ink)
    }
}

/// `handwriting <pinyin.data> <rows.tsv>`: the rows read by ink alone, then as a sentence at each ink weight, then with the
/// sentence model of the 性能档位 asked.
pub fn handwriting(operands: &[String], o: &Options) -> Result<i32> {
    let list = |name: &str, default: f64| -> Result<Vec<f64>> {
        let text = o.get(name).map_or_else(|| default.to_string(), str::to_string);
        text.split(',').map(|w| w.parse().or_else(|_| fail(format!("--{name}: not {w}")))).collect()
    };
    let (weights, model_weights) = (list("weights", INK_WEIGHT)?, list("model-weights", WEIGHT as f64)?);
    ensure!(o.has("models") || !o.has("model-weights"), "--model-weights with --models");
    ensure!(!o.has("models") || weights.len() == 1, "one ink weight with --models");
    let alternatives = o.count("alternatives", ALTERNATIVES)?;
    let data = engine::data(&operands[0])?;
    let index = engine::index(data);
    let mut rows = written(&operands[1])?;
    rows.truncate(o.count("limit", usize::MAX)?);
    let mut alone = Ink::default();
    for (c, p) in rows.iter().flat_map(|r| r.characters.iter().zip(&r.positions)) {
        alone.chars += 1;
        alone.last += (p.texts.first() == Some(c)) as usize;
        alone.in_ten += p.texts.iter().take(IN_TEN).any(|t| t == c) as usize;
    }
    alone.as_written = alone.last;
    println!("ink alone            {alone}");
    let words = text_words(data, index);
    let reader = Reader { data, index, words, readings: char_readings_of(&data.dictionary, &data.vocabulary) };
    for &w in &weights {
        println!("sentence, ink {:<5} {}", format!("{w:?}"), reader.read(&rows, w, alternatives, &mut |_, _| 0)?);
    }
    let models = Models::new(o);
    models.check()?;
    let Some(small) = models.small() else { return Ok(0) };
    for &mw in &model_weights {
        let mut reranker = Reranker::new(small, mw as f32, LIMIT);
        let mut pick = |before: &[u16], d: &Decoding| reranker.pick(before, &d.best(), &d.best_scores());
        println!("{:<6} {mw:<5}     {}", models.tier(), reader.read(&rows, weights[0], alternatives, &mut pick)?);
    }
    Ok(0)
}

/// What was written, and what came next.
struct Continuation {
    context: String,
    next: String,
}

#[derive(Default)]
struct Offered {
    samples: usize,
    top1: usize,
    shown: usize,
    /// The characters the first hit saves, summed.
    saved: usize,
}

const OFFERED: usize = 5;

impl Offered {
    fn of<'a>(each: impl Iterator<Item = (&'a Continuation, &'a Vec<String>)>) -> Offered {
        let mut s = Offered::default();
        for (sample, offers) in each {
            let hit = |o: &&String| !o.is_empty() && sample.next.starts_with(o.as_str());
            s.samples += 1;
            s.top1 += offers.first().filter(hit).is_some() as usize;
            if let Some(hit) = offers.iter().take(OFFERED).find(hit) {
                s.shown += 1;
                s.saved += code_point_count(&u16s(hit));
            }
        }
        s
    }
}

impl std::fmt::Display for Offered {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let n = self.samples;
        let saved = if n == 0 { "-".into() } else { format!("{:.2}", self.saved as f64 / n as f64) };
        let (top1, shown) = (percent(self.top1, n, 1), percent(self.shown, n, 1));
        write!(f, "samples {n}  top1 {top1}  top{OFFERED} {shown}  chars saved per sample {saved}")
    }
}

fn texts(candidates: impl Iterator<Item = String>) -> Vec<String> {
    let mut out = Vec::new();
    for text in candidates {
        if !out.contains(&text) {
            out.push(text);
        }
    }
    out
}

fn predictor<'p>(
    data: Data,
    coarse: &'p youmo_engine::lattice::CoarseWords,
    char_readings: &'p CharReadings,
    user: Option<&'p UserModel<'static>>,
    user_weight: f32,
) -> Predictor<'p, 'static> {
    Predictor {
        model: &data.model,
        vocabulary: &data.vocabulary,
        dictionary: Some(&data.dictionary),
        user,
        user_weight,
        coarse: Some(coarse),
        char_readings,
        after: Text::new(),
    }
}

/// `predict <pinyin.data> <predict.tsv>` (`context<TAB>next` a line): what is offered after each context, a hit when the
/// text that came next starts with it; `--rerank <model>` orders the offers by a sentence model too.
pub fn predict(operands: &[String], o: &Options) -> Result<i32> {
    let mut samples = Vec::new();
    for (i, line) in read(&operands[1])?.lines().enumerate().filter(|l| !l.1.trim().is_empty() && !l.1.starts_with('#'))
    {
        let fields: Vec<&str> = line.split('\t').collect();
        ensure!(
            fields.len() == 2 && !fields[1].is_empty(),
            "line {}: expected context<TAB>next, got \"{line}\"",
            i + 1
        );
        samples.push(Continuation { context: fields[0].into(), next: fields[1].into() });
    }
    let weight = o.weight("weight", WEIGHT)?;
    let model = o.get("rerank").map(engine::model).transpose()?;
    let offers = dealt(&samples, o.threads()?, |hand| {
        let data = engine::data(&operands[0])?;
        let index = engine::index(data);
        let (words, coarse) = (text_words(data, index), engine::coarse(index));
        let char_readings = char_readings_of(&data.dictionary, &data.vocabulary);
        let mut predictor = predictor(data, &coarse, &char_readings, None, PREDICTOR_USER_WEIGHT);
        let mut scorer = model.as_ref().map(|m| youmo_engine::rerank::Scorer::new(m, ROOM, m.kept_limit(), false));
        let offers = |s: &&Continuation| {
            let context = spaces_as_commas(&u16s(&s.context)).into_owned();
            let (prev2, prev) = previous(&words.last_two(&context));
            let mut offered = predictor.predict(prev2, prev, PREDICTOR_LIMIT, NO_WORD, &mut || NO_WORD);
            if let Some(scorer) = scorer.as_mut().filter(|_| !offered.is_empty()) {
                let all: Vec<Text> = offered.iter().map(|c| u16s(&c.text)).collect();
                let lm = scorer.score(&context, &all, false);
                let mut by: Vec<_> =
                    offered.into_iter().zip(lm).map(|(c, lm)| (c.score * 10f32.ln() + weight * lm, c)).collect();
                by.sort_by(|a, b| b.0.total_cmp(&a.0));
                offered = by.into_iter().map(|b| b.1).collect();
            }
            texts(offered.into_iter().map(|c| c.text))
        };
        Ok(hand.iter().map(offers).collect())
    })?;
    if let Some(path) = o.get("offers") {
        let line = |(s, o): (&Continuation, &Vec<String>)| format!("{}\t{}\t{}", s.context, s.next, o.join(" "));
        write_lines(path, samples.iter().zip(&offers).map(line))?;
    }
    println!("{}", Offered::of(samples.iter().zip(&offers)));
    Ok(0)
}

/// After each word of each sample's text but the last, the text to it and what follows.
fn continuations(samples: &[Sample], words: &Words) -> Vec<Continuation> {
    let of = |s: &Sample| {
        let text = u16s(&s.expected);
        let cuts = words.boundaries(&text);
        let inner = cuts.get(1..cuts.len().saturating_sub(1)).unwrap_or_default().to_vec();
        inner.into_iter().map(move |b| Continuation { context: lossy(&text[..b]), next: lossy(&text[b..]) })
    };
    samples.iter().flat_map(of).collect()
}

/// `predict-set <pinyin.data> <set.tsv> <predict.tsv>`.
pub fn predict_set(operands: &[String], _: &Options) -> Result<i32> {
    let data = engine::data(&operands[0])?;
    let words = text_words(data, engine::index(data));
    let all = continuations(&sets::parse(&read(&operands[1])?)?, &words);
    write_lines(&operands[2], all.iter().map(|c| format!("{}\t{}", c.context, c.next)))?;
    Ok(0)
}

/// `predict-learn <pinyin.data> <set.tsv>`: what learning gains 联想 on the tune half before and after typing it, then on the
/// held-out one.
pub fn predict_learn(operands: &[String], o: &Options) -> Result<i32> {
    let data = engine::data(&operands[0])?;
    let index = engine::index(data);
    let weight = o.weight("user-weight", PREDICTOR_USER_WEIGHT)?;
    let with_phrases = o.on("continuations", true)?;
    let samples = sets::parse(&read(&operands[1])?)?;
    let [tune, held_out] = HALVES.map(|h| of_half(samples.clone(), Some(h)));
    let words = text_words(data, index);
    let coarse = engine::coarse(index);
    let char_readings = char_readings_of(&data.dictionary, &data.vocabulary);
    let mut user = EvalUser::new(data, index);
    let mut parts = engine::pinyin_parts(data, index, Keys::Plain(Box::new(PinyinSegmenter::new())));
    parts.prediction = false;
    parts.learn_to = user.learn_to(u16s(kinds::FULL));
    let mut typist = PinyinSession::new(parts, user.side.take());
    let score = |typist: &mut PinyinSession<'static>, set: &[Sample]| {
        let Some(side) = typist.user.as_mut() else { return Offered::default() };
        side.settle();
        let model = &side.model;
        let mut predictor = predictor(data, &coarse, &char_readings, Some(model), weight);
        let all = continuations(set, &words);
        let offers = |c: &Continuation| {
            let context = u16s(&c.context);
            let (prev2, prev) = previous(&words.last_two(&spaces_as_commas(&context)));
            // the word before as the session has it (the user's too), else what was put in last
            let last = if prev == NO_WORD { last_word(&context, &words) } else { predictor.text_of(prev) };
            let phrases = if with_phrases { phrases(&context, &last, model, &words) } else { Vec::new() };
            let id_of = |t: &[u16]| model.ids_of_text(t).first().copied().unwrap_or_else(|| index.find(t));
            let offer = prediction_order::offer(
                &mut predictor,
                &id_of,
                user.habits(),
                prev2,
                prev,
                NO_WORD,
                &mut || NO_WORD,
                &phrases,
                &last,
            );
            texts(offer.candidates.iter().map(|c| c.text.clone()))
        };
        let offers: Vec<Vec<String>> = all.iter().map(offers).collect();
        Offered::of(all.iter().zip(&offers))
    };
    let say = |label: &str, score: Offered| println!("{label:<28} {score}");
    say("tune, nothing learned", score(&mut typist, &tune));
    say("held-out, nothing learned", score(&mut typist, &held_out));
    tune.iter().for_each(|s| drop(type_out(&mut typist, s)));
    say("tune, typed once", score(&mut typist, &tune));
    (0..2).for_each(|_| tune.iter().for_each(|s| drop(type_out(&mut typist, s))));
    say("tune, typed three times", score(&mut typist, &tune));
    say("held-out, tune learned", score(&mut typist, &held_out));
    Ok(0)
}

// the whole phrases [context] ends a start of, after its last word [last], as the session finds them
fn phrases(context: &[u16], last: &[u16], model: &UserModel, words: &Words) -> Vec<Found> {
    if last.is_empty() {
        return Vec::new();
    }
    let tail = tail(context);
    let starts: Vec<i32> = words.boundaries(tail).into_iter().map(|b| b as i32).collect();
    model.continuations_after_default(tail, &starts, last)
}

// the last of [context]'s words, as typed a word at a time
fn last_word(context: &[u16], words: &Words) -> Text {
    let cuts = words.boundaries(context);
    cuts.len().checked_sub(2).map(|at| context[cuts[at]..].to_vec()).unwrap_or_default()
}

/// `lm <model.safetensors> <context> <text>...`: each text's log-probability after the context, and a character's share.
pub fn lm(operands: &[String], _: &Options) -> Result<i32> {
    let model = engine::model(&operands[0])?;
    let texts: Vec<Text> = operands[2..].iter().map(|t| u16s(t)).collect();
    let mut scorer = youmo_engine::rerank::Scorer::new(&model, ROOM, KEPT_FLOATS, false);
    for (text, score) in texts.iter().zip(scorer.score(&u16s(&operands[1]), &texts, false)) {
        println!("{score:>8.3} {:>6.3} {}", score / text.len() as f32, lossy(text));
    }
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_neutral_syllable_agrees_with_any_tone() {
        assert!(agrees("dōng xi", "dōng xī") && agrees("nǐ hǎo", "nǐ hǎo"));
        assert!(!agrees("dōng xī", "dōng xi") && !agrees("nǐ", "nǐ hǎo") && !agrees("xi", "shī"));
    }

    #[test]
    fn an_offer_hits_where_the_text_goes_on_with_it() {
        let c = Continuation { context: "今天".into(), next: "天气很好".into() };
        let offers = |o: &str| o.split(' ').map(String::from).collect::<Vec<_>>();
        let all = [offers("天气 天"), offers("下午 天气"), offers("a b c d e 天气")];
        let s = Offered::of(std::iter::repeat(&c).zip(&all));
        assert_eq!((s.samples, s.top1, s.shown, s.saved), (3, 1, 2, 4));
        assert_eq!(Offered::default().to_string(), "samples 0  top1 -  top5 -  chars saved per sample -");
    }
}
