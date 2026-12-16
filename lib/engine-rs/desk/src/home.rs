//! The folder a desktop's engine keeps everything in, and the engine opened on it:
//!
//! ```text
//! packs/         the text pack ([packs](crate::packs))
//! engine/        what was learned, engine.lock beside it
//! host-config/   繁體 and full-width marks as last set
//! host-data/     quick input's own entries
//! settings.json  [settings](crate::settings), with settings-keys.txt to look in
//! ```

use crate::packs;
use crate::settings::{self, Settings};
use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime};
use youmo_engine::runtime::assets::files;
use youmo_kept::confs::Confs;
use youmo_kept::phrases::Phrases;
use youmo_os_file::rename;
use youmo_pack::shelf::Checker;
use youmo_typist::host::{CHAR_SELECT, OPENCC};
use youmo_typist::opener::Opener;
use youmo_typist::typist::{Typist, lock_user_dir};

const SETTINGS: &str = "settings.json";
const GUIDE: &str = "settings-keys.txt";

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

// a file as last looked at
type Seen = Option<(SystemTime, u64)>;

pub struct Home {
    root: PathBuf,
    app: PathBuf,
    checker: Arc<Checker>,
    opener: Opener,
    phrases: Phrases,
    confs: Confs,
    settings: Seen,
    dropped: Seen,
}

impl Home {
    /// `app`: where [LENT] lie.
    pub fn new(root: &Path, app: &Path, checker: Checker) -> io::Result<Home> {
        for dir in ["packs", "engine", "host-config", "host-data"] {
            fs::create_dir_all(root.join(dir))?;
        }
        let text = |dir: &str| root.join(dir).to_string_lossy().into_owned();
        let (phrases, confs) = (Phrases::new(&text("host-data")), Confs::new(&text("host-config")));
        let (root, app, checker) = (root.to_owned(), app.to_owned(), Arc::new(checker));
        Ok(Home { root, app, checker, opener: Opener::new(), phrases, confs, settings: None, dropped: None })
    }

    /// The text pack to open: the one in use, or else the one put in.
    pub fn pack(&mut self) -> Result<PathBuf, String> {
        let dir = self.packs();
        match packs::current(&self.checker, &dir) {
            Ok(Some(path)) => Ok(path),
            none => {
                self.dropped = seen(&dir.join(packs::DROPPED));
                packs::receive(&self.checker, &dir).map_err(|e| format!("no text pack: {e}; in use: {none:?}"))
            }
        }
    }

    /// A pack put in since the last look: what checks it and gives where it is, for a thread of its own.
    pub fn dropped(&mut self) -> Option<impl FnOnce() -> Result<PathBuf, String> + Send + use<>> {
        let dir = self.packs();
        let now = seen(&dir.join(packs::DROPPED));
        let new = now.is_some() && now != self.dropped;
        self.dropped = now;
        let checker = self.checker.clone();
        new.then_some(move || packs::receive(&checker, &dir))
    }

    /// The engine over `pack`, which is then the one in use. It learns in memory alone where the learning is another
    /// process's for longer than `wait` ([Typist::keeps]).
    pub fn open(&self, pack: &Path, offset_ms: i32, wait: Duration) -> Result<Typist, String> {
        let name = pack.display().to_string();
        let file = fs::File::open(pack).map_err(|e| format!("{name}: {e}"))?;
        let size = file.metadata().map_err(|e| format!("{name}: {e}"))?.len();
        let lent = LENT.iter().filter_map(|name| {
            let file = fs::File::open(self.app.join(name.rsplit('/').next()?)).ok()?;
            let length = file.metadata().ok()?.len();
            Some(((*name).to_owned(), file, 0, length))
        });
        let user = self.learning();
        let typist = self
            .opener
            .open_within(file, 0, size, &name, lent.collect(), Some(&user), offset_ms, wait)?
            .ok_or("the same pack did not open before")?;
        // files that do not read now are not written over either ([Home::keep])
        let mut files = self.phrases.files().unwrap_or_default();
        files.extend(self.confs.files());
        typist.set_files(&files)?;
        packs::settle(&self.packs(), pack)?;
        Ok(typist)
    }

    /// What a key changed of the host's files, written.
    pub fn keep(&self, typist: &Typist) -> io::Result<()> {
        let changed = typist.take_files();
        if changed.is_empty() {
            return Ok(());
        }
        let phrases = self.phrases.keep(&changed);
        phrases.and(self.confs.keep(&changed))
    }

    /// Whether an engine opened now would have the learning.
    pub fn learning_free(&self) -> bool {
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
        Some(match fs::read(&path) {
            Ok(bytes) => Settings::read(&bytes).map_err(|e| format!("{SETTINGS}: {e}")),
            Err(e) if e.kind() == ErrorKind::NotFound => {
                let made = put(&path, &settings::first());
                self.settings = seen(&path);
                made.map(|()| Settings::default()).map_err(|e| format!("{SETTINGS}: {e}"))
            }
            Err(e) => {
                // an editor has it for now
                self.settings = None;
                Err(format!("{SETTINGS}: {e}"))
            }
        })
    }

    /// The list of settings beside settings.json, for a person editing it.
    pub fn guide(&self, methods: &[String]) -> io::Result<()> {
        let (path, text) = (self.root.join(GUIDE), settings::guide(methods));
        if fs::read(&path).is_ok_and(|old| old == text.as_bytes()) { Ok(()) } else { put(&path, &text) }
    }

    fn packs(&self) -> PathBuf {
        self.root.join("packs")
    }

    fn learning(&self) -> PathBuf {
        self.root.join("engine")
    }
}

fn put(path: &Path, text: &str) -> io::Result<()> {
    let new = path.with_extension("new");
    fs::write(&new, text)?;
    rename(&new, path)
}

fn seen(path: &Path) -> Seen {
    let m = fs::metadata(path).ok()?;
    Some((m.modified().ok()?, m.len()))
}

#[cfg(test)]
mod tests;
