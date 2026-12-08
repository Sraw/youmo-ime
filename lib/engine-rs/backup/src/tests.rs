use crate::zip::read_with;
use crate::*;
use serde_json::{Value, json};
use youmo_zip::ZipWriter;

fn app() -> AppInfo {
    AppInfo {
        platform: "android".into(),
        version: "0.7.2".into(),
        build: 7224,
        package: Some("io.github.sraw.youmo".into()),
    }
}

fn manifest(items: Vec<Item>) -> Manifest {
    Manifest { format: FORMAT, app: app(), created: 1_796_000_000_000, owns: vec!["customphrase".into()], items }
}

fn item(kind: &str, path: &str) -> Item {
    Item { kind: kind.into(), path: path.into(), v: 1, ..Item::default() }
}

#[derive(Default)]
struct Kept {
    entries: Vec<(String, usize, bool, Vec<u8>)>,
}

impl Sink for Kept {
    fn open(&mut self, name: &str, item: usize, dir: bool) -> Result<(), Refusal> {
        self.entries.push((name.into(), item, dir, Vec::new()));
        Ok(())
    }
    fn write(&mut self, bytes: &[u8]) -> Result<(), Refusal> {
        self.entries.last_mut().unwrap().3.extend_from_slice(bytes);
        Ok(())
    }
    fn close(&mut self) -> Result<(), Refusal> {
        Ok(())
    }
}

fn names_in(zip: &[u8]) -> Vec<String> {
    let mut z = youmo_zip::ZipStream::new(zip);
    let mut names = Vec::new();
    while let Some(h) = z.next_entry().unwrap() {
        names.push(h.name);
    }
    names
}

#[test]
fn a_manifest_alone_read_back() {
    let (zip, written) = write(Vec::new(), manifest(vec![]), vec![]).unwrap();
    assert_eq!(written, manifest(vec![]));
    let mut kept = Kept::default();
    assert_eq!(read(&zip[..], &mut kept), Ok(manifest(vec![])));
    assert!(kept.entries.is_empty());
    assert_eq!(names_in(&zip), [MANIFEST]);
    assert_eq!(write(Vec::new(), manifest(vec![]), vec![]).unwrap().0, zip, "the same bytes each time");
    let later = Manifest { created: 1_796_000_000_001, ..manifest(vec![]) };
    let (again, _) = write(Vec::new(), later.clone(), vec![]).unwrap();
    assert_ne!(again, zip);
    assert_eq!(read(&again[..], &mut Discard), Ok(later));
}

fn sample_entries(dir: &std::path::Path) -> (Manifest, Vec<Entry>) {
    std::fs::write(dir.join("theme.xml"), "<theme/>").unwrap();
    std::fs::write(dir.join("a.png"), vec![7u8; 3000]).unwrap();
    let m = manifest(vec![
        Item { count: Some(1), ..item("settings", "settings.json") },
        Item { id: Some("mine".into()), name: Some("我的主题".into()), ..item("theme", "themes/mine/") },
    ]);
    let entries = vec![
        Entry { name: "themes/mine/theme.xml".into(), item: 1, source: Source::File(dir.join("theme.xml")) },
        Entry { name: "themes/mine/fonts/".into(), item: 1, source: Source::Dir },
        Entry { name: "settings.json".into(), item: 0, source: Source::Bytes(br#"{"v":1,"values":{}}"#.to_vec()) },
        Entry { name: "themes/mine/a.png".into(), item: 1, source: Source::File(dir.join("a.png")) },
    ];
    (m, entries)
}

fn sample() -> (Vec<u8>, Manifest) {
    let dir = tempfile::tempdir().unwrap();
    let (m, entries) = sample_entries(dir.path());
    write(Vec::new(), m, entries).unwrap()
}

#[test]
fn items_written_in_order_and_read_back() {
    let (zip, written) = sample();
    assert_eq!(
        names_in(&zip),
        [MANIFEST, "settings.json", "themes/mine/a.png", "themes/mine/fonts/", "themes/mine/theme.xml"]
    );
    assert_eq!(written.items[1].files, Some(2));
    assert_eq!(written.items[0].files, None);
    let mut kept = Kept::default();
    assert_eq!(read(&zip[..], &mut kept), Ok(written));
    let got: Vec<_> = kept.entries.iter().map(|(n, i, d, b)| (n.as_str(), *i, *d, b.len())).collect();
    assert_eq!(
        got,
        [
            ("settings.json", 0, false, 19),
            ("themes/mine/a.png", 1, false, 3000),
            ("themes/mine/fonts/", 1, true, 0),
            ("themes/mine/theme.xml", 1, false, 8)
        ]
    );
    assert_eq!(sample().0, zip, "the same files give the same bytes");
}

#[test]
fn a_writer_puts_names_in_nfc() {
    let nfd = "themes/cafe\u{301}/";
    let m = manifest(vec![item("theme", nfd)]);
    let e = vec![Entry { name: format!("{nfd}theme.xml"), item: 0, source: Source::Bytes(b"<theme/>".to_vec()) }];
    let (zip, written) = write(Vec::new(), m, e).unwrap();
    assert_eq!(written.items[0].path, "themes/café/");
    assert_eq!(names_in(&zip), [MANIFEST, "themes/café/theme.xml"]);
    assert_eq!(read(&zip[..], &mut Discard), Ok(written));
}

#[test]
fn a_writer_writes_nothing_a_reader_refuses() {
    let bytes = |b: &[u8]| Source::Bytes(b.to_vec());
    let one = |name: &str, source| vec![Entry { name: name.into(), item: 0, source }];
    let theme = || manifest(vec![item("theme", "themes/mine/")]);
    let invalid = |m: Manifest, e: Vec<Entry>| matches!(write(Vec::new(), m, e), Err(BackupError::Invalid(_)));
    assert!(invalid(theme(), one("themes/mine/../x", bytes(b""))));
    assert!(invalid(theme(), one("layouts/x.xml", bytes(b"")))); // not its item's
    assert!(invalid(theme(), one("themes/mine/x", Source::Dir)));
    assert!(invalid(theme(), one("themes/mine/x/", bytes(b""))));
    assert!(invalid(theme(), vec![]), "an item without entries");
    assert!(invalid(
        theme(),
        vec![
            Entry { name: "themes/mine/a".into(), item: 0, source: bytes(b"") },
            Entry { name: "themes/mine/A".into(), item: 0, source: bytes(b"") }
        ]
    ));
    assert!(invalid(
        manifest(vec![Item { id: Some("Mine".into()), ..item("theme", "themes/mine/") }]),
        one("themes/mine/a", bytes(b""))
    ));
    let big = manifest(vec![item("settings", "settings.json")]);
    let too_big = one("settings.json", bytes(&vec![b' '; (SMALL_BYTES + 1) as usize]));
    assert!(matches!(write(Vec::new(), big, too_big), Err(BackupError::TooBig)));
    let many = (0..ENTRIES).map(|n| Entry { name: format!("themes/mine/{n}"), item: 0, source: bytes(b"") }).collect();
    assert!(matches!(write(Vec::new(), theme(), many), Err(BackupError::TooManyEntries)));
}

#[test]
fn a_file_of_zeros_is_written_so_that_it_reads_back() {
    let zeros = vec![0u8; 2 << 20];
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("db"), &zeros).unwrap();
    let bytes = |n: usize| Source::Bytes(vec![0u8; n]);
    let entries = vec![
        Entry { name: "android/databases/a".into(), item: 0, source: bytes(2 << 20) },
        Entry { name: "android/databases/b".into(), item: 0, source: Source::File(dir.path().join("db")) },
        Entry { name: "android/databases/c".into(), item: 0, source: bytes(9 << 10) },
    ];
    let (zip, written) = write(Vec::new(), manifest(vec![item("android", "android/")]), entries).unwrap();
    let mut kept = Kept::default();
    assert_eq!(read(&zip[..], &mut kept), Ok(written));
    assert!(kept.entries[0].3 == zeros && kept.entries[1].3 == zeros);
    // a small one too: many of them are a bomb together
    assert!(zip.len() > (4 << 20) + (9 << 10));
}

// --- the guards: each damage refused whole

/// A zip as anyone could make it: `manifest` first (STORED), then each entry, DEFLATED (a directory STORED).
fn raw(manifest: &str, entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut z = ZipWriter::new(Vec::new());
    z.stored(MANIFEST, manifest.as_bytes()).unwrap();
    for (name, data) in entries {
        if name.ends_with('/') { z.stored(name, data).unwrap() } else { z.deflated(name, *data).unwrap() }
    }
    z.finish().unwrap()
}

/// The manifest listing `items` (kind, path), each digest right for `entries`.
fn listing(items: &[(&str, &str)], entries: &[(&str, &[u8])]) -> Value {
    let items: Vec<Item> = items
        .iter()
        .map(|(kind, path)| {
            let i = item(kind, path);
            let lines = entries
                .iter()
                .filter(|(n, _)| i.holds(n))
                .map(|(n, d)| Line { path: (*n).into(), len: d.len() as u64, sha256: sha256(d) })
                .collect();
            Item { digest: digest(lines), ..i }
        })
        .collect();
    serde_json::from_str(&manifest(items).to_json()).unwrap()
}

fn backup(items: &[(&str, &str)], entries: &[(&str, &[u8])]) -> Vec<u8> {
    raw(&listing(items, entries).to_string(), entries)
}

const THEME: &[(&str, &str)] = &[("theme", "themes/mine/")];

/// `zip` refused alike by a read and by a restore's first part, the phone left as it was.
fn refused(zip: &[u8]) -> Refusal {
    let mut kept = Kept::default();
    let r = read(zip, &mut kept).expect_err("refused");
    assert_eq!(crate::inspect::tests::refused_untouched(zip, &crate::inspect::tests::phone()), r);
    r
}

#[test]
fn guards_names() {
    for bad in ["themes/mine/../x", "/themes/mine/x", "themes/mine//x", "themes/mine\\x", "themes/mine/cafe\u{301}"] {
        assert_eq!(refused(&backup(THEME, &[(bad, b"x")])), Refusal::BadPath, "{bad:?}");
    }
    let alike = backup(THEME, &[("themes/mine/a", b"1"), ("themes/mine/A", b"2")]);
    assert_eq!(refused(&alike), Refusal::BadPath);
    let alike_nfc = backup(THEME, &[("themes/mine/é", b"1"), ("themes/mine/É", b"2")]);
    assert_eq!(refused(&alike_nfc), Refusal::BadPath);
    let both = backup(
        &[("theme", "themes/mine/"), ("theme", "themes/Mine/")],
        &[("themes/mine/a", b"1"), ("themes/Mine/b", b"2")],
    );
    assert_eq!(refused(&both), Refusal::BadPath, "two items alike but for case");
}

fn central_at(zip: &[u8], name: &str) -> usize {
    (0..zip.len())
        .find(|&p| {
            zip[p..].starts_with(&[0x50, 0x4b, 0x01, 0x02]) && {
                let n = u16::from_le_bytes([zip[p + 28], zip[p + 29]]) as usize;
                zip.get(p + 46..p + 46 + n) == Some(name.as_bytes())
            }
        })
        .unwrap()
}

#[test]
fn guards_a_symlink_read_as_plain_bytes() {
    let mut zip = backup(&[("android", "android/")], &[("android/external/link", b"../../../etc/passwd")]);
    let p = central_at(&zip, "android/external/link");
    zip[p + 4..p + 6].copy_from_slice(&0x0314u16.to_le_bytes()); // made by unix
    zip[p + 38..p + 42].copy_from_slice(&((0o120777u32) << 16).to_le_bytes()); // a symlink's mode
    let mut kept = Kept::default();
    read(&zip[..], &mut kept).unwrap();
    assert_eq!(kept.entries, [("android/external/link".to_string(), 0, false, b"../../../etc/passwd".to_vec())]);
    let ph = crate::inspect::tests::phone();
    let t = |s| Token::new(s).unwrap();
    inspect(crate::inspect::tests::saved(&zip).path(), &ph.caps, &ph.roots, &t("t1"), &t("launch")).unwrap();
    let staged = ph.dir.path().join("ext").join(RESTORE_DIR).join("t1").join(STAGING).join("android/external/link");
    assert!(std::fs::symlink_metadata(staged).unwrap().is_file());
}

/// Bytes that do not compress, so no ratio is what refuses them.
fn noise(n: usize) -> Vec<u8> {
    let mut x = 0x2545_f491_u32;
    (0..n)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            x as u8
        })
        .collect()
}

#[test]
fn guards_bombs() {
    let dict: &[(&str, &str)] = &[("dictionary", "data/pinyin/dictionaries/a.txt")];
    let zeros = vec![0u8; 2 << 20];
    assert_eq!(
        refused(&backup(dict, &[("data/pinyin/dictionaries/a.txt", &zeros)])),
        Refusal::TooBig,
        "past the ratio"
    );
    // a DEFLATED entry's header says 0 bytes: what is inflated is what counts
    let settings = noise((SMALL_BYTES + 1) as usize);
    assert_eq!(refused(&backup(&[("settings", "settings.json")], &[("settings.json", &settings)])), Refusal::TooBig);
    let small = |total: u64, entries: u64| youmo_zip::Limits { total_bytes: total, entries, ..LIMITS };
    let two = backup(THEME, &[("themes/mine/a", &noise(600)), ("themes/mine/b", &noise(600))]);
    assert!(read_with(&two[..], &mut Discard, small(2000, 3)).is_ok());
    assert_eq!(read_with(&two[..], &mut Discard, small(1100, 3)), Err(Refusal::TooBig), "all entries' bytes");
    assert_eq!(read_with(&two[..], &mut Discard, small(2000, 2)), Err(Refusal::TooManyEntries));
    let big_manifest = listing(THEME, &[("themes/mine/a", b"1")]);
    let mut big_manifest = big_manifest.as_object().unwrap().clone();
    big_manifest.insert("later".into(), json!(" ".repeat(SMALL_BYTES as usize)));
    let zip = raw(&Value::Object(big_manifest).to_string(), &[("themes/mine/a", b"1")]);
    assert_eq!(refused(&zip), Refusal::TooBig, "a manifest past 4 MB");
}

#[test]
fn guards_a_data_descriptor_that_lies() {
    let data = noise(5000);
    let mut zip = backup(THEME, &[("themes/mine/a", &data)]);
    let d = (0..zip.len()).rev().find(|&p| zip[p..].starts_with(&[0x50, 0x4b, 0x07, 0x08])).unwrap();
    let c = central_at(&zip, "themes/mine/a");
    zip[d + 12..d + 16].copy_from_slice(&10u32.to_le_bytes());
    zip[c + 24..c + 28].copy_from_slice(&10u32.to_le_bytes());
    assert_eq!(refused(&zip), Refusal::Corrupt { item: None });
}

#[test]
fn guards_the_central_directory_against_the_entries() {
    let mut zip = backup(THEME, &[("themes/mine/a", b"1"), ("themes/mine/b", b"2")]);
    let c = central_at(&zip, "themes/mine/b");
    zip[c + 16] ^= 1; // its CRC
    assert_eq!(refused(&zip), Refusal::Corrupt { item: None });
}

#[test]
fn guards_the_manifest_against_the_entries() {
    let entries: &[(&str, &[u8])] = &[("themes/mine/a", b"1")];
    let more = backup(&[("theme", "themes/mine/"), ("layout", "layouts/x.xml")], entries);
    assert_eq!(refused(&more), Refusal::Corrupt { item: Some("layouts/x.xml".into()) }, "listed, not there");
    let fewer = raw(&listing(&[], entries).to_string(), entries);
    assert_eq!(refused(&fewer), Refusal::Corrupt { item: None }, "there, not listed");
    let mut wrong = listing(THEME, entries);
    wrong["items"][0]["digest"] = json!("0".repeat(64));
    assert_eq!(refused(&raw(&wrong.to_string(), entries)), Refusal::Corrupt { item: Some("themes/mine/".into()) });
    let later: &[(&str, &[u8])] = &[("later/a", b"1")];
    let mut skipped = listing(&[("sticker-pack", "later/")], later);
    skipped["items"][0]["digest"] = json!("0".repeat(64));
    let r = refused(&raw(&skipped.to_string(), later));
    assert_eq!(r, Refusal::Corrupt { item: Some("later/".into()) }, "one this reader skips too");
    let mut files = listing(THEME, entries);
    files["items"][0]["files"] = json!(2);
    assert_eq!(refused(&raw(&files.to_string(), entries)), Refusal::Corrupt { item: Some("themes/mine/".into()) });
    let filled_dir = backup(THEME, &[("themes/mine/d/", b"x")]);
    assert_eq!(refused(&filled_dir), Refusal::Corrupt { item: Some("themes/mine/".into()) });
    let mut newer = listing(THEME, entries);
    newer["format"] = json!(FORMAT + 1);
    assert_eq!(refused(&raw(&newer.to_string(), entries)), Refusal::NewerFormat { version: FORMAT + 1 });
}

#[test]
fn guards_what_is_not_a_backup() {
    assert_eq!(refused(b""), Refusal::NotABackup);
    assert_eq!(refused(b"not a zip at all"), Refusal::NotABackup);
    let mut z = ZipWriter::new(Vec::new());
    z.deflated("shared_prefs/x.xml", &b"<map/>"[..]).unwrap();
    z.stored(MANIFEST, manifest(vec![]).to_json().as_bytes()).unwrap();
    assert_eq!(refused(&z.finish().unwrap()), Refusal::NotABackup, "the manifest not first");
}

#[test]
fn guards_a_cut_file() {
    let (zip, _) = sample();
    let first = names_in(&zip[..]).len();
    assert_eq!(first, 5);
    let after_manifest = zip.windows(4).skip(4).position(|w| w == [0x50, 0x4b, 0x03, 0x04]).unwrap() + 4;
    for cut in [after_manifest + 10, zip.len() / 2, zip.len() - 30, zip.len() - 1] {
        assert_eq!(refused(&zip[..cut]), Refusal::Corrupt { item: None }, "cut at {cut} of {}", zip.len());
    }
    let mut longer = zip.clone();
    longer.push(0);
    assert_eq!(refused(&longer), Refusal::Corrupt { item: None }, "bytes after the end");
}
