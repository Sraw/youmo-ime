//! Files made to fill the phone's memory: the most a process reading one ever holds, measured. Each is read by this
//! binary run again for it alone, its peak told by the system.

use std::path::{Path, PathBuf};
use std::process::Command;
use youmo_backup::*;
use youmo_zip::ZipWriter;

/// Set where this is the process measured: the directory holding the file.
const CHILD: &str = "YOUMO_HOSTILE_DIR";
const FILE: &str = "hostile.youmobackup";

fn read_it(dir: &Path) -> Result<Preview, Refusal> {
    let root = |n: &str| Root { path: dir.join(n), volume: 0 };
    let roots = Roots::new(
        root("engine"),
        root("data"),
        root("config"),
        root("themes"),
        root("layouts"),
        vec![("external".into(), root("ext"))],
        vec![Some(dir.to_path_buf())],
    )
    .unwrap();
    let caps = Caps {
        platform: Platform::Ios,
        app_version: "0.7.2".into(),
        restores: ALL.into_iter().filter(|k| *k != ItemKind::Android).collect(),
        owns: vec![],
        themes: vec![],
        input_methods: vec![],
        free: vec![Room { volume: dir.to_path_buf(), free: 1 << 40, disk: 0 }],
    };
    let t = |s| Token::new(s).unwrap();
    inspect(&dir.join(FILE), &caps, &roots, &t("t1"), &t("launch"))
}

/// What `inspect` says of `zip`, and the MB its process held at most.
fn measured(zip: &[u8]) -> (String, u64) {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join(FILE), zip).unwrap();
    let me = std::env::current_exe().unwrap();
    let mut c = if cfg!(target_os = "macos") {
        let mut c = Command::new("/usr/bin/time");
        c.arg("-l").arg(me);
        c
    } else {
        Command::new(me)
    };
    let out = c.args(["--exact", "measured_process", "--nocapture"]).env(CHILD, dir.path()).output().unwrap();
    let text = String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr);
    let line = |what: &str| text.lines().find(|l| l.contains(what)).unwrap_or_else(|| panic!("no {what}: {text}"));
    let number = |l: &str| l.split_whitespace().find_map(|w| w.parse::<u64>().ok()).unwrap();
    let mb = if cfg!(target_os = "macos") {
        number(line("maximum resident set size")) >> 20
    } else if cfg!(windows) {
        number(line("peak working set")) >> 20
    } else {
        number(line("VmHWM")) >> 10
    };
    (line("inspected: ").to_owned(), mb)
}

#[test]
fn measured_process() {
    let Some(dir) = std::env::var_os(CHILD) else { return };
    let r = read_it(&PathBuf::from(dir));
    println!("\ninspected: {r:?}");
    if let Ok(s) = std::fs::read_to_string("/proc/self/status") {
        println!("{s}");
    }
    if let Some(bytes) = youmo_os_file::testing::peak_memory() {
        println!("peak working set: {bytes}");
    }
}

fn manifest(items: &str) -> String {
    format!(
        r#"{{"format":1,"app":{{"platform":"android","version":"0.7.2","build":1}},"created":1,"owns":[],"items":[{items}]}}"#
    )
}

fn zip(manifest: &str, names: &[String]) -> Vec<u8> {
    let mut z = ZipWriter::new(Vec::new());
    z.stored(MANIFEST, manifest.as_bytes()).unwrap();
    for n in names {
        z.stored(n, b"").unwrap();
    }
    z.finish().unwrap()
}

/// One item of `kind` holding empty files, its digest right.
fn one(kind: &str, path: &str, names: &[String]) -> Vec<u8> {
    let lines = names.iter().map(|n| Line { path: n.clone(), len: 0, sha256: sha256(b"") }).collect();
    zip(&manifest(&format!(r#"{{"kind":"{kind}","path":"{path}","v":1,"digest":"{}"}}"#, digest(lines))), names)
}

// @Uat("PR-82")
#[test]
fn memory_stays_small_whatever_the_file_says() {
    let (_, least) = measured(&zip(&manifest(""), &[]));
    let held = |zip: &[u8], want: &str, most: u64| {
        let (r, mb) = measured(zip);
        println!("{} KB: {} MB, {r}", zip.len() / 1024, mb.saturating_sub(least));
        assert!(r.contains(want), "{r}");
        assert!(mb.saturating_sub(least) <= most, "{mb} MB, {least} for nothing");
    };
    // a skipped item's names are held to the rules all the same; before they were counted, 600 MB
    let names: Vec<String> = (0..2000).map(|n| format!("android/external/{n}{}", "/a".repeat(500))).collect();
    held(&one("android", "android/", &names), "BadPath", 16);
    let names: Vec<String> = (0..20_000).map(|n| format!("android/external/{n}{}", "/a".repeat(13))).collect();
    held(&one("android", "android/", &names), "TooManyEntries", 48);
    // the most that is taken
    let names: Vec<String> = (0..49_000).map(|n| format!("android/external/{n:068}")).collect();
    held(&one("android", "android/", &names), "Ok(", 64);
    // before it was read into what it holds alone, 390 MB
    let leaves = format!(r#"{{"format":1,"later":[{}0]}}"#, r#"{"":0},"#.repeat(590_000));
    held(&zip(&leaves, &[]), "Corrupt", 24);
    let owns = manifest("").replace("\"owns\":[]", &format!("\"owns\":[{}\"\"]", "\"\",".repeat(1_300_000)));
    held(&zip(&owns, &[]), "TooManyEntries", 24);
}
