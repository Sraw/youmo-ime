//! 并入基础词库 for the app (Android's 拼音词库 page, its base half): the typist's base dictionaries
//! (`base_dictionaries`) under the host data's `pinyin/dictionaries`. Each call is slow for a large dictionary: Swift
//! runs them off the main thread, one at a time. The keyboard reads the compiled file when told (`set_additions_merged`).

use crate::import_door::ImportWork;
use crate::{TypingError, failed};
use std::fs::File;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;
use youmo_engine::text::charset::Charset;
use youmo_engine::user::dictionary_format::{Detected, Order, Reading, Source, Weight};
use youmo_typist::base_dictionaries::{self, Base, Dictionaries, Missing, Refusal};
use youmo_typist::typist::Typist;

/// What reading a picked file found: `refused` (a `DictionaryFormat.Reason`'s name, `OWN` the user dictionary's own
/// export, `NAME`, `TAKEN`, `EMPTY` for no words, `UNMADE` for one that did not compile in, `CANCELLED`, `IO` with `message`), else what it is, for the confirming dialog:
/// `charset` a text not UTF-8's (GBK, UTF-16), `reading` and `weight` the Kotlin enums' names.
#[derive(Debug, Default, PartialEq, uniffi::Record)]
pub struct BasePicked {
    pub refused: Option<String>,
    pub message: String,
    pub rime: bool,
    pub charset: Option<String>,
    pub pinyin_first: bool,
    pub reading: String,
    pub weight: String,
    pub words: i32,
    pub guessed: i32,
    pub text_only: i32,
    pub unguessed: i32,
    pub unread: i32,
}

/// What of a dictionary is not in the base though its file is there ([Missing]).
#[derive(Debug, PartialEq, uniffi::Enum)]
pub enum BaseMissing {
    /// Damaged: `words` are those before the damage.
    Unreadable,
    /// An older build's, not converted.
    Unconverted,
}

/// A dictionary as the page lists it: `words` as compiled in, its file's lines where it is off or not compiled.
#[derive(Debug, PartialEq, uniffi::Record)]
pub struct BaseDictionaryRow {
    pub name: String,
    pub on: bool,
    pub words: i32,
    pub missing: Option<BaseMissing>,
}

/// A compile's counts; `made` false where nothing needed compiling.
#[derive(Debug, PartialEq, uniffi::Record)]
pub struct BaseMade {
    pub made: bool,
    pub words: i32,
    pub in_base: i32,
    pub unread: i32,
}

fn refused(r: Refusal) -> BasePicked {
    let (reason, message) = match r {
        Refusal::Format(r) => (r.name(), String::new()),
        Refusal::OwnExport => ("OWN", String::new()),
        Refusal::Name => ("NAME", String::new()),
        Refusal::Taken => ("TAKEN", String::new()),
        Refusal::NoWords => ("EMPTY", String::new()),
        Refusal::Unmade(e) => ("UNMADE", e),
        Refusal::Cancelled => ("CANCELLED", String::new()),
        Refusal::Io(e) => ("IO", e.to_string()),
    };
    BasePicked { refused: Some(reason.into()), message, ..BasePicked::default() }
}

fn detected(d: &Detected) -> BasePicked {
    BasePicked {
        rime: d.source == Source::Rime,
        charset: match d.charset {
            Charset::Utf8 => None,
            Charset::Gb18030 => Some("GBK".into()),
            Charset::Utf16Le | Charset::Utf16Be => Some("UTF-16".into()),
        },
        pinyin_first: d.order == Some(Order::PinyinFirst),
        reading: match d.reading {
            Reading::Apostrophes => "APOSTROPHES",
            Reading::Spaces => "SPACES",
            Reading::RunTogether => "RUN_TOGETHER",
            Reading::None => "NONE",
        }
        .into(),
        weight: match d.weight {
            Weight::Probability => "PROBABILITY",
            Weight::Count => "COUNT",
            Weight::Log => "LOG",
            Weight::None => "NONE",
        }
        .into(),
        words: d.words,
        guessed: d.guessed,
        text_only: d.text_only,
        unguessed: d.unguessed,
        unread: d.unread,
        ..BasePicked::default()
    }
}

// the text pack's pinyin data; none where it holds none or is not there (its words then are not told apart)
fn base_of(pack: Option<&str>) -> Option<Base> {
    pack.and_then(|p| Base::of_pack(Path::new(p)).ok())
}

/// The name a picked file is kept under (its extension off), to ask about one already there before reading it all.
#[uniffi::export]
pub fn base_name(file_name: String) -> Option<String> {
    base_dictionaries::dictionary_name(&file_name)
}

/// The picked file at [path], named [name], read through for the base into [out] (nothing kept there when refused); a
/// word without pinyin given its reading by an engine on the text pack at [pack], which learns nothing.
#[uniffi::export]
pub fn base_prepare(
    path: String,
    name: String,
    out: String,
    pack: Option<String>,
    work: Arc<ImportWork>,
) -> BasePicked {
    let mut input = match File::open(&path) {
        Ok(f) => f,
        Err(e) => return refused(Refusal::Io(e)),
    };
    let base = base_of(pack.as_deref());
    let typist = pack.as_deref().and_then(|p| Typist::open(Path::new(p), None, 0, Duration::ZERO).ok());
    let found = match typist.as_ref() {
        Some(t) => {
            let mut guess = |w: &str| t.pinyin_of(w).ok().flatten();
            base_dictionaries::prepare_told(
                &mut input,
                &name,
                Path::new(&out),
                base.as_ref(),
                Some(&mut guess),
                &work.0,
            )
        }
        None => base_dictionaries::prepare_told(&mut input, &name, Path::new(&out), base.as_ref(), None, &work.0),
    };
    if let Some(mut t) = typist {
        let _ = t.close(0);
    }
    match found {
        Ok(d) => detected(&d),
        Err(r) => {
            let _ = std::fs::remove_file(&out);
            refused(r)
        }
    }
}

/// The dictionaries in [dir], by name.
#[uniffi::export]
pub fn base_dictionaries(dir: String) -> Result<Vec<BaseDictionaryRow>, TypingError> {
    let list = Dictionaries::new(Path::new(&dir)).list().map_err(|e| failed(e.to_string()))?;
    let missing = |m| match m {
        Missing::None => None,
        Missing::Unreadable => Some(BaseMissing::Unreadable),
        Missing::Unconverted => Some(BaseMissing::Unconverted),
    };
    let row = |d: base_dictionaries::BaseDictionary| BaseDictionaryRow {
        name: d.name,
        on: d.on,
        words: d.words,
        missing: missing(d.missing),
    };
    Ok(list.into_iter().map(row).collect())
}

/// [base_prepare]'s [lines], [words] of them, kept in [dir] as [name], on, and compiled in for the text pack at [pack]; refused as
/// [base_prepare] says, and then nothing of it stays. [ims]: as [base_make].
#[uniffi::export]
pub fn base_import(
    dir: String,
    lines: String,
    name: String,
    words: i32,
    pack: Option<String>,
    ims: Vec<String>,
    work: Arc<ImportWork>,
) -> Option<BasePicked> {
    let base = base_of(pack.as_deref());
    let dictionaries = Dictionaries::new(Path::new(&dir)).typing(ims);
    dictionaries.import_made(Path::new(&lines), &name, words, base.as_ref(), &work.0).err().map(refused)
}

/// [name] turned [on] or off: none when done, else refused (`GONE` where it is not there, `TOO_MANY` past what the
/// compiler takes) as [base_prepare] says.
#[uniffi::export]
pub fn base_turn(dir: String, name: String, on: bool) -> Option<BasePicked> {
    if !named(&name) {
        return Some(BasePicked { refused: Some("GONE".into()), ..BasePicked::default() });
    }
    match Dictionaries::new(Path::new(&dir)).turn(&name, on) {
        Ok(true) => None,
        Ok(false) => Some(BasePicked { refused: Some("GONE".into()), ..BasePicked::default() }),
        Err(r) => Some(refused(r)),
    }
}

// a name the page listed, as an import names one: never a path out of the directory
fn named(name: &str) -> bool {
    base_dictionaries::dictionary_name(&format!("{name}.txt")).as_deref() == Some(name)
}

/// [name]'s files deleted; false where one stays.
#[uniffi::export]
pub fn base_delete(dir: String, name: String) -> Result<bool, TypingError> {
    if !named(&name) {
        return Err(failed(format!("{name}: not a dictionary's name")));
    }
    Dictionaries::new(Path::new(&dir)).delete(&name).map_err(|e| failed(e.to_string()))
}

/// The dictionaries on in [dir] compiled for the text pack at [pack], where they are not already (a new pack, an
/// import, a turn), and indexed for the code tables and 笔画 among [ims], the input methods on; the files deleted where none
/// is on.
#[uniffi::export]
pub fn base_make(dir: String, pack: Option<String>, ims: Vec<String>) -> Result<BaseMade, TypingError> {
    let base = base_of(pack.as_deref());
    Ok(match Dictionaries::new(Path::new(&dir)).typing(ims).make(base.as_ref()).map_err(failed)? {
        Some(m) => BaseMade { made: true, words: m.words, in_base: m.in_base, unread: m.unread },
        None => BaseMade { made: false, words: 0, in_base: 0, unread: 0 },
    })
}

/// Whether [base_make] has something to do that did not fail, or end the app twice, before.
#[uniffi::export]
pub fn base_owed(dir: String, pack: Option<String>, ims: Vec<String>) -> Result<bool, TypingError> {
    let base = base_of(pack.as_deref());
    Dictionaries::new(Path::new(&dir)).typing(ims).owed(base.as_ref(), true).map_err(|e| failed(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir() -> tempfile::TempDir {
        tempfile::tempdir().unwrap()
    }

    #[test]
    fn a_name_that_is_a_path_is_neither_turned_nor_deleted() {
        let home = dir();
        let dicts = home.path().join("dictionaries");
        std::fs::create_dir_all(&dicts).unwrap();
        std::fs::write(home.path().join("outside.txt.gz"), b"").unwrap();
        let at = dicts.display().to_string();
        assert!(base_delete(at.clone(), "../outside".into()).is_err());
        assert_eq!(base_turn(at, "../outside".into(), false).and_then(|p| p.refused).as_deref(), Some("GONE"));
        assert!(home.path().join("outside.txt.gz").exists());
    }

    #[test]
    fn a_list_is_read_kept_turned_and_deleted() {
        let home = dir();
        let picked = home.path().join("picked.txt");
        std::fs::write(&picked, "你好\tni hao\n世界\tshi jie\n测试\tce shi\n").unwrap();
        let out = home.path().join("lines");
        let dicts = home.path().join("dictionaries").to_string_lossy().into_owned();
        let p = base_prepare(
            picked.to_string_lossy().into(),
            "专业.txt".into(),
            out.to_string_lossy().into(),
            None,
            Default::default(),
        );
        assert_eq!(p.refused, None, "{p:?}");
        assert_eq!((p.words, p.reading.as_str(), p.charset), (3, "SPACES", None));
        let name = base_name("专业.txt".into()).unwrap();
        assert_eq!(
            base_import(
                dicts.clone(),
                out.to_string_lossy().into(),
                name.clone(),
                p.words,
                None,
                vec![],
                Default::default()
            ),
            None
        );
        let again = base_import(
            dicts.clone(),
            out.to_string_lossy().into(),
            name.clone(),
            p.words,
            None,
            vec![],
            Default::default(),
        );
        assert_eq!(again.and_then(|a| a.refused).as_deref(), Some("TAKEN"));
        assert!(!base_owed(dicts.clone(), None, vec![]).unwrap());
        assert!(!base_make(dicts.clone(), None, vec![]).unwrap().made, "made by the import");
        assert_eq!(
            base_dictionaries(dicts.clone()).unwrap(),
            vec![BaseDictionaryRow { name: name.clone(), on: true, words: 3, missing: None }]
        );
        assert_eq!(base_turn(dicts.clone(), name.clone(), false), None);
        assert!(!base_dictionaries(dicts.clone()).unwrap()[0].on);
        base_make(dicts.clone(), None, vec![]).unwrap();
        assert!(base_delete(dicts.clone(), name.clone()).unwrap());
        assert!(base_dictionaries(dicts.clone()).unwrap().is_empty());
        assert_eq!(base_turn(dicts, name, true).and_then(|t| t.refused).as_deref(), Some("GONE"));
    }

    // @Uat("WD-95")
    #[test]
    fn a_damaged_dictionary_is_listed_so_on_or_off() {
        let home = dir();
        let dicts = home.path().join("dictionaries").to_string_lossy().into_owned();
        let lines = home.path().join("lines");
        std::fs::write(&lines, "你好\tni'hao\t0\n").unwrap();
        assert_eq!(
            base_import(
                dicts.clone(),
                lines.to_string_lossy().into(),
                "坏的".into(),
                1,
                None,
                vec![],
                Default::default()
            ),
            None
        );
        let mut files = std::fs::read_dir(&dicts).unwrap().map(|e| e.unwrap().path());
        let kept = files.find(|p| p.to_string_lossy().contains("坏的")).unwrap();
        std::fs::write(&kept, &std::fs::read(&kept).unwrap()[..5]).unwrap();
        for on in [false, true] {
            assert_eq!(base_turn(dicts.clone(), "坏的".into(), on), None);
            base_make(dicts.clone(), None, vec![]).unwrap();
        }
        let listed = || base_dictionaries(dicts.clone()).unwrap().remove(0);
        assert_eq!((listed().on, listed().words, listed().missing), (true, 0, Some(BaseMissing::Unreadable)));
        assert_eq!(base_turn(dicts.clone(), "坏的".into(), false), None);
        assert_eq!((listed().on, listed().missing), (false, Some(BaseMissing::Unreadable)));
    }

    #[test]
    fn a_refused_file_leaves_nothing() {
        let home = dir();
        let picked = home.path().join("picked.txt");
        std::fs::write(&picked, [0u8, 1, 2, 3, 0, 0, 0, 0xff].repeat(64)).unwrap();
        let out = home.path().join("lines");
        let p = base_prepare(
            picked.to_string_lossy().into(),
            "x.txt".into(),
            out.to_string_lossy().into(),
            None,
            Default::default(),
        );
        assert!(p.refused.is_some(), "{p:?}");
        assert!(!out.exists());
        let gone =
            base_prepare("/nowhere".into(), "x.txt".into(), out.to_string_lossy().into(), None, Default::default());
        assert_eq!(gone.refused.as_deref(), Some("IO"));
    }
}
