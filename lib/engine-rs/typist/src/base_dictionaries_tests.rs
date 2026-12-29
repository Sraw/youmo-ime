//! 并入基础词库's shared part: a picked list prepared, kept, compiled and read by the keyboard's engine.

use super::*;
use crate::tests::{NOW, ZONE, pack};
use crate::typist::Key;
use std::io::Cursor;
use youmo_pack::testing::scratch;

fn base() -> Base {
    let data = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../parity/fixture.data")).unwrap();
    Base::of(Bytes::Owned(data))
}

// [text] prepared and imported as [name]: its words
fn imported(d: &Dictionaries, at: &Path, name: &str, text: &str) -> Result<i32, Refusal> {
    let lines = at.join(format!("{name}.lines"));
    let found = prepare(&mut Cursor::new(text), &format!("{name}.txt"), &lines, Some(&base()), None)?;
    d.import(&lines, name, found.words)?;
    Ok(found.words)
}

fn lines_of(gzip: &[u8]) -> Vec<String> {
    let mut lines = Vec::new();
    let read = text_lines(gzip, &mut |l| {
        lines.push(l.to_string());
        Ok::<_, ()>(())
    });
    read.unwrap();
    lines
}

#[test]
fn a_gzips_lines_read_back_and_a_damaged_ones_as_far_as_it_goes() {
    // past the piece a gzip is read in, so lines are cut by its end; the last ends in no line break
    let text = (0..20_000).map(|i| format!("甲乙 jia'yi {i}\r\n\n")).collect::<String>() + "丙 bing 0";
    let whole: Vec<String> = text.lines().map(str::to_string).collect();
    let g = gzip(text.as_bytes());
    assert_eq!(lines_of(&g), whole);
    let part = lines_of(&g[..g.len() / 2]);
    let (last, full) = part.split_last().unwrap();
    assert!(
        full.len() > 1000
            && full == &whole[..full.len()]
            && whole[full.len()].starts_with(last.trim_end_matches('\u{fffd}'))
    );
    assert_eq!(lines_of(b"not a gzip"), Vec::<String>::new());
    assert_eq!(lines_of(&gzip(b"a \xff\xe7\x94\n\xe7")), ["a \u{fffd}\u{fffd}", "\u{fffd}"]);
}

// a restored source of one line that inflates to a gigabyte: held whole, it would end the process at every look
#[test]
fn a_line_no_import_writes_is_skipped_and_those_beside_it_kept() {
    let at = "甲乙 jia'yi 1\n";
    let most = "a".repeat(MAX_KEPT_LINE);
    // cut by a piece's end or not, first, between and last
    for long in [MAX_KEPT_LINE + 1, 1 << 16, 1 << 20] {
        let long = "a".repeat(long);
        for (text, kept) in [
            (format!("{long}\n{at}{long}\n{most}\n{at}{long}"), vec![at.trim_end(), &most, at.trim_end()]),
            (long.clone(), vec![]),
        ] {
            let g = gzip(text.as_bytes());
            assert_eq!(lines_of(&g), kept);
            assert_eq!(source_lines(&g, usize::MAX).0, kept.len());
        }
    }
}

#[test]
fn lines_are_counted_a_piece_at_a_time_as_the_whole_text_reads() {
    let texts: [&[u8]; 9] = [
        "甲乙 jia'yi 0\n# 注\n\n\u{3000}\u{3000}\n  \r\n丙\r\n#x".as_bytes(),
        b"",
        b"\n\n",
        "\u{feff}# a\n\u{3000}b".as_bytes(),
        b"a\xff\n \xe3\x80\n\xe3\x80\x80 \n",
        "\u{3000}\u{3000}\u{3000}\u{3000}\u{3000}\u{3000}丁\n".as_bytes(),
        b"\xe3",
        b" \t\n#\n x",
        b"\x0b\n\x0b\x0c a\x0b\n",
    ];
    for text in texts {
        let whole =
            String::from_utf8_lossy(text).lines().filter(|l| !l.trim().is_empty() && !l.starts_with('#')).count();
        for piece in 1..=text.len().max(1) {
            let mut lines = LineCount::default();
            text.chunks(piece).for_each(|c| lines.take(c));
            assert_eq!(lines.total(), whole, "{text:?} in pieces of {piece}");
        }
    }
    let mut lines = LineCount::default();
    let text = "甲乙 jia'yi 0\n".repeat(1000);
    assert!(!inflated(&gzip(text.as_bytes()), &mut |p| {
        lines.take(p);
        true
    }));
    assert_eq!(lines.total(), 1000);
}

#[test]
fn a_source_past_the_limit_is_counted_only_as_far_as_it() {
    let bomb = gzip("a\n".repeat(1 << 20).as_bytes());
    assert_eq!(source_lines(&bomb, usize::MAX), (1 << 20, false));
    // inflate's pieces are at most 64 KiB: the one that passes 1 KiB is the last read
    let (n, _) = source_lines(&bomb, 1 << 10);
    assert!(n > 0 && n <= 1 << 15, "{n}");
}

// @Uat("WD-14e")
#[test]
fn names_are_the_files_without_their_extension() {
    assert_eq!(dictionary_name("网络流行新词.scel").as_deref(), Some("网络流行新词"));
    assert_eq!(dictionary_name("dir/a.b.txt").as_deref(), Some("a.b"));
    assert_eq!(dictionary_name(".txt"), None);
    assert_eq!(dictionary_name("luna_pinyin.Dict.yaml").as_deref(), Some("luna_pinyin"));
    assert_eq!(dictionary_name("词.dict.yaml").as_deref(), Some("词"));
    assert_eq!(dictionary_name(".dict.yaml"), None);
    assert_eq!(name_of("a.txt.gz.disable"), "a");
    assert_eq!(name_of("a.txt"), "a");
}

#[test]
fn an_import_is_kept_compiled_read_by_the_engine_and_turned_off() {
    let at = scratch("base-dicts");
    let d = Dictionaries::new(&at.join("pinyin/dictionaries"));
    let none = d.seen(Some(&base())).unwrap();
    assert!(none.dictionary.is_none() && none.token.is_empty() && !none.stale && !none.pending, "{none:?}");
    let words = imported(&d, &at, "mine", "好你 ni hao 1\n乲义 ni hao 1\n").unwrap();
    assert_eq!(words, 2);
    assert_eq!(d.list().unwrap(), [BaseDictionary { name: "mine".into(), on: true, words: 2, missing: Missing::None }]);
    let seen = d.seen(Some(&base())).unwrap();
    assert!(seen.pending && seen.dictionary.is_none(), "{seen:?}");
    let made = d.make(Some(&base())).unwrap().unwrap();
    assert_eq!((made.words, made.unread), (2, 0));
    assert_eq!(d.make(Some(&base())).unwrap(), None, "already of them");
    let seen = d.seen(Some(&base())).unwrap();
    assert!(!seen.pending && !seen.stale && seen.token.starts_with("merged.ymd "), "{seen:?}");
    assert!(d.seen(None).unwrap().stale, "compiled against a pack");
    // the keyboard's engine offers the words
    let mut t = Typist::open(&pack("base-dicts-pack"), None, ZONE, NOW).unwrap();
    let before = { "nihao".chars().map(|c| t.key(Key::Char(c), true).unwrap()).last().unwrap().candidates };
    t.reset().unwrap();
    t.set_additions_merged("", "", "", &seen).unwrap();
    let after = "nihao".chars().map(|c| t.key(Key::Char(c), true).unwrap()).last().unwrap().candidates;
    assert!(!before.contains(&"好你".to_string()) && after.contains(&"好你".to_string()), "{before:?} {after:?}");
    // off: nothing on, the file deleted
    assert!(d.turn("mine", false).unwrap());
    assert!(!d.list().unwrap()[0].on);
    assert_eq!(d.make(Some(&base())).unwrap(), None);
    assert!(!at.join("pinyin/dictionaries").join(FILE).exists());
    assert!(d.turn("mine", true).unwrap());
    assert!(d.make(Some(&base())).unwrap().is_some());
    assert!(d.delete("mine").unwrap());
    assert_eq!(d.list().unwrap(), []);
    assert!(!d.turn("mine", true).unwrap(), "not there");
}

#[test]
fn imports_are_refused_before_anything_is_kept() {
    let at = scratch("base-dicts-refused");
    let d = Dictionaries::new(&at.join("dicts"));
    imported(&d, &at, "a", "乲么 ni hao 1\n").unwrap();
    assert!(matches!(imported(&d, &at, "a", "乲义 ni hao 1\n"), Err(Refusal::Taken)));
    let lines = at.join("a.lines");
    assert!(matches!(d.import(&lines, "b", MAX_WORDS as i32), Err(Refusal::Format(Reason::TooMany))));
    assert!(matches!(d.import(&lines, "b", 0), Err(Refusal::NoWords)));
    assert!(matches!(d.import(&lines, "../b", 1), Err(Refusal::Name)));
    let refused = prepare(&mut Cursor::new(b"\x00\x01binary"), "x.txt", &at.join("x"), None, None);
    assert!(matches!(refused, Err(Refusal::Format(Reason::Binary))), "{refused:?}");
    assert_eq!(d.list().unwrap().len(), 1);
}

#[test]
fn a_dictionary_kept_on_and_off_keeps_the_newer_and_an_older_text_is_converted() {
    let at = scratch("base-dicts-settle");
    let dir = at.join("dicts");
    std::fs::create_dir_all(&dir).unwrap();
    let d = Dictionaries::new(&dir);
    std::fs::write(dir.join("a.txt.gz"), gzip("乲么 ni'hao 1\n".as_bytes())).unwrap();
    std::fs::write(dir.join("a.txt.gz.disable"), gzip("乲么 ni'hao 1\n".as_bytes())).unwrap();
    set_time(&dir.join("a.txt.gz"), 1_000_000);
    set_time(&dir.join("a.txt.gz.disable"), 2_000_000);
    std::fs::write(dir.join("b.txt"), "乲义 ni'hao 1\n乲么 ni'hao 2\n").unwrap();
    let list = d.list().unwrap();
    assert_eq!(
        list,
        [
            BaseDictionary { name: "a".into(), on: false, words: 1, missing: Missing::None },
            BaseDictionary { name: "b".into(), on: true, words: 2, missing: Missing::None }
        ]
    );
    let made = d.make(None).unwrap().unwrap();
    assert_eq!(made.words, 2);
    assert!(dir.join("b.txt.gz").exists() && !dir.join("b.txt").exists());
}

#[test]
fn a_text_on_is_owed_till_it_is_converted() {
    let dir = scratch("base-dicts-text").join("dicts");
    std::fs::create_dir_all(&dir).unwrap();
    let d = Dictionaries::new(&dir);
    std::fs::write(dir.join("b.txt.disable"), "乲义 ni'hao 1\n").unwrap();
    assert!(!d.seen(None).unwrap().pending, "off: none of its words");
    fs::rename(dir.join("b.txt.disable"), dir.join("b.txt")).unwrap();
    assert!(d.seen(None).unwrap().pending, "none compiled");
    d.make(None).unwrap().unwrap();
    assert!(!d.seen(None).unwrap().pending);
    std::fs::write(dir.join("c.txt"), "乲么 ni'hao 2\n").unwrap();
    assert!(d.seen(None).unwrap().pending, "beside a compiled file");
    assert_eq!(d.make(None).unwrap().unwrap().words, 2);
    assert!(!d.seen(None).unwrap().pending);
}

#[test]
fn what_ended_its_process_is_done_once_more_unasked_and_what_failed_not_at_all() {
    let at = scratch("base-dicts-killed");
    let dir = at.join("dicts");
    let d = Dictionaries::new(&dir);
    imported(&d, &at, "mine", "好你 ni hao 1\n").unwrap();
    let base = base();
    let owed = |unasked| d.owed(Some(&base), unasked).unwrap();
    // a process that dies in its work leaves the mark as it was then
    let killed = || {
        let mut mark = String::new();
        d.marking(Some(&base), || {
            mark = d.marked().unwrap();
            Ok(())
        })
        .unwrap();
        fs::write(dir.join(FAILED), mark).unwrap();
    };
    let left = [dir.join(".merged.ymd.build"), dir.join("merged.ymd.tmp")];
    let texts: [&dyn Fn(); 2] = [&|| {}, &|| fs::write(dir.join("old.txt"), "乲么 ni'hao 2\n").unwrap()];
    for (i, more) in texts.iter().enumerate() {
        more();
        assert!(owed(true), "{i}");
        killed();
        assert!(owed(true), "{i}: killed once");
        killed();
        fs::create_dir(&left[0]).unwrap();
        fs::write(&left[1], "half").unwrap();
        assert!(!owed(true) && owed(false), "{i}: killed twice, the page's alone");
        assert!(left.iter().all(|f| !f.exists()), "{i}: not left for a make that is not to come");
    }
    // asked for it is done, and nothing kept of it
    assert_eq!(d.make(Some(&base)).unwrap().unwrap().words, 2);
    assert!(!owed(true) && !owed(false) && d.marked().is_none());
    // a failure is one at once; other files are tried again
    imported(&d, &at, "more", "乲义 ni hao 1\n").unwrap();
    fs::remove_file(dir.join(FILE)).unwrap();
    fs::create_dir_all(dir.join(FILE).join("in its way")).unwrap();
    assert!(owed(true));
    d.make(Some(&base)).unwrap_err();
    assert!(!owed(true) && owed(false));
    d.turn("more", false).unwrap();
    assert!(owed(true));
    fs::remove_dir_all(dir.join(FILE)).unwrap();
    assert!(d.make(Some(&base)).unwrap().is_some() && !owed(false));
}

#[test]
fn a_killed_compiles_files_and_mark_go_though_there_is_nothing_to_compile() {
    let at = scratch("base-dicts-swept");
    let dir = at.join("dicts");
    let d = Dictionaries::new(&dir);
    imported(&d, &at, "mine", "好你 ni hao 1\n").unwrap();
    d.make(None).unwrap().unwrap();
    let work = [dir.join(".merged.ymd.build"), dir.join("merged.ymd.tmp")];
    let killed = || {
        fs::create_dir(&work[0]).unwrap();
        fs::write(work[0].join("0"), "a run").unwrap();
        fs::write(&work[1], "half").unwrap();
    };
    killed();
    d.marking(None, || fs::copy(dir.join(FAILED), at.join("mark")).map_err(|e| e.to_string())).unwrap();
    fs::copy(at.join("mark"), dir.join(FAILED)).unwrap();
    assert_eq!(d.make(None).unwrap(), None, "already of them");
    assert!(work.iter().all(|f| !f.exists()) && d.marked().is_none());
    assert!(d.delete("mine").unwrap());
    killed();
    assert_eq!(d.make(None).unwrap(), None, "none on");
    assert!(work.iter().all(|f| !f.exists()) && !dir.join(FILE).exists());
}

#[test]
fn the_keyboard_reads_only_the_compiled_files_header() {
    let at = scratch("base-dicts-header");
    let d = Dictionaries::new(&at.join("dicts"));
    imported(&d, &at, "mine", "好你 ni hao 1\n").unwrap();
    d.make(Some(&base())).unwrap().unwrap();
    let path = at.join("dicts").join(FILE);
    set_time(&path, 1_000_000);
    let whole = d.seen(Some(&base())).unwrap();
    let bytes = fs::read(&path).unwrap();
    let file = DataFile::open(&bytes, KIND_USER_DICTIONARY, dictionary_file::VERSION, false).unwrap();
    let count = u32::from_le_bytes(bytes[16..20].try_into().unwrap()) as usize;
    let (head, meta) = (HEAD + count * ENTRY, file.span(META).unwrap());
    // every byte but the header and the meta garbage, and a long garbage tail after
    let mut garbled: Vec<u8> =
        (0..bytes.len()).map(|i| if i < head || meta.contains(&i) { bytes[i] } else { 0xa5 }).collect();
    garbled.resize(bytes.len() + (8 << 20), 0x5a);
    fs::write(&path, &garbled).unwrap();
    // its time is in the token
    set_time(&path, 1_000_000);
    assert!(DictionaryFile::open(&garbled, false).is_err(), "the sections are garbage");
    let seen = d.seen(Some(&base())).unwrap();
    assert_eq!((seen.token, seen.stale, seen.pending), (whole.token, false, false));
    assert_eq!(seen.dictionary.unwrap().stamp, whole.dictionary.unwrap().stamp);
    // a header past the file, or not a dictionary's, reads as none compiled
    fs::write(&path, &bytes[..head]).unwrap();
    assert!(d.seen(Some(&base())).unwrap().dictionary.is_none());
    let mut other = bytes.clone();
    other[12] ^= 1;
    fs::write(&path, &other).unwrap();
    assert!(d.seen(Some(&base())).unwrap().dictionary.is_none());
}

// @Uat("WD-95")
#[test]
fn a_damaged_dictionary_is_listed_so_on_or_off_and_one_not_converted() {
    let at = scratch("base-dicts-damaged");
    let d = Dictionaries::new(&at.join("pinyin/dictionaries"));
    let text: String = (0..5000).map(|i| format!("好你 ni hao {i}\n")).collect();
    imported(&d, &at, "cut", &text).unwrap();
    imported(&d, &at, "none", &text).unwrap();
    imported(&d, &at, "whole", "乲义 ni hao 1\n").unwrap();
    let missing = || d.list().unwrap().into_iter().map(|d| (d.name, d.missing, d.words > 0)).collect::<Vec<_>>();
    let is = |cut, none| {
        [
            ("cut".to_string(), cut, true),
            ("none".to_string(), none, cut == Missing::None),
            ("whole".into(), Missing::None, true),
        ]
    };
    d.make(Some(&base())).unwrap().unwrap();
    assert_eq!(missing(), is(Missing::None, Missing::None));
    let gz = |name: &str| at.join("pinyin/dictionaries").join(format!("{name}.txt.gz"));
    let bytes = fs::read(gz("cut")).unwrap();
    fs::write(gz("cut"), &bytes[..bytes.len() / 2]).unwrap();
    fs::write(gz("none"), "not a gzip").unwrap();
    d.make(Some(&base())).unwrap().unwrap();
    let damaged = is(Missing::Unreadable, Missing::Unreadable);
    assert_eq!(missing(), damaged);
    // compiled by a build that noted none
    fs::remove_file(at.join("pinyin/dictionaries").join(UNREAD)).unwrap();
    assert_eq!(missing(), damaged);
    assert!(at.join("pinyin/dictionaries").join(UNREAD).exists());
    d.turn("cut", false).unwrap();
    d.make(Some(&base())).unwrap();
    assert_eq!(missing(), damaged);
    // its last bytes gone alone
    fs::write(gz("whole"), &fs::read(gz("whole")).unwrap()[..20]).unwrap();
    assert_eq!(missing()[2].1, Missing::None, "as compiled");
    d.make(Some(&base())).unwrap();
    assert_eq!(missing()[2].1, Missing::Unreadable);
    d.delete("whole").unwrap();
    imported(&d, &at, "whole", "乲义 ni hao 1\n").unwrap();
    assert_eq!(missing()[2].1, Missing::None, "not compiled yet");
    // put in again, it is whole
    d.delete("cut").unwrap();
    imported(&d, &at, "cut", &text).unwrap();
    d.make(Some(&base())).unwrap();
    assert_eq!(missing()[0].1, Missing::None);
}

#[test]
fn a_bit_gone_wrong_in_a_dictionary_is_noticed() {
    let text: String = (0..100).map(|i| format!("好你 ni hao {i}\n")).collect();
    let good = gzip(text.as_bytes());
    assert_eq!(source_lines(&good, MAX_KEPT_TEXT), (100, false));
    // past the header, whose date and system say nothing of the text
    let unnoticed = (80..good.len() * 8)
        .filter(|bit| {
            let mut bad = good.clone();
            bad[bit / 8] ^= 1 << (bit % 8);
            let mut read = Vec::new();
            let damaged = inflated(&bad, &mut |piece| {
                read.extend_from_slice(piece);
                true
            });
            // the last bits of the last byte are nobody's
            !damaged && read != text.as_bytes()
        })
        .count();
    assert_eq!(unnoticed, 0);
}

// @Uat("WD-95")
#[test]
fn a_text_that_was_not_converted_is_listed_so_once_it_failed() {
    let at = scratch("base-dicts-unconverted");
    let dir = at.join("pinyin/dictionaries");
    let d = Dictionaries::new(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("old.txt"), "好你 ni hao 1\n").unwrap();
    assert_eq!(d.list().unwrap()[0].missing, Missing::None);
    // where its gzip would be written
    fs::create_dir(dir.join("old.txt.gz.tmp")).unwrap();
    assert!(d.make(Some(&base())).is_err());
    assert_eq!(d.list().unwrap()[0].missing, Missing::Unconverted);
    fs::remove_dir(dir.join("old.txt.gz.tmp")).unwrap();
    d.make(Some(&base())).unwrap();
    assert_eq!(d.list().unwrap()[0].missing, Missing::None);
}

fn names(dir: &Path) -> Vec<String> {
    let mut all: Vec<String> =
        fs::read_dir(dir).unwrap().map(|f| f.unwrap().file_name().into_string().unwrap()).collect();
    all.sort();
    all
}

#[test]
fn an_import_cancelled_at_any_step_or_not_compiled_in_leaves_nothing_behind() {
    let at = scratch("base-cancelled");
    let d = Dictionaries::new(&at.join("dicts"));
    imported(&d, &at, "先", "氪喵\tke miao\t5\n").unwrap();
    d.make(Some(&base())).unwrap();
    let before = names(&d.dir);
    let compiled = fs::read(d.path(FILE)).unwrap();
    let lines = at.join("后.lines");
    let text = "灯港\tdeng gang\t5\n";
    for step in [Step::Analysing, Step::Converting] {
        let work = ImportWork::cancelled_at(step);
        let name = if step == Step::Converting { "后.scel" } else { "后.txt" };
        let read = prepare_told(&mut Cursor::new(text), name, &lines, Some(&base()), None, &work);
        assert!(matches!(read, Err(Refusal::Cancelled)), "{step:?}: {read:?}");
    }
    let words = prepare(&mut Cursor::new(text), "后.txt", &lines, Some(&base()), None).unwrap().words;
    let import = |work: &ImportWork| d.import_made(&lines, "后", words, Some(&base()), work);
    for step in [Step::Saving, Step::Compiling, Step::Merging, Step::Writing] {
        let done = import(&ImportWork::cancelled_at(step));
        assert!(matches!(done, Err(Refusal::Cancelled)), "{step:?}: {done:?}");
        assert_eq!(names(&d.dir), before, "{step:?}");
        assert_eq!(fs::read(d.path(FILE)).unwrap(), compiled, "{step:?}");
    }
    // the compile has nowhere to write
    let block = d.path(&format!("{FILE}{TMP}"));
    fs::create_dir_all(block.join("x")).unwrap();
    let done = import(&ImportWork::default());
    assert!(matches!(done, Err(Refusal::Unmade(_))), "{done:?}");
    fs::remove_dir_all(&block).unwrap();
    assert_eq!(names(&d.dir), before);
    let work = ImportWork::default();
    import(&work).unwrap();
    assert!(!work.cancellable());
    assert_eq!(d.list().unwrap().len(), 2);
}

#[test]
fn an_import_undone_whose_file_stays_says_so() {
    let at = scratch("base-stays");
    let d = Dictionaries::new(&at.join("dicts"));
    imported(&d, &at, "甲", "氪喵\tke miao\t5\n").unwrap();
    // no file, so not removed as one
    fs::create_dir_all(d.path(&text_name("甲", false))).unwrap();
    let stays = d.removed("甲");
    assert!(matches!(&stays, Err(Refusal::Io(e)) if e.to_string().contains("「甲」")), "{stays:?}");
    fs::remove_dir(d.path(&text_name("甲", false))).unwrap();
    d.removed("甲").unwrap();
    assert_eq!(names(&d.dir), Vec::<String>::new());
}

#[test]
fn the_only_dictionary_cancelled_leaves_an_empty_base() {
    let at = scratch("base-cancelled-alone");
    let d = Dictionaries::new(&at.join("dicts"));
    let lines = at.join("a.lines");
    let words = prepare(&mut Cursor::new("灯港\tdeng gang\t5\n"), "a.txt", &lines, None, None).unwrap().words;
    let done = d.import_made(&lines, "a", words, None, &ImportWork::cancelled_at(Step::Writing));
    assert!(matches!(done, Err(Refusal::Cancelled)), "{done:?}");
    assert_eq!(names(&d.dir), Vec::<String>::new());
}

const KEPT: &str = "merged.engine-wubi.ymc";

// the text pack of the engine's goldens, its base with their tables
fn with_tables(name: &str) -> (PathBuf, Base) {
    let files = Path::new(env!("CARGO_MANIFEST_DIR")).join("../parity/engine/files");
    let read = |f: &str| fs::read(files.join(f)).unwrap();
    let data = fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../parity/fixture.data")).unwrap();
    let names = ["engine/stroke.data", "engine/table/wbx.data", "engine/table/wbx98.data", "engine/table/cj.data"];
    let mut entries = vec![("manifest.json", b"{}".to_vec()), (PINYIN_DATA, data)];
    entries.extend(names.map(|f| (f, read(f))));
    let entries: Vec<(&str, &[u8])> = entries.iter().map(|(n, b)| (*n, &b[..])).collect();
    let pack = scratch(name).join("text.youmopack");
    fs::write(&pack, youmo_pack::testing::stored_zip(&entries)).unwrap();
    let base = Base::of_pack(&pack).unwrap();
    (pack, base)
}

// the first two strokes of each of [word]'s characters, split
fn split_strokes(base: &Base, word: &str) -> String {
    let data = &base.tables.iter().find(|t| t.0 == im::STROKE).unwrap().1;
    let table = CodeTable::open(data, false).unwrap();
    let of = |c: char| {
        let at = (0..table.size()).find(|&i| String::from_utf16_lossy(&table.text(i)) == c.to_string()).unwrap();
        String::from_utf16_lossy(&table.code(at)).chars().take(2).collect::<String>()
    };
    word.chars().map(of).collect::<Vec<_>>().join("'")
}

// @Uat("TBL-144")
#[test]
fn the_app_indexes_the_merged_words_for_the_input_methods_on_and_the_keyboard_types_them() {
    let (pack, base) = with_tables("base-indexed-pack");
    let at = scratch("base-indexed");
    let dir = at.join("dicts");
    let typing = |ims: &[&str]| Dictionaries::new(&dir).typing(ims.iter().map(|s| s.to_string()).collect());
    let there = || names(&dir).into_iter().filter(|f| is_index(f)).collect::<Vec<_>>();
    // the keyboard's own, which makes nothing and owes nothing
    let keyboard = Dictionaries::new(&dir);
    let word = "乲义么义乲";
    let keys = split_strokes(&base, word);
    let types = || {
        let mut t = Typist::open(&pack, None, ZONE, NOW).unwrap();
        t.set_method(im::STROKE, true).unwrap();
        t.set_additions_merged("", "", "", &keyboard.seen(Some(&base)).unwrap()).unwrap();
        keys.chars().for_each(|c| _ = t.key(Key::Char(c), true).unwrap());
        t.candidates(0, 100).unwrap().contains(&word.to_string())
    };
    imported(&typing(&[]), &at, "mine", &format!("{word} ni hao ni hao ni 1\n")).unwrap();
    // as 0.8.0 left it: compiled, no index
    typing(&[im::PINYIN]).make(Some(&base)).unwrap().unwrap();
    assert!(there().is_empty() && !types());
    let before = keyboard.seen(Some(&base)).unwrap().token;
    let both = typing(&[im::PINYIN, im::WUBI, im::STROKE]);
    assert!(both.owed(Some(&base), true).unwrap() && !keyboard.owed(Some(&base), true).unwrap());
    assert_eq!(both.make(Some(&base)).unwrap(), None, "no word compiled again");
    assert_eq!(there(), [KEPT, "merged.engine-wubi98.ymc", tables::STROKES_INDEX]);
    assert!(!both.owed(Some(&base), false).unwrap() && both.marked().is_none());
    assert_ne!(keyboard.seen(Some(&base)).unwrap().token, before, "the keyboard reads them");
    assert!(types());
    // another import is theirs too; an input method taken off leaves no file
    imported(&both, &at, "more", "乲义 ni hao 1\n").unwrap();
    both.make(Some(&base)).unwrap().unwrap();
    assert!(!both.owed(Some(&base), false).unwrap() && types());
    let strokes = typing(&[im::STROKE]);
    imported(&strokes, &at, "last", "么义 ni hao 1\n").unwrap();
    strokes.make(Some(&base)).unwrap().unwrap();
    assert_eq!(there(), [tables::STROKES_INDEX]);
    // they go with the words
    for name in ["mine", "more", "last"] {
        assert!(strokes.delete(name).unwrap());
    }
    strokes.make(Some(&base)).unwrap();
    assert!(there().is_empty() && !dir.join(INDEXED).exists());
}

#[test]
fn a_damaged_compiled_file_made_again_is_read_by_the_keyboard_running() {
    let (pack, base) = with_tables("base-damaged-pack");
    let at = scratch("base-damaged");
    let d = Dictionaries::new(&at.join("dicts"));
    imported(&d, &at, "mine", "乲义 ni hao 1\n").unwrap();
    d.make(Some(&base)).unwrap().unwrap();
    let mut wrong = fs::read(d.path(FILE)).unwrap();
    // in its middle: the header, by which it is seen, is whole
    let at = wrong.len() - 1;
    wrong[at] ^= 1;
    fs::write(d.path(FILE), &wrong).unwrap();
    set_time(&d.path(FILE), 1_000_000);
    let damaged = d.seen(Some(&base)).unwrap();
    let mut t = Typist::open(&pack, None, ZONE, NOW).unwrap();
    let _ = t.set_additions_merged("", "", "", &damaged);
    assert!(d.make(Some(&base)).unwrap().is_some());
    let mended = d.seen(Some(&base)).unwrap();
    assert_ne!(mended.token, damaged.token);
    t.set_additions_merged("", "", "", &mended).unwrap();
    "nihao".chars().for_each(|c| _ = t.key(Key::Char(c), true).unwrap());
    assert!(t.candidates(0, 100).unwrap().contains(&"乲义".to_string()));
}

#[test]
fn an_index_that_cannot_be_made_costs_its_words_alone_and_is_tried_again_as_asked() {
    let (_, base) = with_tables("base-unindexed-pack");
    let at = scratch("base-unindexed");
    let d = Dictionaries::new(&at.join("dicts")).typing(vec![im::WUBI.into(), im::STROKE.into()]);
    imported(&d, &at, "mine", "乲义 ni hao 1\n").unwrap();
    let in_its_way = d.path(tables::STROKES_INDEX);
    fs::create_dir_all(in_its_way.join("full")).unwrap();
    assert_eq!(d.make(Some(&base)).unwrap().unwrap().words, 1);
    let seen = d.seen(Some(&base)).unwrap();
    assert!(seen.dictionary.is_some() && !seen.pending && seen.unindexed);
    assert!(d.path(KEPT).exists());
    assert!(!d.owed(Some(&base), true).unwrap() && d.owed(Some(&base), false).unwrap());
    fs::remove_dir_all(&in_its_way).unwrap();
    d.make(Some(&base)).unwrap();
    assert!(in_its_way.is_file() && !d.owed(Some(&base), false).unwrap());
    // killed twice at it: the page's alone
    fs::remove_file(d.path(INDEXED)).unwrap();
    assert!(d.owed(Some(&base), true).unwrap());
    fs::write(d.path(FAILED), d.work_stamp(Some(&base)).unwrap()).unwrap();
    assert!(!d.owed(Some(&base), true).unwrap() && d.owed(Some(&base), false).unwrap());
}

#[test]
fn an_index_that_fits_no_more_or_is_damaged_is_owed_and_made_again() {
    let (_, mut base) = with_tables("base-stale-index-pack");
    let at = scratch("base-stale-index");
    let d = Dictionaries::new(&at.join("dicts")).typing(vec![im::WUBI.into(), im::STROKE.into()]);
    imported(&d, &at, "mine", "乲义么义乲 ni hao ni hao ni 1\n").unwrap();
    d.make(Some(&base)).unwrap().unwrap();
    let files = [(im::WUBI, KEPT), (im::STROKE, tables::STROKES_INDEX)];
    let read = |f: &str| fs::read(d.path(f)).unwrap();
    let whole = files.map(|f| read(f.1));
    let owed = |base: &Base| d.owed(Some(base), true).unwrap();
    let token = || d.seen(None).unwrap().token;
    let made_again = |base: &Base, why: &str| {
        let before = token();
        assert!(owed(base), "{why}");
        assert_eq!(d.make(Some(base)).unwrap(), None, "{why}: no word compiled again");
        assert!(!owed(base) && d.marked().is_none(), "{why}");
        assert_ne!(token(), before, "{why}: the keyboard is told");
    };
    assert!(!owed(&base));
    for ((im, file), whole) in files.iter().zip(&whole) {
        fs::write(d.path(file), &whole[..whole.len() / 2]).unwrap();
        made_again(&base, &format!("{im} cut short"));
        assert_eq!(read(file), *whole);
        fs::remove_file(d.path(file)).unwrap();
        made_again(&base, &format!("{im} gone"));
        assert_eq!(read(file), *whole);
        // of an earlier format, in the file's head and the note
        let mut old = whole.clone();
        old[4..8].iter_mut().for_each(|b| *b = 0);
        fs::write(d.path(file), &old).unwrap();
        let line = d.index_line(im, &base.tables.iter().find(|t| t.0 == *im).unwrap().1).unwrap();
        let note = fs::read_to_string(d.path(INDEXED)).unwrap();
        let old_line = line.replacen(&format!("{im} "), &format!("{im} 0"), 1);
        let lines: Vec<&str> =
            note.lines().map(|l| if l.starts_with(&format!("{im} ")) { &old_line } else { l }).collect();
        fs::write(d.path(INDEXED), lines.join("\n")).unwrap();
        made_again(&base, &format!("{im} of another format"));
        assert_eq!(read(file), *whole);
        // a byte gone wrong is only seen as it is opened whole
        let mut wrong = whole.clone();
        *wrong.last_mut().unwrap() ^= 1;
        fs::write(d.path(file), &wrong).unwrap();
        d.make(Some(&base)).unwrap();
        assert_eq!(read(file), *whole, "{im}");
        assert!(!owed(&base));
    }
    // a later pack's strokes and 五笔 table, its pinyin the same: some other table's bytes
    let cangjie = base.tables.iter().find(|t| t.0 == im::CANGJIE).unwrap().1.clone();
    let strokes = fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../parity/reading/stroke.data")).unwrap();
    for (im, bytes) in [(im::STROKE, strokes.into()), (im::WUBI, cangjie)] {
        base.tables.iter_mut().find(|t| t.0 == im).unwrap().1 = bytes;
        let before = read(files.iter().find(|f| f.0 == im).unwrap().1);
        made_again(&base, &format!("{im} of another pack"));
        assert_ne!(read(files.iter().find(|f| f.0 == im).unwrap().1), before, "{im}");
    }
    // nothing to do: the note, and so the keyboard, left as they are
    let before = token();
    d.make(Some(&base)).unwrap();
    assert_eq!(token(), before);
}
