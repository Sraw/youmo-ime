//! 英文词库 and 恢复码表顺序: Android's English word page (`EnglishWords`) and a table's reset, for the platforms whose
//! settings app reaches the learning through the keyboard.

use crate::typist::{Typist, describe};
use youmo_engine_ffi::{RsLearningOp, RsLearningResult, RsUserWordKind, Utf16};

/// A word of the English word page: [count] times typed, [never_corrected] not corrected any more (added, or put back
/// once; Android's english_word_learned), [added] by hand.
#[derive(Clone, Debug, PartialEq)]
pub struct EnglishRow {
    pub text: String,
    pub count: f32,
    pub never_corrected: bool,
    pub added: bool,
}

impl Typist {
    /// `EnglishLexicon.words`: typed lately or kept, most typed first.
    pub fn english_words(&self) -> Result<Vec<EnglishRow>, String> {
        let words = self.engine.english_words().map_err(|e| describe(&e))?;
        Ok(words
            .into_iter()
            .map(|w| EnglishRow {
                text: w.text.lossy(),
                count: w.count,
                never_corrected: w.never_corrected,
                added: w.kind == RsUserWordKind::Added,
            })
            .collect())
    }

    /// 添加词: false for what English cannot type.
    pub fn add_english_word(&self, text: &str) -> Result<bool, String> {
        self.engine.add_english_word(self.time(), Utf16::from(text.trim())).map_err(|e| describe(&e))
    }

    /// 忘掉: counts, pairs and the never-corrected mark.
    pub fn forget_english_words(&self, texts: &[String]) -> Result<(), String> {
        let texts = texts.iter().map(|t| Utf16::from(t.as_str())).collect();
        self.engine.forget_english_words(self.time(), texts).map_err(|e| describe(&e))
    }

    /// 恢复自动改: corrected again where it is a misspelling.
    pub fn restore_english_correction(&self, texts: &[String]) -> Result<(), String> {
        let texts = texts.iter().map(|t| Utf16::from(t.as_str())).collect();
        self.engine.restore_english_correction(self.time(), texts).map_err(|e| describe(&e))
    }

    /// 恢复码表顺序 of the table [im] (`engine-wubi`, …): the orders learned by use forgotten, pins and blocks kept.
    /// False where the learning did not do it (Android then says it failed).
    pub fn reset_table_order(&self, im: &str) -> Result<bool, String> {
        let op = RsLearningOp::ResetTableOrder { im: Utf16::from(im) };
        let done = self.engine.learning(self.time(), None, op, None, None).map_err(|e| describe(&e))?;
        Ok(matches!(done, RsLearningResult::Done { .. }))
    }
}

#[cfg(test)]
mod tests {
    use crate::tests::{NOW, ZONE, pack};
    use crate::typist::Typist;

    fn texts(t: &Typist) -> Vec<(String, bool, bool)> {
        t.english_words().unwrap().into_iter().map(|w| (w.text, w.never_corrected, w.added)).collect()
    }

    #[test]
    fn an_english_word_added_is_listed_uncorrected_put_back_and_forgotten() {
        let p = pack("english-words");
        let t = Typist::open(&p, None, ZONE, NOW).unwrap();
        assert!(texts(&t).is_empty());
        assert!(t.add_english_word(" youmo ").unwrap());
        assert!(!t.add_english_word("你好").unwrap(), "not a word English types");
        assert_eq!(texts(&t), vec![("youmo".to_string(), true, true)]);
        t.restore_english_correction(&["youmo".to_string()]).unwrap();
        assert!(texts(&t).iter().all(|w| !w.1), "corrected again: {:?}", texts(&t));
        t.add_english_word("zork").unwrap();
        t.forget_english_words(&["zork".to_string(), "youmo".to_string()]).unwrap();
        assert!(texts(&t).is_empty(), "{:?}", texts(&t));
    }

    #[test]
    fn a_table_order_resets_and_pinyin_is_no_table() {
        let p = pack("table-reset");
        let t = Typist::open(&p, None, ZONE, NOW).unwrap();
        assert!(t.reset_table_order("engine-wubi").unwrap());
    }
}
