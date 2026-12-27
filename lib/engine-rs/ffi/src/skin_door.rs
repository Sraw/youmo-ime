// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Another input method's skin made a theme's files for Android's import (`youmo_themes::skins`). The conversion runs on
//! a thread of its own, with the stack a deep file wants, and never calls the app: it says what it wants (a picture
//! decoded, a font tried, a container decrypted) and waits, and [SkinJob::next] hands that over. The app is given files,
//! not bytes, and gives pixels a strip at a time: neither side holds a skin twice.

use std::cell::RefCell;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};
use std::{fs, io};
use youmo_scene::skin::look::SkinNote;
use youmo_scene::skin::pixels::Pixels;
use youmo_scene::skin::{Reason, SkinError, converter, format, limits};
use youmo_themes::skins::{self, Written};
use youmo_themes::{Codec, Refused};

const STACK: usize = 16 << 20;

/// What did not carry over, by [SkinNote]'s names.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum RsSkinNote {
    Layout,
    /// the boards' ids
    LayoutSome,
    /// the boards' ids
    LayoutExtra,
    /// each a board's id and a `lacks` finding's arguments, tab-separated
    LayoutLacks,
    Decoration,
    Animation,
    KeyboardAnimation,
    FrameAnimation,
    TextSize,
    Font,
    /// how many
    ToolbarIcons,
    KeyIcons,
    LetterImages,
    Sound,
    DarkPicture,
    NoDark,
    MorePeriods,
    Images,
    /// how many
    Includes,
    MoreThemes,
    Panels,
}

impl From<SkinNote> for RsSkinNote {
    fn from(n: SkinNote) -> Self {
        match n {
            SkinNote::Layout => Self::Layout,
            SkinNote::LayoutSome => Self::LayoutSome,
            SkinNote::LayoutExtra => Self::LayoutExtra,
            SkinNote::LayoutLacks => Self::LayoutLacks,
            SkinNote::Decoration => Self::Decoration,
            SkinNote::Animation => Self::Animation,
            SkinNote::KeyboardAnimation => Self::KeyboardAnimation,
            SkinNote::FrameAnimation => Self::FrameAnimation,
            SkinNote::TextSize => Self::TextSize,
            SkinNote::Font => Self::Font,
            SkinNote::ToolbarIcons => Self::ToolbarIcons,
            SkinNote::KeyIcons => Self::KeyIcons,
            SkinNote::LetterImages => Self::LetterImages,
            SkinNote::Sound => Self::Sound,
            SkinNote::DarkPicture => Self::DarkPicture,
            SkinNote::NoDark => Self::NoDark,
            SkinNote::MorePeriods => Self::MorePeriods,
            SkinNote::Images => Self::Images,
            SkinNote::Includes => Self::Includes,
            SkinNote::MoreThemes => Self::MoreThemes,
            SkinNote::Panels => Self::Panels,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct RsSkinTold {
    pub note: RsSkinNote,
    pub args: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum RsSkinFormat {
    Shouxin,
    Gboard,
    Cang,
    Apk,
}

/// Why a skin is not imported, with what the app's sentence for it names.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum RsSkinRefusal {
    NotZip,
    Unknown,
    TooBig { most_bytes: i64 },
    TooManyFiles { most: i32 },
    UnpackedTooBig,
    Encrypted,
    UnsafeName { file: String },
    SogouEncrypted,
    SogouPc,
    NoKeyboard,
    Unusable,
    Broken,
    Unsupported { format: RsSkinFormat },
}

impl From<SkinError> for RsSkinRefusal {
    fn from(e: SkinError) -> Self {
        match e.reason {
            Reason::NotZip => Self::NotZip,
            Reason::Unknown => Self::Unknown,
            Reason::TooBig => Self::TooBig { most_bytes: limits::MAX_ARCHIVE_BYTES },
            Reason::TooManyFiles => Self::TooManyFiles { most: limits::MAX_ENTRIES },
            Reason::UnpackedTooBig => Self::UnpackedTooBig,
            Reason::Encrypted => Self::Encrypted,
            Reason::UnsafeName => Self::UnsafeName { file: e.detail },
            Reason::SogouEncrypted => Self::SogouEncrypted,
            Reason::SogouPc => Self::SogouPc,
            Reason::NoKeyboard => Self::NoKeyboard,
            Reason::Unusable => Self::Unusable,
            Reason::Broken => Self::Broken,
            Reason::Unsupported => match e.detail.as_str() {
                format::SHOUXIN => Self::Unsupported { format: RsSkinFormat::Shouxin },
                format::GBOARD => Self::Unsupported { format: RsSkinFormat::Gboard },
                format::CANG => Self::Unsupported { format: RsSkinFormat::Cang },
                format::APK => Self::Unsupported { format: RsSkinFormat::Apk },
                _ => Self::Unknown,
            },
        }
    }
}

/// A theme's files, written in the import's folder.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct RsSkin {
    /// a keyboard's under `layouts/`
    pub names: Vec<String>,
    pub notes: Vec<RsSkinTold>,
    /// theme.xml for the skin's keyboards taken too, where it has any
    pub theme_xml_with_layouts: Option<String>,
}

impl From<Written> for RsSkin {
    fn from(w: Written) -> Self {
        let told = |(note, args): (SkinNote, _)| RsSkinTold { note: note.into(), args };
        RsSkin {
            names: w.names,
            notes: w.notes.into_iter().map(told).collect(),
            theme_xml_with_layouts: w.with_layouts,
        }
    }
}

/// Where a conversion is. A file named here is the job's own, gone once [SkinJob::answer]ed.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum RsSkinStep {
    /// at work still: ask again
    Working,
    /// [SkinJob::picture], its [SkinJob::rows], then the answer whether it was read
    Picture {
        file: String,
        most_pixels: i64,
    },
    /// whether the system opens it
    Font {
        file: String,
    },
    /// AES-256-CBC with PKCS#7, `key` and `iv` in hex: whether `file` was decrypted whole to `into`
    Sealed {
        file: String,
        into: String,
        key: String,
        iv: String,
    },
    /// whether the app has a theme of its own of that name
    Name {
        name: String,
    },
    Done {
        skin: RsSkin,
    },
    Refused {
        why: RsSkinRefusal,
    },
    /// the phone's storage failed, full most likely
    Failed {
        reason: String,
    },
    /// it panicked: no more is told of it than a log may hold
    Panicked {
        trace: String,
    },
}

struct Answer {
    yes: bool,
    picture: Option<Pixels>,
}

/// One skin's conversion. Closed before its end, it stops at its next picture, text or file, and its thread clears the
/// folder: the app need not wait for it.
#[derive(uniffi::Object)]
pub struct SkinJob {
    app: Mutex<App>,
    stop: Arc<AtomicBool>,
    until: Instant,
}

/// The app's end.
enum App {
    Given { bytes: Vec<u8>, conversion: Conversion },
    Running { steps: Receiver<RsSkinStep>, answers: Sender<Answer>, picture: Option<(i32, i32, Vec<i32>)> },
    Ended(RsSkinStep),
}

struct Conversion {
    file_name: String,
    folder: PathBuf,
    #[cfg_attr(not(feature = "sealed-skins"), expect(dead_code, reason = "no container is opened"))]
    most_unsealed: i32,
    stop: Arc<AtomicBool>,
    until: Instant,
}

#[uniffi::export]
impl SkinJob {
    /// The skin named `file_name`, into `folder`, an empty one of the import's own, within `most_millis`. `most_unsealed`:
    /// how large the files of a Sogou container may be, where that is less than the limit.
    #[uniffi::constructor]
    pub fn new(file_name: String, folder: String, most_millis: u32, most_unsealed: i32) -> Arc<Self> {
        let stop = Arc::new(AtomicBool::new(false));
        let until = Instant::now() + Duration::from_millis(most_millis.into());
        let app = match converter::unsupported(&file_name, &[]) {
            Some(f) => App::Ended(refused(SkinError::with(Reason::Unsupported, f))),
            None => App::Given {
                bytes: Vec::new(),
                conversion: Conversion { file_name, folder: folder.into(), most_unsealed, stop: stop.clone(), until },
            },
        };
        Arc::new(SkinJob { app: Mutex::new(app), stop, until })
    }

    /// The file's bytes in their order; whether more are wanted. None are of a format told by the file's name alone, nor
    /// past the size a skin may have.
    pub fn give(&self, part: Vec<u8>) -> bool {
        let mut app = self.app();
        let App::Given { bytes, .. } = &mut *app else { return false };
        if bytes.try_reserve(part.len()).is_err() {
            *app = App::Ended(refused(SkinError::new(Reason::UnpackedTooBig)));
            return false;
        }
        bytes.extend(part);
        bytes.len() as i64 <= limits::MAX_ARCHIVE_BYTES
    }

    /// What the conversion wants, once the file is given, or its end: within `wait_millis`, else [RsSkinStep::Working].
    pub fn next(&self, wait_millis: u32) -> RsSkinStep {
        let mut app = self.app();
        *app = match std::mem::replace(&mut *app, App::Ended(broken())) {
            App::Given { bytes, conversion } => started(bytes, conversion),
            going => going,
        };
        let step = match &*app {
            App::Ended(step) => return step.clone(),
            App::Given { .. } => broken(),
            App::Running { steps, .. } => match steps.recv_timeout(Duration::from_millis(wait_millis.into())) {
                Ok(step) => step,
                Err(RecvTimeoutError::Timeout) if Instant::now() <= self.until => RsSkinStep::Working,
                Err(_) => {
                    self.stop.store(true, Ordering::Relaxed);
                    broken()
                }
            },
        };
        if let RsSkinStep::Done { .. }
        | RsSkinStep::Refused { .. }
        | RsSkinStep::Failed { .. }
        | RsSkinStep::Panicked { .. } = &step
        {
            *app = App::Ended(step.clone());
        }
        step
    }

    /// The picture asked for is of this size, its rows to follow; false: too large, answer that it was not read.
    pub fn picture(&self, width: i32, height: i32) -> bool {
        let mut app = self.app();
        let App::Running { picture, .. } = &mut *app else { return false };
        let size = i64::from(width.max(0)) * i64::from(height.max(0));
        let mut argb = Vec::new();
        if size == 0 || size > limits::MAX_IMAGE_PIXELS || argb.try_reserve_exact(size as usize).is_err() {
            return false;
        }
        *picture = Some((width, height, argb));
        true
    }

    /// Its next pixels, row by row: ARGB, not premultiplied, little-endian.
    pub fn rows(&self, argb: Vec<u8>) {
        if let App::Running { picture: Some((width, height, all)), .. } = &mut *self.app() {
            let room = (*width as usize * *height as usize).saturating_sub(all.len());
            all.extend(argb.as_chunks().0.iter().take(room).map(|p| i32::from_le_bytes(*p)));
        }
    }

    pub fn answer(&self, yes: bool) {
        if let App::Running { answers, picture, .. } = &mut *self.app() {
            let whole = |(w, h, argb): (i32, i32, Vec<i32>)| {
                (argb.len() == w as usize * h as usize).then(|| Pixels::with(w, h, argb))
            };
            // one that ended meanwhile wants none
            _ = answers.send(Answer { yes, picture: picture.take().and_then(whole) });
        }
    }
}

impl SkinJob {
    fn app(&self) -> MutexGuard<'_, App> {
        self.app.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Drop for SkinJob {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

fn refused(e: SkinError) -> RsSkinStep {
    RsSkinStep::Refused { why: e.into() }
}

fn broken() -> RsSkinStep {
    refused(SkinError::new(Reason::Broken))
}

fn started(bytes: Vec<u8>, c: Conversion) -> App {
    crate::error::hook_panics();
    let (to_app, steps) = channel();
    let (answers, from_app) = channel();
    let run = move || {
        let folder = c.folder.clone();
        let asking = Asking { steps: to_app, answers: from_app, conversion: c, failed: RefCell::new(None) };
        let end = to_its_end(|| asking.convert(bytes));
        // the app closed the job and cleared the folder, which files may have come into since
        if asking.steps.send(end).is_err() {
            _ = fs::remove_dir_all(folder);
        }
    };
    match std::thread::Builder::new().name("skin".into()).stack_size(STACK).spawn(run) {
        Ok(_) => App::Running { steps, answers, picture: None },
        // no memory for one more
        Err(_) => App::Ended(refused(SkinError::new(Reason::UnpackedTooBig))),
    }
}

fn to_its_end(convert: impl FnOnce() -> RsSkinStep) -> RsSkinStep {
    let caught = |p: Box<dyn std::any::Any + Send>| RsSkinStep::Panicked { trace: crate::scene::panicked(&*p).1 };
    catch_unwind(AssertUnwindSafe(convert)).unwrap_or_else(caught)
}

/// The conversion's end, on its thread.
struct Asking {
    steps: Sender<RsSkinStep>,
    answers: Receiver<Answer>,
    conversion: Conversion,
    /// a file for the app that was not written: it ends the conversion, which would take it for one that does not read
    failed: RefCell<Option<io::Error>>,
}

impl Asking {
    fn convert(&self, bytes: Vec<u8>) -> RsSkinStep {
        let c = &self.conversion;
        let own = |name: &str| self.yes(RsSkinStep::Name { name: name.into() });
        let made = skins::write(bytes, &c.file_name, &c.folder, true, self, c.until, own);
        match self.failed.take().map_or(made, |e| Err(Refused::Io(e))) {
            Ok(w) => RsSkinStep::Done { skin: w.into() },
            Err(Refused::Skin(e)) => refused(e),
            Err(Refused::Io(e)) => RsSkinStep::Failed { reason: e.to_string() },
            Err(_) => broken(),
        }
    }

    // none once the job is closed
    fn asked(&self, step: RsSkinStep) -> Option<Answer> {
        self.steps.send(step).ok()?;
        self.answers.recv().ok()
    }

    fn yes(&self, step: RsSkinStep) -> bool {
        self.asked(step).is_some_and(|a| a.yes)
    }

    fn file(&self, name: &str) -> PathBuf {
        self.conversion.folder.join(name)
    }

    fn written(&self, file: &Path, bytes: &[u8]) -> bool {
        let done = fs::write(file, bytes);
        done.map_err(|e| self.failed.replace(Some(e))).is_ok()
    }
}

fn said(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

impl Codec for Asking {
    fn image_size(&self, _: &Path) -> Option<(u32, u32)> {
        None
    }

    fn font_reads(&self, file: &Path) -> bool {
        self.yes(RsSkinStep::Font { file: said(file) })
    }

    fn let_go(&self) -> bool {
        self.conversion.stop.load(Ordering::Relaxed) || self.failed.borrow().is_some()
    }

    fn image(&self, bytes: &[u8], most: u64) -> Option<Pixels> {
        let file = self.file(".picture");
        if !self.written(&file, bytes) {
            return None;
        }
        let read = self.asked(RsSkinStep::Picture { file: said(&file), most_pixels: most as i64 });
        _ = fs::remove_file(&file);
        read.filter(|a| a.yes)?.picture
    }

    #[cfg(feature = "sealed-skins")]
    fn unseal(&self, sealed: &[u8]) -> Option<Box<dyn std::io::Read + '_>> {
        use youmo_scene::skin::files::{SOGOU_IV, SOGOU_KEY};
        let (file, into) = (self.file(".sealed"), self.file(".plain"));
        if !self.written(&file, sealed) {
            return None;
        }
        let opened = self.yes(RsSkinStep::Sealed {
            file: said(&file),
            into: said(&into),
            key: SOGOU_KEY.into(),
            iv: SOGOU_IV.into(),
        });
        _ = fs::remove_file(&file);
        let plain = fs::File::open(&into).ok();
        // read on by the open file: its name goes now
        _ = fs::remove_file(&into);
        plain.filter(|_| opened).map(|f| Box::new(std::io::BufReader::new(f)) as Box<dyn std::io::Read>)
    }

    #[cfg(feature = "sealed-skins")]
    fn most_unsealed(&self) -> i32 {
        self.conversion.most_unsealed
    }
}

#[cfg(test)]
#[path = "skin_tests.rs"]
mod tests;
