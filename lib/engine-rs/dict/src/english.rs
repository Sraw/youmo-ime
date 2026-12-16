// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! `english.data`: words as written, a trigram model, and the words sorted by [key] for lookup.

use crate::container::{Writer, packed};
use crate::ngram::Ngrams;
use crate::text::Result;
use youmo_engine::data::{DataFile, pinyin_sections as section};
use youmo_engine::english::{EnglishData, key, text::START};
use youmo_engine::text::u16s;

/// [model]'s words are the commonest first, as english-lm writes them: the decoder takes a lower id as commoner.
pub fn build(model: &Ngrams) -> Result<Vec<u8>> {
    let (unknown, start) = (model.known("<unk>")?, model.known(START)?);
    let mut out = Writer::new(DataFile::KIND_ENGLISH, EnglishData::VERSION);
    let meta = [("lm.vocabulary", model.size() as i32), ("lm.unknown", unknown), ("lm.start", start)];
    out.meta(section::META, &meta.map(|(k, v)| (k.to_string(), v.to_string())))?;
    out.strings(section::VOCAB_OFFSETS, section::VOCAB_CHARS, model.words.iter().map(String::as_str));
    model.write(&mut out)?;
    let mut order: Vec<(Vec<u16>, i32)> = (0..model.size() as i32)
        .filter(|&id| id != unknown && id != start)
        .map(|id| (key(&u16s(&model.words[id as usize])), id))
        .collect();
    order.sort_by(|a, b| a.0.cmp(&b.0).then(model.prob(b.1).total_cmp(&model.prob(a.1))).then(a.1.cmp(&b.1)));
    out.add(EnglishData::KEY_ORDER, packed(&order.iter().map(|o| o.1).collect::<Vec<_>>()));
    Ok(out.bytes())
}

#[cfg(test)]
mod tests {
    use super::*;
    use youmo_engine::data::NgramModel;
    use youmo_engine::english::EnglishDecoder;

    #[test]
    fn the_engine_reads_the_words_by_their_keys() {
        let mut m = Ngrams::default();
        for (w, p) in [("<unk>", -5.0), ("<s>", -99.0), ("don't", -2.0), ("I", -1.0), ("i", -3.0), ("apple", -4.0)] {
            m.unigram(w, p, 0.0).unwrap();
        }
        m.ngram(&["<s>", "I"], -0.5, 0.0).unwrap();
        let bytes = build(&m).unwrap();
        let data = EnglishData::open(&bytes, true).unwrap();
        let keyed: Vec<String> = (0..data.keyed()).map(|r| data.word(data.keyed_word(r))).collect();
        assert_eq!(keyed, ["apple", "don't", "I", "i"]);
        assert_eq!(build(&Ngrams::default()).unwrap_err().0, "\"<unk>\" is not a unigram");
    }

    /// ime-dict-tool counts the pages so (its EnglishContextTest): a spelling the data lacks is the word it was counted as.
    #[test]
    fn a_context_is_read_as_the_pages_were_counted() {
        let mut m = Ngrams::default();
        for (i, w) in "<unk> <s> can't don't the we'd well cant we'll wed".split(' ').enumerate() {
            m.unigram(w, -1.0 - i as f32 * 0.1, 0.0).unwrap();
        }
        let bytes = build(&m).unwrap();
        let data = EnglishData::open(&bytes, true).unwrap();
        let decoder = EnglishDecoder::plain(&data);
        let read = |typed: &str, start: &str| {
            let words = typed.split(' ').map(|w| {
                let before: Vec<String> = start.split_whitespace().chain([w]).map(Into::into).collect();
                data.word(NgramModel::prev_of(decoder.context(&before)))
            });
            words.collect::<Vec<_>>().join(" ")
        };
        assert_eq!(
            read("well WELL we'll WE'LL We'll wed WED we'd WE'D dont DONT don't THE The cant CANT", ""),
            "well well we'll we'll we'll wed wed we'd we'd don't don't don't the the cant can't"
        );
        assert_eq!(read("The Well We'll Dont Wed", "<s>"), "the well we'll don't wed");
    }
}
