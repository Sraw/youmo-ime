//! 基础词库: the dictionaries read beside the pack's own, listed, imported, turned on and off and deleted. One change at a
//! time, compiled on a thread of its own while typing goes on with what there was; the engine is told between keys.

use super::{Answered, Done, Fail, Here, Manager, What, answer, fail, open_file, text};
use crate::settings::Settings;
use serde_json::{Value as Json, json};
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::mpsc::sync_channel;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use youmo_engine::text::charset::Charset;
use youmo_engine::user::dictionary_format::{Detected, Order, Reading, Source, Weight};
use youmo_typist::base_dictionaries::{Base, Dictionaries, Missing, Refusal, dictionary_name, prepare_told};
use youmo_typist::import_work::ImportWork;
use youmo_typist::typist::Typist;

#[derive(Default)]
enum Now {
    #[default]
    Idle,
    /// The files are read for a page.
    Listed,
    /// They are changed and compiled; an import may be cancelled.
    Changed { work: Arc<ImportWork>, import: bool },
    /// Done, and the engine has what there was still.
    Told,
}

/// A file on its way to be asked about.
#[derive(Default)]
enum Read {
    #[default]
    None,
    Going(Arc<ImportWork>),
    /// What was found, or why not, till the page has it.
    Done(Json),
}

#[derive(Default)]
pub(super) struct Shelf {
    now: Now,
    read: Read,
    rows: Json,
    // what the last change asked for came to, till a page has it
    came: Option<Json>,
}

type Shared = Arc<Mutex<Shelf>>;

fn lock(shelf: &Shared) -> MutexGuard<'_, Shelf> {
    shelf.lock().unwrap_or_else(PoisonError::into_inner)
}

// Whatever becomes of the thread, the next change is not kept waiting.
struct Ends(Shared, bool);

impl Drop for Ends {
    fn drop(&mut self) {
        lock(&self.0).now = if self.1 { Now::Told } else { Now::Idle };
    }
}

enum Change {
    Import {
        file: PathBuf,
        name: String,
        words: i32,
    },
    Turn(String, bool),
    Delete(String),
    /// What a restore, another pack or an input method put on left to compile; `asked` for by a page, which tries again
    /// what failed.
    Owed {
        asked: bool,
    },
}

// `name`: the file's, or the one it was to be kept under
fn refused(r: Refusal, name: &str) -> Fail {
    let of_it = |why| Fail::with(why, json!({"name": name}));
    match r {
        Refusal::Format(reason) => Fail::with("bases.format", json!({"reason": reason.name()})),
        Refusal::OwnExport => fail("bases.own"),
        Refusal::Name => of_it("bases.name"),
        Refusal::Taken => fail("bases.taken"),
        Refusal::NoWords => of_it("bases.empty"),
        Refusal::Unmade(_) => fail("bases.unmade"),
        Refusal::Cancelled => fail("gone"),
        Refusal::Io(e) => e.into(),
    }
}

// An import undone but for its file, which would not go, is told in Chinese and by no system's error.
fn not_imported(r: Refusal, name: &str) -> Fail {
    match r {
        Refusal::Io(e) if e.kind() == ErrorKind::Other => Fail::with("bases.left", json!({"name": name})),
        r => refused(r, name),
    }
}

fn found(name: &str, d: &Detected) -> Json {
    let charset = match d.charset {
        Charset::Utf8 => None,
        Charset::Gb18030 => Some("GBK"),
        Charset::Utf16Le | Charset::Utf16Be => Some("UTF-16"),
    };
    let reading = match d.reading {
        Reading::Apostrophes => "apostrophes",
        Reading::Spaces => "spaces",
        Reading::RunTogether => "run_together",
        Reading::None => "no_pinyin",
    };
    let weight = match d.weight {
        Weight::Probability => "probability",
        Weight::Count => "count",
        Weight::Log => "log",
        Weight::None => "no_weight",
    };
    json!({
        "name": name, "rime": d.source == Source::Rime, "charset": charset,
        "pinyin_first": d.order == Some(Order::PinyinFirst), "reading": reading, "weight": weight, "words": d.words,
        "guessed": d.guessed, "text_only": d.text_only, "unguessed": d.unguessed, "unread": d.unread
    })
}

fn rows(all: &Dictionaries) -> Done {
    let missing = |m| match m {
        Missing::None => None,
        Missing::Unreadable => Some("unreadable"),
        Missing::Unconverted => Some("unconverted"),
    };
    let row = |d| {
        let youmo_typist::base_dictionaries::BaseDictionary { name, on, words, missing: m } = d;
        json!({"name": name, "on": on, "words": words, "missing": missing(m)})
    };
    Ok(all.list()?.into_iter().map(row).collect())
}

// What came of it, for a page, and whether the engine has anything new to read.
fn changed(all: &Dictionaries, base: Option<&Base>, work: &ImportWork, change: Change) -> (Option<Json>, bool) {
    let done = match change {
        Change::Import { file, name, words } => {
            let done = all.import_made(&file, &name, words, base, work);
            let _ = fs::remove_file(file);
            return match done {
                Ok(()) => (Some(json!({"imported": name, "words": words})), true),
                Err(Refusal::Cancelled) => (None, true),
                Err(r) => (Some(not_imported(r, &name).json()), true),
            };
        }
        Change::Owed { asked } => {
            let made = if all.owed(base, !asked).unwrap_or(false) { all.make(base).map(|_| true) } else { Ok(false) };
            let failed = made.as_ref().err().filter(|_| asked);
            return (failed.map(|_| fail("bases.not_updated").json()), made.unwrap_or(false));
        }
        Change::Turn(name, on) => all.turn(&name, on).map_err(|r| refused(r, &name)),
        Change::Delete(name) => all.delete(&name).map_err(Fail::from),
    };
    match done {
        Ok(true) => (all.make(base).err().map(|_| fail("bases.not_updated").json()), true),
        Ok(false) => (Some(fail("bases.not_changed").json()), true),
        Err(f) => (Some(f.json()), false),
    }
}

impl Manager {
    fn dictionaries(at: &Here) -> Dictionaries {
        let stored = at.home.stored().ok().and_then(|s| serde_json::to_vec(&s).ok());
        let on = stored.and_then(|b| Settings::read(&b).ok()).unwrap_or_default().methods;
        at.home.dictionaries().typing(on)
    }

    /// The dictionaries' files are read or written: none of what holds them is to be moved.
    pub fn compiling(&self) -> bool {
        matches!(lock(&self.shelf).now, Now::Changed { .. } | Now::Listed)
    }

    /// Whether [Manager::compile_owed] or [Manager::tell_bases] has something to do or to wait for.
    pub fn bases_wait(&self, methods: &[String]) -> bool {
        !matches!(lock(&self.shelf).now, Now::Idle) || !self.looked_at(methods)
    }

    fn looked_at(&self, methods: &[String]) -> bool {
        self.compiled_for.as_ref().is_some_and(|(opened, on)| *opened == self.opened && on == methods)
    }

    /// What another engine's opening (a restore, a new pack) or another input method (`methods`: those on) leaves to
    /// compile, begun; once for each.
    pub fn compile_owed(&mut self, at: &Here, methods: &[String]) {
        let ours = at.desk.as_ref().is_some_and(|d| d.typist().keeps());
        if !ours || self.looked_at(methods) || !matches!(lock(&self.shelf).now, Now::Idle) {
            return;
        }
        self.compiled_for = Some((self.opened, methods.to_vec()));
        self.begin(at, Change::Owed { asked: false });
    }

    /// A change that is done, told to the engine: true where there was one. Not amid a word.
    pub fn tell_bases(&mut self, at: &Here) -> Result<bool, String> {
        {
            let mut shelf = lock(&self.shelf);
            if !matches!(shelf.now, Now::Told) {
                return Ok(false);
            }
            shelf.now = Now::Idle;
        }
        at.added().map(|()| true)
    }

    fn begin(&self, at: &Here, change: Change) {
        let (all, pack, shelf) = (Self::dictionaries(at), at.home.opened().map(Path::to_owned), self.shelf.clone());
        let work = Arc::new(ImportWork::importing());
        let import = matches!(change, Change::Import { .. });
        // one done and not told yet is told with this one, whatever comes of it
        let before = std::mem::replace(&mut lock(&shelf).now, Now::Changed { work: work.clone(), import });
        let untold = matches!(before, Now::Told);
        let mut ends = Ends(shelf, untold);
        std::thread::spawn(move || {
            let base = pack.and_then(|p| Base::of_pack(&p).ok());
            let asked = !matches!(change, Change::Owed { asked: false });
            let (came, tell) = changed(&all, base.as_ref(), &work, change);
            // the pack is let go of before another may take its place
            drop(base);
            ends.1 |= tell;
            if asked {
                lock(&ends.0).came = came;
            }
        });
    }

    // Refused while another goes on, and where the files are another process's to change.
    fn asked_for(&self, at: &Here, change: Change) -> Done {
        if !at.desk.as_ref().ok_or_else(|| fail("no_engine"))?.typist().keeps() {
            return Err(fail("words.elsewhere"));
        }
        self.begin(at, change);
        Ok(json!({}))
    }

    /// The rows, or while a change goes on how far it is, and what the last one came to: that once.
    pub(super) fn bases(&self, at: &Here) -> Answered {
        let mut shelf = lock(&self.shelf);
        let working = match &shelf.now {
            Now::Idle => None,
            Now::Listed => Some(json!({})),
            Now::Told => Some(json!({"step": null})),
            Now::Changed { work, import: false } => Some(json!({"step": null, "percent": work.percent()})),
            Now::Changed { work, import: true } => Some(json!({
                "step": format!("{:?}", work.step()).to_lowercase(), "percent": work.percent(),
                "cancels": work.cancellable()
            })),
        };
        if let Some(working) = working {
            return Answered::Now(json!({"rows": shelf.rows, "working": working}));
        }
        shelf.now = Now::Listed;
        let ends = Ends(self.shelf.clone(), false);
        let all = Self::dictionaries(at);
        Answered::Later(Box::new(move || {
            let read = rows(&all);
            let mut shelf = lock(&ends.0);
            let said = answer(read.map(|rows| {
                shelf.rows = rows.clone();
                json!({"rows": rows, "came": shelf.came.take()})
            }));
            drop(shelf);
            drop(ends);
            said
        }))
    }

    /// What was left to compile tried again, where there is any.
    pub(super) fn bases_update(&self, at: &Here) -> Done {
        if Self::dictionaries(at).owed(at.home.base(), false)? {
            self.asked_for(at, Change::Owed { asked: true })
        } else {
            Ok(json!({}))
        }
    }

    /// A file read through for them, on a thread of its own ([Manager::bases_read]); what it is is for the user to say yes to.
    pub(super) fn bases_file(&mut self, at: &Here, ask: &Json) -> Answered {
        let file = || Ok((Path::new(text(ask, "path")?).to_owned(), self.passing(at, "base")?));
        let (path, out) = match file() {
            Ok(f) => f,
            Err(f) => return Answered::Now(Fail::json(f)),
        };
        let (all, pack) = (at.home.dictionaries(), at.home.opened().map(Path::to_owned));
        let work = Arc::new(ImportWork::default());
        let reading = work.clone();
        let (opens, opened) = sync_channel::<()>(0);
        let staged = self.stage(move || {
            let file = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
            let name = dictionary_name(&file).ok_or_else(|| refused(Refusal::Name, &file))?;
            // before it is read whole for nothing
            if all.has(&name) {
                return Err(fail("bases.taken"));
            }
            let mut from = open_file(&path)?;
            drop(opens);
            let base = pack.as_deref().and_then(|p| Base::of_pack(p).ok());
            // for a word without its pinyin; it learns nothing and keeps nothing
            let mut typist = pack.as_deref().and_then(|p| Typist::open(p, None, 0, Duration::ZERO).ok());
            let read = {
                let mut reads = typist.as_ref().map(|t| |word: &str| t.pinyin_of(word).ok().flatten());
                let guess = reads.as_mut().map(|g| g as &mut youmo_typist::base_dictionaries::Guess);
                prepare_told(&mut from, &file, &out, base.as_ref(), guess, &work)
            };
            if let Some(t) = &mut typist {
                let _ = t.close(0);
            }
            let read = read.map_err(|r| refused(r, &file)).inspect_err(|_| _ = fs::remove_file(&out))?;
            let said = found(&name, &read);
            Ok((What::Base { file: out, name, words: read.words }, said))
        });
        let Answered::Later(read) = staged else { return staged };
        lock(&self.shelf).read = Read::Going(reading.clone());
        let shelf = self.shelf.clone();
        // not on the caller's thread, which hears no 取消 till it has answered
        std::thread::spawn(move || {
            let said = read();
            let mut shelf = lock(&shelf);
            if matches!(&shelf.read, Read::Going(work) if Arc::ptr_eq(work, &reading)) {
                shelf.read = Read::Done(said);
            }
        });
        // macOS' settings program takes its copy of the file away once it is answered
        Answered::Later(Box::new(move || {
            let _ = opened.recv();
            json!({})
        }))
    }

    /// How far the reading of a file is, or what [Manager::bases_file] found: that once.
    pub(super) fn bases_read(&self) -> Done {
        let mut shelf = lock(&self.shelf);
        if let Read::Going(work) = &shelf.read {
            let step = format!("{:?}", work.step()).to_lowercase();
            return Ok(json!({"working": {"step": step, "percent": work.percent()}}));
        }
        match std::mem::take(&mut shelf.read) {
            Read::Done(said) => Ok(said),
            _ => Err(fail("gone")),
        }
    }

    /// The file being read is asked about no more.
    pub(super) fn stop_reading(&self) {
        if let Read::Going(work) = std::mem::take(&mut lock(&self.shelf).read) {
            work.cancel();
        }
    }

    pub(super) fn bases_import(&mut self, at: &Here, ask: &Json) -> Done {
        let What::Base { file, name, words } = self.take(ask)? else { return Err(fail("gone")) };
        self.asked_for(at, Change::Import { file, name, words })
    }

    pub(super) fn bases_turn(&self, at: &Here, ask: &Json) -> Done {
        self.asked_for(at, Change::Turn(named(ask)?, ask["on"] == true))
    }

    pub(super) fn bases_delete(&self, at: &Here, ask: &Json) -> Done {
        self.asked_for(at, Change::Delete(named(ask)?))
    }

    /// 取消 of an import under way.
    pub(super) fn bases_cancel(&self) -> Done {
        let cancelled = match &lock(&self.shelf).now {
            Now::Changed { work, import: true } => work.cancel(),
            _ => false,
        };
        if cancelled { Ok(json!({})) } else { Err(fail("gone")) }
    }
}

// a name the page listed, as an import gives one: never a path out of the folder
fn named(ask: &Json) -> Result<String, Fail> {
    let name = text(ask, "name")?;
    let ours = dictionary_name(&format!("{name}.txt")).as_deref() == Some(name);
    if ours { Ok(name.to_owned()) } else { Err(fail("gone")) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io;

    #[test]
    fn an_import_whose_file_would_not_go_has_a_name_and_a_disk_its_own_error() {
        let said = |e| not_imported(Refusal::Io(e), "mine").json();
        assert_eq!(said(io::Error::other("它还在")), json!({"error": "bases.left", "name": "mine"}));
        assert_eq!(said(io::Error::from(ErrorKind::PermissionDenied))["error"], "io");
    }
}
