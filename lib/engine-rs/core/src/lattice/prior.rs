// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::WordScorer;
use crate::data::{DataError, Result, Trigrams, WordLayers, java_min0};
use std::borrow::Cow;

/// The layer of a word past the dictionary's (a pack's, by [`LayerPrior::layer`]'s index), and the model word a
/// user word is scored as (`LayerPrior.PackLayers`).
pub trait PackLayers {
    /// -1 for none.
    fn layer_of(&self, word: i32) -> i32;

    /// A user word mapped so takes that word's layer.
    fn model_word(&self, word: i32) -> i32 {
        word
    }
}

/// A fixed log10 adjustment per dictionary layer ([`WordLayers`]) and word-pack layer (`LayerPrior.kt`): lifts
/// recent words the model under-scores, including ones the user never typed, which user counts cannot reach.
/// The base layer stays at 0 (except via [parse](Self::parse), for measuring).
pub struct LayerPrior<'l> {
    layers: &'l WordLayers<'l>,
    extra: Option<&'l dyn PackLayers>,
    // borrowed: a session makes one per decode
    names: Cow<'l, [String]>,
    values: Cow<'l, [f32]>,
}

/// What a word of the new-word lexicon gains in a sentence (log10): 1.0 gains new words little more and loses the
/// common ones that sound like them.
pub const NEW_WORDS: f32 = 0.5;

impl<'l> LayerPrior<'l> {
    /// The app's values over [layers]: [NEW_WORDS] for the new-word lexicon; None where there is none.
    pub fn app(layers: &WordLayers) -> Option<Vec<f32>> {
        let value = |n: &String| if n == WordLayers::NEW { NEW_WORDS } else { 0.0 };
        layers.names.iter().any(|n| n == WordLayers::NEW).then(|| layers.names.iter().map(value).collect())
    }

    pub fn new(
        layers: &'l WordLayers<'l>,
        values: Option<Vec<f32>>,
        extra: Option<&'l dyn PackLayers>,
    ) -> Result<Self> {
        Self::over(layers, values.map(Cow::Owned), extra)
    }

    /// [new](Self::new) with [values] borrowed.
    pub fn over(
        layers: &'l WordLayers<'l>,
        values: Option<Cow<'l, [f32]>>,
        extra: Option<&'l dyn PackLayers>,
    ) -> Result<Self> {
        let values = values.unwrap_or_else(|| Cow::Owned(vec![0.0; layers.count()]));
        if values.len() != layers.count() {
            return Err(DataError(format!("{} values for {} layers", values.len(), layers.count())));
        }
        if !values.iter().all(|v| v.is_finite()) {
            return Err(DataError(format!("prior {values:?}")));
        }
        Ok(LayerPrior { layers, extra, names: Cow::Borrowed(&layers.names), values })
    }

    /// [spec] as `name=value,...` over [layers]' names then [packs]' (indexed in that order for [extra]); unnamed
    /// layers are 0.
    pub fn parse(
        layers: &'l WordLayers<'l>,
        spec: &str,
        packs: &[&str],
        extra: Option<&'l dyn PackLayers>,
    ) -> Result<Self> {
        let mut prior = LayerPrior::new(layers, None, extra)?;
        for p in packs {
            prior.layer(p);
        }
        for part in spec.split(',').filter(|p| !p.is_empty()) {
            let name = part.split('=').next().unwrap_or(part);
            let Some(index) = prior.names.iter().position(|n| n == name) else {
                return Err(DataError(format!("no layer \"{name}\" among {:?}", prior.names)));
            };
            // NaN and infinities would break the decoder's pruning
            let value = part.split_once('=').and_then(|(_, v)| v.trim().parse::<f32>().ok()).filter(|v| v.is_finite());
            prior.values.to_mut()[index] = value.ok_or_else(|| DataError(format!("bad prior \"{part}\"")))?;
        }
        Ok(prior)
    }

    pub fn count(&self) -> usize {
        self.names.len()
    }

    pub fn get(&self, layer: usize) -> f32 {
        self.values[layer]
    }

    #[inline]
    pub fn of(&self, word: i32) -> f32 {
        self.values[self.layer_of(word)]
    }

    fn layer_of(&self, word: i32) -> usize {
        let Some(extra) = self.extra else { return self.layers.layer(word) };
        // a user-chosen word scored as the model's word of its text takes that word's layer (a pack's too); else
        // a pack word is the pack's layer even if the dictionary has it, as the pack scores it then
        let model = extra.model_word(word);
        if model != word {
            return self.layers.layer(model);
        }
        let packed = extra.layer_of(word);
        if packed >= 0 { packed as usize } else { self.layers.layer(word) }
    }

    /// Added if new; at 0 unless [parse](Self::parse) names it.
    pub fn layer(&mut self, name: &str) -> usize {
        if let Some(at) = self.names.iter().position(|n| n == name) {
            return at;
        }
        self.names.to_mut().push(name.to_string());
        self.values.to_mut().push(0.0);
        self.names.len() - 1
    }

    /// [inner] with each word's layer added, held to 0 as a score must be.
    pub fn scorer<'s>(&'s self, inner: &'s dyn WordScorer) -> PriorScorer<'s> {
        PriorScorer { inner, prior: self }
    }
}

/// `name=value,...` of the non-zero layers, as [parse](LayerPrior::parse) takes it.
impl std::fmt::Display for LayerPrior<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut first = true;
        for (name, value) in self.names.iter().zip(self.values.iter()).filter(|(_, v)| **v != 0.0) {
            if !first {
                f.write_str(",")?;
            }
            first = false;
            write!(f, "{name}={value:?}")?;
        }
        Ok(())
    }
}

/// A scorer with [LayerPrior] added ([`LayerPrior::scorer`]).
pub struct PriorScorer<'s> {
    inner: &'s dyn WordScorer,
    prior: &'s LayerPrior<'s>,
}

impl WordScorer for PriorScorer<'_> {
    fn context(&self, prev2: i32, prev: i32) -> i64 {
        self.inner.context(prev2, prev)
    }

    fn trigrams(&self, context: i64) -> Trigrams {
        self.inner.trigrams(context)
    }

    fn score_after(&self, context: i64, trigrams: Trigrams, word: i32) -> f32 {
        java_min0(self.inner.score_after(context, trigrams, word) + self.prior.of(word))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Pack;

    impl PackLayers for Pack {
        fn layer_of(&self, word: i32) -> i32 {
            if word >= 100 { 2 } else { -1 }
        }

        fn model_word(&self, word: i32) -> i32 {
            if word == 200 { 7 } else { word }
        }
    }

    struct Flat;

    impl WordScorer for Flat {
        fn score_after(&self, _context: i64, _trigrams: Trigrams, _word: i32) -> f32 {
            -1.0
        }
    }

    #[test]
    fn packs_and_mapped_words_take_their_layers() {
        let layers = WordLayers::new(vec!["base".into(), "new".into()], None, 10).unwrap();
        let prior = LayerPrior::parse(&layers, "new=0.5,pack=-0.25", &["pack"], Some(&Pack)).unwrap();
        assert_eq!(prior.count(), 3);
        assert_eq!(prior.of(3), 0.0);
        assert_eq!(prior.of(150), -0.25);
        // scored as word 7, which no packed layer holds: base
        assert_eq!(prior.of(200), 0.0);
        let flat = Flat;
        assert_eq!(prior.scorer(&flat).score_after(0, Trigrams(0, 0), 150), -1.25);
        assert_eq!(prior.to_string(), "new=0.5,pack=-0.25");
    }

    #[test]
    fn the_app_lifts_the_new_word_lexicon_alone() {
        let layers = |names: &[&str]| WordLayers::new(names.iter().map(|n| n.to_string()).collect(), None, 10).unwrap();
        assert_eq!(LayerPrior::app(&layers(&["base", "new", "latin"])), Some(vec![0.0, NEW_WORDS, 0.0]));
        assert_eq!(LayerPrior::app(&layers(&["base"])), None);
    }

    #[test]
    fn refuses_unknown_layers_and_bad_values() {
        let layers = WordLayers::new(vec!["base".into()], None, 10).unwrap();
        assert!(LayerPrior::parse(&layers, "nope=1", &[], None).is_err());
        assert!(LayerPrior::parse(&layers, "base=NaN", &[], None).is_err());
        assert!(LayerPrior::parse(&layers, "base=x", &[], None).is_err());
        assert!(LayerPrior::new(&layers, Some(vec![0.0, 1.0]), None).is_err());
    }
}
