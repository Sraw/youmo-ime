use crate::built;
use crate::ed25519::verify;
use crate::manifest::{Manifest, PackKind, hex, key_name};
use crate::shelf::{Checker, ImportResult, Ports, Reason, Refusal, Shelf, Status, UNLISTED, VerifyDue};
use crate::testing::{b64, scratch, stored_zip, test_seed};
use ed25519_dalek::{Signer, SigningKey};
use sha2::{Digest, Sha256};
use std::path::Path;
use std::sync::atomic::{AtomicI64, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

fn h(s: &str) -> Vec<u8> {
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
}

#[test]
fn rfc_8032_vectors_verify_and_a_changed_bit_does_not() {
    // RFC 8032 §7.1, TEST 1, 2 and 3
    let vectors = [
        (
            "d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a",
            "",
            "e5564300c360ac729086e2cc806e828a84877f1eb8e5d974d873e065224901555fb8821590a33bacc61e39701cf9b46bd25bf5f0595bbe24655141438e7a100b",
        ),
        (
            "3d4017c3e843895a92b70aa74d1b7ebc9c982ccf2ec4968cc0cd55f12af4660c",
            "72",
            "92a009a9f0d4cab8720e820b5f642540a2b27b5416503f8fb3762223ebdb69da085ac1e43e15996e458f3613d0f11d8c387b2eaeb4302aeeb00d291612bb0c00",
        ),
        (
            "fc51cd8e6218a1a38da47ed00230f0580816ed13ba3303ac5deb911548908025",
            "af82",
            "6291d657deec24024827e69c3abe01a30ce548a284743a445e3680d7db5ac3ac18ff9b538d16f290ae67f760984dc6594a7c15e9716ed28dc027beceea1ec40a",
        ),
    ];
    for (key, msg, sig) in vectors {
        let (key, msg, sig) = (h(key), h(msg), h(sig));
        assert!(verify(&key, &msg, &sig));
        let mut bad = sig.clone();
        bad[0] ^= 1;
        assert!(!verify(&key, &msg, &bad));
        let mut other = msg.clone();
        other.push(0);
        assert!(!verify(&key, &other, &sig));
        // S plus the group order: the same point, refused as Kotlin's `s >= L`
        let mut big = sig.clone();
        let l = h("edd3f55c1a631258d69cf7a2def9de1400000000000000000000000000000010");
        let mut carry = 0u16;
        for i in 0..32 {
            let v = u16::from(big[32 + i]) + u16::from(l[i]) + carry;
            big[32 + i] = v as u8;
            carry = v >> 8;
        }
        assert!(!verify(&key, &msg, &big));
        assert!(!verify(&key[..31], &msg, &sig) && !verify(&key, &msg, &sig[..63]));
    }
}

fn manifest_json(kind: &str, version: i32, format: i32, files: &[(&str, &[u8])]) -> Vec<u8> {
    let list: Vec<String> = files
        .iter()
        .map(|(p, d)| format!(r#"{{"path":"{p}","size":{},"sha256":"{}"}}"#, d.len(), hex(&Sha256::digest(d))))
        .collect();
    format!(r#"{{"pack":"{kind}","version":{version},"format":{format},"key":"test","files":[{}]}}"#, list.join(","))
        .into_bytes()
}

fn signed_pack(seed: [u8; 32], manifest: &[u8], files: &[(&str, &[u8])]) -> Vec<u8> {
    let sig = SigningKey::from_bytes(&seed).sign(manifest).to_bytes();
    let mut entries: Vec<(&str, &[u8])> = vec![("manifest.json", manifest), ("manifest.sig", &sig)];
    entries.extend_from_slice(files);
    stored_zip(&entries)
}

const PINYIN: &[u8] = b"pinyin data, as many bytes as it takes";
const FILES: &[(&str, &[u8])] = &[("engine/pinyin.data", PINYIN), ("handwriting/model.bin", b"ink")];

fn good(version: i32) -> Vec<u8> {
    signed_pack(test_seed(), &manifest_json("text", version, built::TEXT_FORMAT, FILES), FILES)
}

struct FakePorts {
    now: Arc<AtomicI64>,
    free: Arc<AtomicU64>,
    log: Arc<Mutex<Vec<String>>>,
}

impl Ports for FakePorts {
    fn now_ms(&self) -> i64 {
        self.now.load(Ordering::Relaxed)
    }
    fn free_space(&self, _: &Path) -> u64 {
        self.free.load(Ordering::Relaxed)
    }
    fn refusal(&self, engine: &str) -> Option<Reason> {
        (engine == built::FUN).then_some(Reason::Cpu)
    }
    fn log(&self, line: &str) {
        self.log.lock().unwrap().push(line.to_string());
    }
}

fn logging(root: &Path) -> (Shelf, Arc<Mutex<Vec<String>>>) {
    let log = Arc::new(Mutex::new(Vec::new()));
    let ports =
        FakePorts { now: Arc::new(AtomicI64::new(1_000)), free: Arc::new(AtomicU64::new(u64::MAX)), log: log.clone() };
    (Shelf::new(root.to_path_buf(), built::checker(), 0, Box::new(ports)), log)
}

fn shelf(root: &Path) -> (Shelf, Arc<AtomicI64>, Arc<AtomicU64>) {
    let (now, free) = (Arc::new(AtomicI64::new(1_000)), Arc::new(AtomicU64::new(u64::MAX)));
    let ports = FakePorts { now: now.clone(), free: free.clone(), log: Arc::default() };
    (Shelf::new(root.to_path_buf(), built::checker(), 0, Box::new(ports)), now, free)
}

fn import(s: &Shelf, bytes: &[u8]) -> ImportResult {
    s.import(bytes, &mut |_, _| {})
}

#[test]
fn a_good_pack_is_installed_read_back_and_verified_once_due() {
    let root = scratch("shelf-good");
    let (s, ..) = shelf(&root);
    s.load(true);
    assert_eq!(s.status(PackKind::Text), Status::Missing);
    let mut seen = 0;
    let r = s.import(good(2).as_slice(), &mut |done, total| {
        assert_eq!(total, (PINYIN.len() + 3) as u64);
        seen = done;
    });
    assert!(matches!(r, ImportResult::Imported { replaced: None, .. }), "{r:?}");
    assert_eq!(seen, (PINYIN.len() + 3) as u64);
    let (again, now, _) = shelf(&root);
    again.load(true);
    let dir = again.dir(PackKind::Text).unwrap();
    assert_eq!(std::fs::read(dir.join("engine/pinyin.data")).unwrap(), PINYIN);
    assert_eq!(again.due(PackKind::Text), VerifyDue::Unverified);
    assert!(!again.verify(PackKind::Text));
    assert_eq!(again.verified_at(PackKind::Text), Some(1_000));
    assert_eq!(again.due(PackKind::Text), VerifyDue::None);
    now.store(1_000 + crate::shelf::VERIFY_EVERY_MS + 1, Ordering::Relaxed);
    assert_eq!(again.due(PackKind::Text), VerifyDue::Stale);
    assert!(matches!(import(&again, &good(2)), ImportResult::AlreadyThere(_)));
    // a newer one replaces it; the old generation stays till the sweep
    let r = import(&again, &good(3));
    assert!(matches!(&r, ImportResult::Imported { replaced: Some(m), .. } if m.version == 2), "{r:?}");
    assert_eq!(std::fs::read_dir(root.join("text")).unwrap().count(), 3);
    again.sweep();
    assert_eq!(std::fs::read_dir(root.join("text")).unwrap().count(), 2);
}

#[test]
fn a_file_changed_after_the_import_is_damage_found_by_the_verify() {
    let root = scratch("shelf-damage");
    let (s, ..) = shelf(&root);
    import(&s, &good(2));
    std::fs::write(s.dir(PackKind::Text).unwrap().join("engine/pinyin.data"), b"pinyin data, as many bytes as it tak3")
        .unwrap();
    assert!(s.verify(PackKind::Text));
    assert!(matches!(s.status(PackKind::Text), Status::Damaged(_)));
    let (again, ..) = shelf(&root);
    again.load(false);
    assert!(matches!(again.status(PackKind::Text), Status::Damaged(_)), "the mark kept");
    // imported again: mended
    assert!(matches!(import(&again, &good(2)), ImportResult::Imported { .. }));
}

#[test]
fn bad_packs_are_refused_and_nothing_in_use_changes() {
    let root = scratch("shelf-bad");
    let (s, _, free) = shelf(&root);
    let other = signed_pack([7; 32], &manifest_json("text", 2, built::TEXT_FORMAT, FILES), FILES);
    assert_eq!(import(&s, &other), ImportResult::Refused(Refusal::BadSignature("test".into())));
    let pack = good(2);
    let at = pack.windows(PINYIN.len()).position(|w| w == PINYIN).unwrap();
    // cut within a file's bytes (a cut in the central directory alone loses nothing a stream reads)
    assert_eq!(import(&s, &pack[..at + 5]), ImportResult::Refused(Refusal::BadFile("engine/pinyin.data".into())));
    let mut changed = pack.clone();
    changed[at] ^= 1;
    assert_eq!(import(&s, &changed), ImportResult::Refused(Refusal::BadFile("engine/pinyin.data".into())));
    let newer = manifest_json("text", 2, built::TEXT_FORMAT + 1, FILES);
    assert!(matches!(
        import(&s, &signed_pack(test_seed(), &newer, FILES)),
        ImportResult::Refused(Refusal::Incompatible(m)) if m.format == built::TEXT_FORMAT + 1
    ));
    let missing = signed_pack(test_seed(), &manifest_json("text", 2, built::TEXT_FORMAT, FILES), &FILES[..1]);
    assert_eq!(import(&s, &missing), ImportResult::Refused(Refusal::BadFile("handwriting/model.bin".into())));
    let extra: Vec<(&str, &[u8])> = [FILES, &[("engine/stroke.data", b"x")]].concat();
    let unlisted = signed_pack(test_seed(), &manifest_json("text", 2, built::TEXT_FORMAT, FILES), &extra);
    assert_eq!(import(&s, &unlisted), ImportResult::Refused(Refusal::BadFile(UNLISTED.into())));
    assert!(matches!(import(&s, b"not a zip"), ImportResult::Refused(Refusal::NotAPack(_))));
    free.store(10, Ordering::Relaxed);
    assert!(matches!(import(&s, &pack), ImportResult::Refused(Refusal::NoSpace { free: 10, .. })));
    assert_eq!(s.status(PackKind::Text), Status::Missing);
    assert!(std::fs::read_dir(root.join("text")).unwrap().next().is_none(), "no staging left");
}

#[test]
fn a_pack_file_is_checked_in_place_as_an_import_would() {
    let dir = scratch("check-file");
    let checker = built::checker();
    let p = dir.join("text.youmopack");
    std::fs::write(&p, good(2)).unwrap();
    assert_eq!(checker.check_file(&p).unwrap().version, 2);
    let mut changed = good(2);
    let at = changed.windows(PINYIN.len()).position(|w| w == PINYIN).unwrap();
    changed[at + 3] ^= 0x20;
    std::fs::write(&p, &changed).unwrap();
    assert_eq!(checker.check_file(&p), Err(Refusal::BadFile("engine/pinyin.data".into())));
    assert!(matches!(built::checker().check_file(&dir), Err(Refusal::Unreadable(_))));
}

#[test]
fn only_the_enhanced_engine_asks_for_the_cpu_and_memory() {
    const GIB: u64 = 1 << 30;
    for (why, missing, memory, want) in [
        ("8 GiB, every CPU feature", Some(0), 8 * GIB, None),
        ("a 6 GB phone as it reports itself", Some(0), 5 * GIB + GIB / 2, None),
        ("just 5 GiB", Some(0), 5 * GIB, None),
        ("a byte under 5 GiB", Some(0), 5 * GIB - 1, Some(Reason::Memory)),
        ("a CPU feature missing", Some(1), 8 * GIB, Some(Reason::Cpu)),
        ("a CPU feature missing before the memory low", Some(4), 3 * GIB, Some(Reason::Cpu)),
        ("the library not loading, whatever the CPU lacks", None, 8 * GIB, Some(Reason::Runtime)),
        ("the library missing before the memory low", None, 3 * GIB, Some(Reason::Runtime)),
    ] {
        assert_eq!(built::engine_refusal(built::FUN, missing, memory), want, "{why}");
    }
    for engine in [PackKind::Voice.engine(), PackKind::Text.engine()] {
        assert_eq!(built::engine_refusal(engine, None, 0), None);
    }
}

#[test]
fn manifests_are_read_as_kotlins_reads_them() {
    let m = Manifest::parse(&manifest_json("text", 2, 1, FILES)).unwrap();
    assert_eq!((m.kind, m.engine.as_str(), m.size()), (PackKind::Text, "text", (PINYIN.len() + 3) as u64));
    let bad = |json: &str| Manifest::parse(json.as_bytes()).unwrap_err();
    let file = |p: &str, size: &str| {
        format!(
            r#"{{"pack":"text","version":1,"format":1,"files":[{{"path":"{p}","size":{size},"sha256":"{}"}}]}}"#,
            "0".repeat(64)
        )
    };
    assert_eq!(bad(&file("engine/../x", "1")), "bad path engine/../x");
    assert_eq!(bad(&file("voice/x", "1")), "voice/x is not the text pack's");
    assert_eq!(bad(&file("engine/pinyin.data", "1.5")), "bad engine/pinyin.data's size");
    assert_eq!(bad(&file("engine/pinyin.data", "-1")), "bad engine/pinyin.data's size");
    assert!(Manifest::parse(file("engine/pinyin.data", "1e3").as_bytes()).is_ok());
    assert_eq!(bad(r#"{"pack":"maps"}"#), "unknown pack maps");
    assert_eq!(bad("[]"), "manifest is no object");
    let voice = Manifest::parse(br#"{"pack":"voice","engine":"fun","version":1,"format":2,"files":[]}"#).unwrap();
    assert_eq!(voice.engine, "fun");
    assert!(matches!(built::checker().judge(&voice), Status::Ready(_) | Status::NeedsUpdate(_)));
    // contract: the content hash AssetPacksPlugin and PackManifestTest.kt have for the same manifest
    let one = r#"{"pack":"voice","version":1,"format":1,"files":[{"path":"voice/a","size":1,"sha256":"ZEROS"}]}"#;
    let one = Manifest::parse(one.replace("ZEROS", &"0".repeat(64)).as_bytes()).unwrap();
    assert_eq!(one.content_sha256(), "22673f57195026c437f22687cb73a037475ed8f8f1a6d27980e4b389971da34e");
    assert!(m.same_as(&Manifest::parse(&manifest_json("text", 2, 1, &[FILES[1], FILES[0]])).unwrap()));
    assert_eq!(key_name(&b64("02FVPxAbApzuvozq7cQSHWSYMO3BkTbmq2FJghOZOxk=")).len(), 16);
}

#[test]
fn an_engine_this_phone_does_not_run_is_refused_before_a_copy() {
    let root = scratch("shelf-fun");
    let (s, ..) = shelf(&root);
    let files: &[(&str, &[u8])] = &[("voice/model.bin", b"m")];
    let m = format!(
        r#"{{"pack":"voice","engine":"fun","version":{},"format":{},"files":[{{"path":"voice/model.bin","size":1,"sha256":"{}"}}]}}"#,
        built::VOICE_FUN_MIN_VERSION,
        built::VOICE_FUN_FORMAT,
        hex(&Sha256::digest(b"m"))
    );
    let r = import(&s, &signed_pack(test_seed(), m.as_bytes(), files));
    assert!(matches!(r, ImportResult::Refused(Refusal::Unsupported(_, Reason::Cpu))), "{r:?}");
    assert!(!root.join("voice").exists() || std::fs::read_dir(root.join("voice")).unwrap().next().is_none());
}

#[test]
fn checker_wants_a_key_and_each_slot() {
    assert!(Checker::new(vec![], built::requirements()).is_err());
    assert!(!built::RELEASE_KEYS.is_empty() && !built::TEST_KEYS.is_empty());
}

fn signed_any(files: &[(&str, &[u8])], deflate: bool, descriptor: bool) -> Vec<u8> {
    let manifest = manifest_json("text", 2, built::TEXT_FORMAT, files);
    let sig = SigningKey::from_bytes(&test_seed()).sign(&manifest).to_bytes();
    let mut entries: Vec<(&str, &[u8])> = vec![("manifest.json", &manifest), ("manifest.sig", &sig)];
    entries.extend_from_slice(files);
    crate::testing::any_zip(&entries, deflate, descriptor)
}

#[test]
fn a_pack_zipped_again_with_compression_imports_and_is_stored_for_mapping() {
    let big: Vec<u8> = (0..200_000u32).flat_map(|i| (i % 251).to_le_bytes()).collect();
    let files: &[(&str, &[u8])] = &[("engine/pinyin.data", &big), ("handwriting/model.bin", b"ink")];
    for (deflate, descriptor) in [(true, true), (true, false), (false, false)] {
        let root = scratch("shelf-rezipped");
        let (s, ..) = shelf(&root);
        let pack = signed_any(files, deflate, descriptor);
        assert!(matches!(import(&s, &pack), ImportResult::Imported { .. }), "{deflate} {descriptor}");
        assert_eq!(std::fs::read(s.dir(PackKind::Text).unwrap().join("engine/pinyin.data")).unwrap(), big);
        let dir = scratch("check-rezipped");
        let (src, out) = (dir.join("in.zip"), dir.join("text.youmopack"));
        std::fs::write(&src, &pack).unwrap();
        let checker = built::checker();
        assert_eq!(checker.begin(&src).and_then(|c| c.write_to(&out)).unwrap().version, 2);
        // what it wrote maps in place and checks through again
        let source = crate::DataSource::open(&out).unwrap();
        assert_eq!(source.find("engine/pinyin.data").unwrap().length, big.len() as u64);
        assert!(checker.check_file(&out).is_ok());
    }
    // compressed bytes changed or cut: refused, and no output left
    let pack = signed_any(files, true, true);
    let dir = scratch("check-rezipped-bad");
    let (src, out) = (dir.join("in.zip"), dir.join("text.youmopack"));
    let mut changed = pack.clone();
    let at = changed.len() / 2;
    changed[at] ^= 0x55;
    std::fs::write(&src, &changed).unwrap();
    assert!(built::checker().begin(&src).and_then(|c| c.write_to(&out)).is_err());
    assert!(!out.exists());
}

// a download that did not finish, wherever it stopped: damaged on every platform, never a zip library's words
#[test]
fn a_pack_cut_off_anywhere_is_a_damaged_one() {
    let files: &[(&str, &[u8])] = &[("engine/pinyin.data", PINYIN), ("handwriting/model.bin", b"strokes")];
    for (deflate, descriptor) in [(false, false), (true, false), (true, true)] {
        let pack = signed_any(files, deflate, descriptor);
        let dir = scratch("cut-off");
        let (src, out) = (dir.join("in.zip"), dir.join("text.youmopack"));
        let starts: Vec<_> = (0..pack.len() - 3).filter(|&i| pack[i..i + 4] == [0x50, 0x4b, 3, 4]).collect();
        // from the first header's end to the last file's
        for len in 30..pack.len() - 22 {
            std::fs::write(&src, &pack[..len]).unwrap();
            let told = built::checker().begin(&src).and_then(|c| c.write_to(&out));
            let Err(Refusal::BadFile(name)) = &told else { panic!("{deflate} {descriptor} cut at {len}: {told:?}") };
            let names = ["manifest.json", "manifest.sig", "engine/pinyin.data", "handwriting/model.bin"];
            let within = starts.iter().filter(|&&s| s <= len).count() - 1;
            assert_eq!(name, names[within], "{deflate} {descriptor} cut at {len}");
            assert!(!out.exists());
        }
        let r = import_fresh(&pack[..starts[2] + 60]);
        assert_eq!(r, ImportResult::Refused(Refusal::BadFile("engine/pinyin.data".into())), "Android's way in");
    }
}

// a local header field of the entry [name] in [zip], set to [value]
fn patch(zip: &mut [u8], name: &str, field: usize, value: u32) {
    let at = (0..zip.len() - 30)
        .find(|&i| zip[i..i + 4] == [0x50, 0x4b, 3, 4] && zip[i + 30..].starts_with(name.as_bytes()))
        .unwrap();
    zip[at + field..at + field + 4].copy_from_slice(&value.to_le_bytes());
}

fn import_fresh(pack: &[u8]) -> ImportResult {
    static N: AtomicU64 = AtomicU64::new(0);
    let (s, ..) = shelf(&scratch(&format!("shelf-quirks-{}", N.fetch_add(1, Ordering::Relaxed))));
    import(&s, pack)
}

// a pack whose manifest lists [listed], its zip holding [extra] after them
fn signed_with(listed: &[(&str, &[u8])], extra: &[(&str, &[u8])], deflate: bool) -> Vec<u8> {
    let manifest = manifest_json("text", 2, built::TEXT_FORMAT, listed);
    let sig = SigningKey::from_bytes(&test_seed()).sign(&manifest).to_bytes();
    let mut all: Vec<(&str, &[u8])> = vec![("manifest.json", &manifest), ("manifest.sig", &sig)];
    all.extend_from_slice(listed);
    all.extend_from_slice(extra);
    crate::testing::any_zip(&all, deflate, deflate)
}

#[test]
fn stored_entries_are_read_as_javas_reads_them() {
    let files: &[(&str, &[u8])] = &[("engine/pinyin.data", PINYIN), ("handwriting/model.bin", b"")];
    // a STORED entry's compressed size is never looked at, nor an empty one's CRC
    let mut pack = signed_any(files, false, false);
    patch(&mut pack, "engine/pinyin.data", 18, 7);
    patch(&mut pack, "handwriting/model.bin", 14, 0xDEAD_BEEF);
    {
        let r = import_fresh(&pack);
        assert!(matches!(r, ImportResult::Imported { .. }), "{r:?}");
    }
    // a CRC wrong on a file with bytes still fails
    let mut pack = signed_any(files, false, false);
    patch(&mut pack, "engine/pinyin.data", 14, 0xDEAD_BEEF);
    assert_eq!(import_fresh(&pack), ImportResult::Refused(Refusal::BadFile("engine/pinyin.data".into())));
}

// tampered with by hand: the zip's own checksums right, the signature the real manifest's
#[test]
fn a_file_changed_with_the_zips_checksum_made_right_is_refused() {
    let other = PINYIN.iter().map(|b| b ^ 1).collect::<Vec<_>>();
    let manifest = manifest_json("text", 2, built::TEXT_FORMAT, FILES);
    let sig = SigningKey::from_bytes(&test_seed()).sign(&manifest).to_bytes();
    let pack = |pinyin: &[u8], deflate| {
        let entries = [("manifest.json", &manifest[..]), ("manifest.sig", &sig), (FILES[0].0, pinyin), FILES[1]];
        crate::testing::any_zip(&entries, deflate, deflate)
    };
    for deflate in [false, true] {
        assert!(matches!(import_fresh(&pack(PINYIN, deflate)), ImportResult::Imported { .. }), "{deflate}");
        let r = import_fresh(&pack(&other, deflate));
        assert_eq!(r, ImportResult::Refused(Refusal::BadFile("engine/pinyin.data".into())), "{deflate}");
        // the iPhone's and HarmonyOS's way in
        let dir = scratch("check-tampered");
        let (picked, out) = (dir.join("in.zip"), dir.join("text.youmopack"));
        std::fs::write(&picked, pack(&other, deflate)).unwrap();
        let r = built::checker().begin(&picked).and_then(|c| c.write_to(&out));
        assert_eq!(r, Err(Refusal::BadFile("engine/pinyin.data".into())), "{deflate}");
        assert!(!out.exists(), "{deflate}");
    }
}

#[test]
fn an_unknown_method_fails_on_reading_the_entry() {
    let mut pack = signed_any(&[("engine/pinyin.data", PINYIN)], false, false);
    patch(&mut pack, "engine/pinyin.data", 8, 12);
    assert_eq!(import_fresh(&pack), ImportResult::Refused(Refusal::BadFile("engine/pinyin.data".into())));
    let mut pack = signed_with(&[("engine/pinyin.data", PINYIN)], &[("x/other", b"z")], false);
    patch(&mut pack, "x/other", 8, 12);
    assert_eq!(import_fresh(&pack), ImportResult::Refused(Refusal::BadFile(UNLISTED.into())));
}

#[test]
fn a_directory_entry_holding_bytes_is_refused_and_an_empty_one_taken() {
    let listed: &[(&str, &[u8])] = &[("engine/pinyin.data", PINYIN)];
    let r = import_fresh(&signed_with(listed, &[("engine/", b"")], true));
    assert!(matches!(r, ImportResult::Imported { .. }), "{r:?}");
    let zeros = vec![0u8; 1 << 20];
    let r = import_fresh(&signed_with(listed, &[("engine/", &zeros)], true));
    assert_eq!(r, ImportResult::Refused(Refusal::BadFile(UNLISTED.into())));
}

#[test]
fn a_mapped_pack_whose_directory_points_past_its_checked_entries_is_refused() {
    let dir = scratch("forged-directory");
    let p = dir.join("text.youmopack");
    let genuine = good(2);
    std::fs::write(&p, &genuine).unwrap();
    assert_eq!(built::checker().installed(&p).unwrap().version, 2);
    // forged bytes appended behind junk, the directory's pinyin record pointed at them
    let dir_at = u32::from_le_bytes(genuine[genuine.len() - 6..genuine.len() - 2].try_into().unwrap()) as usize;
    let mut forged = genuine[..dir_at].to_vec();
    forged.extend_from_slice(b"junk");
    let local_at = forged.len() as u32;
    forged.extend_from_slice(&crate::testing::stored_zip(&[("engine/pinyin.data", b"evil")])[..30 + 18 + 4]);
    let mut directory = genuine[dir_at..].to_vec();
    let name = directory.windows(18).position(|w| w == b"engine/pinyin.data").unwrap();
    directory[name - 4..name].copy_from_slice(&local_at.to_le_bytes());
    let new_dir_at = forged.len() as u32;
    let end = directory.len() - 22;
    directory[end + 16..end + 20].copy_from_slice(&new_dir_at.to_le_bytes());
    forged.extend_from_slice(&directory);
    std::fs::write(&p, &forged).unwrap();
    assert!(crate::DataSource::open(&p).is_err());
    assert!(matches!(built::checker().installed(&p), Err(Refusal::Unreadable(_))));
    // a changed manifest's signature fails there too
    let mut changed = genuine.clone();
    let at = changed.windows(6).position(|w| w == b"\"text\"").unwrap();
    changed[at + 1] = b'T';
    std::fs::write(&p, &changed).unwrap();
    assert!(matches!(built::checker().installed(&p), Err(Refusal::BadSignature(_))));
}

#[test]
fn text_from_a_pack_is_shown_without_control_or_direction_marks() {
    assert_eq!(crate::shelf::shown("key\n\u{202E}ok"), "keyok…");
    assert_eq!(crate::shelf::shown("release"), "release");
    assert_eq!(crate::shelf::shown(&"x".repeat(100)).chars().count(), 65);
}

#[test]
fn a_generation_name_taken_by_a_kept_generation_is_not_chosen_again() {
    let dir = scratch("fresh-generation");
    std::fs::create_dir_all(dir.join("g5000-7/engine")).unwrap();
    std::fs::create_dir_all(dir.join("g5000-8")).unwrap();
    assert_eq!(crate::shelf::fresh_generation(&dir, 5000, 7), dir.join("g5000-9"));
    assert_eq!(crate::shelf::fresh_generation(&dir, 5000, 3), dir.join("g5000-3"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_rename_that_fails_on_a_name_taken_meanwhile_leaves_what_took_it() {
    let root = scratch("shelf-rename-fails");
    let (s, ..) = shelf(&root);
    s.load(true);
    assert!(matches!(import(&s, &good(2)), ImportResult::Imported { .. }));
    let installed = s.dir(PackKind::Text).unwrap();
    // the name taken by the pack in use: the rename onto its non-empty directory fails
    crate::shelf::BEFORE_RENAME.set(Some(Box::new(move |generation: &Path| {
        std::fs::rename(&installed, generation).unwrap();
        std::fs::write(
            generation.parent().unwrap().join("current"),
            generation.file_name().unwrap().as_encoded_bytes(),
        )
        .unwrap();
    })));
    let r = import(&s, &good(3));
    crate::shelf::BEFORE_RENAME.set(None);
    assert!(!matches!(r, ImportResult::Imported { .. }), "{r:?}");
    let (again, ..) = shelf(&root);
    again.load(true);
    assert!(matches!(again.status(PackKind::Text), Status::Ready(m) if m.version == 2));
    assert_eq!(std::fs::read(again.dir(PackKind::Text).unwrap().join("engine/pinyin.data")).unwrap(), PINYIN);
    let _ = std::fs::remove_dir_all(&root);
}

// what the pack's folder holds, by name
fn in_folder(root: &Path) -> Vec<String> {
    let list = std::fs::read_dir(root.join("text")).unwrap();
    let mut names: Vec<_> = list.map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
    names.sort();
    names
}

#[cfg(unix)]
#[test]
fn a_pointer_that_cannot_be_read_deletes_no_pack() {
    use std::os::unix::fs::PermissionsExt;
    let root = scratch("shelf-unreadable");
    let (s, ..) = shelf(&root);
    import(&s, &good(2));
    let pointer = root.join("text/current");
    let there = in_folder(&root);
    let readable = |mode| std::fs::set_permissions(&pointer, std::fs::Permissions::from_mode(mode)).unwrap();
    readable(0o000);
    assert!(std::fs::read(&pointer).is_err(), "run as root, which reads it all the same");
    let (again, ..) = shelf(&root);
    again.load(true);
    assert!(matches!(again.status(PackKind::Text), Status::Missing));
    again.tidy();
    again.sweep();
    assert_eq!(in_folder(&root), there);
    readable(0o600);
    again.load(true);
    assert!(matches!(again.status(PackKind::Text), Status::Ready(m) if m.version == 2));
    let _ = std::fs::remove_dir_all(&root);
}

// killed in its first import: nothing installed names what is in use
#[test]
fn a_sweep_clears_what_a_first_import_cut_short_left() {
    let root = scratch("shelf-first-killed");
    let (s, ..) = shelf(&root);
    let staged = root.join("text/.staging-1");
    std::fs::create_dir_all(&staged).unwrap();
    std::fs::write(staged.join("half"), b"half").unwrap();
    s.sweep();
    assert_eq!(in_folder(&root).len(), 1, "may still be going on");
    let old = std::time::SystemTime::now() - std::time::Duration::from_secs(3600);
    let mut dir = std::fs::File::options();
    dir.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // FILE_WRITE_ATTRIBUTES, and FILE_FLAG_BACKUP_SEMANTICS as it is a directory
        dir.access_mode(0x100).custom_flags(0x0200_0000);
    }
    dir.open(&staged).unwrap().set_modified(old).unwrap();
    s.sweep();
    assert!(in_folder(&root).is_empty(), "{:?}", in_folder(&root));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_sweep_leaves_the_pack_another_process_is_installing() {
    let root = scratch("shelf-installing");
    let (s, ..) = shelf(&root);
    import(&s, &good(2));
    let (other, at) = (root.clone(), root.join("text"));
    // the moment between the two renames: the new one has its name, the pointer still names the old
    crate::shelf::BEFORE_RENAME.set(Some(Box::new(move |generation: &Path| {
        let staging = std::fs::read_dir(&at)
            .unwrap()
            .map(|e| e.unwrap().path())
            .find(|p| p.is_dir() && p.file_name().unwrap().to_string_lossy().starts_with(".staging-"));
        let staging = staging.unwrap();
        std::fs::rename(&staging, generation).unwrap();
        shelf(&other).0.sweep();
        std::fs::rename(generation, &staging).expect("swept");
    })));
    let r = import(&s, &good(3));
    crate::shelf::BEFORE_RENAME.set(None);
    assert!(matches!(r, ImportResult::Imported { .. }), "{r:?}");
    // and then only what it replaced goes
    s.sweep();
    assert_eq!(in_folder(&root).len(), 2, "{:?}", in_folder(&root));
    let (again, ..) = shelf(&root);
    again.load(false);
    assert!(matches!(again.status(PackKind::Text), Status::Ready(m) if m.version == 3));
    let _ = std::fs::remove_dir_all(&root);
}

// any failure but its absence, here the pointer a folder: not taken for a shelf with no pack in use
#[test]
fn only_a_pointer_not_there_says_no_pack_is_in_use() {
    let root = scratch("shelf-pointer");
    let (s, ..) = shelf(&root);
    import(&s, &good(2));
    let pointer = root.join("text/current");
    std::fs::remove_file(&pointer).unwrap();
    std::fs::create_dir(&pointer).unwrap();
    let there = in_folder(&root);
    let (again, log) = logging(&root);
    again.load(true);
    assert_eq!(in_folder(&root), there);
    std::fs::remove_dir(&pointer).unwrap();
    assert!(matches!(import(&again, &good(2)), ImportResult::Imported { .. }));
    let said = log.lock().unwrap().join("\n");
    assert!(said.starts_with("pack import: text v2 copied, the one there (unread) not used: current: "), "{said}");
    std::fs::remove_file(&pointer).unwrap();
    again.load(true);
    assert!(in_folder(&root).is_empty());
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn the_same_pack_copied_again_logs_why() {
    let root = scratch("shelf-why");
    let (s, log) = logging(&root);
    import(&s, &good(2));
    assert!(matches!(import(&s, &good(2)), ImportResult::AlreadyThere(_)));
    assert!(log.lock().unwrap().is_empty());
    let file = s.dir(PackKind::Text).unwrap().join("engine/pinyin.data");
    let mut bytes = PINYIN.to_vec();
    bytes[0] ^= 1;
    std::fs::write(&file, &bytes).unwrap();
    assert!(matches!(import(&s, &good(2)), ImportResult::Imported { .. }));
    let hash = format!(
        "pack import: text v2 copied, the one there (v2) not used: engine/pinyin.data: {} bytes, another hash",
        PINYIN.len()
    );
    assert_eq!(*log.lock().unwrap(), [hash]);
    log.lock().unwrap().clear();
    let dir = s.dir(PackKind::Text).unwrap();
    std::fs::write(dir.join("engine/pinyin.data"), b"").unwrap();
    s.load(false);
    import(&s, &good(2));
    let size = "pack import: text v2 copied, the one there (v2) not used: engine/pinyin.data: 0 bytes";
    assert_eq!(*log.lock().unwrap(), [size]);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_pack_copied_whole_but_not_pointed_to_is_deleted() {
    let root = scratch("shelf-unpointed");
    let (s, ..) = shelf(&root);
    import(&s, &good(2));
    let before = in_folder(&root);
    // a folder where the pointer is written: that write fails, after the new pack has its name
    let in_the_way = root.join("text/current.tmp");
    let made = in_the_way.clone();
    crate::shelf::BEFORE_RENAME.set(Some(Box::new(move |_: &Path| std::fs::create_dir(&made).unwrap())));
    let r = import(&s, &good(3));
    crate::shelf::BEFORE_RENAME.set(None);
    assert!(matches!(r, ImportResult::Refused(Refusal::Unreadable(_))), "{r:?}");
    std::fs::remove_dir(&in_the_way).unwrap();
    assert_eq!(in_folder(&root), before);
    assert!(matches!(s.status(PackKind::Text), Status::Ready(m) if m.version == 2));
    let _ = std::fs::remove_dir_all(&root);
}

// a raised text format: this build still takes the older packs, while a build of the older format alone (up to 0.7.2)
// refuses the newer one as needing a newer app, not reading characters past the BMP it cannot index
#[test]
fn the_older_text_format_is_still_taken_and_a_build_of_it_alone_refuses_the_newer() {
    const { assert!(built::TEXT_MIN_FORMAT < built::TEXT_FORMAT) };
    let root = scratch("shelf-formats");
    let (s, ..) = shelf(&root);
    let older = signed_pack(test_seed(), &manifest_json("text", 2, built::TEXT_MIN_FORMAT, FILES), FILES);
    assert!(matches!(import(&s, &older), ImportResult::Imported { .. }));
    let newer = signed_pack(test_seed(), &manifest_json("text", 3, built::TEXT_FORMAT, FILES), FILES);
    assert!(matches!(import(&s, &newer), ImportResult::Imported { .. }));
    let below = signed_pack(test_seed(), &manifest_json("text", 2, built::TEXT_MIN_FORMAT - 1, FILES), FILES);
    assert!(matches!(import(&s, &below), ImportResult::Refused(Refusal::Incompatible(_))));

    let old_build = crate::manifest::Requirement::of(PackKind::Text, built::TEXT_MIN_FORMAT, 1);
    let m = Manifest::parse(&manifest_json("text", 3, built::TEXT_FORMAT, FILES)).unwrap();
    assert!(old_build.needs_newer_app(&m));
    let m = Manifest::parse(&manifest_json("text", 2, built::TEXT_MIN_FORMAT, FILES)).unwrap();
    assert!(!old_build.needs_newer_app(&m) && !old_build.needs_update(&m));
}

// as text pack 5 brings 笔画's words to an app of 0.8.0: a file in the pack's own directories is taken, whatever its name
#[test]
fn a_file_this_build_does_not_know_comes_in_with_the_pack() {
    let root = scratch("shelf-unknown");
    let (s, ..) = shelf(&root);
    s.load(true);
    let files: &[(&str, &[u8])] = &[FILES[0], ("engine/table/stroke-words.data", b"ranked"), FILES[1]];
    let pack = signed_pack(test_seed(), &manifest_json("text", 5, built::TEXT_FORMAT, files), files);
    let r = import(&s, &pack);
    assert!(matches!(r, ImportResult::Imported { .. }), "{r:?}");
    let dir = s.dir(PackKind::Text).unwrap();
    assert_eq!(std::fs::read(dir.join("engine/table/stroke-words.data")).unwrap(), b"ranked");
}
