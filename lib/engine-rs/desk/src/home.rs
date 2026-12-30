//! The folder a desktop's engine keeps everything in, and the engine opened on it:
//!
//! ```text
//! packs/         the text pack ([packs](crate::packs))
//! engine/        what was learned, engine.lock beside it
//! host-config/   繁體 and full-width marks as last set
//! host-data/     quick input's own entries, the user's phrases, 常用词 and dictionaries
//! themes/        the user's themes, a folder each
//! layouts/       a phone's, for a backup to go back with
//! settings.json  [settings](crate::settings), with settings-keys.txt to look in; a phone's input methods there too
//! ```

use crate::look;
use crate::packs;
use crate::settings::{self, Settings};
use crate::system::Computer;
use serde_json::{Map, Value as Json};
use std::cell::RefCell;
use std::fs;
use std::io::{self, ErrorKind, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};
use youmo_engine::runtime::assets::files;
use youmo_kept::confs::Confs;
use youmo_kept::phrases::{self, Files, Phrases};
use youmo_os_file::{create_anew, create_beside, rename};
use youmo_pack::shelf::{Checker, Status};
use youmo_scene::built_in;
use youmo_themes::{THEME_XML, THEME_XML_BYTES, valid_id};
use youmo_typist::base_dictionaries::{Base, Dictionaries, Merged};
use youmo_typist::host::{CHAR_SELECT, OPENCC};
use youmo_typist::opener::Opener;
use youmo_typist::typist::{Typist, lock_user_dir};
use youmo_typist::word_files::MAX_WORDS;
use youmo_wire::message::Look;
use youmo_zip::ZipStream;

const SETTINGS: &str = "settings.json";
const GUIDE: &str = "settings-keys.txt";
// what a restore left the engine to take in
const STASH: &str = "learn.restore";

/// The user's own texts under `host-data/`, as [Home::add] tells them.
pub const PHRASES: &str = "pinyin/customphrase";
pub const COMMON_WORDS: &str = "pinyin/commonwords.txt";
pub const RARE_CHARS: &str = "pinyin/rarechars.txt";
// the dictionaries of the user's read beside the pack's
const DICTIONARIES: &str = "pinyin/dictionaries";

/// What the app has and the pack lacks, by its name in a pack; each a file of its last part's name in the app's folder.
pub const LENT: [&str; 7] = [
    files::EMOJI_DATA,
    files::CHAIZI_DATA,
    files::CHAR_INFO_DATA,
    files::CHAR_LEVELS_DATA,
    files::AUX_CODE_DATA,
    OPENCC,
    CHAR_SELECT,
];

const LEARNING_AGAIN: Duration = Duration::from_secs(600);
// after each time in a row that the host's files did not read or could not be written, and so on at the last
const KEEP_AGAIN: [u64; 6] = [2, 4, 8, 15, 30, 60];
// what holds a file as the computer starts is mostly gone by then
const CANNOT_KEEP: Duration = Duration::from_secs(10);

fn again_in(tries: usize) -> Duration {
    Duration::from_secs(KEEP_AGAIN[tries.min(KEEP_AGAIN.len() - 1)])
}

// a file as last looked at
pub(crate) type Seen = Option<(SystemTime, u64)>;

pub struct Home {
    computer: Computer,
    root: PathBuf,
    app: PathBuf,
    checker: Arc<Checker>,
    opener: Opener,
    phrases: Phrases,
    confs: Confs,
    settings: Seen,
    // why settings.json could not be read the last time, which is said once, how often in a row and since when
    unread: Option<(ErrorKind, usize, Instant)>,
    // as it was when last checked, or given to be
    dropped: Seen,
    // when an engine was last to be opened for the learning, which was free and yet not kept
    tried: Option<Instant>,
    /// A pack here the user is still asked about.
    pub waits: Option<PathBuf>,
    /// The text pack that came with the program, for every user of the computer.
    pub shared: Option<PathBuf>,
    // it did not open when last it was to
    shared_fails: bool,
    // the pack an engine opened last, and what of it the dictionaries go by
    opened: Option<(PathBuf, Option<Base>)>,
    // the dictionaries as last read
    merged: RefCell<Option<Merged>>,
    // the quick phrases as the engine was given them last, and whether they may be other ones by now
    given: Files,
    phrases_behind: bool,
    // when a quick phrase was last used, where that could not be written; the settings files' is with `confs`
    unkept: Vec<(String, String)>,
    // the host's files are to be read or written again: how often in a row by now, and when next
    tries: usize,
    again: Option<Instant>,
    // since when a toggle turned is in no file
    owes: Option<Instant>,
}

impl Home {
    /// `app`: where [LENT] lie, and the built-in themes' packs.
    pub fn new(computer: Computer, root: &Path, app: &Path, checker: impl Into<Arc<Checker>>) -> io::Result<Home> {
        for dir in ["packs", "engine", "host-config", "host-data", "themes"] {
            fs::create_dir_all(root.join(dir))?;
        }
        let text = |dir: &str| root.join(dir).to_string_lossy().into_owned();
        let (phrases, confs) = (Phrases::new(&text("host-data")), Confs::new(&text("host-config")));
        let (root, app, checker) = (root.to_owned(), app.to_owned(), checker.into());
        let mut home = Home {
            computer,
            root,
            app,
            checker,
            opener: Opener::new(),
            phrases,
            confs,
            settings: None,
            unread: None,
            dropped: None,
            tried: None,
            waits: None,
            shared: None,
            shared_fails: false,
            opened: None,
            merged: RefCell::default(),
            given: Files::new(),
            phrases_behind: false,
            unkept: Vec::new(),
            tries: 0,
            again: None,
            owes: None,
        };
        if let Ok(mut all) = home.stored()
            && settings::take_back_hints(&mut all)
        {
            // one that cannot be written now is looked at again as a setting is next written, or at the next start
            let _ = home.store(&all);
        }
        Ok(home)
    }

    /// The text pack to open: the one in use, or else the one put in.
    pub fn pack(&mut self) -> Result<PathBuf, String> {
        if let Some(path) = self.usable().into_iter().next() {
            return Ok(path);
        }
        let none = packs::current(&self.checker, &self.packs());
        self.take_dropped().map_err(|e| format!("no text pack: {e}; in use: {none:?}"))
    }

    /// The user's own and the shared one, as far as they may be opened, the one to use first.
    pub(crate) fn usable(&self) -> Vec<PathBuf> {
        packs::usable(&self.checker, &self.packs(), self.shared.as_deref())
    }

    /// The shared pack, but for one that did not open when last it was to.
    pub(crate) fn shared_opens(&self) -> Option<&Path> {
        self.shared.as_deref().filter(|_| !self.shared_fails)
    }

    /// The pack in use, else what is wrong with the one there is; and whether that is the shared one. `open`: an engine is.
    pub(crate) fn status(&self, open: bool) -> (Status, bool) {
        let used = if open { self.opened.as_ref().map(|o| o.0.clone()) } else { self.usable().into_iter().next() };
        if let Some(path) = used {
            return (packs::status_of(&self.checker, &path), self.shared.as_ref() == Some(&path));
        }
        match (packs::status(&self.checker, &self.packs()), &self.shared) {
            (Status::Missing, Some(shared)) => (packs::status_of(&self.checker, shared), true),
            (own, _) => (own, false),
        }
    }

    /// The engine over [Home::pack]; where that one does not open, over the other there is, or the one put in, which need
    /// not be newer.
    pub fn start(&mut self, offset_ms: i32, wait: Duration) -> Result<Typist, String> {
        let pack = self.pack()?;
        let mut said = match self.open(&pack, offset_ms, wait) {
            Ok(typist) => return Ok(typist),
            Err(e) => e,
        };
        for other in self.usable().into_iter().filter(|p| *p != pack) {
            match self.open(&other, offset_ms, wait) {
                Ok(typist) => return Ok(typist),
                Err(e) => said = format!("{said}; {e}"),
            }
        }
        let other = self.take_dropped().map_err(|none| format!("{said}; put in: {none}"))?;
        self.open(&other, offset_ms, wait)
    }

    pub fn computer(&self) -> Computer {
        self.computer
    }

    /// What a program is told where no engine opened.
    pub fn why_none(&self) -> &'static str {
        match self.status(false).0 {
            Status::Missing => self.computer.no_pack(),
            Status::NeedsNewerApp(_) => "文字包要更新版本的输入法才能用：装新版本，或在设置里导入旧一点的文字包",
            _ => self.computer.bad_pack(),
        }
    }

    /// The candidate window's, by the theme `settings` name.
    pub fn look(&self, settings: &Settings, system_dark: bool) -> Look {
        look::of(settings, system_dark, &|id, user| {
            if user {
                let file = valid_id(id).then(|| self.root.join("themes").join(id).join(THEME_XML))?;
                return short(fs::File::open(file).ok()?);
            }
            built_in::theme(id).map(str::to_owned).or_else(|| pack_theme(&self.app, id))
        })
    }

    fn take_dropped(&mut self) -> Result<PathBuf, String> {
        let dir = self.packs();
        self.dropped = seen(&dir.join(packs::DROPPED));
        packs::receive(&self.checker, &dir, None)
    }

    /// A pack put in since the last look: what checks it and gives where it is, for a thread of its own.
    pub fn dropped(&mut self) -> Option<impl FnOnce() -> Result<PathBuf, String> + Send + use<>> {
        let dir = self.packs();
        let now = seen(&dir.join(packs::DROPPED));
        let new = now.is_some() && now != self.dropped;
        self.dropped = now;
        if !new {
            return None;
        }
        let (checker, opened, shared) = (self.checker.clone(), self.opened().map(Path::to_owned), self.shared.clone());
        Some(move || {
            let over = opened.or_else(|| packs::usable(&checker, &dir, shared.as_deref()).into_iter().next());
            packs::receive(&checker, &dir, over.as_deref())
        })
    }

    /// The engine over `pack`, which is then the one in use. It learns in memory alone where the learning is another
    /// process's for longer than `wait` ([Typist::keeps]). Not while a pack put in is being checked.
    pub fn open(&mut self, pack: &Path, offset_ms: i32, wait: Duration) -> Result<Typist, String> {
        let shared = self.shared.as_deref() == Some(pack);
        self.shared_fails |= shared;
        let name = pack.file_name().unwrap_or_default().display().to_string();
        let file = fs::File::open(pack).map_err(|e| format!("{name}: {e}"))?;
        let size = file.metadata().map_err(|e| format!("{name}: {e}"))?.len();
        let lent = LENT.iter().filter_map(|name| {
            let file = fs::File::open(self.app.join(name.rsplit('/').next()?)).ok()?;
            let length = file.metadata().ok()?.len();
            Some(((*name).to_owned(), file, 0, length))
        });
        let user = self.learning();
        let restored = fs::read_dir(user.join(STASH)).is_ok_and(|mut d| d.next().is_some());
        let typist = self
            .opener
            .open_within(file, 0, size, &name, lent.collect(), Some(&user), offset_ms, wait)?
            .ok_or("the same pack did not open before")?;
        self.shared_fails &= !shared;
        let _ = self.write(Vec::new());
        self.tell(&typist)?;
        self.pace(Instant::now());
        self.opened = Some((pack.to_owned(), Base::of_pack(pack).ok()));
        self.add(&typist)?;
        if restored && typist.keeps() {
            // too many imported words: those left over go the next time
            let _ = typist.trim_restored(&user, MAX_WORDS);
        }
        let dir = self.packs();
        // one put in since stays to be looked at
        let done = seen(&dir.join(packs::DROPPED)) == self.dropped;
        packs::settle(&dir, pack, self.shared.as_deref(), self.waits.as_deref(), done)?;
        if typist.keeps() {
            self.tried = None;
        }
        Ok(typist)
    }

    /// The user's phrases, words and dictionaries told to `typist`.
    pub fn add(&self, typist: &Typist) -> Result<(), String> {
        let text = |name| self.text(name).unwrap_or_default();
        // a file changed as it is looked at: what was read last goes on till the change is told
        if let Ok(seen) = self.dictionaries().seen(self.base()) {
            *self.merged.borrow_mut() = Some(seen);
        }
        let (phrases, words, rare) = (text(PHRASES), text(COMMON_WORDS), text(RARE_CHARS));
        match &*self.merged.borrow() {
            Some(merged) => typist.set_additions_merged(&phrases, &words, &rare, merged),
            None => typist.set_additions(&phrases, &words, &rare),
        }
    }

    pub(crate) fn dictionaries(&self) -> Dictionaries {
        Dictionaries::new(&self.host_data().join(DICTIONARIES))
    }

    pub(crate) fn base(&self) -> Option<&Base> {
        self.opened.as_ref()?.1.as_ref()
    }

    /// The pack the engine was opened over last.
    pub(crate) fn opened(&self) -> Option<&Path> {
        self.opened.as_ref().map(|(pack, _)| pack.as_path())
    }

    /// One of the texts above; empty where there is none.
    pub fn text(&self, name: &str) -> io::Result<String> {
        match fs::read(self.host_data().join(name)) {
            Ok(bytes) => String::from_utf8(bytes).map_err(|_| ErrorKind::InvalidData.into()),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(String::new()),
            Err(e) => Err(e),
        }
    }

    /// [Home::text] written.
    pub fn put_text(&self, name: &str, text: &str) -> io::Result<()> {
        let path = self.host_data().join(name);
        path.parent().map_or(Ok(()), fs::create_dir_all)?;
        put(&path, text)
    }

    /// What a key changed of the host's files, written; what cannot be is tried again by [Home::follow] and with later keys.
    pub fn keep(&mut self, typist: &Typist, now: Instant) -> io::Result<()> {
        let changed = typist.take_files();
        if changed.is_empty() && (!self.owed() || !self.due(now)) {
            return Ok(());
        }
        if !changed.is_empty() {
            // the user's own are no tries in a row, which would put the next one off
            self.tries = 0;
        }
        let done = self.write(changed);
        self.pace(now);
        done
    }

    /// The host's files that did not read or could not be written tried again, once it is time, and `typist` told what they
    /// have that it does not. Not amid a word.
    pub fn follow(&mut self, typist: &Typist, now: Instant) -> Result<(), String> {
        if !self.wants() || !self.due(now) {
            return Ok(());
        }
        let done = self.write(typist.take_files()).map_err(|e| e.to_string());
        let told = self.give(typist, false);
        self.pace(now);
        done.and(told)
    }

    /// How long until [Home::follow] has something to do, or amid a word [Home::keep]; none where nothing waits.
    pub fn follows_in(&self, now: Instant, rests: bool) -> Option<Duration> {
        (if rests { self.wants() } else { self.owed() })
            .then(|| self.again.map_or(Duration::ZERO, |at| at.saturating_duration_since(now)))
    }

    /// As the engine ends, whatever was tried just before.
    pub fn keep_last(&mut self, typist: Option<&Typist>) -> io::Result<()> {
        self.write(typist.map_or_else(Vec::new, Typist::take_files))
    }

    /// Whether a toggle the user turned is in no file for so long that they are to know.
    pub fn cannot_keep(&self, now: Instant) -> bool {
        self.owes.is_some_and(|since| now.saturating_duration_since(since) >= CANNOT_KEEP)
    }

    /// What is not written yet is given up: a restore put the files back since.
    pub(crate) fn forget_unkept(&mut self) {
        self.confs.forget();
        self.unkept.clear();
        self.pace(Instant::now());
    }

    fn owed(&self) -> bool {
        self.confs.owes() || !self.unkept.is_empty()
    }

    fn wants(&self) -> bool {
        self.owed() || self.confs.behind() || self.phrases_behind
    }

    fn due(&self, now: Instant) -> bool {
        self.again.is_none_or(|at| now >= at)
    }

    // after a try: when the next one is
    fn pace(&mut self, now: Instant) {
        self.owes = self.confs.owes().then(|| self.owes.unwrap_or(now));
        if self.owed() || self.confs.unread() || self.phrases_behind {
            self.again = Some(now + again_in(self.tries));
            self.tries += 1;
        } else {
            (self.tries, self.again) = (0, None);
        }
    }

    fn write(&mut self, changed: Vec<(String, String)>) -> io::Result<()> {
        let confs = self.confs.keep(&changed);
        // the last has all the times of the ones before it
        let used = changed.into_iter().rfind(|(path, _)| *path == phrases::used());
        if let Some(used) = used {
            self.unkept = vec![used];
        }
        let phrases = self.phrases.keep(&self.unkept);
        if phrases.is_ok() {
            self.unkept.clear();
        }
        phrases.and(confs)
    }

    /// Whether to open the engine again for the learning, which the one open does not keep: as soon as another process
    /// lets go of it, and then at a slow pace, as a folder that cannot be written is free too.
    pub fn learning_back(&mut self, now: Instant) -> bool {
        if !self.learning_free() {
            self.tried = None;
            return false;
        }
        let back = self.tried.is_none_or(|at| now - at >= LEARNING_AGAIN);
        if back {
            self.tried = Some(now);
        }
        back
    }

    fn learning_free(&self) -> bool {
        lock_user_dir(&self.learning(), Duration::ZERO).is_ok()
    }

    /// The settings where they changed since the last look; Err where the file does not read as any. A first one is made
    /// where there is none.
    pub fn settings(&mut self) -> Option<Result<Settings, String>> {
        let path = self.root.join(SETTINGS);
        let now = seen(&path);
        if now.is_some() && now == self.settings {
            return None;
        }
        self.settings = now;
        let read = fs::read(&path);
        let why = read.as_ref().err().map(io::Error::kind).filter(|k| *k != ErrorKind::NotFound);
        let now = Instant::now();
        let was = self.unread.take();
        self.unread = why.map(|why| match was {
            Some(was) if was.0 == why && now < was.2 + again_in(was.1) => was,
            Some(was) if was.0 == why => (why, was.1 + 1, now),
            _ => (why, 0, now),
        });
        if why.is_some() && why == was.map(|w| w.0) {
            self.settings = None;
            return None;
        }
        Some(match read {
            Ok(bytes) => Settings::read(&bytes).map_err(|e| format!("{SETTINGS}: {e}")),
            Err(e) if e.kind() == ErrorKind::NotFound => {
                let made = put(&path, &settings::first());
                self.settings = seen(&path);
                made.map(|()| Settings { stand_in: false, ..Settings::default() })
                    .map_err(|e| format!("{SETTINGS}: {e}"))
            }
            Err(e) => {
                // an editor has it for now
                self.settings = None;
                Err(format!("{SETTINGS}: {e}"))
            }
        })
    }

    /// How long until [Home::settings] is to look with no key at a settings.json that could not be read.
    pub fn settings_in(&self, now: Instant) -> Option<Duration> {
        self.unread.map(|(_, tries, at)| (at + again_in(tries)).saturating_duration_since(now))
    }

    /// settings.json's lines, those not known here too; none where there is no file, Err where it does not read, as it
    /// is then not to be written over.
    pub fn stored(&self) -> Result<Map<String, Json>, String> {
        match fs::read(self.root.join(SETTINGS)) {
            Ok(bytes) => settings::object(&bytes),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(Map::new()),
            Err(e) => Err(e.to_string()),
        }
    }

    /// Whether settings.json holds what does not read, and is not only another program's for now.
    pub fn broken(&self) -> bool {
        fs::read(self.root.join(SETTINGS)).is_ok_and(|b| settings::object(&b).is_err())
    }

    /// `all` as settings.json, seen as a change by [Home::settings].
    pub fn store(&mut self, all: &Map<String, Json>) -> io::Result<()> {
        put(&self.root.join(SETTINGS), &settings::file(all))?;
        self.settings = None;
        Ok(())
    }

    /// A settings.json that does not read, put by under a name nothing has; what that is.
    pub fn put_by(&mut self) -> io::Result<String> {
        let free = |n: u32| format!("settings-{n}.old.json");
        let name = (1..).map(free).find(|n| !self.root.join(n).exists()).unwrap_or_default();
        rename(self.root.join(SETTINGS), self.root.join(&name))?;
        self.settings = None;
        Ok(name)
    }

    /// The list of settings beside settings.json, for a person editing it.
    pub fn guide(&self, methods: &[String]) -> io::Result<()> {
        let (path, text) = (self.root.join(GUIDE), settings::guide(self.computer, methods));
        if fs::read(&path).is_ok_and(|old| old == text.as_bytes()) { Ok(()) } else { put(&path, &text) }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub(crate) fn packs(&self) -> PathBuf {
        self.root.join("packs")
    }

    pub(crate) fn learning(&self) -> PathBuf {
        self.root.join("engine")
    }

    pub(crate) fn host_data(&self) -> PathBuf {
        self.root.join("host-data")
    }

    pub(crate) fn checker(&self) -> &Arc<Checker> {
        &self.checker
    }

    pub(crate) fn phrases(&self) -> &Phrases {
        &self.phrases
    }

    /// The host's files as they are now, told to `typist`.
    pub(crate) fn tell(&mut self, typist: &Typist) -> Result<(), String> {
        self.give(typist, true)
    }

    // `always`: whether or not they changed. The host takes what it is not given for its defaults: those that do not read
    // are given as it had them.
    fn give(&mut self, typist: &Typist, always: bool) -> Result<(), String> {
        let had = self.confs.had();
        let read = self.phrases.files();
        self.phrases_behind = read.is_err();
        let other = read.as_ref().is_ok_and(|now| *now != self.given);
        self.given = read.unwrap_or_else(|_| std::mem::take(&mut self.given));
        let mut files = self.given.clone();
        files.extend(self.confs.files());
        if always || other || self.confs.had() != had {
            typist.set_files(&files)?;
        }
        Ok(())
    }
}

/// `text` in the place of what `path` has, which is there whole until this is on the disk whole.
pub(crate) fn put(path: &Path, text: &str) -> io::Result<()> {
    let mut new = path.as_os_str().to_owned();
    new.push(".new");
    let new = Path::new(&new);
    write_new(new, text)?;
    place(new, path).inspect_err(|_| _ = fs::remove_file(new))
}

/// As [put], to a path the user chose: nothing else of the user's beside it is touched.
pub(crate) fn put_out(path: &Path, text: &str) -> io::Result<()> {
    let (new, file) = create_beside(path)?;
    fill(file, text).and_then(|()| place(&new, path)).inspect_err(|_| _ = fs::remove_file(&new))
}

/// A file that is to be put in another's place whole, on the disk before that; none is left where it did not all go in.
pub(crate) fn write_new(new: &Path, text: &str) -> io::Result<()> {
    write_by(new, |file| fill(file, text))
}

fn write_by(new: &Path, write: impl FnOnce(fs::File) -> io::Result<()>) -> io::Result<()> {
    write(create_anew(new)?).inspect_err(|_| _ = fs::remove_file(new))
}

// closed after it, as Windows takes away and renames none that is open
fn fill(mut file: fs::File, text: &str) -> io::Result<()> {
    file.write_all(text.as_bytes())?;
    file.sync_all()
}

pub(crate) fn place(new: &Path, path: &Path) -> io::Result<()> {
    rename(new, path)?;
    // the name too, where a directory syncs
    let _ = path.parent().map(|d| youmo_os_file::open_to_sync(d).and_then(|d| d.sync_all()));
    Ok(())
}

pub(crate) fn seen(path: &Path) -> Seen {
    let m = fs::metadata(path).ok()?;
    Some((m.modified().ok()?, m.len()))
}

/// The theme.xml of a built-in theme whose pack lies in `dir`.
pub(crate) fn pack_theme(dir: &Path, id: &str) -> Option<String> {
    let name = format!("builtin_theme_{}.theme", id.replace('-', "_"));
    let mut zip = ZipStream::new(fs::File::open(dir.join(name)).ok()?);
    while zip.next_entry().ok()??.name != THEME_XML {}
    let (mut text, mut part) = (Vec::new(), [0; 4096]);
    loop {
        match zip.read(&mut part).ok()? {
            0 => return String::from_utf8(text).ok(),
            n => text.extend(&part[..n]),
        }
    }
}

fn short(mut from: impl Read) -> Option<String> {
    let mut text = String::new();
    let length = from.by_ref().take(THEME_XML_BYTES + 1).read_to_string(&mut text).ok()?;
    (length as u64 <= THEME_XML_BYTES).then_some(text)
}

#[cfg(test)]
pub(crate) mod tests;
