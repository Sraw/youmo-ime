//! The user's words: listed, removed, added, cleared, in and out of files, and the copies the engine keeps.

use super::{Answered, Done, Fail, Here, Manager, What, fail, text};
use serde_json::{Value as Json, json};
use std::fs::File;
use std::path::Path;
use youmo_typist::typist::{ItemList, ItemRow, Typist, WordKind, WordPut, WordRow};
use youmo_typist::word_files::{ImportDone, MAX_WORDS, Prepared, Refusal, prepare};

// a page of a list, well within a frame
const MOST: usize = 200;
const UNKNOWN: i32 = i32::MIN;

// a row with what a search reads of it
type Row = (String, String, i64, Json);

enum List {
    Words(WordKind),
    Items(ItemList),
    English,
}

impl List {
    fn of(ask: &Json) -> Result<List, Fail> {
        let name = text(ask, "list")?;
        let words = WordKind::named(name).map(List::Words);
        let list = words.or_else(|| ItemList::named(name).map(List::Items));
        list.or_else(|| (name == "english").then_some(List::English))
            .ok_or_else(|| Fail::with("asked", json!({"what": name})))
    }

    fn rows(&self, t: &Typist) -> Result<Vec<Row>, String> {
        Ok(match self {
            List::Words(kind) => t.user_words(*kind)?.iter().map(word).collect(),
            List::Items(list) => t.list_items(*list)?.iter().map(item).collect(),
            List::English => t
                .english_words()?
                .iter()
                .map(|w| {
                    let row = json!({"text": w.text, "count": w.count, "kept": w.never_corrected, "added": w.added});
                    (w.text.clone(), String::new(), 0, row)
                })
                .collect(),
        })
    }
}

fn word(w: &WordRow) -> Row {
    let known = |n: i32| if n == UNKNOWN { Json::Null } else { json!(n) };
    let row = json!({
        "text": w.text, "pinyin": w.pinyin, "count": w.count, "last": known(w.last_used), "idle": known(w.idle),
        "table": w.table
    });
    (w.text.clone(), w.pinyin.clone(), w.order, row)
}

fn item(i: &ItemRow) -> Row {
    let row = json!({
        "text": i.text, "reading": i.reading, "prev": i.prev, "kind": i.kind, "keys": i.keys, "shown": i.shown,
        "form": i.form, "scheme": i.scheme, "old": i.old
    });
    (i.text.clone(), i.shown.clone(), 0, row)
}

// as Android's searchKey: don't as dont, pinyin however spaced
fn key(s: &str) -> String {
    s.trim().to_lowercase().chars().filter(|c| !c.is_whitespace() && *c != '\'').collect()
}

// those beginning with it first
fn found(rows: Vec<Row>, find: &str) -> Vec<Row> {
    if find.is_empty() {
        return rows;
    }
    let (mut first, mut within) = (Vec::new(), Vec::new());
    for row in rows {
        let (text, pinyin) = (key(&row.0), key(&row.1));
        if text.starts_with(find) || pinyin.starts_with(find) {
            first.push(row);
        } else if text.contains(find) || pinyin.contains(find) {
            within.push(row);
        }
    }
    first.append(&mut within);
    first
}

fn field(row: &Json, name: &str) -> String {
    row[name].as_str().unwrap_or_default().to_owned()
}

// The engine whose learning is the user's, read and written.
fn learning<'a>(at: &'a Here) -> Result<&'a Typist, Fail> {
    let typist = at.desk.as_ref().ok_or_else(|| fail("no_engine"))?.typist();
    if typist.keeps() { Ok(typist) } else { Err(fail("words.elsewhere")) }
}

// a list that did not read is not to be shown as empty
fn read<'a>(at: &'a Here) -> Result<&'a Typist, Fail> {
    let typist = learning(at)?;
    if typist.record_saved()? {
        return Ok(typist);
    }
    Err(fail(if typist.record_open()? { "words.unread" } else { "words.closed" }))
}

fn kept<T>(typist: &Typist, change: impl FnOnce(&Typist) -> Result<T, String>) -> Result<T, Fail> {
    typist.kept(change)?.ok_or_else(|| fail("words.unsaved"))
}

impl Manager {
    /// `from` and `count` of the rows of `list` that `find` is in; `recent`: the last learned first.
    pub(super) fn words(&self, at: &Here, ask: &Json) -> Done {
        let mut rows = List::of(ask)?.rows(read(at)?)?;
        let total = rows.len();
        if ask["recent"] == true {
            rows.sort_by_key(|r| std::cmp::Reverse(r.2));
        }
        let rows = found(rows, &key(ask["find"].as_str().unwrap_or_default()));
        let number = |name: &str| ask[name].as_u64().and_then(|n| usize::try_from(n).ok());
        let count = number("count").unwrap_or(MOST).min(MOST);
        let shown: Vec<Json> = rows.iter().skip(number("from").unwrap_or(0)).take(count).map(|r| r.3.clone()).collect();
        Ok(json!({"total": total, "found": rows.len(), "rows": shown}))
    }

    pub(super) fn word_counts(&self, at: &Here) -> Done {
        let t = read(at)?;
        let mut out = json!({});
        for name in ["added", "learned", "blocked", "pins", "no_predict", "demoted", "table_blocks", "english"] {
            out[name] = json!(List::of(&json!({"list": name}))?.rows(t)?.len());
        }
        Ok(out)
    }

    pub(super) fn words_remove(&self, at: &Here, ask: &Json) -> Done {
        let rows = ask["rows"].as_array().cloned().unwrap_or_default();
        let t = learning(at)?;
        let n = match List::of(ask)? {
            List::Words(kind) => {
                let row = |r: &Json| WordRow {
                    text: field(r, "text"),
                    pinyin: field(r, "pinyin"),
                    count: 0.0,
                    last_used: UNKNOWN,
                    idle: UNKNOWN,
                    order: 0,
                    table: field(r, "table"),
                };
                let rows: Vec<_> = rows.iter().map(row).collect();
                kept(t, |t| t.remove_words(kind, &rows))?.count
            }
            List::Items(list) => {
                let row = |r: &Json| ItemRow {
                    text: field(r, "text"),
                    reading: field(r, "reading"),
                    prev: field(r, "prev"),
                    kind: field(r, "kind"),
                    keys: field(r, "keys"),
                    ..ItemRow::default()
                };
                let rows: Vec<_> = rows.iter().map(row).collect();
                kept(t, |t| t.remove_items(list, &rows))?
            }
            List::English => {
                let texts: Vec<String> = rows.iter().map(|r| field(r, "text")).collect();
                kept(t, |t| t.forget_english_words(&texts))?.count
            }
        };
        Ok(json!({"removed": n}))
    }

    /// `block`: never to be shown; `english`: one of English's.
    pub(super) fn words_put(&self, at: &Here, ask: &Json) -> Done {
        let (word, t) = (text(ask, "text")?, learning(at)?);
        if ask["english"] == true {
            let put = kept(t, |t| t.add_english_word(word))?;
            return if put { Ok(json!({})) } else { Err(fail("words.not_english")) };
        }
        let pinyin = ask["pinyin"].as_str().unwrap_or_default();
        match kept(t, |t| t.put_word(word, pinyin, ask["block"] == true))? {
            WordPut::Put(pinyin) => Ok(json!({"pinyin": pinyin})),
            WordPut::Unknown => Err(fail("words.no_reading")),
            WordPut::Invalid => Err(fail("words.wrong_reading")),
        }
    }

    // 恢复自动改
    pub(super) fn words_correct(&self, at: &Here, ask: &Json) -> Done {
        let word = text(ask, "text")?.to_owned();
        kept(learning(at)?, |t| t.restore_english_correction(&[word]))?;
        Ok(json!({}))
    }

    /// What was learned; `all`: back to as installed; `recent`: a span of [Typist::clear_recent].
    pub(super) fn words_clear(&mut self, at: &mut Here, ask: &Json) -> Done {
        if let Some(desk) = at.desk.as_mut() {
            desk.forget_typed();
        }
        let t = learning(at)?;
        let done = match ask["recent"].as_str() {
            Some(span) => t.clear_recent(span)?.is_some(),
            // the lists rewritten too
            None if ask["all"] == true => kept(t, |t| t.clear_learned(true))?,
            None => t.clear_learned(false)?,
        };
        if !done {
            return Err(fail("words.closed"));
        }
        // no undo of a restore is to bring back what was cleared
        Ok(json!({"undo_dropped": youmo_backup::drop_undo(&self.roots(at)?).is_ok()}))
    }

    pub(super) fn words_file(&mut self, at: &Here, ask: &Json) -> Answered {
        let file = || Ok((Path::new(text(ask, "path")?).to_owned(), self.passing(at, "words")?));
        let (path, out) = match file() {
            Ok(f) => f,
            Err(f) => return Answered::Now(Fail::json(f)),
        };
        self.stage(move || {
            let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
            let read = prepare(&mut File::open(&path)?, &name, &out).map_err(refused)?;
            let (words, said) = match read {
                Prepared::Backup { made } => (None, json!({"name": name, "made": made.map(|m| m.0)})),
                Prepared::Words { words, .. } => (Some(words), json!({"name": name, "words": words})),
            };
            Ok((What::Words { file: out, name, words }, said))
        })
    }

    pub(super) fn words_import(&mut self, at: &Here, ask: &Json) -> Done {
        learning(at)?;
        let What::Words { file, name, words } = self.take(ask)? else { return Err(fail("gone")) };
        let done = learning(at)?.import_within(&file, &name, words, MAX_WORDS);
        let _ = std::fs::remove_file(&file);
        let (done, dropped) = done?;
        imported(done, dropped)
    }

    /// The whole library as a learning backup.
    pub(super) fn words_export(&self, at: &Here, ask: &Json) -> Done {
        let done = read(at)?.export_words(Path::new(text(ask, "path")?))?;
        Ok(json!({"empty": done.empty}))
    }

    pub(super) fn imports(&self, at: &Here) -> Done {
        let rows = read(at)?.import_batches()?;
        let rows: Vec<Json> =
            rows.iter().map(|b| json!({"id": b.id, "file": b.file, "day": b.day, "left": b.left})).collect();
        Ok(json!({"rows": rows}))
    }

    pub(super) fn imports_drop(&self, at: &Here, ask: &Json) -> Done {
        let t = learning(at)?;
        let batch = t
            .import_batches()?
            .into_iter()
            .find(|b| ask["id"] == json!(b.id) && ask["file"] == json!(b.file) && ask["day"] == json!(b.day));
        let Some(batch) = batch else { return Err(fail("gone")) };
        Ok(json!({"removed": kept(t, |t| t.drop_import(&batch))?}))
    }

    /// 学习备份.
    pub(super) fn copies(&self, at: &Here) -> Done {
        let (rows, revert) = learning(at)?.kept_backups()?;
        let rows: Vec<Json> =
            rows.iter().map(|b| json!({"name": b.name, "time": b.time, "day": b.day, "own": b.own})).collect();
        Ok(json!({"rows": rows, "revert": revert}))
    }

    pub(super) fn copies_restore(&self, at: &Here, ask: &Json) -> Done {
        let (done, dropped) = learning(at)?.restore_kept(text(ask, "name")?, MAX_WORDS)?;
        imported(done, dropped)
    }

    pub(super) fn copies_remove(&self, at: &Here, ask: &Json) -> Done {
        learning(at)?.delete_backup(text(ask, "name")?)?;
        Ok(json!({}))
    }

    pub(super) fn copies_revert(&self, at: &Here) -> Done {
        imported(learning(at)?.revert_restore()?, 0)
    }
}

fn imported(done: ImportDone, dropped: u64) -> Done {
    match done {
        ImportDone::Words { imported, added, blocked, unread } => {
            Ok(json!({"imported": imported, "added": added, "blocked": blocked, "unread": unread}))
        }
        ImportDone::Restored => Ok(json!({"restored": true, "dropped": dropped})),
        ImportDone::Unsaved => Err(fail("words.unsaved")),
        ImportDone::Undropped => Err(fail("words.undropped")),
        ImportDone::Full => Err(Fail::with("words.full", json!({"most": MAX_WORDS}))),
        ImportDone::Gone => Err(fail("gone")),
    }
}

fn refused(r: Refusal) -> Fail {
    match r {
        Refusal::Backup => fail("words.not_a_backup"),
        Refusal::Words => fail("words.too_many"),
        Refusal::Format(reason) => Fail::with("words.format", json!({"reason": reason.name()})),
        Refusal::Cancelled => fail("gone"),
        Refusal::Io(e) => e.into(),
    }
}
