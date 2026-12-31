//! What a settings program asks of the engine's process, which alone writes the user's data: one JSON object a request,
//! `{"do": …}`, and one an answer. What went wrong is `{"error": <name>, …}`, its words the program's own. Nothing here
//! tells of what is typed or where.

mod auxiliary;
mod backup;
mod bases;
mod common;
mod dress;
mod phrases;
mod rare;
pub(crate) mod voice_pack;
mod words;

use crate::home::{Home, Seen};
use crate::settings::{self, METHODS, Settings};
use crate::system::Computer;
use crate::{Desk, Shortcuts, name, packs};
use serde_json::{Map, Value as Json, json};
use std::fs;
use std::hash::{BuildHasher, RandomState};
use std::io::{self, Read};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use youmo_backup::{Pending, Roots, Token};
use youmo_engine::runtime::im;
use youmo_engine::stroke::aux_code::AuxImported;
use youmo_engine::user::word_lists::NOT_TEXT;
use youmo_pack::built::FUN;
use youmo_pack::manifest::PackKind;
use youmo_pack::shelf::{Checker, Refusal, Status};
use youmo_settings::schema::{Kind, SettingDef, Value, backup_json};
use youmo_typist::typist::Typist;

/// For the learning, which an engine just told to end may still have.
pub const LEARNING_WAIT: Duration = Duration::from_secs(3);

// files made for a moment, gone at the next start
const PASSING: &str = "import";
// beside what is written, as a disk full to the last byte lets nothing be kept
const ROOM_MARGIN: u64 = 64 << 20;

// what reads, moves or changes the dictionaries' files, or puts another pack in the place of the one they are compiled
// with: not while they are compiled
const BASES: [&str; 13] = [
    "bases.update",
    "bases.file",
    "bases.import",
    "bases.turn",
    "bases.delete",
    "pack.use",
    "pack.shared",
    "open",
    "backup.export",
    "backup.restore",
    "backup.undo",
    "backup.go_on",
    "backup.abandon",
];

/// What the program that has the engine tells of itself.
#[derive(Clone)]
pub struct About {
    /// A version as the packs and themes ask for one.
    pub version: String,
    pub notes: bool,
    pub which: Shortcuts,
    /// It can listen to a talk.
    pub voice: bool,
    /// With the enhanced pack too.
    pub enhanced: bool,
    /// The bytes left for `path`'s files; none where it cannot be told.
    pub free: fn(&Path) -> Option<u64>,
}

/// The engine asked about, and what it keeps.
pub struct Here<'a> {
    pub home: &'a mut Home,
    /// None where there is no pack to open, or none that opens.
    pub desk: &'a mut Option<Desk>,
    pub offset_ms: i32,
}

impl Here<'_> {
    // the user's texts as they are now, told to the engine there is
    fn added(&self) -> Result<(), String> {
        self.desk.as_ref().map_or(Ok(()), |desk| self.home.add(desk.typist()))
    }

    // a text of the user's written and told; as it was `before` again where the engine does not take it
    fn changed(&self, name: &str, before: &str, after: &str) -> Result<(), Fail> {
        self.home.put_text(name, after)?;
        self.added().inspect_err(|_| {
            let _ = self.home.put_text(name, before);
            let _ = self.added();
        })?;
        Ok(())
    }
}

/// An answer, or the work that gives it without the engine: for a thread where it may take long.
pub enum Answered {
    Now(Json),
    Later(Box<dyn FnOnce() -> Json + Send>),
}

/// Why something was not done; nothing was changed but where its name says so.
#[derive(Debug)]
pub struct Fail {
    name: &'static str,
    more: Json,
}

type Done = Result<Json, Fail>;

fn fail(name: &'static str) -> Fail {
    Fail { name, more: json!({}) }
}

impl Fail {
    fn with(name: &'static str, more: Json) -> Fail {
        Fail { name, more }
    }

    fn json(self) -> Json {
        let mut out = json!({"error": self.name});
        if let (Some(out), Json::Object(more)) = (out.as_object_mut(), self.more) {
            out.extend(more);
        }
        out
    }
}

impl From<io::Error> for Fail {
    fn from(e: io::Error) -> Fail {
        if youmo_backup::full(&e) {
            fail("no_room")
        } else if e.to_string() == NOT_TEXT {
            fail("not_text")
        } else {
            Fail::with("io", json!({"why": e.to_string(), "kind": format!("{:?}", e.kind())}))
        }
    }
}

// what an engine failed at
impl From<String> for Fail {
    fn from(why: String) -> Fail {
        // a sentence, not a reason: it has a name
        if why == NOT_TEXT { fail("not_text") } else { Fail::with("failed", json!({"why": why})) }
    }
}

/// The user's file opened. One picked may be a pipe, which would hold whoever reads it until somebody writes; nothing
/// else on the management door is answered meanwhile.
fn open_file(path: &Path) -> Result<fs::File, Fail> {
    is_file(path)?;
    Ok(fs::File::open(path)?)
}

/// [open_file]'s question, for what opens the file itself: one that is not there is its to tell of.
fn is_file(path: &Path) -> Result<(), Fail> {
    match fs::metadata(path) {
        Ok(is) if !is.is_file() => Err(fail("not_a_file")),
        _ => Ok(()),
    }
}

fn answer(done: Done) -> Json {
    done.unwrap_or_else(Fail::json)
}

// what a file read whole is for
#[derive(Clone, Copy, PartialEq)]
enum Picked {
    Common,
    Phrases,
    Quick,
}

// read and checked, shown to the user, and not done yet
enum What {
    Read(Picked, Vec<u8>),
    /// a table written out, and what was read of it
    Codes(PathBuf, AuxImported),
    /// and whether it is there by this reading alone
    Pack(PathBuf, bool),
    /// a voice pack, open: macOS's settings program deletes its copy as soon as this is answered. None once put in
    Voice(Option<fs::File>),
    Words {
        file: PathBuf,
        name: String,
        words: Option<usize>,
    },
    /// a dictionary's lines, and how many words
    Base {
        file: PathBuf,
        name: String,
        words: i32,
    },
    Theme(Box<youmo_themes::Opened>, PathBuf),
    Backup {
        roots: Box<Roots>,
        owner: Token,
    },
}

impl What {
    fn give_up(self) {
        match self {
            What::Pack(path, true) => _ = fs::remove_file(path),
            What::Pack(..) | What::Read(..) | What::Voice(_) => {}
            What::Codes(file, _) | What::Words { file, .. } | What::Base { file, .. } => _ = fs::remove_file(file),
            What::Theme(opened, themes) => youmo_themes::give_up(&themes, &opened.dir),
            What::Backup { roots, owner } => youmo_backup::discard(&roots, &owner),
        }
    }
}

#[derive(Default)]
struct Stage {
    // of the last file read: an older one's is let go
    number: u64,
    // a thread reads one
    busy: bool,
    what: Option<What>,
}

pub struct Manager {
    about: About,
    // this process, as the backups' files tell one from another
    launch: Token,
    stage: Arc<Mutex<Stage>>,
    // a restore begun and not done
    pending: Option<Pending>,
    opened: u32,
    // the rare characters' file before the last step and after it
    rare_step: Option<(String, String)>,
    // the auxiliary table's file as it was counted, and its characters
    aux_count: Arc<Mutex<(Seen, usize)>>,
    shelf: Arc<Mutex<bases::Shelf>>,
    // the engine and the input methods what was owed was last looked for
    compiled_for: Option<(u32, Vec<String>)>,
}

fn random() -> Token {
    Token::new(&format!("{:016x}", RandomState::new().hash_one(()))).expect("hex digits")
}

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

fn text<'a>(ask: &'a Json, key: &str) -> Result<&'a str, Fail> {
    ask[key].as_str().ok_or_else(|| Fail::with("asked", json!({"what": key})))
}

impl Manager {
    pub fn new(about: About) -> Manager {
        Manager {
            about,
            launch: random(),
            stage: Arc::default(),
            pending: None,
            opened: 0,
            rare_step: None,
            aux_count: Arc::default(),
            shelf: Arc::default(),
            compiled_for: None,
        }
    }

    /// The engine's first opening: a restore a process before began is gone on with, and then the pack in use or one put
    /// in opened. Err: there is none that opens, and `at` has no engine.
    pub fn start(&mut self, at: &mut Here) -> Result<(), String> {
        let _ = fs::remove_dir_all(at.home.root().join(PASSING));
        let _ = youmo_themes::sweep(&at.home.root().join("themes"));
        self.go_on(at.home);
        let typist = at.home.start(at.offset_ms, LEARNING_WAIT)?;
        self.has(at, typist)?;
        self.revert(at);
        Ok(())
    }

    // Puts `typist` in, where there was no engine.
    fn has(&mut self, at: &mut Here, typist: Typist) -> Result<(), String> {
        let About { version, notes, which, .. } = &self.about;
        let mut desk = Desk::new(typist, version, *notes, *which)?;
        // fcitx5's menu of a candidate, and IBus has none
        if at.home.computer() == Computer::Linux {
            desk.menus_alone();
        }
        *at.desk = Some(desk);
        self.opened += 1;
        Ok(())
    }

    /// The engine opened again over `pack`, or the one in use, `between` done while none has the learning. Err: none
    /// opened, and a desk there has no engine until this goes well. Not while [Manager::busy].
    pub fn again(
        &mut self,
        at: &mut Here,
        pack: Option<&Path>,
        between: impl FnOnce(&mut Manager, &mut Home),
    ) -> Result<(), String> {
        self.again_after(at, pack, |m, home| {
            m.go_on(home);
            between(m, home);
        })
    }

    // As [Manager::again], a restore begun gone on with only where `between` does.
    fn again_after(
        &mut self,
        at: &mut Here,
        pack: Option<&Path>,
        between: impl FnOnce(&mut Manager, &mut Home),
    ) -> Result<(), String> {
        let Here { home, desk, offset_ms } = at;
        let offset_ms = *offset_ms;
        home.waits = match &self.staged().what {
            Some(What::Pack(pack, _)) => Some(pack.clone()),
            _ => None,
        };
        let open = |m: &mut Manager, home: &mut Home| {
            between(m, home);
            match pack {
                Some(pack) => home.open(pack, offset_ms, LEARNING_WAIT),
                None => home.start(offset_ms, LEARNING_WAIT),
            }
        };
        if let Some(there) = desk.as_mut() {
            there.reopen(|| open(self, home))?;
            self.opened += 1;
        } else {
            let typist = open(self, home)?;
            self.has(at, typist)?;
        }
        self.revert(at);
        Ok(())
    }

    /// How many engines were opened so far. Each is told the settings by who has the desk.
    pub fn opened(&self) -> u32 {
        self.opened
    }

    /// A file put in is being read: what is in the folders is not to be tidied.
    pub fn busy(&self) -> bool {
        self.staged().busy
    }

    /// The program that asked is gone, and what it was shown is not to be done.
    pub fn left(&mut self) {
        self.let_go();
    }

    /// What `ask` asks. A changed setting is in [Home::settings], for who has the engine to set.
    pub fn hear(&mut self, at: &mut Here, ask: &Json) -> Answered {
        let Some(what) = ask["do"].as_str() else { return Answered::Now(fail("asked").json()) };
        if self.compiling() && BASES.contains(&what) {
            return Answered::Now(fail("bases.busy").json());
        }
        let done = match what {
            // it reads the user's file, and for long
            "pack.file" => return self.pack_file(at, ask),
            "pack.voice" => return self.voice_use(at, ask),
            "words.file" => return self.words_file(at, ask),
            "theme.file" => return self.theme_file(at, ask),
            "backup.file" => return self.backup_file(at, ask),
            "backup.export" => return self.export(at, ask),
            "common.file" => return self.common_file(ask),
            "phrases.file" => return self.phrases_file(at, ask),
            "quick.file" => return self.quick_file(at, ask),
            "aux.file" => return self.aux_file(at, ask),
            "aux" => return self.aux(at),
            "bases" => return self.bases(at),
            "bases.file" => return self.bases_file(at, ask),
            "cancel" => {
                self.let_go();
                Ok(json!({}))
            }
            "state" => Ok(self.state(at)),
            "open" => self.open(at),
            "pack.use" => self.pack_use(at, ask),
            "pack.shared" => self.pack_shared(at),
            "settings" => Ok(self.settings(at)),
            "settings.set" => self.set(at, ask),
            "settings.put_by" => at.home.put_by().map(|name| json!({"name": name})).map_err(Fail::from),
            "words" => self.words(at, ask),
            "words.counts" => self.word_counts(at),
            "words.remove" => self.words_remove(at, ask),
            "words.typed" => Ok(json!({"text": at.desk.as_mut().map(|d| d.take_to_add()).unwrap_or_default()})),
            "words.put" => self.words_put(at, ask),
            "words.correct" => self.words_correct(at, ask),
            "words.clear" => self.words_clear(at, ask),
            "words.import" => self.words_import(at, ask),
            "words.export" => self.words_export(at, ask),
            "imports" => self.imports(at),
            "imports.drop" => self.imports_drop(at, ask),
            "copies" => self.copies(at),
            "copies.restore" => self.copies_restore(at, ask),
            "copies.remove" => self.copies_remove(at, ask),
            "copies.revert" => self.copies_revert(at),
            "phrases" => self.phrases(at),
            "phrases.put" => self.phrases_put(at, ask),
            "phrases.import" => self.phrases_import(at, ask),
            "phrases.export" => self.phrases_export(at, ask),
            "quick" => self.quick(at),
            "quick.put" => self.quick_put(at, ask),
            "quick.table" => self.quick_table(at, ask),
            "quick.import" => self.quick_import(at, ask),
            "quick.export" => self.quick_export(at, ask),
            "common" => self.common(at),
            "common.pinyin" => self.common_pinyin(at, ask),
            "common.put" => self.common_put(at, ask),
            "common.move" => self.common_move(at, ask),
            "common.clear" => self.common_clear(at),
            "common.import" => self.common_import(at, ask),
            "common.export" => self.common_export(at, ask),
            "bases.read" => self.bases_read(),
            "bases.update" => self.bases_update(at),
            "bases.import" => self.bases_import(at, ask),
            "bases.turn" => self.bases_turn(at, ask),
            "bases.delete" => self.bases_delete(at, ask),
            "bases.cancel" => self.bases_cancel(),
            "rare" => self.rare(at),
            "rare.group" => self.rare_group(at, ask),
            "rare.search" => self.rare_search(at, ask),
            "rare.set" => self.rare_set(at, ask),
            "aux.import" => self.aux_import(at, ask),
            "themes" => self.themes(at),
            "theme.import" => self.theme_import(at, ask),
            "theme.remove" => self.theme_remove(at, ask),
            "backup.restore" => self.restore(at, ask),
            "backup.undo" => self.undo(at),
            "backup.go_on" => self.go_on_asked(at),
            "backup.abandon" => self.abandon(at),
            "backup.drop_kept" => self.drop_kept(at),
            other => Err(Fail::with("asked", json!({"what": other}))),
        };
        Answered::Now(answer(done))
    }

    fn staged(&self) -> MutexGuard<'_, Stage> {
        self.stage.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn let_go(&mut self) {
        self.stop_reading();
        let what = {
            let mut stage = self.staged();
            stage.number += 1;
            stage.what.take()
        };
        if let Some(w) = what {
            w.give_up();
        }
    }

    // Reads a file on the caller's thread, and what came of it kept for the token in its answer. One at a time.
    fn stage(&mut self, read: impl FnOnce() -> Result<(What, Json), Fail> + Send + 'static) -> Answered {
        if self.busy() {
            return Answered::Now(fail("busy").json());
        }
        self.let_go();
        let number = {
            let mut stage = self.staged();
            stage.busy = true;
            stage.number
        };
        let stage = self.stage.clone();
        Answered::Later(Box::new(move || {
            let done = catch_unwind(AssertUnwindSafe(read)).unwrap_or_else(|_| Err(fail("failed")));
            let mut stage = stage.lock().unwrap_or_else(PoisonError::into_inner);
            stage.busy = false;
            match done {
                Ok((what, mut said)) if stage.number == number => {
                    stage.what = Some(what);
                    said["token"] = json!(number);
                    said
                }
                Ok((what, _)) => {
                    what.give_up();
                    fail("gone").json()
                }
                Err(f) => f.json(),
            }
        }))
    }

    // What was shown under the request's token, to be done now.
    fn take(&mut self, ask: &Json) -> Result<What, Fail> {
        let mut stage = self.staged();
        if ask["token"].as_u64() != Some(stage.number) {
            return Err(fail("gone"));
        }
        stage.what.take().ok_or_else(|| fail("gone"))
    }

    // The file at `ask`'s path read whole, `most` bytes at most, for what goes on with it under its token. `told`: what
    // is said of it, on the caller's thread too.
    fn picked(
        &mut self,
        ask: &Json,
        what: Picked,
        most: usize,
        told: impl FnOnce(&[u8]) -> Done + Send + 'static,
    ) -> Answered {
        let path = match text(ask, "path") {
            Ok(p) => PathBuf::from(p),
            Err(f) => return Answered::Now(f.json()),
        };
        self.stage(move || {
            let mut bytes = Vec::new();
            open_file(&path)?.take(most as u64 + 1).read_to_end(&mut bytes)?;
            if bytes.len() > most {
                return Err(fail("too_large"));
            }
            let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
            let mut said = told(&bytes)?;
            said["name"] = json!(name);
            Ok((What::Read(what, bytes), said))
        })
    }

    fn take_picked(&mut self, ask: &Json, what: Picked) -> Result<Vec<u8>, Fail> {
        match self.take(ask)? {
            What::Read(read, bytes) if read == what => Ok(bytes),
            other => {
                other.give_up();
                Err(fail("gone"))
            }
        }
    }

    // under the token it was taken by
    fn keep_picked(&mut self, what: Picked, bytes: Vec<u8>) {
        self.staged().what = Some(What::Read(what, bytes));
    }

    // a file's name there, as made for a moment
    fn passing(&self, at: &Here, name: &str) -> Result<PathBuf, Fail> {
        let dir = at.home.root().join(PASSING);
        fs::create_dir_all(&dir)?;
        Ok(dir.join(name))
    }

    fn state(&self, at: &mut Here) -> Json {
        let (status, shared) = at.home.status(at.desk.is_some());
        let mut pack = match status {
            Status::Missing => json!({"is": "missing"}),
            Status::Ready(m) => json!({"is": "ready", "version": m.version, "bytes": m.size()}),
            Status::NeedsUpdate(m) => json!({"is": "old", "version": m.version}),
            Status::NeedsNewerApp(m) => json!({"is": "new", "version": m.version}),
            Status::Damaged(m) => json!({"is": "damaged", "version": m.version}),
        };
        // the other of the two: the user's own not used, or the shared one that could be
        let other = if shared {
            packs::status(at.home.checker(), &at.home.packs())
        } else {
            let usable = at.home.shared.as_deref().filter(|s| at.home.usable().iter().any(|p| p == s));
            usable.map_or(Status::Missing, |p| packs::status_of(at.home.checker(), p))
        };
        pack["shared"] = shared.into();
        pack["other"] = other.manifest().map(|m| json!({"version": m.version, "bytes": m.size()})).into();
        let voice = self.about.voice.then(|| voice_pack::state(at.home.checker(), &at.home.packs()));
        json!({
            "version": self.about.version,
            "pack": pack,
            "voice_pack": voice,
            "open": at.desk.is_some(),
            "keeps": at.desk.as_ref().is_some_and(|d| d.typist().keeps()),
            "kept_aside": at.desk.as_mut().is_some_and(Desk::kept_aside),
            "voice": self.about.voice,
            "settings_read": at.home.stored().is_ok(),
            "busy": self.busy(),
            "restore": self.restores(at),
        })
    }

    fn open(&mut self, at: &mut Here) -> Done {
        if at.desk.is_none() && !self.busy() {
            self.again(at, None, |_, _| {}).map_err(|why| Fail::with("not_opened", json!({"why": why})))?;
        }
        Ok(json!({}))
    }

    fn settings(&self, at: &Here) -> Json {
        let (stored, read) = at.home.stored().map_or_else(|_| (Map::new(), false), |s| (s, true));
        let mut defs = Map::new();
        for d in settings::here(at.home.computer()) {
            let set = stored.get(d.key).and_then(settings::value).and_then(|v| d.kind.accept(&v));
            let set = set.map(|v| if let Value::Text(t) = v { Value::Text(settings::here_as(d.key, t)) } else { v });
            let is = set.as_ref().or(d.default.as_ref()).map_or(Json::Null, json_of);
            let mut def = kind(&d);
            def["is"] = if d.key == settings::FONT_SIZE && set.is_none() { Json::Null } else { is };
            defs.insert(d.key.to_owned(), def);
        }
        let now = serde_json::to_vec(&stored).ok().and_then(|b| Settings::read(&b).ok()).unwrap_or_default();
        let all = at.desk.as_ref().map_or_else(known, Desk::all_methods);
        let all: Vec<Json> = all.iter().map(|m| json!({"id": m, "name": name(m)})).collect();
        json!({"settings": defs, "methods": {"on": now.methods, "all": all}, "read": read, "broken": at.home.broken()})
    }

    // `values` by their keys, null for the default; `methods`: the enabled ones in order
    fn set(&mut self, at: &mut Here, ask: &Json) -> Done {
        let mut stored = at.home.stored().map_err(|why| Fail::with("settings.unread", json!({"why": why})))?;
        // where the start could not: what is set now is the user's
        settings::take_back_hints(&mut stored);
        let defs: Vec<SettingDef> = settings::here(at.home.computer()).collect();
        for (key, v) in ask["values"].as_object().into_iter().flatten() {
            let wrong = || Fail::with("settings.value", json!({"key": key}));
            let def = defs.iter().find(|d| d.key == key).ok_or_else(wrong)?;
            if v.is_null() {
                stored.remove(key);
                continue;
            }
            let v = settings::value(v).and_then(|v| def.kind.accept(&v)).ok_or_else(wrong)?;
            if matches!(&v, Value::Text(t) if settings::here_as(key, t.clone()) != *t) {
                return Err(wrong());
            }
            stored.insert(key.clone(), json_of(&v));
        }
        if let Some(on) = ask["methods"].as_array() {
            if on.is_empty() || !on.iter().all(Json::is_string) {
                return Err(Fail::with("settings.value", json!({"key": METHODS})));
            }
            stored.insert(METHODS.into(), json!(on));
        }
        at.home.store(&stored)?;
        Ok(self.settings(at))
    }

    fn pack_file(&mut self, at: &mut Here, ask: &Json) -> Answered {
        let path = match text(ask, "path") {
            Ok(p) => PathBuf::from(p),
            Err(f) => return Answered::Now(f.json()),
        };
        let (checker, dir, opens) = (at.home.checker().clone(), at.home.packs(), at.desk.is_some());
        let (free, voice, (now, _)) = (self.about.free, self.about.voice, at.home.status(opens));
        let enhanced = self.about.enhanced;
        let shared = at.home.shared_opens().filter(|_| opens).map(|p| packs::status_of(&checker, p));
        self.stage(move || {
            is_file(&path)?;
            let checking = checker.begin(&path).map_err(|r| refused(&checker, r, voice))?;
            let new = checking.manifest().clone();
            if new.kind != PackKind::Text {
                return match new.engine == FUN && !enhanced {
                    _ if !voice => Err(fail("pack.voice")),
                    true => Err(fail("pack.enhanced")),
                    false => voice_pack::read(&checker, &dir, &path, &new),
                };
            }
            let now = now.manifest();
            let same = now.as_ref().is_some_and(|m| packs::file_name(m) == packs::file_name(&new));
            if same && opens {
                return Err(Fail::with("pack.same", json!({"version": new.version})));
            }
            // no second copy of what is there for everybody and opens
            if matches!(&shared, Some(Status::Ready(m)) if packs::file_name(m) == packs::file_name(&new)) {
                return Err(Fail::with("pack.installed", json!({"version": new.version})));
            }
            let need = new.size() + ROOM_MARGIN;
            if let Some(free) = free(&dir).filter(|f| *f < need) {
                return Err(Fail::with("pack.no_room", json!({"need": need, "free": free})));
            }
            let there = dir.join(packs::file_name(&new)).is_file();
            let to = packs::take(checking, &dir).map_err(|r| refused(&checker, r, voice))?;
            let said = json!({"version": new.version, "now": now.map(|m| m.version)});
            Ok((What::Pack(to, !there), said))
        })
    }

    fn pack_use(&mut self, at: &mut Here, ask: &Json) -> Done {
        let What::Pack(path, new) = self.take(ask)? else { return Err(fail("gone")) };
        let before = at.home.opened().map(Path::to_owned);
        if let Err(why) = self.again(at, Some(&path), |_, _| {}) {
            if new {
                let _ = fs::remove_file(&path);
            }
            if at.desk.is_some() && before.is_none_or(|p| self.again(at, Some(&p), |_, _| {}).is_err()) {
                *at.desk = None;
            }
            return Err(Fail::with("pack.not_opened", json!({"why": why})));
        }
        // an older one would give way to the shared one at the next start
        if let Some(shared) = &at.home.shared {
            packs::choose(&at.home.packs(), shared).map_err(|why| Fail::with("pack.not_kept", json!({"why": why})))?;
        }
        Ok(json!({}))
    }

    // The shared pack in the place of the user's own, which goes.
    fn pack_shared(&mut self, at: &mut Here) -> Done {
        let shared = at.home.shared.clone().filter(|s| at.home.usable().contains(s)).ok_or_else(|| fail("gone"))?;
        if at.desk.is_none() || at.home.opened() != Some(&shared) {
            let before = at.home.opened().map(Path::to_owned);
            if let Err(why) = self.again(at, Some(&shared), |_, _| {}) {
                if at.desk.is_some() && before.is_none_or(|p| self.again(at, Some(&p), |_, _| {}).is_err()) {
                    *at.desk = None;
                }
                return Err(Fail::with("pack.not_opened", json!({"why": why})));
            }
        }
        let waits = match &self.staged().what {
            Some(What::Pack(pack, _)) => Some(pack.clone()),
            _ => None,
        };
        packs::forget(&at.home.packs(), waits.as_deref())
            .map_err(|why| Fail::with("pack.not_kept", json!({"why": why})))?;
        Ok(json!({}))
    }
}

// where no engine tells which there are
fn known() -> Vec<String> {
    let first = [im::PINYIN, im::SHUANGPIN].into_iter();
    first.chain(im::TABLES).chain([im::ENGLISH]).map(str::to_owned).collect()
}

fn json_of(v: &Value) -> Json {
    // a float as short as the file has it
    serde_json::from_str(&backup_json(v)).unwrap_or(Json::Null)
}

// what the setting takes, for a page
fn kind(d: &SettingDef) -> Json {
    let default = d.default.as_ref().map_or(Json::Null, json_of);
    match &d.kind {
        Kind::Bool => json!({"default": default}),
        Kind::Int { min, max, .. } => json!({"default": default, "min": min, "max": max}),
        Kind::Float { min, max } => json!({"default": default, "min": min, "max": max}),
        Kind::Choice(names) => json!({"default": default, "of": names}),
        Kind::Text(_) => json!({"default": default}),
    }
}

// `voice`: a voice pack is of use here
fn refused(checker: &Checker, r: Refusal, voice: bool) -> Fail {
    match r {
        Refusal::NotAPack(_) => fail("pack.not_a_pack"),
        Refusal::BadSignature(_) => fail("pack.signature"),
        Refusal::BadFile(file) => Fail::with("pack.damaged", json!({"file": file})),
        Refusal::Incompatible(m) if m.kind != PackKind::Text && !voice => fail("pack.voice"),
        Refusal::Incompatible(m) => {
            let name = if matches!(checker.judge(&m), Status::NeedsNewerApp(_)) { "pack.newer" } else { "pack.older" };
            Fail::with(name, json!({"version": m.version, "voice": m.kind == PackKind::Voice}))
        }
        Refusal::NoSpace { need, free } => Fail::with("pack.no_room", json!({"need": need, "free": free})),
        Refusal::Unreadable(why) => Fail::with("pack.unreadable", json!({"why": why})),
        Refusal::Unsupported(..) => fail("pack.voice"),
    }
}

#[cfg(test)]
mod tests;
