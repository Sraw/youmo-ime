//! 常用词: the user's words and what each is to give first, listed, edited, moved, and in and out of files.

use super::{Answered, Done, Fail, Here, Manager, Picked, fail, text};
use crate::home::{COMMON_WORDS, put_out};
use serde_json::{Value as Json, json};
use std::path::Path;
use youmo_engine::phrase::CommonWords;
use youmo_engine::user::word_lists::picked_text;
use youmo_typist::common_words::{CommonWord, MAX_LINES, common_word, common_words_of, common_words_text, too_long};
use youmo_typist::word_files::MAX_TEXT;

fn row(w: &CommonWord) -> Json {
    json!({
        "text": w.text, "pinyin": w.pinyin, "replacements": w.replacements, "keys": w.keys, "full_only": w.full_only
    })
}

fn wrong(what: &str) -> Fail {
    Fail::with("common.wrong", json!({"what": what.to_lowercase()}))
}

fn listed(at: &Here) -> Result<Vec<CommonWord>, Fail> {
    common_words_of(&at.home.text(COMMON_WORDS)?).ok_or_else(|| fail("common.newer"))
}

fn written(at: &mut Here, list: &[CommonWord]) -> Done {
    let before = at.home.text(COMMON_WORDS)?;
    at.changed(COMMON_WORDS, &before, &common_words_text(list, &before)?)?;
    Ok(json!({"rows": list.iter().map(row).collect::<Vec<_>>()}))
}

impl Manager {
    pub(super) fn common(&self, at: &Here) -> Done {
        Ok(json!({"rows": listed(at)?.iter().map(row).collect::<Vec<_>>()}))
    }

    /// The dictionary's reading, for the user to check; null for none.
    pub(super) fn common_pinyin(&self, at: &Here, ask: &Json) -> Done {
        let typist = at.desk.as_ref().ok_or_else(|| fail("no_engine"))?.typist();
        Ok(json!({"pinyin": typist.pinyin_of(text(ask, "text")?)?}))
    }

    /// `new` in the place of the word `old`, or after them all; either may be none.
    pub(super) fn common_put(&self, at: &mut Here, ask: &Json) -> Done {
        let mut list = listed(at)?;
        let mut place = list.len();
        if let Some(old) = ask["old"].as_str() {
            place = list.iter().position(|w| w.text == old).ok_or_else(|| fail("gone"))?;
            list.remove(place);
        }
        if !ask["new"].is_null() {
            let new = &ask["new"];
            let word = text(new, "text")?.trim();
            let lines: Vec<String> = text(new, "replacements")?.lines().map(str::to_owned).collect();
            if word.is_empty() {
                return Err(wrong("no_text"));
            }
            let made = common_word(word, text(new, "pinyin")?, &lines).map_err(wrong)?;
            if list.iter().any(|w| w.text == made.text) {
                return Err(fail("common.listed"));
            }
            if list.len() >= CommonWords::MAX_WORDS {
                return Err(wrong("too_many"));
            }
            list.insert(place, made);
        }
        written(at, &list)
    }

    /// The word one place up or down: of those read alike the first in the list gives first.
    pub(super) fn common_move(&self, at: &mut Here, ask: &Json) -> Done {
        let mut list = listed(at)?;
        let word = text(ask, "text")?;
        let from = list.iter().position(|w| w.text == word).ok_or_else(|| fail("gone"))?;
        let to = if ask["up"] == true { from.checked_sub(1) } else { Some(from + 1).filter(|i| *i < list.len()) };
        list.swap(from, to.ok_or_else(|| fail("gone"))?);
        written(at, &list)
    }

    pub(super) fn common_clear(&self, at: &mut Here) -> Done {
        listed(at)?;
        written(at, &[])
    }

    pub(super) fn common_file(&mut self, ask: &Json) -> Answered {
        self.picked(ask, Picked::Common, MAX_TEXT, |_| Ok(json!({})))
    }

    /// What the file read would do to the list; done with `sure`, and else kept for that.
    pub(super) fn common_import(&mut self, at: &mut Here, ask: &Json) -> Done {
        let bytes = self.take_picked(ask, Picked::Common)?;
        let typist = at.desk.as_ref().ok_or_else(|| fail("no_engine"))?.typist();
        // before the import says it in Chinese
        if too_long(&picked_text(&bytes)?) {
            return Err(Fail::with("common.too_long", json!({"most": MAX_LINES})));
        }
        let made = typist.import_common_words(&listed(at)?, &bytes)?;
        if ask["sure"] == true {
            if made.added + made.updated > 0 {
                written(at, &made.list)?;
            }
        } else {
            self.keep_picked(Picked::Common, bytes);
        }
        let skipped: Vec<Json> = made
            .skipped
            .iter()
            .map(|(line, text, what)| json!({"line": line, "text": text, "what": what.to_lowercase()}))
            .collect();
        Ok(json!({
            "added": made.added, "updated": made.updated, "passed": made.passed, "skipped": skipped, "full": made.full
        }))
    }

    /// With the file's lines that did not read, so that another computer or phone loses none.
    pub(super) fn common_export(&self, at: &Here, ask: &Json) -> Done {
        let file = common_words_text(&listed(at)?, &at.home.text(COMMON_WORDS)?)?;
        put_out(Path::new(text(ask, "path")?), &file)?;
        Ok(json!({}))
    }
}
