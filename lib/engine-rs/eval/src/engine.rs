// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The engine's data, a scheme's keys and the sentence models, as the options ask for them.

use crate::args::Options;
use crate::typed::{ZHUYIN_SCHEMES, grouped_scheme, shuangpin, t9_letters, zhuyin_keys};
use crate::{Result, ensure, fail};
use std::cell::RefCell;
use std::path::Path;
use std::sync::LazyLock;
use youmo_engine::data::{CodeTable, PinyinData, WordIndex};
use youmo_engine::lattice::{CoarseWords, ModelScores, TextWords};
use youmo_engine::pinyin::{
    Corrections, Fuzzy, GroupedShuangpinSegmenter, LatinSource, LatinWords, NineKeyLetters, PinyinSegmenter,
    ShuangpinSegmenter, T9Segmenter,
};
use youmo_engine::reading::ReadingTable;
use youmo_engine::rerank::reranker::{LIMIT, WEIGHT};
use youmo_engine::rerank::{GatedPicker, Reranker, SentenceModel, SentencePicker};
use youmo_engine::runtime::factory;
use youmo_engine::session::{Keys, PinyinParts};
use youmo_engine::stroke::Strokes;
use youmo_engine::text::{Text, u16s};

/// [path] mapped for the rest of the run.
#[allow(unsafe_code)]
pub fn map(path: &str) -> Result<&'static [u8]> {
    let file = std::fs::File::open(path).or_else(|e| fail(format!("{path}: {e}")))?;
    // SAFETY: read only, and nothing here writes a data file while it is mapped
    let map = unsafe { memmap2::Mmap::map(&file) }.or_else(|e| fail(format!("{path}: {e}")))?;
    Ok(Box::leak(Box::new(map)))
}

pub type Data = &'static PinyinData<'static>;

pub fn data(path: &str) -> Result<Data> {
    let data = PinyinData::open(map(path)?, true).or_else(|e| fail(format!("{path}: {e}")))?;
    Ok(Box::leak(Box::new(data)))
}

/// A thread's own index of [data]'s words, the same at every call: `tune` makes a run for each setting it tries.
pub fn index(data: Data) -> &'static WordIndex<'static, 'static> {
    type Made = Vec<(Data, &'static WordIndex<'static, 'static>)>;
    thread_local!(static MADE: RefCell<Made> = const { RefCell::new(Vec::new()) });
    MADE.with_borrow_mut(|made| {
        if let Some(known) = made.iter().find(|m| std::ptr::eq(m.0, data)) {
            return known.1;
        }
        let index = WordIndex::new(&data.vocabulary, data.model.vocabulary_size as usize);
        let index: &'static _ = Box::leak(Box::new(index));
        made.push((data, index));
        index
    })
}

pub fn table(path: &str) -> Result<CodeTable<'static>> {
    CodeTable::open(map(path)?, true).or_else(|e| fail(format!("{path}: {e}")))
}

/// 笔画's order, a character scored by [data]'s model.
pub fn strokes(path: &str, data: Data, index: &'static WordIndex<'static, 'static>) -> Result<Strokes<'static>> {
    let score = move |c: &[u16]| match index.find(c) {
        id if id < 0 => f32::NEG_INFINITY,
        id => data.model.score1(id),
    };
    Strokes::new(table(path)?, Box::new(score)).or_else(|e| fail(format!("{path}: {e}")))
}

pub type Words = TextWords<'static, 'static, ModelScores<'static, 'static>>;

pub fn text_words(data: Data, index: &'static WordIndex<'static, 'static>) -> Words {
    TextWords::new(&data.model, index, ModelScores(&data.model))
}

/// The words never offered unasked, as the app's session has them.
pub fn coarse(index: &WordIndex) -> CoarseWords {
    CoarseWords::of(factory::coarse_list(), |w| index.find(&u16s(w))).with_alone(factory::coarse_alone())
}

pub const NO_LATIN: &str = "no-latin";

/// A pinyin session's parts over [data], the words no first page lists unasked known as in the app.
pub fn pinyin_parts<'m>(
    data: Data,
    index: &'static WordIndex<'static, 'static>,
    keys: Keys<'static>,
) -> PinyinParts<'m> {
    let mut parts = PinyinParts::new(data, index, keys);
    parts.coarse = coarse(index);
    parts
}

/// Which keyboard `--scheme` names.
#[derive(Clone, Copy, PartialEq)]
pub enum Family {
    Pinyin,
    NoLatin,
    Shuangpin,
    Grouped,
    Keys,
    Zhuyin,
}

pub fn family(scheme: Option<&str>) -> Option<Family> {
    Some(match scheme {
        None | Some("pinyin") => Family::Pinyin,
        Some(NO_LATIN) => Family::NoLatin,
        Some(s) if shuangpin(s).is_some() => Family::Shuangpin,
        Some(s) if grouped_scheme(s).is_some() => Family::Grouped,
        Some(s) if ZHUYIN_SCHEMES.contains(&s) => Family::Zhuyin,
        Some(s) if t9_letters(s).is_some() => Family::Keys,
        _ => return None,
    })
}

pub fn fuzzy_pairs(names: &str) -> Option<Vec<Fuzzy>> {
    match names {
        "all" => Some(Fuzzy::ALL.to_vec()),
        "off" => Some(Vec::new()),
        _ => names.split(',').map(|n| Fuzzy::ALL.iter().copied().find(|f| f.name().to_lowercase() == n)).collect(),
    }
}

/// `twice`, `missed` and `swapped`, any of them, by commas; None where another is named.
pub fn corrections(names: &str) -> Option<Corrections> {
    let mut on = Corrections::default();
    for name in names.split(',') {
        match name {
            "twice" => on.twice = true,
            "missed" => on.missed = true,
            "swapped" => on.swapped = true,
            _ => return None,
        }
    }
    Some(on)
}

/// The keys [o] types with, reading [data]'s Latin words as the app does, on every keyboard, unless the scheme is
/// [NO_LATIN] or `--latin off`.
pub fn segmenter(o: &Options, data: Data) -> Keys<'static> {
    let scheme = o.get("scheme");
    let fuzzy = o.get("fuzzy").and_then(fuzzy_pairs).unwrap_or_default();
    let neighbours = o.get("neighbours") == Some("on");
    let typos = o.get("typos") != Some("off");
    let fixes = o.get("corrections").and_then(corrections).unwrap_or_default();
    let abbreviations = o.get("sp-abbrev") != Some("off");
    let latin = || -> Vec<&'static dyn LatinSource> {
        if o.get("latin") == Some("off") {
            Vec::new()
        } else {
            vec![Box::leak(Box::new(LatinWords::of(&data.dictionary)))]
        }
    };
    let name = scheme.unwrap_or_default();
    match family(scheme).expect("a scheme checked already") {
        Family::Pinyin => Keys::Plain(Box::new(
            PinyinSegmenter::with(&fuzzy, typos, neighbours).with_corrections(fixes).with_latin(latin()),
        )),
        Family::NoLatin => {
            Keys::Plain(Box::new(PinyinSegmenter::with(&fuzzy, typos, neighbours).with_corrections(fixes)))
        }
        Family::Zhuyin => {
            let keys = zhuyin_keys(name).expect("zhuyin's keys");
            Keys::Keyed(Box::new(T9Segmenter::new(&fuzzy, false, keys, neighbours).with_corrections(fixes)))
        }
        Family::Keys => {
            let keys = t9_letters(name).expect("keys");
            let seg = T9Segmenter::new(&fuzzy, !name.ends_with("-strict"), keys, neighbours);
            Keys::Keyed(Box::new(seg.with_corrections(fixes).with_latin(latin())))
        }
        Family::Grouped => {
            let (scheme, keys) = grouped_scheme(name).expect("a grouped scheme");
            let seg = GroupedShuangpinSegmenter::new(scheme, keys, &fuzzy, abbreviations).with_neighbours(neighbours);
            Keys::Keyed(Box::new(seg.with_corrections(fixes).with_latin(latin())))
        }
        Family::Shuangpin => {
            let seg = ShuangpinSegmenter::new(shuangpin(name).expect("a scheme"), &fuzzy, typos, abbreviations);
            Keys::Plain(Box::new(seg.with_neighbours(neighbours).with_corrections(fixes).with_latin(latin())))
        }
    }
}

/// Whether a character read so may have the tone typed, on zhuyin's keys alone.
pub fn tones(o: &Options, data: Data) -> Option<impl Fn(u32, i32, i32) -> bool + 'static> {
    let zhuyin = family(o.get("scheme")) == Some(Family::Zhuyin);
    zhuyin.then_some(move |c: u32, syllable, tone| data.tones.allows(c as i32, syllable, tone))
}

/// The grouped or nine keys a pinyin scheme types on.
pub fn keys_of(scheme: Option<&str>) -> Option<&'static NineKeyLetters> {
    scheme.and_then(t9_letters)
}

type Lazy = LazyLock<
    Result<Option<SentenceModel<'static>>>,
    Box<dyn FnOnce() -> Result<Option<SentenceModel<'static>>> + Send>,
>;

/// The sentence models a 性能档位 runs (`--tier`, 高档 by default with `--models <dir>`), loaded once and shared; each
/// picker keeps its own state.
pub struct Models {
    tier: usize,
    small: Lazy,
    large: Lazy,
}

pub const TIERS: [&str; 3] = ["low", "medium", "high"];

impl Models {
    pub fn new(o: &Options) -> Models {
        let dir = o.get("models").map(str::to_string);
        let of_dir = if dir.is_some() { 2 } else { 0 };
        let tier = o.get("tier").and_then(|t| TIERS.iter().position(|x| *x == t)).unwrap_or(of_dir);
        let load = |name: &'static str, from: usize| {
            let path = dir.clone().filter(|_| tier >= from).map(|d| Path::new(&d).join(name));
            Lazy::new(Box::new(move || path.map(|p| model(&p.to_string_lossy())).transpose()))
        };
        Models {
            tier,
            small: load("sentence-model.safetensors", 1),
            large: load("sentence-model-large.safetensors", 2),
        }
    }

    pub fn tier(&self) -> &'static str {
        TIERS[self.tier]
    }

    /// Reads those the tier runs, so a missing file is said before the run.
    pub fn check(&self) -> Result<()> {
        [&self.small, &self.large]
            .into_iter()
            .try_for_each(|m| LazyLock::force(m).as_ref().map(|_| ()).map_err(Clone::clone))
    }

    fn of(model: &Lazy) -> Option<&SentenceModel<'static>> {
        LazyLock::force(model).as_ref().ok()?.as_ref()
    }

    pub fn small(&self) -> Option<&SentenceModel<'static>> {
        Self::of(&self.small)
    }

    /// Whether pinyin runs the 高档 gate.
    pub fn gates(&self) -> bool {
        self.small().is_some() && Self::of(&self.large).is_some()
    }

    /// The small one alone, as tables and handwriting have it at 中档 and 高档.
    pub fn small_picker(&self) -> Option<Reranker<'_, 'static>> {
        self.small().map(|m| Reranker::new(m, WEIGHT, LIMIT))
    }

    /// As a pinyin session has it ([nine_keys]: on keys of letter groups): at 高档 the gate.
    pub fn picker(&self, nine_keys: bool) -> Option<Picker<'_>> {
        let small = self.small_picker()?;
        Some(match Self::of(&self.large) {
            None => Picker::Small(small),
            Some(large) => Picker::Gate(GatedPicker::of(small, Some(Reranker::new(large, WEIGHT, LIMIT)), nine_keys)),
        })
    }
}

pub fn model(path: &str) -> Result<SentenceModel<'static>> {
    SentenceModel::load_with(map(path)?, false, youmo_engine_kernel::Simd::best())
        .or_else(|e| fail(format!("{path}: {e}")))
}

#[allow(clippy::large_enum_variant)]
pub enum Picker<'m> {
    Small(Reranker<'m, 'static>),
    Gate(GatedPicker<'m, 'static, Option<Reranker<'m, 'static>>>),
}

impl Picker<'_> {
    /// Keys the gate sent to the large model.
    pub fn escalations(&self) -> u64 {
        match self {
            Picker::Small(_) => 0,
            Picker::Gate(g) => g.escalations(),
        }
    }
}

impl SentencePicker for Picker<'_> {
    fn pick(&mut self, context: &[u16], readings: &[Text], scores: &[f32]) -> usize {
        match self {
            Picker::Small(p) => p.pick(context, readings, scores),
            Picker::Gate(p) => p.pick(context, readings, scores),
        }
    }
}

/// [work] over [items] on up to [threads] threads, each with a hand of its own, results in order; dealt a card at a time.
pub fn dealt<T: Sync, R: Send>(
    items: &[T],
    threads: usize,
    work: impl Fn(Vec<&T>) -> Result<Vec<R>> + Sync,
) -> Result<Vec<R>> {
    let n = threads.clamp(1, items.len().max(1));
    let play = |hand: usize| -> Result<Vec<R>> {
        let cards: Vec<&T> = items.iter().skip(hand).step_by(n).collect();
        let count = cards.len();
        let results = work(cards)?;
        ensure!(results.len() == count, "{} results for {count} items", results.len());
        Ok(results)
    };
    let hands: Vec<Result<Vec<R>>> = std::thread::scope(|s| {
        let play = &play;
        let running: Vec<_> = (0..n).map(|hand| s.spawn(move || play(hand))).collect();
        running.into_iter().map(|r| r.join().unwrap_or_else(|e| std::panic::resume_unwind(e))).collect()
    });
    let mut hands: Vec<_> = hands.into_iter().map(|h| h.map(Vec::into_iter)).collect::<Result<_>>()?;
    Ok((0..items.len()).filter_map(|i| hands[i % n].next()).collect())
}
