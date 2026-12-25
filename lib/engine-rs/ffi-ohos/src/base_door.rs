//! 并入基础词库 for ArkTS: the typist's base dictionaries (`base_dictionaries`), each call on libuv's thread, as
//! Android's page runs them off the main thread; the keyboard reads the compiled file at its next field.

use crate::ohos::{PACK_NAME, borrowed, failed};
use napi_derive_ohos::napi;
use napi_ohos::bindgen_prelude::{AsyncTask, ToNapiValue, TypeName};
use napi_ohos::{Env, Result, Task};
use std::fs::File;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::time::Duration;
use youmo_engine::runtime::assets::files::PINYIN_DATA;
use youmo_engine::user::dictionary_format::Source;
use youmo_engine_ffi::map_region;
use youmo_pack::DataSource;
use youmo_typist::base_dictionaries::{self, Base, Dictionaries, Missing, Refusal};
use youmo_typist::opener::Opener as Policy;

/// What [prepare_base] found: `words`, or `refused` with the reason: a `DictionaryFormat.Reason`'s name, `OWN` (the
/// user dictionary's own export), `NAME`, `TAKEN`, `EMPTY` (no words) or `IO` with the message.
#[napi(object)]
pub struct BasePicked {
    pub outcome: String,
    pub reason: String,
    pub message: String,
    pub rime: bool,
    pub words: i32,
    pub guessed: i32,
    pub text_only: i32,
    pub unguessed: i32,
    pub unread: i32,
}

/// A dictionary as the page lists it.
#[napi(object)]
pub struct BaseDictionary {
    pub name: String,
    pub on: bool,
    pub words: i32,
    /// `unreadable`: its file is damaged; `unconverted`: an older build's text, not gzipped yet; else empty.
    pub missing: String,
}

/// A compile's counts; [made] false where nothing needed compiling.
#[napi(object)]
pub struct BaseMade {
    pub made: bool,
    pub words: i32,
    pub in_base: i32,
    pub unread: i32,
}

/// One call's work on libuv's thread; its error is the message thrown.
pub struct BaseWork<T: Send + 'static> {
    work: Option<Box<dyn FnOnce() -> std::result::Result<T, String> + Send>>,
}

impl<T: Send + ToNapiValue + TypeName + 'static> Task for BaseWork<T> {
    type Output = T;
    type JsValue = T;

    fn compute(&mut self) -> Result<T> {
        let Some(work) = self.work.take() else { return Err(failed("done already".into())) };
        // a panic here would end the app: on libuv's thread nothing catches it
        catch_unwind(AssertUnwindSafe(work)).unwrap_or_else(|_| Err("the dictionaries panicked".into())).map_err(failed)
    }

    fn resolve(&mut self, _env: Env, found: T) -> Result<T> {
        Ok(found)
    }
}

fn task<T: Send + ToNapiValue + TypeName + 'static>(
    work: impl FnOnce() -> std::result::Result<T, String> + Send + 'static,
) -> AsyncTask<BaseWork<T>> {
    AsyncTask::new(BaseWork { work: Some(Box::new(work)) })
}

// the text pack's pinyin data, mapped; none where the pack holds none (the words then are not told apart from it)
fn base_of(pack: &File, offset: i64, length: i64) -> std::result::Result<Option<Base>, String> {
    let file = pack.try_clone().map_err(|e| e.to_string())?;
    let source = DataSource::open_within(file, offset as u64, length as u64, PACK_NAME)
        .map_err(|e| format!("{PACK_NAME}: {e}"))?;
    let Ok((file, region)) = source.open_region(PINYIN_DATA) else { return Ok(None) };
    let bytes = map_region(file, region.offset, region.length, PINYIN_DATA).map_err(|e| e.to_string())?;
    Ok(Some(Base::of(bytes)))
}

fn refused(reason: &str, message: String) -> BasePicked {
    BasePicked {
        outcome: "refused".into(),
        reason: reason.into(),
        message,
        rime: false,
        words: 0,
        guessed: 0,
        text_only: 0,
        unguessed: 0,
        unread: 0,
    }
}

fn picked(found: std::result::Result<youmo_engine::user::dictionary_format::Detected, Refusal>) -> BasePicked {
    match found {
        Ok(d) => BasePicked {
            outcome: "words".into(),
            reason: String::new(),
            message: String::new(),
            rime: d.source == Source::Rime,
            words: d.words,
            guessed: d.guessed,
            text_only: d.text_only,
            unguessed: d.unguessed,
            unread: d.unread,
        },
        Err(r) => said(r),
    }
}

fn said(r: Refusal) -> BasePicked {
    match r {
        Refusal::Format(r) => refused(r.name(), String::new()),
        Refusal::OwnExport => refused("OWN", String::new()),
        Refusal::Name => refused("NAME", String::new()),
        Refusal::Taken => refused("TAKEN", String::new()),
        Refusal::NoWords => refused("EMPTY", String::new()),
        Refusal::Unmade(e) => refused("UNMADE", e),
        Refusal::Cancelled => refused("CANCELLED", String::new()),
        Refusal::Io(e) => refused("IO", e.to_string()),
    }
}

/// The picked file in [fd], named [name], read through for the base into [out] (refused: nothing kept there), a word
/// without pinyin given the reading of an engine on the text pack in [packFd] from [packOffset] for [packLength], as
/// `getRawFdSync` gives it. Every fd is the caller's to close once this returns.
#[napi(catch_unwind)]
pub fn prepare_base(
    fd: i32,
    name: String,
    out: String,
    pack_fd: i32,
    pack_offset: i64,
    pack_length: i64,
) -> Result<AsyncTask<BaseWork<BasePicked>>> {
    // duplicated now, while the caller holds them; one that is not, the promise's rejection, not a throw here
    let (input, pack) = (borrowed(fd).map_err(|e| e.reason.clone()), borrowed(pack_fd).map_err(|e| e.reason.clone()));
    Ok(task(move || {
        let (mut input, pack) = (input?, pack?);
        let base = base_of(&pack, pack_offset, pack_length)?;
        let opened = Policy::new().open_within(
            pack,
            pack_offset as u64,
            pack_length as u64,
            PACK_NAME,
            Vec::new(),
            None,
            0,
            Duration::ZERO,
        )?;
        let Some(mut typist) = opened else { return Err("the text pack did not open".to_string()) };
        let mut guess = |t: &str| typist.pinyin_of(t).ok().flatten();
        let found = base_dictionaries::prepare(&mut input, &name, Path::new(&out), base.as_ref(), Some(&mut guess));
        // what is in out is found all the same: a close that failed is the log's, not a refusal
        if let Err(e) = typist.close(0) {
            crate::ohos::hilog(youmo_typist::typist::Level::Warn, "a base dictionary's engine", &e);
        }
        Ok(picked(found))
    }))
}

/// The dictionaries in [dir] (the host data's `pinyin/dictionaries`), by name.
#[napi(catch_unwind)]
pub fn base_dictionaries(dir: String) -> AsyncTask<BaseWork<Vec<BaseDictionary>>> {
    task(move || {
        let list = Dictionaries::new(Path::new(&dir)).list().map_err(|e| e.to_string())?;
        let missing = |m| match m {
            Missing::None => "",
            Missing::Unreadable => "unreadable",
            Missing::Unconverted => "unconverted",
        };
        let row = |d: base_dictionaries::BaseDictionary| BaseDictionary {
            name: d.name,
            on: d.on,
            words: d.words,
            missing: missing(d.missing).into(),
        };
        Ok(list.into_iter().map(row).collect())
    })
}

/// [prepareBase]'s [lines], [words] of them, kept in [dir] as [name], on; refused as [prepareBase] says (`outcome`
/// `words` when kept). [makeBase] then compiles them in.
#[napi(catch_unwind)]
pub fn import_base(dir: String, lines: String, name: String, words: i32) -> AsyncTask<BaseWork<BasePicked>> {
    task(move || {
        Ok(match Dictionaries::new(Path::new(&dir)).import(Path::new(&lines), &name, words) {
            Ok(()) => BasePicked { outcome: "words".into(), words, ..refused("", String::new()) },
            Err(r) => said(r),
        })
    })
}

/// [name] turned [on] or off: `words` done, `gone` where it is not there, else refused (`TOO_MANY`: one past what the
/// compiler takes).
#[napi(catch_unwind)]
pub fn turn_base(dir: String, name: String, on: bool) -> AsyncTask<BaseWork<BasePicked>> {
    task(move || {
        if !named(&name) {
            return Ok(BasePicked { outcome: "gone".into(), ..refused("", String::new()) });
        }
        Ok(match Dictionaries::new(Path::new(&dir)).turn(&name, on) {
            Ok(true) => BasePicked { outcome: "words".into(), ..refused("", String::new()) },
            Ok(false) => BasePicked { outcome: "gone".into(), ..refused("", String::new()) },
            Err(r) => said(r),
        })
    })
}

/// [name]'s files deleted; false where one stays.
#[napi(catch_unwind)]
pub fn delete_base(dir: String, name: String) -> AsyncTask<BaseWork<bool>> {
    task(move || {
        if !named(&name) {
            return Err(format!("{name}: not a dictionary's name"));
        }
        Dictionaries::new(Path::new(&dir)).delete(&name).map_err(|e| e.to_string())
    })
}

// a name the page listed, as an import names one: never a path out of the directory
fn named(name: &str) -> bool {
    base_dictionaries::dictionary_name(&format!("{name}.txt")).as_deref() == Some(name)
}

/// The dictionaries on in [dir] compiled for the text pack in [packFd] as [prepareBase] takes it (the pack's fd the
/// caller's to close once this returns), where they are not already, and indexed for the code tables and 笔画 among [ims],
/// the input methods on.
#[napi(catch_unwind)]
pub fn make_base(
    dir: String,
    pack_fd: i32,
    pack_offset: i64,
    pack_length: i64,
    ims: Vec<String>,
) -> Result<AsyncTask<BaseWork<BaseMade>>> {
    let pack = borrowed(pack_fd).map_err(|e| e.reason.clone());
    let dir = PathBuf::from(dir);
    Ok(task(move || {
        let pack = pack?;
        let base = base_of(&pack, pack_offset, pack_length)?;
        let made = Dictionaries::new(&dir).typing(ims).make(base.as_ref())?;
        Ok(match made {
            Some(m) => BaseMade { made: true, words: m.words, in_base: m.in_base, unread: m.unread },
            None => BaseMade { made: false, words: 0, in_base: 0, unread: 0 },
        })
    }))
}

/// Whether [dir]'s compiled file is behind its sources or was compiled for another pack: [makeBase] owed. [unasked] (not
/// the user's own look at the dictionaries): not where it failed on them, or ended the app twice.
#[napi(catch_unwind)]
pub fn base_owed(
    dir: String,
    pack_fd: i32,
    pack_offset: i64,
    pack_length: i64,
    ims: Vec<String>,
    unasked: bool,
) -> Result<AsyncTask<BaseWork<bool>>> {
    let pack = borrowed(pack_fd).map_err(|e| e.reason.clone());
    Ok(task(move || {
        let pack = pack?;
        let base = base_of(&pack, pack_offset, pack_length)?;
        Dictionaries::new(Path::new(&dir)).typing(ims).owed(base.as_ref(), unasked).map_err(|e| e.to_string())
    }))
}
