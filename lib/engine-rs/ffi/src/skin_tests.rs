use super::*;
use youmo_scene::skin::files::Entries;
use youmo_zip::ZipWriter;

// what the skins' tests share: cases of the corpus, pictures in its own format
#[path = "../../scene/tests/common/skins.rs"]
mod corpus;

// skins of the corpus, under their tests' own names: a Baidu one of pictures, a Sogou one
const BAIDU: &str = "b0bce53520aeac4d";
const SOGOU: &str = "3bb176d88981e4a5";

fn zip(files: &Entries) -> Vec<u8> {
    let mut z = ZipWriter::new(Vec::new());
    for (n, b) in files.iter() {
        // the corpus's pictures pack too well: stored, none is a bomb
        if b.starts_with(b"IMG") { z.stored(n, b) } else { z.deflated(n, b) }.unwrap();
    }
    z.finish().unwrap()
}

fn one(name: &str, bytes: &[u8]) -> Vec<u8> {
    zip(&[(name.to_string(), bytes.to_vec())].into_iter().collect())
}

struct Phone {
    dir: tempfile::TempDir,
    folder: PathBuf,
}

impl Phone {
    fn new() -> Phone {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("import");
        fs::create_dir(&folder).unwrap();
        Phone { dir, folder }
    }

    fn job(&self, name: &str, bytes: &[u8], millis: u32) -> Arc<SkinJob> {
        let job = SkinJob::new(name.into(), said(&self.folder), millis, i32::MAX);
        for part in bytes.chunks(64 << 10) {
            if !job.give(part.to_vec()) {
                break;
            }
        }
        job
    }

    fn left(&self) -> Vec<String> {
        let mut out: Vec<String> =
            fs::read_dir(&self.folder).unwrap().map(|f| f.unwrap().file_name().into_string().unwrap()).collect();
        out.sort();
        out
    }
}

fn waited(job: &SkinJob) -> RsSkinStep {
    loop {
        match job.next(100) {
            RsSkinStep::Working => {}
            step => return step,
        }
    }
}

/// Hands over the picture `file` holds, a few rows at a time.
fn shown(job: &SkinJob, file: &str) {
    let read = fs::read(file).unwrap().strip_prefix(b"IMG").and_then(corpus::picture);
    let taken = read.is_some_and(|p| {
        let taken = job.picture(p.width, p.height);
        for rows in p.argb.chunks(p.width as usize * 7) {
            job.rows(rows.iter().flat_map(|c| c.to_le_bytes()).collect());
        }
        taken
    });
    job.answer(taken);
}

/// The job to its end, `own` names being the app's.
fn ended(job: &SkinJob, own: &str) -> RsSkinStep {
    loop {
        match waited(job) {
            RsSkinStep::Picture { file, .. } => shown(job, &file),
            RsSkinStep::Font { .. } => job.answer(true),
            RsSkinStep::Sealed { .. } => job.answer(false),
            RsSkinStep::Name { name } => job.answer(name == own),
            end => return end,
        }
    }
}

fn why(step: RsSkinStep) -> RsSkinRefusal {
    match step {
        RsSkinStep::Refused { why } => why,
        other => panic!("{other:?}"),
    }
}

fn refusal(name: &str, bytes: &[u8]) -> RsSkinRefusal {
    let phone = Phone::new();
    let why = why(ended(&phone.job(name, bytes, 60_000), ""));
    let written = phone.left();
    assert!(written.iter().all(|n| !n.starts_with('.')), "{written:?}");
    why
}

fn until(what: &str, is: impl Fn() -> bool) {
    let from = Instant::now();
    while !is() {
        assert!(from.elapsed() < Duration::from_secs(20), "{what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn a_skin_becomes_a_themes_files_in_the_folder() {
    let (skin, file) = corpus::case(BAIDU);
    let phone = Phone::new();
    let RsSkinStep::Done { skin: made } = ended(&phone.job(&file, &zip(&skin), 60_000), "") else { panic!() };
    // the corpus holds what comes of it
    let expected = converter::convert(&skin, &corpus::Fixtures, &file).unwrap();
    assert_eq!(fs::read_to_string(phone.folder.join("theme.xml")).unwrap(), expected.theme_xml);
    let look: Vec<&str> = expected.files.iter().map(|f| f.name()).collect();
    let mut names = vec!["theme.xml".to_string()];
    names.extend(look.iter().map(|n| n.to_string()));
    names.extend(expected.layouts.iter().map(|(id, _)| format!("layouts/{id}.xml")));
    assert_eq!(made.names, names);
    assert_eq!(made.theme_xml_with_layouts.is_some(), !expected.layouts.is_empty());
    let mut top: Vec<String> = names.iter().filter(|n| !n.contains('/')).cloned().collect();
    top.extend((!expected.layouts.is_empty()).then(|| "layouts".to_string()));
    top.sort();
    assert_eq!(phone.left(), top, "none of the job's own files");
    let told: Vec<String> = made.notes.iter().map(|n| format!("{:?}", n.note).to_lowercase()).collect();
    let known: Vec<String> = expected.notes.0.iter().map(|(n, _)| n.name().replace('_', "").to_lowercase()).collect();
    assert_eq!(told, known);
}

#[test]
fn one_named_as_the_apps_own_theme_is_told_apart() {
    let (skin, file) = corpus::case(BAIDU);
    let name = converter::convert(&skin, &corpus::Fixtures, &file).unwrap().name;
    let phone = Phone::new();
    assert!(matches!(ended(&phone.job(&file, &zip(&skin), 60_000), &name), RsSkinStep::Done { .. }));
    let xml = fs::read_to_string(phone.folder.join("theme.xml")).unwrap();
    assert!(!xml.contains(&format!("name=\"{name}\"")), "{name}");
}

#[test]
fn a_format_told_by_the_files_name_is_refused_unread() {
    for (ext, format) in [
        ("sxi", RsSkinFormat::Shouxin),
        ("pack", RsSkinFormat::Gboard),
        ("cskin", RsSkinFormat::Cang),
        ("apk", RsSkinFormat::Apk),
    ] {
        let job = SkinJob::new(format!("a.{ext}"), String::new(), 60_000, i32::MAX);
        assert!(!job.give(vec![1]));
        assert_eq!(why(job.next(0)), RsSkinRefusal::Unsupported { format });
        assert_eq!(why(job.next(0)), RsSkinRefusal::Unsupported { format }, "asked again");
    }
}

/// One file of each reason, as a user's could be.
// @Uat("ST-205")
#[test]
fn each_refusal() {
    assert_eq!(refusal("a.bds", b"text"), RsSkinRefusal::NotZip);
    assert_eq!(refusal("a.zip", &one("a.txt", b"x")), RsSkinRefusal::Unknown);
    assert_eq!(refusal("a.ssf", &one("skin.ini", b"x")), RsSkinRefusal::SogouPc);
    assert_eq!(refusal("a.ssf", b"Skin\x03\0\0\0junk"), RsSkinRefusal::SogouEncrypted);
    assert_eq!(refusal("a.bds", &one("../a", b"x")), RsSkinRefusal::UnsafeName { file: "../a".into() });
    let many: Entries = (0..=limits::MAX_ENTRIES).map(|i| (format!("{i}"), Vec::new())).collect();
    assert_eq!(refusal("a.bds", &zip(&many)), RsSkinRefusal::TooManyFiles { most: limits::MAX_ENTRIES });
    assert_eq!(refusal("a.bds", &one("a", &vec![0; 8 << 20])), RsSkinRefusal::UnpackedTooBig);
    let mut locked = one("a.ini", b"none of it plain");
    for (sig, flags) in [(b"PK\x03\x04", 6), (b"PK\x01\x02", 8)] {
        let at = locked.windows(4).position(|w| w == sig).unwrap();
        locked[at + flags] |= 1;
    }
    let data = 30 + "a.ini".len();
    locked[data..data + 4].fill(0xA5);
    assert_eq!(refusal("a.bds", &locked), RsSkinRefusal::Encrypted);
    let most = limits::MAX_ARCHIVE_BYTES;
    assert_eq!(refusal("a.bds", &vec![0; most as usize + 1]), RsSkinRefusal::TooBig { most_bytes: most });
    // a skin.ini of the phone's kind with nothing in it that is a keyboard
    let (skin, file) = corpus::case(BAIDU);
    let bare: Entries = skin.iter().map(|(n, _)| (n.to_string(), Vec::new())).collect();
    assert_eq!(refusal(&file, &zip(&bare)), RsSkinRefusal::NoKeyboard);
}

#[test]
fn every_reason_has_its_refusal() {
    let of = |reason| RsSkinRefusal::from(SkinError::new(reason));
    assert_eq!(of(Reason::Unusable), RsSkinRefusal::Unusable);
    assert_eq!(of(Reason::Broken), RsSkinRefusal::Broken);
    assert!(format::ALL.iter().all(|f| {
        let why = RsSkinRefusal::from(SkinError::with(Reason::Unsupported, *f));
        matches!(why, RsSkinRefusal::Unsupported { .. })
    }));
}

/// The conversion's thread holds the job's stop too, till it ends.
fn thread_ends(stop: &Arc<AtomicBool>) {
    until("the thread ends", || Arc::strong_count(stop) == 1);
}

#[test]
fn past_its_time_it_is_refused_whatever_the_thread_does() {
    let (skin, file) = corpus::case(BAIDU);
    let phone = Phone::new();
    let job = phone.job(&file, &zip(&skin), 400);
    let mut step = waited(&job);
    while let RsSkinStep::Picture { .. } = step {
        // decoded for longer than there is
        std::thread::sleep(Duration::from_millis(500));
        step = job.next(1000);
    }
    assert_eq!(why(step), RsSkinRefusal::Broken);
    let stop = job.stop.clone();
    drop(job);
    thread_ends(&stop);
    assert!(!phone.folder.exists(), "the thread was at work still, and clears what it wrote");
}

#[test]
fn closed_while_it_asks_it_ends_and_clears_its_folder() {
    let (skin, file) = corpus::case(BAIDU);
    let phone = Phone::new();
    let job = phone.job(&file, &zip(&skin), 60_000);
    assert!(matches!(waited(&job), RsSkinStep::Picture { .. }));
    let stop = job.stop.clone();
    drop(job);
    thread_ends(&stop);
    assert!(!phone.folder.exists());
    // before it began: no thread, nothing to clear
    drop(phone.job(&file, &zip(&skin), 60_000));
    assert_eq!(phone.dir.path().read_dir().unwrap().count(), 0);
}

#[test]
fn a_picture_is_taken_whole_or_not_at_all() {
    let (skin, file) = corpus::case(BAIDU);
    let phone = Phone::new();
    let job = phone.job(&file, &zip(&skin), 60_000);
    assert!(!job.picture(4, 4), "none asked for");
    let RsSkinStep::Picture { most_pixels, .. } = waited(&job) else { panic!() };
    assert!(most_pixels > 0);
    for (w, h) in [(0, 4), (-1, -1), (i32::MAX, i32::MAX), (limits::MAX_IMAGE_PIXELS as i32 + 1, 1)] {
        assert!(!job.picture(w, h), "{w}x{h}");
    }
    // half its rows, or more than it has: none of it goes past the size said
    assert!(job.picture(2, 2));
    job.rows(vec![0xFF; 8]);
    job.answer(true);
    let mut step = waited(&job);
    while let RsSkinStep::Picture { .. } = step {
        assert!(job.picture(2, 2));
        job.rows(vec![0xFF; 4000]);
        job.rows(vec![0xFF; 3]);
        job.answer(true);
        step = waited(&job);
    }
    assert!(!matches!(step, RsSkinStep::Working | RsSkinStep::Failed { .. }), "{step:?}");
}

/// Bad files, each to its end: refused, or converted as far as it reads, and no panic past the job.
#[test]
fn no_bad_file_gets_past_the_door() {
    let mut bad = Vec::new();
    for case in [BAIDU, SOGOU] {
        let (skin, file) = corpus::case(case);
        let whole = zip(&skin);
        bad.extend((1..12).map(|i| (file.clone(), whole[..whole.len() * i / 12].to_vec())));
        // xorshift: the same changes each run
        let mut x = 0x9E37_79B9u32;
        let mut next = || {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            x as usize
        };
        for _ in 0..12 {
            let mut b = whole.clone();
            for _ in 0..1 + next() % 24 {
                let at = next() % b.len();
                b[at] = next() as u8;
            }
            bad.push((file.clone(), b));
            // and in its files, past the ZIP's checksums
            let changed = skin.iter().map(|(n, b)| {
                let mut b = b.to_vec();
                if !b.is_empty() && next() % 3 == 0 {
                    let at = next() % b.len();
                    b[at] = next() as u8;
                }
                (n.to_string(), b)
            });
            bad.push((file.clone(), zip(&changed.collect())));
        }
    }
    let deep = |open: &str, close: &str| format!("{}{}", open.repeat(100_000), close.repeat(100_000));
    let trime = format!("style: {}\npreset_color_schemes: {{}}\n", deep("[", "]"));
    bad.push(("a.zip".into(), one("a.trime.yaml", trime.as_bytes())));
    let floris: Entries = [
        ("extension.json".to_string(), deep("[", "]").into_bytes()),
        ("stylesheets/a.json".to_string(), deep("{\"a\":", "}").into_bytes()),
    ]
    .into_iter()
    .collect();
    bad.push(("a.flex".into(), zip(&floris)));
    let mut nested = one("a.bds", b"x");
    for _ in 0..200 {
        nested = one("a.bds", &nested);
    }
    bad.push(("a.bds".into(), nested));
    for (i, (file, b)) in bad.iter().enumerate() {
        let phone = Phone::new();
        let end = ended(&phone.job(file, b, 60_000), "");
        assert!(matches!(end, RsSkinStep::Done { .. } | RsSkinStep::Refused { .. }), "{i} {file}: {end:?}");
    }
}

/// A picture the storage has no room for is no picture that does not read.
#[test]
fn a_file_that_is_not_written_ends_it_as_the_storages_failure() {
    let (skin, file) = corpus::case(BAIDU);
    let phone = Phone::new();
    fs::create_dir(phone.folder.join(".picture")).unwrap();
    let end = ended(&phone.job(&file, &zip(&skin), 60_000), "");
    assert!(matches!(end, RsSkinStep::Failed { .. }), "{end:?}");
    assert_eq!(phone.left(), [".picture"]);
}

#[test]
fn a_panic_is_told_for_the_log_without_what_it_quotes() {
    crate::error::hook_panics();
    let name = "my skin";
    let step = to_its_end(|| panic!("no such picture: '{name}'"));
    let RsSkinStep::Panicked { trace } = step else { panic!("{step:?}") };
    assert!(trace.contains("skin_tests.rs") && trace.contains("no such picture"), "{trace}");
    assert!(!trace.contains(name), "{trace}");
}

/// The app's cipher, as a test has it: the inflated length and zlib data are what a container decrypts to.
#[cfg(feature = "sealed-skins")]
mod sealed {
    use super::*;

    // as long as what comes of it may be 200 times
    const SEALED: &[u8] = &[7; 256 << 10];

    fn payload(skin: &Entries) -> Vec<u8> {
        let word = |n: usize| (n as u32).to_le_bytes();
        let from = 8 + 4 * skin.iter().count();
        let (mut index, mut bodies) = (Vec::new(), Vec::new());
        for (name, data) in skin.iter() {
            index.extend(word(from + bodies.len()));
            let name: Vec<u8> = name.encode_utf16().flat_map(u16::to_le_bytes).collect();
            for part in [&word(name.len())[..], &name[..], &word(data.len())[..], data] {
                bodies.extend_from_slice(part);
            }
        }
        [&word(0)[..], &word(index.len())[..], &index[..], &bodies[..]].concat()
    }

    /// The end of a container whose plain text the app writes as `plain`, or cannot open.
    fn opened(plain: Option<&[u8]>, most: i32) -> (Phone, RsSkinStep) {
        let phone = Phone::new();
        let job = SkinJob::new("a.ssf".into(), said(&phone.folder), 60_000, most);
        assert!(job.give([&b"Skin\x03\0\0\0"[..], SEALED].concat()));
        let RsSkinStep::Sealed { file, into, key, iv } = waited(&job) else { panic!() };
        assert_eq!((key.len(), iv.len()), (64, 32));
        assert_eq!(fs::read(file).unwrap(), SEALED, "past the header");
        if let Some(b) = plain {
            fs::write(into, b).unwrap();
        }
        job.answer(plain.is_some());
        let end = ended(&job, "");
        (phone, end)
    }

    fn stated(len: usize, zlib: &[u8]) -> Vec<u8> {
        [&(len as u32).to_le_bytes()[..], zlib].concat()
    }

    #[test]
    fn a_container_that_is_not_written_is_none_that_does_not_open() {
        let phone = Phone::new();
        fs::create_dir(phone.folder.join(".sealed")).unwrap();
        let end = ended(&phone.job("a.ssf", &[&b"Skin\x03\0\0\0"[..], SEALED].concat(), 60_000), "");
        assert!(matches!(end, RsSkinStep::Failed { .. }), "{end:?}");
    }

    // @Uat("ST-406")
    #[test]
    fn a_sogou_container_is_opened_by_the_apps_cipher() {
        let (skin, _) = corpus::case(SOGOU);
        let whole = payload(&skin);
        let zlib = miniz_oxide::deflate::compress_to_vec_zlib(&whole, 6);
        let (phone, end) = opened(Some(&stated(whole.len(), &zlib)), i32::MAX);
        assert!(matches!(end, RsSkinStep::Done { .. }), "{end:?}");
        assert!(phone.left().iter().all(|n| !n.starts_with('.')), "none of its plain text stays");
        let refused = |plain: Option<&[u8]>, most| why(opened(plain, most).1);
        assert_eq!(refused(None, i32::MAX), RsSkinRefusal::SogouEncrypted);
        for (what, plain) in [
            ("nothing", Vec::new()),
            ("no zlib", stated(100, &[1; 100])),
            ("cut", stated(whole.len(), &zlib[..zlib.len() / 2])),
            ("longer than said", stated(whole.len() - 1, &zlib)),
            ("shorter than said", stated(whole.len() + 1, &zlib)),
            ("a wrong key's length", stated(u32::MAX as usize, &[1; 100])),
        ] {
            assert_eq!(refused(Some(&plain), i32::MAX), RsSkinRefusal::SogouEncrypted, "{what}");
        }
        // what a phone low on memory takes of it, and what none does
        assert_eq!(refused(Some(&stated(whole.len(), &zlib)), 1000), RsSkinRefusal::UnpackedTooBig);
        let past = limits::MAX_TOTAL_BYTES as usize + 1;
        let huge = refused(Some(&stated(past, &zlib)), i32::MAX);
        assert!(matches!(huge, RsSkinRefusal::UnpackedTooBig | RsSkinRefusal::SogouEncrypted), "{huge:?}");
    }
}
