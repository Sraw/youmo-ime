//! 自定义短语 and 快速输入's own entries, listed, edited, and in and out of files.

use super::{Answered, Done, Fail, Here, Manager, Picked, fail, now_ms, text};
use crate::home::{PHRASES, put_out};
use serde_json::{Value as Json, json};
use std::path::Path;
use youmo_kept::phrases::{self, ImportedPhrases, QuickPhrase};
use youmo_typist::phrases::{MAX_PHRASES, PhraseImport, import_phrases};
use youmo_typist::typist::{PhraseLine, is_phrase_key, phrases_of, phrases_text};
use youmo_typist::word_files::MAX_TEXT;

// as far as one page goes; more are the file's all the same
const MOST: usize = 2_000;
const LONGEST: usize = 2_000;

fn row(p: &PhraseLine) -> Json {
    json!({"key": p.key, "order": p.order, "value": p.value})
}

fn line(j: &Json) -> Option<PhraseLine> {
    let order = i32::try_from(j["order"].as_i64()?).ok()?;
    Some(PhraseLine { key: j["key"].as_str()?.into(), order, value: j["value"].as_str()?.into() })
}

// None where `ask` has none, which removes; one that does not read is refused, not taken for none
fn part<T>(ask: &Json, name: &str, read: fn(&Json) -> Option<T>, wrong: &'static str) -> Result<Option<T>, Fail> {
    match &ask[name] {
        Json::Null => Ok(None),
        j => read(j).map(Some).ok_or_else(|| fail(wrong)),
    }
}

fn quick_row(e: &QuickPhrase) -> Json {
    json!({"key": e.key, "content": e.content, "note": e.note, "folder": e.folder, "variables": e.variables})
}

fn quick_line(j: &Json) -> Option<QuickPhrase> {
    let part = |name: &str| j[name].as_str().unwrap_or_default().to_owned();
    let content = j["content"].as_str()?.to_owned();
    let variables = j["variables"] == true;
    Some(QuickPhrase { key: part("key"), content, note: part("note"), folder: part("folder"), variables })
}

fn phrases_told(made: &PhraseImport) -> Json {
    json!({"added": made.added.len(), "over": made.over, "most": MAX_PHRASES})
}

fn quick_told(made: &ImportedPhrases) -> Json {
    json!({
        "added": made.added, "duplicates": made.duplicates, "too_long": made.too_long, "bad_key": made.bad_key,
        "keyless": made.keyless, "over": made.over_limit
    })
}

impl Manager {
    pub(super) fn phrases(&self, at: &Here) -> Done {
        let all = phrases_of(&at.home.text(PHRASES)?);
        Ok(json!({"total": all.len(), "rows": all.iter().take(MOST).map(row).collect::<Vec<_>>()}))
    }

    /// `new` in the place of `old`; either may be none.
    pub(super) fn phrases_put(&self, at: &mut Here, ask: &Json) -> Done {
        let (old, new) = (part(ask, "old", line, "asked")?, part(ask, "new", line, "phrases.value")?);
        let mut all = phrases_of(&at.home.text(PHRASES)?);
        let mut place = all.len();
        // as long as it was, one written elsewhere may still be turned off
        let longest = old.as_ref().map_or(LONGEST, |o: &PhraseLine| o.value.chars().count().max(LONGEST));
        if let Some(old) = old {
            place = all.iter().position(|p| *p == old).ok_or_else(|| fail("gone"))?;
            all.remove(place);
        }
        if let Some(new) = new {
            if !is_phrase_key(&new.key) {
                return Err(fail("phrases.key"));
            }
            if new.value.trim().is_empty() || new.value.chars().count() > longest || new.order == 0 {
                return Err(fail("phrases.value"));
            }
            if all.iter().any(|p| p.key == new.key && p.value == new.value) {
                return Err(fail("phrases.there"));
            }
            all.insert(place, new);
        }
        at.home.put_text(PHRASES, &phrases_text(&all))?;
        at.added()?;
        self.phrases(at)
    }

    /// How many of a file's phrases the list has not, for the user to see before they are put after it.
    pub(super) fn phrases_file(&mut self, at: &Here, ask: &Json) -> Answered {
        let all = match at.home.text(PHRASES) {
            Ok(text) => phrases_of(&text),
            Err(e) => return Answered::Now(Fail::from(e).json()),
        };
        self.picked(ask, Picked::Phrases, MAX_TEXT, move |bytes| Ok(phrases_told(&import_phrases(&all, bytes)?)))
    }

    pub(super) fn phrases_import(&mut self, at: &mut Here, ask: &Json) -> Done {
        let bytes = self.take_picked(ask, Picked::Phrases)?;
        let before = at.home.text(PHRASES)?;
        let mut all = phrases_of(&before);
        let made = import_phrases(&all, &bytes)?;
        let told = phrases_told(&made);
        all.extend(made.added);
        at.changed(PHRASES, &before, &phrases_text(&all))?;
        Ok(told)
    }

    pub(super) fn phrases_export(&self, at: &Here, ask: &Json) -> Done {
        put_out(Path::new(text(ask, "path")?), &phrases_text(&phrases_of(&at.home.text(PHRASES)?)))?;
        Ok(json!({}))
    }

    pub(super) fn quick(&self, at: &Here) -> Done {
        let list = at.home.phrases().list()?;
        let rows: Vec<Json> = list.entries.iter().take(MOST).map(quick_row).collect();
        let tables: Vec<Json> =
            phrases::BUILT_IN.iter().map(|t| json!({"name": t, "on": !list.off.iter().any(|o| o == t)})).collect();
        Ok(json!({"total": list.entries.len(), "rows": rows, "tables": tables}))
    }

    /// As [Manager::phrases_put].
    pub(super) fn quick_put(&self, at: &mut Here, ask: &Json) -> Done {
        let (old, new) = (part(ask, "old", quick_line, "asked")?, part(ask, "new", quick_line, "asked")?);
        match (old, new) {
            (old, Some(new)) => {
                if let Some(what) = phrases::wrong(&new) {
                    return Err(Fail::with("quick.wrong", json!({"what": what})));
                }
                if !at.home.phrases().put(old, new, now_ms().cast_signed())? {
                    return Err(fail("phrases.there"));
                }
            }
            (Some(old), None) => _ = at.home.phrases().remove(old)?,
            (None, None) => return Err(fail("asked")),
        }
        self.told(at)
    }

    pub(super) fn quick_table(&self, at: &mut Here, ask: &Json) -> Done {
        let name = text(ask, "name")?;
        if !phrases::BUILT_IN.contains(&name) {
            return Err(fail("asked"));
        }
        at.home.phrases().set_built_in(name, ask["on"] == true)?;
        self.told(at)
    }

    /// As [Manager::phrases_file].
    pub(super) fn quick_file(&mut self, at: &Here, ask: &Json) -> Answered {
        let phrases = at.home.phrases().clone();
        self.picked(ask, Picked::Quick, MAX_TEXT, move |bytes| Ok(quick_told(&phrases.would_import(bytes)?)))
    }

    pub(super) fn quick_import(&mut self, at: &mut Here, ask: &Json) -> Done {
        let bytes = self.take_picked(ask, Picked::Quick)?;
        let made = at.home.phrases().import(&bytes)?;
        self.told(at)?;
        Ok(quick_told(&made))
    }

    pub(super) fn quick_export(&self, at: &Here, ask: &Json) -> Done {
        put_out(Path::new(text(ask, "path")?), &at.home.phrases().export()?)?;
        Ok(json!({}))
    }

    fn told(&self, at: &mut Here) -> Done {
        if let Some(desk) = at.desk.as_ref() {
            // the times of use a key just changed first: what is told takes their place
            let _ = at.home.keep(desk.typist(), std::time::Instant::now());
            at.home.tell(desk.typist())?;
        }
        self.quick(at)
    }
}
