//! Why a skin is not converted, and the limits it is held to: what Kotlin's SogouContainerTest, SkinWiringTest,
//! SkinKindsTest and SkinFaultsTest say beside their conversions (those are the corpus's, skin_corpus.rs).
#[path = "common/skins.rs"]
mod skins;

use skins::{Fixtures, case};
use std::cell::Cell;
use std::rc::Rc;
use youmo_scene::layout::check::Sources;
use youmo_scene::skin::files::{Entries, SkinPlatform};
use youmo_scene::skin::look::SkinNote;
use youmo_scene::skin::pixels::{Pixels, SkinImage};
use youmo_scene::skin::theme::{SkinConversion, SkinOutput, theme_name};
use youmo_scene::skin::{Reason, SkinError, baidu_bda, converter, format, limits, sogou_container, xunfei};

// the corpus's skins, each under its tests' own name
const BAIDU: &str = "147b5e4cf6739efe";
const BDA: &str = "24c3efb9809624c5";
const SOGOU: &str = "3bb176d88981e4a5";

/// SogouFixtures.Sealed: the payload masked, its length before it; [asked] what may be inflated.
#[derive(Default)]
struct Sealed {
    asked: Cell<i32>,
}

impl SkinPlatform for Sealed {
    fn image(&self, b: &[u8]) -> Option<Rc<dyn SkinImage>> {
        Fixtures.image(b)
    }

    fn legacy_text(&self, _: &[u8]) -> String {
        String::new()
    }

    fn sogou_plain(&self, c: &[u8], max: i32) -> Result<Option<Vec<u8>>, SkinError> {
        self.asked.set(max);
        let plain: Vec<u8> = c[8..].iter().map(|b| b ^ 0x5A).collect();
        let raw = u32::from_le_bytes(plain[..4].try_into().unwrap()) as usize;
        if raw != plain.len() - 4 {
            return Ok(None);
        }
        if raw as i64 > max as i64 {
            Err(SkinError::new(Reason::UnpackedTooBig))
        } else {
            Ok(Some(plain[4..].to_vec()))
        }
    }
}

fn word(n: usize) -> [u8; 4] {
    (n as u32).to_le_bytes()
}

// SogouFixtures.payload: [slots] offsets, which [index] makes from the entries' own
fn payload(entries: &[(&str, &[u8])], slots: usize, index: impl Fn(&[usize]) -> Vec<usize>) -> Vec<u8> {
    let from = 8 + 4 * slots;
    let (mut offsets, mut bodies) = (Vec::new(), Vec::new());
    for (name, data) in entries {
        offsets.push(from + bodies.len());
        let name: Vec<u8> = name.encode_utf16().flat_map(u16::to_le_bytes).collect();
        for part in [&word(name.len())[..], &name[..], &word(data.len())[..], data] {
            bodies.extend_from_slice(part);
        }
    }
    let list = index(&offsets);
    assert_eq!(list.len(), slots);
    let mut out = [word(0), word(4 * slots)].concat();
    out.extend(list.into_iter().flat_map(word));
    out.extend(bodies);
    out
}

fn whole(entries: &[(&str, &[u8])]) -> Vec<u8> {
    payload(entries, entries.len(), <[usize]>::to_vec)
}

fn seal(payload: &[u8], stated: usize) -> Vec<u8> {
    let plain = [&word(stated)[..], payload].concat();
    [&b"Skin"[..], &word(3), &plain.iter().map(|b| b ^ 0x5A).collect::<Vec<u8>>()].concat()
}

fn sealed(payload: &[u8]) -> Vec<u8> {
    seal(payload, payload.len())
}

fn open(b: &[u8]) -> Result<Entries, SkinError> {
    sogou_container::open(b, &Sealed::default(), limits::MAX_TOTAL_BYTES)
}

fn said<T>(r: Result<T, SkinError>) -> (Reason, String) {
    let e = r.err().expect("refused");
    (e.reason, e.detail)
}

fn files(all: &[(&str, &[u8])]) -> Entries {
    all.iter().map(|(n, b)| (n.to_string(), b.to_vec())).collect()
}

fn names(e: &Entries) -> Vec<&str> {
    e.names().collect()
}

#[test]
fn the_header_tells_a_container() {
    assert!(sogou_container::is_container(b"Skin\x03"));
    assert!(!sogou_container::is_container(b"Ski"));
    assert!(!sogou_container::is_container(b"PK\x03\x04"));
    assert_eq!(said(open(b"PK\x03\x04junk")).0, Reason::SogouEncrypted);
}

#[test]
fn a_containers_files_come_out_by_their_names() {
    let p = Sealed::default();
    let made = sealed(&whole(&[("phoneTheme.ini", b"[General]"), ("1080\\day\\键.png", &[1, 2]), ("/a..png", &[3])]));
    let got = sogou_container::open(&made, &p, limits::MAX_TOTAL_BYTES).unwrap();
    assert_eq!(names(&got), ["phoneTheme.ini", "1080/day/键.png", "a..png"]);
    assert_eq!(got.get("1080/day/键.png"), Some(&[1, 2][..]));
    // the whole of what may be unpacked is all the platform may inflate
    assert_eq!(p.asked.get() as i64, limits::MAX_TOTAL_BYTES);
    // the first of a name twice, and no folders
    let twice = whole(&[("a/b.ini", &[1]), ("a\\b.ini", &[2]), ("a/", &[]), ("c", &[3])]);
    let got = sogou_container::entries(&twice, limits::MAX_TOTAL_BYTES).unwrap();
    assert_eq!((names(&got), got.get("a/b.ini")), (vec!["a/b.ini", "c"], Some(&[1][..])));
}

#[test]
fn a_containers_names_out_of_the_skin_are_refused() {
    for name in ["../evil.ini", "a\\..\\b", "a/../b", "a\u{1}b", &"x".repeat(261)] {
        assert_eq!(said(open(&sealed(&whole(&[(name, &[1])])))).0, Reason::UnsafeName, "{name}");
    }
}

#[test]
fn a_containers_index_that_does_not_hold_is_broken() {
    let two: [(&str, &[u8]); 2] = [("a", &[1, 2, 3]), ("b", &[4])];
    let ok = whole(&two);
    let with = |at: usize, n: usize| {
        let mut b = ok.clone();
        b[at..at + 4].copy_from_slice(&word(n));
        b
    };
    let rows = [
        ("an offset past the end", payload(&two, 2, |o| vec![o[0], ok.len()])),
        ("an index not of words", with(4, 6)),
        ("a data length past the end", with(ok.len() - 5, 99)),
        ("cut short", ok[..ok.len() - 1].to_vec()),
        ("nothing in it", whole(&[])),
        ("no index", vec![0; 6]),
    ];
    for (why, b) in rows {
        assert_eq!(said(open(&sealed(&b))).0, Reason::SogouEncrypted, "{why}");
    }
    // an odd length of a name is no UTF-16: the entry said by its place
    assert_eq!(said(open(&sealed(&with(16, 3)))), (Reason::UnsafeName, "#1".into()));
}

#[test]
fn a_container_the_platform_does_not_open_is_said_so() {
    let one = whole(&[("a", &[1])]);
    let most = limits::MAX_TOTAL_BYTES;
    assert_eq!(said(sogou_container::open(&sealed(&one), &Fixtures, most)).0, Reason::SogouEncrypted);
    assert_eq!(said(open(&seal(&one, 3))).0, Reason::SogouEncrypted);
    assert_eq!(said(open(&seal(&one, most as usize + 1))).0, Reason::SogouEncrypted);
}

#[test]
fn a_container_is_held_to_a_zips_limits() {
    let entries = |b: &[u8]| sogou_container::entries(b, limits::MAX_TOTAL_BYTES);
    let n = limits::MAX_ENTRIES as usize + 1;
    assert_eq!(said(entries(&payload(&[("a", &[1])], n, |o| vec![o[0]; n]))).0, Reason::TooManyFiles);
    // one copy each time the index names the same data, so offsets that overlap cannot grow it unbounded
    let mb = vec![0; 1 << 20];
    let times = (limits::MAX_TOTAL_BYTES >> 20) as usize + 1;
    assert_eq!(said(entries(&payload(&[("a", &mb)], times, |o| vec![o[0]; times]))).0, Reason::UnpackedTooBig);
    let big = vec![0; limits::MAX_ENTRY_BYTES as usize + 1];
    assert_eq!(said(entries(&whole(&[("a", &big)]))).0, Reason::UnpackedTooBig);
    // too big, not unreadable: the payload opens, only what is left is short of it
    let two = whole(&[("a", &[0; 600]), ("b", &[0; 600])]);
    let p = Sealed::default();
    assert_eq!(said(sogou_container::open(&sealed(&two), &p, 1000)).0, Reason::UnpackedTooBig);
    assert_eq!(p.asked.get(), 1000);
    assert_eq!(said(sogou_container::entries(&two, 1000)).0, Reason::UnpackedTooBig);
}

// what the other files and the container take is not left for what it holds
#[test]
fn a_container_in_a_zip_has_what_the_others_leave() {
    let (skin, _) = case(SOGOU);
    let made = sealed(&whole(&skin.iter().collect::<Vec<_>>()));
    let p = Sealed::default();
    let c = converter::convert(&files(&[("a.ssf", &made)]), &p, "a.ssf").unwrap();
    assert_eq!(c.name, "Warm Orange");
    assert_eq!(p.asked.get() as i64, limits::MAX_TOTAL_BYTES - made.len() as i64);
    let zipped = files(&[("readme.txt", &[0; 1000]), ("x/a.SSF", &made), ("__MACOSX/x/._a.SSF", &[0; 4000])]);
    assert_eq!(converter::convert(&zipped, &p, "a.zip").unwrap().name, "Warm Orange");
    assert_eq!(p.asked.get() as i64, limits::MAX_TOTAL_BYTES - 1000 - made.len() as i64);
    // nothing left: too big, not unreadable
    let mb8 = vec![0; 8 << 20];
    let mut full: Entries = (0..limits::MAX_TOTAL_BYTES >> 23).map(|i| (format!("pad{i}"), mb8.clone())).collect();
    full.put("a.ssf".into(), made);
    assert_eq!(said(converter::convert(&full, &p, "a.zip")).0, Reason::UnpackedTooBig);
}

#[test]
fn a_shops_zip_keeps_its_top_folder_and_opening_once_is_converting() {
    let shop = case("428992a0365fef31").0;
    let opened = converter::open(&shop, &Fixtures).unwrap();
    assert_eq!(names(&opened), names(&shop));
    assert!(xunfei::accepts(&names(&opened)));
    for stem in ["428992a0365fef31", SOGOU, BDA] {
        let (skin, file) = case(stem);
        let direct = converter::convert(&skin, &Fixtures, &file).unwrap();
        let twice = converter::convert_opened(&converter::open(&skin, &Fixtures).unwrap(), &Fixtures, &file).unwrap();
        let of = |c: &SkinConversion| {
            let files: Vec<String> = c.files.iter().map(|f| f.name().to_string()).collect();
            (c.theme_xml.clone(), c.notes.0.clone(), c.layouts.clone(), files)
        };
        assert_eq!(of(&direct), of(&twice), "{file}");
    }
    // a download's folders are taken off where no reader takes the names as they are
    let floris = ["extension.json", "stylesheets/day.json"];
    for under in ["repo-main/", "a/b/"] {
        let wrapped = floris.iter().map(|n| (format!("{under}{n}"), b"{}".to_vec())).collect();
        assert_eq!(names(&converter::open(&wrapped, &Fixtures).unwrap()), floris);
    }
}

#[test]
fn one_folder_over_all_is_taken_off() {
    let of = |all: &[&str]| {
        let e: Entries = all.iter().map(|n| (n.to_string(), vec![1])).collect();
        converter::unwrapped(&e).names().map(str::to_string).collect::<Vec<_>>()
    };
    assert_eq!(of(&["top/a", "top/b/c", "top/"]), ["a", "b/c"]);
    assert_eq!(of(&["x/a", "y/a"]), ["x/a", "y/a"]);
    assert_eq!(of(&["a"]), ["a"]);
}

#[test]
fn the_folder_a_skin_is_in() {
    let at = |names: &[&str]| converter::folder(names);
    assert_eq!(at(&["a.trime.yaml", "x/b.trime.yaml"]).as_deref(), Some(""));
    assert_eq!(at(&["README.md", "docs/a.yaml", "rime/a.trime.yaml", "z/old/a.trime.yaml"]).as_deref(), Some("rime/"));
    assert_eq!(at(&["pnpm-lock.yaml", "src/a.json"]), None);
    assert_eq!(at(&["a/b/c/d/e/a.trime.yaml"]), None);
}

#[test]
fn a_format_not_read_is_told_by_the_files_name_alone() {
    assert_eq!(converter::unsupported("x.pack", &[]), Some(format::GBOARD));
    assert_eq!(converter::unsupported("x.apk", &[]), Some(format::APK));
    assert_eq!(converter::unsupported("x.zip", &[]), None);
}

#[test]
fn each_skin_is_taken_by_its_own_reader_only() {
    let made = files(&[("phoneTheme.ini", &[]), ("1080/skin.ini", &[])]);
    let floris = files(&[("extension.json", &[]), ("stylesheets/day.json", &[])]);
    let template = files(&[("info.ini", &[]), ("1080/style.ini", &[]), ("1080/image.ini", &[])]);
    let trime = files(&[("a.trime.yaml", &[])]);
    let of = |stem| case(stem).0;
    let skins = [of(SOGOU), made, of(BAIDU), of(BDA), floris, trime, of("428992a0365fef31"), template];
    for (i, s) in skins.iter().enumerate() {
        let names = names(s);
        let by: Vec<usize> =
            converter::READERS.iter().enumerate().filter(|(_, (accepts, _))| accepts(&names)).map(|(k, _)| k).collect();
        assert_eq!(by, [i], "skin {i}");
    }
}

/// [Fixtures], its answers changed.
struct Odd {
    layouts: bool,
    fonts: bool,
    // how often it is asked before the import is to end
    ends: Cell<i32>,
}

impl SkinPlatform for Odd {
    fn image(&self, b: &[u8]) -> Option<Rc<dyn SkinImage>> {
        Fixtures.image(b)
    }

    fn legacy_text(&self, _: &[u8]) -> String {
        String::new()
    }

    fn layout_sources(&self) -> Option<&Sources> {
        self.layouts.then(skins::app_layouts)
    }

    fn font_reads(&self, _: &[u8]) -> bool {
        self.fonts
    }

    fn stopped(&self) -> bool {
        self.ends.set(self.ends.get() - 1);
        self.ends.get() < 0
    }
}

#[test]
fn without_the_apps_layouts_none_are_written() {
    let (skin, file) = case("8dc7d07d33b8ce50");
    assert!(!converter::convert(&skin, &Fixtures, &file).unwrap().layouts.is_empty());
    let bare = Odd { layouts: false, fonts: true, ends: Cell::new(i32::MAX) };
    assert!(converter::convert(&skin, &bare, &file).unwrap().layouts.is_empty());
}

#[test]
fn a_font_the_system_does_not_open_is_left_out_and_the_rest_stays() {
    let skin = case(SOGOU).0;
    assert!(converter::convert(&skin, &Fixtures, "file").unwrap().theme_xml.contains("<font "));
    let c = converter::convert(&skin, &Odd { layouts: true, fonts: false, ends: Cell::new(i32::MAX) }, "file").unwrap();
    assert!(!c.theme_xml.contains("<font ") && !c.theme_xml.contains("font="));
    assert!(c.files.iter().all(|f| !f.name().ends_with(".ttf")));
    assert!(c.notes.has(SkinNote::Font));
}

// a Pixels in the corpus's format
fn img(p: &Pixels) -> Vec<u8> {
    let mut b = b"IMG".to_vec();
    for n in [p.width, p.height].iter().chain(&p.argb) {
        b.extend_from_slice(&n.to_be_bytes());
    }
    b
}

// [SOGOU] with [more] in its phoneSkin.ini
fn sogou_with(more: &str) -> Entries {
    let mut skin = case(SOGOU).0;
    let ini = skin.names().find(|n| n.ends_with("phoneSkin.ini")).unwrap().to_string();
    let text = [skin.get(&ini).unwrap(), more.as_bytes()].concat();
    skin.put(ini, text);
    skin
}

#[test]
fn nothing_more_is_drawn_once_the_import_is_to_end() {
    let own: String = ('A'..='Z')
        .map(|c| format!("[Key_{c}]\nBG_IMAGES=Own_{c}\n[Own_{c}]\nNORMAL={c}.png,20,86,20,136\n"))
        .collect();
    let mut skin = sogou_with(&own);
    let at = skin.names().find(|n| n.ends_with("phoneSkin.ini")).unwrap().replace("phoneSkin.ini", "");
    for (i, c) in ('A'..='Z').enumerate() {
        skin.put(format!("{at}{c}.png"), img(&Pixels::filled(106, 156, 0xFF12_3400u32 as i32 + i as i32)));
    }
    let p = Odd { layouts: true, fonts: true, ends: Cell::new(1) };
    let c = converter::convert(&skin, &p, "file").unwrap();
    assert!(p.ends.get() < -1, "asked on");
    let faces = c.files.iter().filter(|f| matches!(f, SkinOutput::Image { .. }) && f.name().starts_with("l-")).count();
    assert_eq!(faces, 1);
}

// a letter's picture that is not in the skin is one not read; a function key's icon has a note of its own
#[test]
fn a_letters_picture_not_there_is_said_and_an_icons_is_another_note() {
    let notes = |more: &str| {
        let c = converter::convert(&sogou_with(more), &Fixtures, "file").unwrap();
        (c.notes.has(SkinNote::Images), c.notes.has(SkinNote::KeyIcons))
    };
    assert_eq!(notes(""), (false, false));
    assert_eq!(notes("[Key_C]\nICON=gone.png\n"), (true, false));
    assert_eq!(notes("[Key_Backspace]\nICON=gone.png\n"), (false, true));
}

#[test]
fn a_name_is_what_can_be_seen_of_it() {
    assert_eq!(theme_name("  a\0\n\t b "), "a b");
    assert_eq!(theme_name("x/y\\z"), "x-y-z");
    assert_eq!(theme_name("..hidden"), "hidden");
    assert_eq!(theme_name("Night#dark#LIGHT"), "Night");
    assert_eq!(theme_name(&"长".repeat(100)), "长".repeat(64));
    assert_eq!(theme_name("\u{200B}\u{2060}\u{FEFF}"), "");
    assert_eq!(theme_name("a\u{85}b\u{9F}"), "ab");
    assert_eq!(theme_name("a\u{200D}b"), "a\u{200D}b");
}

#[test]
fn a_container_with_a_computers_skin_is_said_so() {
    let made = sealed(&whole(&[("skin.ini", b"[General]\nname=pc"), ("bg.png", &[1])]));
    assert_eq!(said(converter::convert(&files(&[("a.ssf", &made)]), &Sealed::default(), "a.ssf")).0, Reason::SogouPc);
}

#[test]
fn a_shops_skin_is_told_from_the_apps_own_and_from_other_files() {
    let shop = case("428992a0365fef31").0;
    let shop = names(&shop);
    assert!(xunfei::accepts(&shop));
    // the app's built-in kind: info.ini and numbered styles
    assert!(!xunfei::accepts(&["skin/info.ini", "skin/720/layout/style.ini", "skin/720/layout/image.ini"]));
    assert!(!xunfei::accepts(&["info.ini", "1/style.ini"]));
    let without = |gone: &dyn Fn(&str) -> bool| shop.iter().copied().filter(|n| !gone(n)).collect::<Vec<_>>();
    // a keyboard's style.ini is no size folder's
    assert!(!xunfei::accepts(&without(&|n| n.starts_with("chunri01/480/") || n.starts_with("chunri01/720/"))));
    // a size folder without its image.ini
    assert!(!xunfei::accepts(&without(&|n| n.ends_with("0/layout/image.ini"))));
    // theme_info.ini in one of two folders
    assert!(!xunfei::accepts(&[&shop[..], &["other/readme.txt"]].concat()));
    assert!(!xunfei::accepts(&names(&case(SOGOU).0)));
}

#[test]
fn a_bda_is_told_by_its_config() {
    assert!(baidu_bda::accepts(&["Info.txt", "port/appearanceConfig"]));
    assert!(!baidu_bda::accepts(&names(&case(BAIDU).0)));
}

/// GBK's 春日, by a fake reading of those two characters.
struct Gbk;

impl SkinPlatform for Gbk {
    fn image(&self, b: &[u8]) -> Option<Rc<dyn SkinImage>> {
        Fixtures.image(b)
    }

    fn legacy_text(&self, b: &[u8]) -> String {
        let s: String = b.iter().filter(|x| **x < 0x80 || **x == 0xB4 || **x == 0xC8).map(|x| *x as char).collect();
        s.replace('\u{B4}', "春").replace('\u{C8}', "日")
    }
}

// no UTF-8: the platform's legacy reading
#[test]
fn a_text_in_an_older_encoding_is_the_platforms_to_read() {
    let mut skin = case("428992a0365fef31").0;
    skin.put("chunri01/theme_info.ini".into(), b"[THEME_INFO]\r\nNAME=\xB4\xBA\xC8\xD5\r\nAUTHOR=A\r\n".to_vec());
    assert_eq!(converter::convert(&skin, &Gbk, "file").unwrap().name, "春日");
}
