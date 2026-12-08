//! The core's dump scripts replayed from a library rather than from each layer's tests, so that every binding's
//! test build (UniFFI on the JVM and Android, Swift, N-API) runs the very same ones and answers byte for byte as
//! `cargo test`.
//!
//! A layer's script is the lines its dump echoes (`@` set-up, `>` calls, `?` questions, `tick`), its transcript the
//! dump: `engine` is EngineDump, `host` HostDump, `scene` SceneDump (`> shot <JSON>` → SceneText). [check] runs every
//! case of the three against its golden file, which the layer's own tests hold to the Kotlin side's; `root` is a
//! directory laid out as the repository (a device gets the [FILES] pushed).

mod host;
mod scene;

use std::fmt::Write;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;

use youmo_engine::PinyinData;
use youmo_engine::runtime::dump::{self, DumpBlobs};

pub(crate) const PARITY: &str = "lib/engine-rs/parity";

/// What [check] reads under `root`, for a platform that has no checkout: files and directories.
pub const FILES: &[&str] = &[
    "lib/engine-rs/parity/fixture.data",
    "lib/engine-rs/parity/engine",
    "lib/engine-rs/parity/host",
    host::PKGDATA,
    host::QUICKPHRASE_USER,
    host::OPENCC,
    "lib/keyboard-scene/src/commonTest/data",
    "lib/keyboard-scene/src/commonMain/layouts",
    "lib/keyboard-scene/src/commonMain/themes",
];

/// Each layer's cases: a missing golden file would otherwise shorten the run unnoticed.
pub const CASES: &[(&str, usize)] = &[("engine", 13), ("host", 32), ("scene", 79)];

pub(crate) fn read(p: &Path) -> Vec<u8> {
    std::fs::read(p).unwrap_or_else(|e| panic!("{}: {e}", p.display()))
}

pub(crate) fn read_text(p: &Path) -> String {
    String::from_utf8(read(p)).unwrap_or_else(|e| panic!("{}: {e}", p.display()))
}

fn panic_text(p: &(dyn std::any::Any + Send)) -> String {
    p.downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| p.downcast_ref::<String>().cloned()).unwrap_or_default()
}

fn with_data<R>(root: &Path, f: impl FnOnce(&PinyinData<'_>) -> R) -> R {
    let buf = read(&root.join(PARITY).join("fixture.data"));
    let data = PinyinData::open(&buf, true).expect("the fixture opens");
    f(&data)
}

fn run(root: &Path, data: Option<&PinyinData<'_>>, layer: &str, script: &str) -> String {
    match layer {
        "engine" | "host" => {
            let go = |data: &PinyinData<'_>| {
                if layer == "host" {
                    host::run(root, data, script)
                } else {
                    let mut out = String::new();
                    let blobs = DumpBlobs(Some(root.join(PARITY).join("engine/files")));
                    dump::run(data, &blobs, script, &mut out);
                    out
                }
            };
            match data {
                Some(d) => go(d),
                None => with_data(root, go),
            }
        }
        "scene" => scene::run(root, script),
        _ => format!("! no layer {layer}\n"),
    }
}

/// [script] of [layer] (`engine`, `host`, `scene`) replayed over the files under [root]: its transcript, or a `!` line
/// for a panic, so a binding never unwinds through its caller.
pub fn replay(layer: &str, script: &str, root: &Path) -> String {
    catch_unwind(AssertUnwindSafe(|| run(root, None, layer, script)))
        .unwrap_or_else(|p| format!("! panic: {}\n", panic_text(&*p)))
}

/// The engine's case script: what EngineDump echoes.
fn engine_script(dump: &str) -> String {
    let lines: Vec<&str> = dump
        .lines()
        .filter(|l| l.starts_with(['@', '?', '!']) || ["e\t", "g\t", "i\t"].iter().any(|t| l.starts_with(t)))
        .collect();
    lines.join("\n")
}

/// Every case of [layer]: its name, script and expected transcript.
pub fn cases(root: &Path, layer: &str) -> Vec<(String, String, String)> {
    match layer {
        "engine" | "host" => (0..)
            .map_while(|n| {
                let p = root.join(PARITY).join(format!("{layer}/case-{n}.tsv"));
                let expected = std::fs::read_to_string(p).ok()?;
                let script = if layer == "host" { host::script_of(&expected) } else { engine_script(&expected) };
                Some((format!("case-{n}"), script, expected))
            })
            .collect(),
        "scene" => scene::cases(root),
        _ => Vec::new(),
    }
}

/// FNV-1a, 64 bits: a transcript's mark in the report, the same on every platform.
pub fn fnv64(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3))
}

/// Every case replayed against its golden file: a line per case (`layer name bytes fnv64 ok`, or the first line that
/// differs), then `replay <n> cases, <m> failed`. A platform's test asserts that last line says 0 failed.
pub fn check(root: &Path) -> String {
    let mut report = String::new();
    let mut failed = 0;
    let mut total = 0;
    let checked = catch_unwind(AssertUnwindSafe(|| {
        with_data(root, |data| {
            for (layer, want) in CASES {
                let cases = cases(root, layer);
                if cases.len() != *want {
                    let _ = writeln!(report, "{layer}\t-\t{} cases, not {want}", cases.len());
                    failed += 1;
                }
                for (name, script, expected) in cases {
                    total += 1;
                    let got = catch_unwind(AssertUnwindSafe(|| run(root, Some(data), layer, &script)))
                        .unwrap_or_else(|p| format!("! panic: {}\n", panic_text(&*p)));
                    let _ = write!(report, "{layer}\t{name}\t{}\t{:016x}\t", got.len(), fnv64(got.as_bytes()));
                    if got == expected {
                        report.push_str("ok\n");
                        continue;
                    }
                    failed += 1;
                    let mut e = expected.lines();
                    let mut g = got.lines();
                    for i in 1.. {
                        let (a, b) = (e.next(), g.next());
                        if a != b {
                            let _ = writeln!(report, "line {i}: want {:?} got {:?}", a.unwrap_or(""), b.unwrap_or(""));
                            break;
                        }
                        if a.is_none() {
                            // the same lines, but not the same bytes: a last newline
                            report.push_str("differs at the end\n");
                            break;
                        }
                    }
                }
            }
        })
    }));
    if let Err(p) = checked {
        let _ = writeln!(report, "! panic: {}", panic_text(&*p));
        failed += 1;
    }
    let _ = write!(report, "replay {total} cases, {failed} failed");
    report
}
