// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! `pinyin`: a set typed a key at a time into the decoder and the sentence models, each key timed.

use crate::args::Options;
use crate::engine::{self, Data, Models, Picker, Words};
use crate::learner::EvalUser;
use crate::sets::{self, RunResult, Sample};
use crate::touch::{Taps, TouchSim, with_places};
use crate::{Result, ensure, fail, read, write_lines};
use std::sync::Arc;
use std::time::Instant;
use youmo_engine::data::{ModelScorer, WordIndex};
use youmo_engine::lattice::{
    Candidate, CoarseWords, DEFAULT_BEAM, DEFAULT_SENTENCES, DEFAULT_WORDS, Decoder, DecoderParts, Decoding,
    LayerPrior, PackLayers, Penalties, UserWords, WordScorer, previous, spaces_as_commas,
};
use youmo_engine::pinyin::{Segmenter, Touch, Typed};
use youmo_engine::rerank::SentencePicker;
use youmo_engine::session::coarse_candidates::{Asked, CoarseCandidates};
use youmo_engine::session::{Cand, Keys, by_keys_read};
use youmo_engine::text::{Text, u16s};
use youmo_engine::user::dictionary_compiler;
use youmo_engine::user::scorer::{DEFAULT_WEIGHT, UserScorer};
use youmo_engine::user::word_pack::{self, WordPack};
use youmo_engine::user::{DictionaryFile, UserModel};

const CANDIDATES: usize = 10;

/// What a run types with besides its keys.
pub struct Setup<'m> {
    pub penalties: Penalties,
    pub beam: usize,
    /// How many whole-input readings the decoder gives the rerankers.
    pub sentences: usize,
    /// A fixed prior per layer, the [pack]'s among them, on top of the model.
    pub layers: Option<String>,
    pub pack: Option<WordPack>,
    /// The dictionaries the user merged, compiled, and whether against another base dictionary (as after an update).
    pub merged: Option<(&'static [u8], bool)>,
    /// Words typed before the run, counted as the user's: what a 双拼 key read alone reads.
    pub typed: Option<String>,
    pub models: Option<&'m Models>,
}

impl Default for Setup<'_> {
    fn default() -> Self {
        Setup {
            penalties: Penalties::default(),
            beam: DEFAULT_BEAM,
            sentences: DEFAULT_SENTENCES,
            layers: None,
            pack: None,
            merged: None,
            typed: None,
            models: None,
        }
    }
}

/// One thread's engine over samples, each typed on its own.
pub struct PinyinRun<'r> {
    keys: &'r Keys<'static>,
    decoder: Decoder<'r>,
    words: Words,
    listed: CoarseCandidates<'r, 'static>,
    setup: &'r Setup<'r>,
    /// Keys a 高档 gate sent to the large model.
    pub escalations: u64,
}

/// [work] with the engine [setup] says over [data].
pub fn with_run<R>(
    data: Data,
    keys: &Keys<'static>,
    tones: Option<&dyn Fn(u32, i32, i32) -> bool>,
    setup: &Setup,
    work: impl FnOnce(&mut PinyinRun) -> R,
) -> Result<R> {
    let index = engine::index(data);
    let user = user(data, index, setup)?;
    // the pack's words are of the user's model
    let prior = setup.layers.as_deref().map(|spec| {
        let pack = setup.pack.as_ref().map(|p| p.layer.as_str());
        let extra = user.as_ref().map(|u| u as &dyn PackLayers);
        LayerPrior::parse(&data.layers, spec, pack.as_slice(), extra).or_else(|e| fail(e.to_string()))
    });
    let prior = prior.transpose()?;
    let model = ModelScorer(&data.model);
    let learned = user.as_ref().map(|u| UserScorer::new(&data.model, u, DEFAULT_WEIGHT));
    let plain: &dyn WordScorer = learned.as_ref().map_or(&model, |u| u);
    let layered = prior.as_ref().map(|p| p.scorer(plain));
    let coarse: CoarseWords = engine::coarse(index);
    let as_typed = |text: &[u16]| segmenter(keys).as_typed(text);
    let mut parts = DecoderParts::new(&data.dictionary, &data.vocabulary, layered.as_ref().map_or(plain, |p| p));
    parts.penalties = setup.penalties;
    parts.beam = setup.beam;
    parts.user = user.as_ref().map(|u| u as &dyn UserWords);
    parts.whole_first = segmenter(keys).types_letters();
    parts.coarse = Some(&coarse);
    parts.as_typed = Some(&as_typed);
    parts.tone_allows = tones;
    let mut run = PinyinRun {
        keys,
        decoder: Decoder::new(parts),
        words: engine::text_words(data, index),
        // where the session lists the candidates with a coarse word, by the same code
        listed: CoarseCandidates { coarse: &coarse, data, index, user: user.as_ref() },
        setup,
        escalations: 0,
    };
    Ok(work(&mut run))
}

fn user(data: Data, index: &'static WordIndex<'static, 'static>, setup: &Setup) -> Result<Option<UserModel<'static>>> {
    if setup.pack.is_none() && setup.merged.is_none() && setup.typed.is_none() {
        return Ok(None);
    }
    let merged = setup.merged.map(|(bytes, _)| DictionaryFile::open(bytes, false).map(Arc::new));
    let merged = merged.transpose().or_else(|e| fail(e.to_string()))?;
    let stale = setup.merged.is_some_and(|m| m.1);
    let mut model = UserModel::new(&data.dictionary, &data.vocabulary, Some(index), merged, stale);
    if let Some(pack) = &setup.pack {
        let layer = match setup.layers.as_deref() {
            None => 1,
            Some(spec) => {
                let prior = LayerPrior::parse(&data.layers, spec, &[&pack.layer], None);
                prior.or_else(|e| fail(e.to_string()))?.layer(&pack.layer) as i32
            }
        };
        list(&mut model, pack, layer, data);
    }
    let Some(lines) = &setup.typed else { return Ok(Some(model)) };
    let mut user = EvalUser::over(model);
    user.history(data, lines);
    Ok(user.side.map(|s| s.model))
}

/// [pack]'s words listed as the user's, scored by the pack.
pub fn list(model: &mut UserModel, pack: &WordPack, layer: i32, data: Data) {
    for word in &pack.words {
        model.list_scored(&word.entry, word.score, layer, data.model.vocabulary_size);
    }
}

pub fn pack(path: &str) -> Result<WordPack> {
    word_pack::parse(read(path)?.lines(), path).or_else(|e| fail(e.to_string()))
}

/// [keys] as the segmenter they are.
fn segmenter<'k>(keys: &'k Keys<'static>) -> &'k dyn Segmenter {
    match keys {
        Keys::Plain(s) => s.as_ref(),
        Keys::Keyed(k) | Keys::Pinned(k) => k.as_ref(),
    }
}

/// Whether the 高档 gate is the nine keys': on keys of letter groups, 双拼 excepted.
pub fn nine_keys(keys: &Keys<'static>) -> bool {
    keys.keyed().is_some() && segmenter(keys).spells_full_pinyin()
}

impl PinyinRun<'_> {
    pub fn run(&mut self, samples: &[&Sample]) -> Vec<RunResult> {
        samples.iter().map(|s| self.sample(s)).collect()
    }

    fn sample(&mut self, sample: &Sample) -> RunResult {
        // a reranker of its own: one keeps what it read, so a result would hang on the sample before
        let mut picker = self.setup.models.and_then(|m| m.picker(nine_keys(self.keys)));
        let input = u16s(&sample.input);
        let mut shown = Vec::new();
        let mut micros = Vec::with_capacity(input.len());
        for n in 1..=input.len() {
            let started = Instant::now();
            let taps = sample.taps.as_ref().map(|t| &t[..n]);
            let touches = sample.touches.as_ref().map(|t| &t[..n]);
            shown = self.type_(&input[..n], &sample.context, taps, touches, picker.as_mut());
            micros.push(started.elapsed().as_micros() as i64);
        }
        self.escalations += picker.map_or(0, |p| p.escalations());
        let candidates = shown.iter().map(|c| c.text.clone()).collect();
        RunResult { input: sample.input.clone(), candidates, micros }
    }

    /// Whole-input readings, then the words the input may start with, with no context.
    pub fn candidates(&mut self, input: &str) -> Vec<String> {
        let shown = self.type_(&u16s(input), "", None, None, None);
        shown.iter().map(|c| c.text.clone()).collect()
    }

    /// What [sample]'s whole input shows after its context, the models' pick first.
    pub fn whole(&mut self, sample: &Sample) -> Vec<String> {
        let mut picker = self.setup.models.and_then(|m| m.picker(nine_keys(self.keys)));
        let shown = self.type_(&u16s(&sample.input), &sample.context, None, None, picker.as_mut());
        shown.iter().map(|c| c.text.clone()).collect()
    }

    /// The whole-input readings of [input] typed after [context], best first, with the decoder's scores.
    pub fn sentences(&mut self, input: &str, context: &str) -> Vec<Candidate> {
        self.decode(&u16s(input), &self.words.last_two(&spaces_as_commas(&u16s(context))), None, None).sentences
    }

    fn decode(
        &mut self,
        input: &[u16],
        before: &[i32],
        taps: Option<&[f32]>,
        touches: Option<&[Option<Touch>]>,
    ) -> Decoding {
        let by_hand = vec![true; input.len()];
        let typed = Typed { taps, touches, by_hand: Some(&by_hand), ..Typed::default() };
        let graph = self.keys.segment(input, &typed);
        let (prev2, prev) = previous(before);
        self.decoder.decode_with(&graph, prev2, prev, self.setup.sentences, DEFAULT_WORDS)
    }

    // what a key typed shows, [input] read after [context]
    fn type_(
        &mut self,
        input: &[u16],
        context: &str,
        taps: Option<&[f32]>,
        touches: Option<&[Option<Touch>]>,
        picker: Option<&mut Picker>,
    ) -> Vec<Cand> {
        let mut context = spaces_as_commas(&u16s(context)).into_owned();
        let before = self.words.last_two(&context);
        // text that ends in no word is no context for the reranker either, as in the session
        if before.is_empty() {
            context.clear();
        }
        let Decoding { mut sentences, words } = self.decode(input, &before, taps, touches);
        if let Some(picker) = picker {
            let texts: Vec<Text> = sentences.iter().map(|c| u16s(&c.text)).collect();
            let scores: Vec<f32> = sentences.iter().map(|c| c.score).collect();
            let first = picker.pick(&context, &texts, &scores);
            if first > 0 {
                let c = sentences.remove(first);
                sentences.insert(0, c);
            }
        }
        // those past the decoder's usual few are there to be weighed, not shown
        sentences.truncate(DEFAULT_SENTENCES);
        let mut listed: Vec<Cand> = Vec::new();
        for c in sentences.into_iter().chain(words) {
            if !listed.iter().any(|l| l.text == c.text) {
                listed.push(Cand::new(c));
            }
        }
        by_keys_read(&mut listed);
        // as the app lists them: a coarse word the user never typed waits past the first page
        let page = youmo_engine::runtime::settings::DEFAULT_PAGE_SIZE as usize;
        let held = self.listed.held(Asked::default(), &listed, page, &|_| false);
        let mut shown = self.listed.order(&listed, page, &held);
        shown.truncate(CANDIDATES);
        shown
    }
}

/// `pinyin <pinyin.data> <set.tsv> <result.tsv>`.
pub fn command(operands: &[String], o: &Options) -> Result<i32> {
    let [data_path, set_path, result_path] = operands else { return Ok(2) };
    ensure!(o.has("touch") || !o.has("touched"), "--touched with --touch");
    let mut penalties = Penalties::default();
    penalties.fuzzy = o.float("fuzzy-cost", penalties.fuzzy)?;
    if o.get("sp-abbrev") != Some("off") {
        penalties.abbrev = o.float("sp-abbrev", penalties.abbrev)?;
    }
    let scheme = o.get("scheme");
    let mut samples = sets::of_half(sets::parse(&read(set_path)?)?, o.get("half"));
    if let Some((spec, keys)) = o.get("taps").zip(engine::keys_of(scheme)) {
        let taps = Taps::parse(spec)?;
        penalties.tap = -taps.alpha;
        samples = taps.convert(&samples, keys);
        ensure!(!samples.is_empty(), "--taps: no sample of {set_path} has one exact reading (a set already of codes?)");
    }
    if let Some(spec) = o.get("touch") {
        samples = TouchSim::parse(spec)?.convert(&samples);
        ensure!(!samples.is_empty(), "--touch: no sample of {set_path} has a key on that keyboard");
        let grouped = scheme.and_then(crate::typed::grouped_scheme).map(|g| g.1);
        let places = o.on("places", true)?;
        if let Some(keys) = engine::keys_of(scheme).or(grouped).filter(|_| places) {
            samples = with_places(samples, keys);
        }
    }
    // the set as tapped, for the device runner (EngineEvalRunner) to type the same
    if let Some(path) = o.get("touched") {
        write_lines(path, samples.iter().map(sets::line))?;
    }
    let models = Models::new(o);
    models.check()?;
    let merged = o.get("merged").map(|source| compile(source, engine::data(data_path)?)).transpose()?;
    let setup = Setup {
        penalties,
        beam: o.count("beam", DEFAULT_BEAM)?,
        sentences: o.count("sentences", DEFAULT_SENTENCES)?,
        layers: o.get("layers").map(Into::into),
        pack: o.get("pack").map(pack).transpose()?,
        merged: merged.map(|m| (m, o.has("stale"))),
        typed: o.get("history").map(read).transpose()?,
        models: Some(&models),
    };
    let escalated = std::sync::atomic::AtomicU64::new(0);
    let results = engine::dealt(&samples, o.threads()?, |hand| {
        let data = engine::data(data_path)?;
        let tones = engine::tones(o, data);
        let tones = tones.as_ref().map(|t| t as &dyn Fn(u32, i32, i32) -> bool);
        with_run(data, &engine::segmenter(o, data), tones, &setup, |run| {
            let results = run.run(&hand);
            escalated.fetch_add(run.escalations, std::sync::atomic::Ordering::Relaxed);
            results
        })
    })?;
    write_lines(result_path, results.iter().map(RunResult::line))?;
    // the gate's share of keys, which the tier guard holds to its baseline
    if models.gates() {
        let keys: usize = samples.iter().map(|s| s.input.chars().count()).sum();
        println!("escalated {} of {keys} keys", escalated.into_inner());
    }
    Ok(0)
}

/// [source], a dictionary's text, compiled as the app compiles it against [data]'s dictionary; its size told on stderr.
pub fn compile(source: &str, data: Data) -> Result<&'static [u8]> {
    let text = read(source)?;
    let lines: Vec<&str> = text.lines().collect();
    let started = Instant::now();
    let made = dictionary_compiler::compile(&[&lines], "eval", "", &dictionary_compiler::in_base(data), &[source]);
    let made = made.or_else(|e| fail(e.to_string()))?;
    eprintln!(
        "merged: {} words, {} the base's, {} unread; {} bytes, compiled in {} ms",
        made.words,
        made.in_base,
        made.unread,
        made.bytes.len(),
        started.elapsed().as_millis()
    );
    Ok(Box::leak(made.bytes.into_boxed_slice()))
}

/// `sentences`: each sample's whole-input readings with their log10 scores, for training a sentence model.
pub fn sentences(operands: &[String], o: &Options) -> Result<i32> {
    let [data_path, set_path, out_path] = operands else { return Ok(2) };
    let samples = sets::parse(&read(set_path)?)?;
    let setup = Setup {
        beam: o.count("beam", DEFAULT_BEAM)?,
        sentences: o.count("sentences", DEFAULT_SENTENCES)?,
        ..Setup::default()
    };
    let lines = engine::dealt(&samples, o.threads()?, |hand| {
        let data = engine::data(data_path)?;
        with_run(data, &engine::segmenter(o, data), None, &setup, |run| {
            let line = |s: &&Sample| {
                let readings = run.sentences(&s.input, &s.context);
                let score = youmo_engine::user::source_text::java_float_string;
                let cells = readings.iter().map(|c| format!("\t{}\t{}", c.text, score(c.score)));
                s.input.clone() + &cells.collect::<String>()
            };
            hand.iter().map(line).collect()
        })
    })?;
    write_lines(out_path, lines)?;
    Ok(0)
}
