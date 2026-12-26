//! The Kotlin skin tests' conversions (lib/keyboard-scene's SkinCorpus, data/skin-corpus) converted again here: each
//! result, theme.xml and files and notes, byte for byte the Kotlin one.

use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use youmo_scene::layout::check::Sources;
use youmo_scene::parsed::Parsed;
use youmo_scene::skin::files::{Entries, SkinPlatform};
use youmo_scene::skin::json::Json;
use youmo_scene::skin::look::{SkinAction, SkinBoard, SkinKeyBox};
use youmo_scene::skin::pixels::{Pixels, PixelsImage, SkinImage};
use youmo_scene::skin::rime_compose::RimeCompose;
use youmo_scene::skin::theme::{SkinConversion, SkinOutput};
use youmo_scene::skin::yaml::{self, Node, Y};
use youmo_scene::skin::{Reason, SkinError};
use youmo_scene::skin::{converter, json, layout_writer};
use youmo_scene::theme::model::SystemColors;
use youmo_scene::theme::reader;

fn corpus() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../keyboard-scene/src/commonTest/data/skin-corpus")
}

const HEAD: usize = 11;

fn be32(b: &[u8], at: usize) -> i32 {
    i32::from_be_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

/// SkinFixtures.Platform: images in the test's own format (`IMG`, width, height, ARGB ints).
struct Plain {
    max_pixels: i64,
    sealed: bool,
    sources: &'static Sources,
}

// the app's layouts and fragments, as SkinFixtures.appLayouts reads them
fn app_layouts() -> &'static Sources {
    thread_local! {
        static SOURCES: &'static Sources = {
            let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../keyboard-scene/src/commonMain/layouts");
            let mut texts: Vec<(String, String)> = fs::read_dir(dir)
                .unwrap()
                .map(|e| e.unwrap().path())
                .filter(|p| p.extension().is_some_and(|e| e == "xml"))
                .map(|p| (p.file_stem().unwrap().to_string_lossy().to_string(), fs::read_to_string(&p).unwrap()))
                .collect();
            texts.sort();
            let (fragments, layouts) = texts.into_iter().partition(|(id, _)| id == "grouped-bottom");
            Box::leak(Box::new(Sources::new(layouts, fragments)))
        };
    }
    SOURCES.with(|s| *s)
}

impl SkinPlatform for Plain {
    fn image(&self, b: &[u8]) -> Option<Rc<dyn SkinImage>> {
        assert!(!b.starts_with(b"BAD"), "a decoder failed");
        if b.len() < HEAD || &b[..3] != b"IMG" {
            return None;
        }
        let (w, h) = (be32(b, 3), be32(b, 7));
        let size = w as i64 * h as i64;
        if w <= 0 || h <= 0 || size > self.max_pixels || (b.len() as i64) < HEAD as i64 + 4 * size {
            return None;
        }
        let argb = (0..size as usize).map(|i| be32(b, HEAD + 4 * i)).collect();
        Some(Rc::new(PixelsImage(Pixels::with(w, h, argb))))
    }

    fn legacy_text(&self, b: &[u8]) -> String {
        format!("LEGACY:{}", b.len())
    }

    fn layout_sources(&self) -> Option<&Sources> {
        Some(self.sources)
    }

    /// SogouFixtures.Sealed: the payload masked.
    fn sogou_plain(&self, c: &[u8], max_bytes: i32) -> Result<Option<Vec<u8>>, SkinError> {
        if !self.sealed {
            return Ok(None);
        }
        if c.len() < 8 + 4 || !c.starts_with(b"Skin") {
            return Ok(None);
        }
        let plain: Vec<u8> = c[8..].iter().map(|x| x ^ 0x5A).collect();
        let raw = u32::from_le_bytes([plain[0], plain[1], plain[2], plain[3]]) as i64;
        if raw != plain.len() as i64 - 4 {
            return Ok(None);
        }
        if raw > max_bytes as i64 {
            return Err(SkinError::new(Reason::UnpackedTooBig));
        }
        Ok(Some(plain[4..].to_vec()))
    }
}

fn unpack(s: &str) -> Vec<u8> {
    let b = s.as_bytes();
    let hex = |i: usize| u8::from_str_radix(&s[i..i + 2], 16).unwrap();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'(' {
            let x = s[i..].find('x').unwrap() + i;
            let n: usize = s[i + 1..x].parse().unwrap();
            let word: Vec<u8> = (0..4).map(|k| hex(x + 1 + 2 * k)).collect();
            for _ in 0..n {
                out.extend_from_slice(&word);
            }
            i = x + 1 + 8 + 1;
        } else {
            out.push(hex(i));
            i += 2;
        }
    }
    out
}

fn fnv(b: impl IntoIterator<Item = u8>) -> String {
    let h = b.into_iter().fold(0xcbf29ce484222325u64, |h, x| (h ^ x as u64).wrapping_mul(0x100000001b3));
    format!("{h:016x}")
}

fn text(out: &mut String, head: &str, t: &str) {
    out.push_str(&format!("{head}\t{}\n{t}\n", t.len()));
}

/// SkinCorpus.result.
fn result(c: &SkinConversion) -> String {
    let mut out = format!("name\t{}\n", c.name);
    for (k, v) in &c.notes.0 {
        out.push_str(&format!("note\t{}{}\n", k.name(), v.iter().map(|a| format!("\t{a}")).collect::<String>()));
    }
    for f in &c.files {
        match f {
            SkinOutput::Image { name, pixels, max_bytes, shrink } => out.push_str(&format!(
                "image\t{name}\t{}\t{}\t{max_bytes}\t{shrink}\t{}\n",
                pixels.width,
                pixels.height,
                fnv(pixels.argb.iter().flat_map(|p| p.to_be_bytes()))
            )),
            SkinOutput::Bytes { name, bytes } => {
                out.push_str(&format!("bytes\t{name}\t{}\t{}\n", bytes.len(), fnv(bytes.iter().copied())))
            }
        }
    }
    for (id, t) in &c.layouts {
        text(&mut out, &format!("layout\t{id}"), t);
    }
    text(&mut out, "xml", &c.theme_xml);
    if c.theme_xml_with_layouts != c.theme_xml {
        text(&mut out, "xmlWithLayouts", &c.theme_xml_with_layouts);
    }
    out
}

thread_local! {
    static PANICS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
    static LAST_PANIC: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) };
    static CONVERTING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

// the panics a hostile skin makes on purpose, counted and not printed; the test's own still told
fn count_panics() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let before = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            if CONVERTING.get() {
                PANICS.set(PANICS.get() + 1);
                let p = info.payload();
                let m = p.downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| p.downcast_ref::<String>().cloned());
                LAST_PANIC.set(m.unwrap_or_default());
            } else {
                before(info);
            }
        }))
    });
}

fn run(case: &str) -> (String, String) {
    let (input, expected) = case.split_once("\n===\n").unwrap();
    let mut platform = Plain { max_pixels: 0, sealed: false, sources: app_layouts() };
    let mut file = String::new();
    let mut entries = Entries::new();
    for line in input.lines() {
        let parts: Vec<&str> = line.split('\t').collect();
        match parts[0] {
            "platform" => {
                platform = Plain {
                    max_pixels: parts[2].parse().unwrap(),
                    sealed: parts[1] == "sealed",
                    sources: app_layouts(),
                }
            }
            "file" => file = parts[1].to_string(),
            "in" => entries.put(
                parts[1].to_string(),
                unpack(fs::read_to_string(corpus().join("blobs").join(parts[2])).unwrap().trim_end()),
            ),
            _ => panic!("{line}"),
        }
    }
    let panics = PANICS.get();
    CONVERTING.set(true);
    let converted = converter::convert(&entries, &platform, &file);
    CONVERTING.set(false);
    let got = match converted {
        Ok(c) => {
            // what the import's check would refuse is no conversion
            for xml in [&c.theme_xml, &c.theme_xml_with_layouts].into_iter().filter(|x| !x.is_empty()) {
                let read = reader::theme(xml, &SystemColors::default(), None, reader::PACK_MAX_STYLES);
                assert!(matches!(&read, Parsed::Ok { .. }), "{xml}\n{read:?}");
            }
            result(&c)
        }
        // a panic the converter caught, as Kotlin's runtime exception caught, says only that: the messages are each
        // language's own (one the layout writer caught before a deliberate BROKEN is no such panic)
        Err(e) if e.reason == Reason::Broken && PANICS.get() > panics && LAST_PANIC.with_borrow(|m| *m == e.detail) => {
            "error\tBROKEN\tcaught\n".to_string()
        }
        Err(e) => format!("error\t{}\t{}\n", e.reason.name(), e.detail),
    };
    (expected.to_string(), got)
}

// @Uat("ST-730", "ST-731", "ST-732", "ST-733")
#[test]
fn every_case_converts_as_kotlin() {
    count_panics();
    let only = std::env::var("SKIN_CASE").ok();
    let mut ran = 0;
    let mut names: Vec<PathBuf> = fs::read_dir(corpus())
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "txt"))
        .collect();
    names.sort();
    let mut failed = Vec::new();
    for p in &names {
        let stem = p.file_stem().unwrap().to_string_lossy().to_string();
        if only.as_ref().is_some_and(|o| *o != stem) {
            continue;
        }
        ran += 1;
        let (want, got) = run(&fs::read_to_string(p).unwrap());
        if let Ok(d) = std::env::var("SKIN_DUMP") {
            fs::write(PathBuf::from(d).join(&stem), &got).unwrap();
        }
        if want != got {
            let diff = want
                .lines()
                .zip(got.lines())
                .position(|(a, b)| a != b)
                .unwrap_or(want.lines().count().min(got.lines().count()));
            let w = want.lines().nth(diff).unwrap_or("<end>").chars().take(160).collect::<String>();
            let g = got.lines().nth(diff).unwrap_or("<end>").chars().take(160).collect::<String>();
            failed.push(format!("{stem} line {diff}:\n  kotlin {w}\n  rust   {g}"));
        }
    }
    let total = ran;
    if let Some(o) = &only {
        assert_eq!(ran, 1, "no case {o}");
    }
    if !failed.is_empty() {
        let shown: Vec<&String> =
            failed.iter().take(if std::env::var("SKIN_ALL").is_ok() { usize::MAX } else { 12 }).collect();
        panic!(
            "{} of {total} differ:\n{}",
            failed.len(),
            shown.iter().map(|s| s.as_str()).collect::<Vec<_>>().join("\n")
        );
    }
    assert!(only.is_some() || total > 500, "{total} cases");
}

// SkinCorpus.esc: a field of a part's line
fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            _ => out.push(c),
        }
    }
    out
}

fn unesc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut it = s.chars();
    while let Some(c) = it.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match it.next() {
            Some('t') => out.push('\t'),
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some(x) => out.push(x),
            None => panic!("a field ending in \\"),
        }
    }
    out
}

fn quoted(s: &str) -> String {
    format!("\"{}\"", esc(s))
}

fn strings(l: &[String]) -> String {
    format!("[{}]", l.iter().map(|s| quoted(s)).collect::<Vec<_>>().join(","))
}

// SkinCorpus.tree of a YAML tree
fn yaml_tree(y: &Y) -> String {
    match y.as_deref() {
        None => "~".into(),
        Some(Node::Str(s)) => quoted(s),
        Some(Node::List(l)) => format!("[{}]", l.iter().map(yaml_tree).collect::<Vec<_>>().join(",")),
        Some(Node::Map(m)) => {
            format!(
                "{{{}}}",
                m.iter().map(|(k, v)| format!("{}:{}", quoted(k), yaml_tree(v))).collect::<Vec<_>>().join(",")
            )
        }
    }
}

fn json_tree(j: &Json) -> String {
    match j {
        Json::Null => "~".into(),
        Json::Str(s) | Json::Num(s) => quoted(s),
        Json::Bool(b) => b.to_string(),
        Json::Arr(l) => format!("[{}]", l.iter().map(json_tree).collect::<Vec<_>>().join(",")),
        Json::Obj(m) => {
            format!(
                "{{{}}}",
                m.iter().map(|(k, v)| format!("{}:{}", quoted(k), json_tree(v))).collect::<Vec<_>>().join(",")
            )
        }
    }
}

fn double(f: &str) -> f64 {
    f64::from_bits(u64::from_str_radix(f, 16).unwrap())
}

fn board(f: &[String]) -> SkinBoard {
    let mut rows: Vec<Vec<SkinKeyBox>> = Vec::new();
    let mut i = 2;
    while i < f.len() {
        if f[i] == "row" {
            rows.push(Vec::new());
            i += 1;
            continue;
        }
        let a = &f[i + 4];
        let action = match &a[..1] {
            "L" => SkinAction::Letter(char::from_u32(a[1..].parse().unwrap()).unwrap()),
            "R" => SkinAction::Role(a[1..].to_string()),
            _ => SkinAction::None,
        };
        let k =
            SkinKeyBox { x: double(&f[i]), y: double(&f[i + 1]), w: double(&f[i + 2]), h: double(&f[i + 3]), action };
        rows.last_mut().unwrap().push(k);
        i += 5;
    }
    SkinBoard { id: f[0].clone(), rows, width: double(&f[1]) }
}

// a part's result as SkinCorpus.part writes it
fn part(kind: &str, f: &[String]) -> Vec<String> {
    match kind {
        "yaml" => vec![yaml_tree(&yaml::parse(&f[0]))],
        "json" => vec![json::parse(&f[0]).map_or("~".into(), |j| json_tree(&j))],
        "compose" => {
            let others: Vec<(&str, &str)> = f[1..].chunks(2).map(|p| (p[0].as_str(), p[1].as_str())).collect();
            let mut files = |id: &str| Ok(others.iter().find(|(k, _)| *k == id).and_then(|(_, t)| yaml::parse(t)));
            match RimeCompose::new(&mut files).compose(yaml::parse(&f[0]), "main") {
                Ok(c) => vec![yaml_tree(&c.root), strings(&c.skipped)],
                Err(e) => vec!["error".into(), e.reason.name().into(), esc(&e.detail)],
            }
        }
        "layout" => {
            let b = board(f);
            CONVERTING.set(true);
            let w = layout_writer::write(&b, app_layouts());
            CONVERTING.set(false);
            match w {
                None => vec!["~".into()],
                Some(w) => vec![
                    esc(&w.text),
                    esc(&w.min_app),
                    w.dropped.to_string(),
                    format!("[{}]", w.lacks.iter().map(|l| strings(l)).collect::<Vec<_>>().join(",")),
                ],
            }
        }
        _ => panic!("{kind}"),
    }
}

#[test]
fn every_part_call_as_kotlin() {
    count_panics();
    let mut failed = Vec::new();
    let mut total = 0;
    for kind in ["yaml", "json", "compose", "layout"] {
        let text = fs::read_to_string(corpus().join("parts").join(format!("{kind}.txt"))).unwrap();
        for (n, line) in text.lines().enumerate() {
            total += 1;
            let f: Vec<&str> = line.split('\t').collect();
            let count: usize = f[0].parse().unwrap();
            let input: Vec<String> = f[1..=count].iter().map(|x| unesc(x)).collect();
            let got =
                f[..=count].iter().map(|x| x.to_string()).chain(part(kind, &input)).collect::<Vec<_>>().join("\t");
            if got != line {
                let at = got.chars().zip(line.chars()).take_while(|(a, b)| a == b).count();
                let cut = |s: &str| s.chars().skip(at.saturating_sub(40)).take(120).collect::<String>();
                failed.push(format!("{kind}.txt line {}:\n  kotlin {}\n  rust   {}", n + 1, cut(line), cut(&got)));
            }
        }
    }
    let shown = failed.iter().take(if std::env::var("SKIN_ALL").is_ok() { usize::MAX } else { 12 });
    assert!(
        failed.is_empty(),
        "{} of {total} differ:\n{}",
        failed.len(),
        shown.cloned().collect::<Vec<_>>().join("\n")
    );
    assert!(total > 3000, "{total} calls");
}

// a step of xorshift: the same cuts and flips every run
fn next(s: &mut u64) -> u64 {
    *s ^= *s << 13;
    *s ^= *s >> 7;
    *s ^= *s << 17;
    *s
}

#[test]
fn a_skin_cut_or_flipped_is_a_theme_or_a_refusal_in_time() {
    count_panics();
    let mut names: Vec<PathBuf> = fs::read_dir(corpus())
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "txt"))
        .collect();
    names.sort();
    let mut seed = 0x9E37_79B9_7F4A_7C15u64;
    let mut slowest = std::time::Duration::ZERO;
    for p in names.iter().step_by(4) {
        let case = fs::read_to_string(p).unwrap();
        let input = case.split_once("\n===\n").unwrap().0;
        let mut file = String::new();
        let mut entries: Vec<(String, Vec<u8>)> = Vec::new();
        let mut platform = Plain { max_pixels: 0, sealed: false, sources: app_layouts() };
        for line in input.lines() {
            let parts: Vec<&str> = line.split('\t').collect();
            match parts[0] {
                "platform" => {
                    platform = Plain {
                        max_pixels: parts[2].parse().unwrap(),
                        sealed: parts[1] == "sealed",
                        sources: app_layouts(),
                    }
                }
                "file" => file = parts[1].to_string(),
                _ => entries.push((
                    parts[1].to_string(),
                    unpack(fs::read_to_string(corpus().join("blobs").join(parts[2])).unwrap().trim_end()),
                )),
            }
        }
        for _ in 0..2 {
            let mut e = Entries::new();
            for (n, b) in &entries {
                let mut b = b.clone();
                if !b.is_empty() {
                    if next(&mut seed) % 2 == 0 {
                        b.truncate((next(&mut seed) % b.len() as u64) as usize);
                    }
                    for _ in 0..1 + next(&mut seed) % 8 {
                        if !b.is_empty() {
                            let at = (next(&mut seed) % b.len() as u64) as usize;
                            b[at] = next(&mut seed) as u8;
                        }
                    }
                }
                e.put(n.clone(), b);
            }
            let t0 = std::time::Instant::now();
            CONVERTING.set(true);
            // a panic past the converter's own catch fails here, as it would end the input method
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| converter::convert(&e, &platform, &file)));
            CONVERTING.set(false);
            assert!(r.is_ok(), "{} cut or flipped: a panic past convert", p.display());
            slowest = slowest.max(t0.elapsed());
        }
    }
    assert!(slowest < std::time::Duration::from_secs(20), "{slowest:?}");
}

// a varint as protobuf writes it
fn varint(out: &mut Vec<u8>, mut v: u64) {
    while v >= 0x80 {
        out.push((v & 0x7F) as u8 | 0x80);
        v >>= 7;
    }
    out.push(v as u8);
}

// a .bda's styles and Info.txt each as many as its limits let a crafted file have: read by key as Kotlin's maps read
// them, not by a scan per key (some 10⁹ steps)
#[test]
fn a_bda_of_many_styles_is_read_in_time() {
    const STYLES: u64 = 60_000;
    let case = fs::read_to_string(corpus().join("24c3efb9809624c5.txt")).unwrap();
    let mut entries = Entries::new();
    for line in case.split_once("\n===\n").unwrap().0.lines().filter(|l| l.starts_with("in\t")) {
        let parts: Vec<&str> = line.split('\t').collect();
        let mut b = unpack(fs::read_to_string(corpus().join("blobs").join(parts[2])).unwrap().trim_end());
        if parts[1] == "port/appearanceConfig" {
            for k in 0..STYLES {
                // an image style (1) of an unused number, its look empty
                let mut e = vec![0x08];
                varint(&mut e, 1_000 + k);
                e.extend_from_slice(&[0x12, 0]);
                b.push(0x0A);
                varint(&mut b, e.len() as u64);
                b.extend_from_slice(&e);
            }
        } else if parts[1] == "Info.txt" {
            b.extend((0..STYLES).flat_map(|k| format!("\nk{k}=v").into_bytes()));
        }
        entries.put(parts[1].to_string(), b);
    }
    let platform = Plain { max_pixels: 12_582_912, sealed: false, sources: app_layouts() };
    let t0 = std::time::Instant::now();
    let c = converter::convert(&entries, &platform, "a.bda").expect("a theme");
    assert!(t0.elapsed() < std::time::Duration::from_secs(10), "{:?}", t0.elapsed());
    assert_eq!("Plum", c.name);
}
