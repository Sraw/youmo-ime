//! 英文词库: Android's English word page (`EnglishWords`), for the platforms whose settings app reaches the learning
//! through the keyboard.

use crate::typist::{Removed, Typist, describe};
use std::collections::HashSet;
use youmo_engine_ffi::{RsUserWordKind, Utf16};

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

    /// 忘掉: counts, pairs and the never-corrected mark; undone by [Typist::undo_removal]. Where the disk refuses it
    /// nothing is forgotten, and there is no undo.
    pub fn forget_english_words(&self, texts: &[String]) -> Result<Removed, String> {
        let asked: HashSet<&String> = texts.iter().collect();
        let mut listed = self.english_words()?;
        listed.retain(|w| asked.contains(&w.text));
        let count = listed.len();
        let texts = listed.iter().map(|w| Utf16::from(w.text.as_str())).collect();
        let undo = match count {
            0 => None,
            _ => self.engine.forget_english_kept(&self.time(), texts).map_err(|e| describe(&e))?,
        };
        Ok(Removed { count, undo })
    }

    /// 恢复自动改: corrected again where it is a misspelling.
    pub fn restore_english_correction(&self, texts: &[String]) -> Result<(), String> {
        let texts = texts.iter().map(|t| Utf16::from(t.as_str())).collect();
        self.engine.restore_english_correction(self.time(), texts).map_err(|e| describe(&e))
    }
}

#[cfg(test)]
mod tests {
    use crate::tests::{NOW, ZONE, pack};
    use crate::typist::{TakenBack, Typist};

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

    // @Uat("WD-132")
    #[test]
    fn english_words_forgotten_are_put_back_by_an_engine_opened_since_with_what_was_added_meanwhile() {
        let p = pack("english-undo");
        let dir = youmo_pack::testing::scratch("english-undo-learning");
        let open = || Typist::open(&p, Some(&dir), ZONE, NOW).unwrap();
        let all = |t: &Typist| {
            let mut all = texts(t);
            all.sort();
            all
        };
        let mut t = open();
        ["youmo", "zork", "frob"].iter().for_each(|w| assert!(t.add_english_word(w).unwrap()));
        let before = all(&t);
        let gone = t.forget_english_words(&["zork", "youmo", "never"].map(String::from)).unwrap();
        assert_eq!(gone.count, 2, "one not listed is not counted");
        assert_eq!(all(&t).len(), 1);
        t.add_english_word("later").unwrap();
        t.close(0).unwrap();
        let t = open();
        let undo = gone.undo.unwrap();
        assert_eq!(t.undo_removal(&undo), Ok(TakenBack::Done));
        let mut both = before;
        both.push(("later".to_string(), true, true));
        both.sort();
        assert_eq!(all(&t), both);
        assert_eq!(t.undo_removal(&undo), Ok(TakenBack::Gone), "asked twice");
    }
}
