//! The core's dump scripts replayed from a library rather than from each layer's tests, so that every binding's
//! test build (UniFFI on the JVM and Android, Swift, N-API) runs the very same ones and answers byte for byte as
//! `cargo test`.
//!
//! A layer's script is the lines its dump echoes (`@` set-up, `>` calls, `?` questions, `tick`), its transcript the
//! dump: `engine` is EngineDump, `host` HostDump, `scene` SceneDump (`> shot <JSON>` → SceneText); `editing`, `touch` and
//! `bar` are the board crate's, a script of ime-eval's parity tests and a line answered for each of its lines. [check] runs
//! every case against its golden file, recorded on the Kotlin side, then plays the binding's own [doors]; `root` is a
//! directory laid out as the repository (a device gets the [FILES] pushed).

mod bar;
pub mod bar_frames;
mod board_touch;
pub mod doors;
mod editing;
mod golden;
mod host;
mod key_swipe_touch;
mod key_touch;
mod scene;
mod stroke_touch;
mod touch;

use std::fmt::Write;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;

use youmo_engine::PinyinData;
use youmo_engine::runtime::dump::{self, DumpBlobs};

use doors::Doors;
use golden::Case;

pub(crate) const PARITY: &str = "lib/engine-rs/parity";

/// What [check] reads under `root`, for a platform that has no checkout: files and directories. Of `keys` and `panels`,
/// large, only the files of the cases in [CASES] (harmony/tools/replay.sh names them).
pub const FILES: &[&str] = &[
    "lib/engine-rs/parity/fixture.data",
    "lib/engine-rs/parity/engine",
    "lib/engine-rs/parity/host",
    "lib/engine-rs/parity/editing",
    "lib/engine-rs/parity/touch",
    "lib/engine-rs/parity/keys",
    "lib/engine-rs/parity/panels",
    "lib/engine-rs/parity/bar",
    "lib/engine-rs/parity/doors",
    doors::RECORDED,
    host::PKGDATA,
    host::QUICKPHRASE_USER,
    host::OPENCC,
    "lib/keyboard-scene/src/commonTest/data",
    "lib/keyboard-scene/src/commonMain/layouts",
    "lib/keyboard-scene/src/commonMain/themes",
];

/// Each layer's cases: a missing golden file would otherwise shorten the run unnoticed.
pub const CASES: &[(&str, usize)] =
    &[("engine", 13), ("host", 32), ("scene", 79), ("editing", 13), ("touch", 10), ("bar", 12)];

fn board_cases(layer: &str) -> Option<&'static [Case]> {
    match layer {
        "editing" => Some(editing::CASES),
        "touch" => Some(touch::CASES),
        "bar" => Some(bar::CASES),
        _ => None,
    }
}

// a board layer's script names its case first: each case reads its lines its own way
fn board_run(layer: &str, script: &str) -> Option<String> {
    let cases = board_cases(layer)?;
    let (name, script) = script.split_once('\n').unwrap_or((script, ""));
    let Some((_, run)) = cases.iter().find(|(n, _)| name.strip_prefix("@ ") == Some(*n)) else {
        return Some(format!("! no case {name}\n"));
    };
    let lines: Vec<&str> = script.lines().collect();
    Some(run(&lines).iter().fold(String::new(), |out, l| out + l + "\n"))
}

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
        _ => board_run(layer, script).unwrap_or_else(|| format!("! no layer {layer}\n")),
    }
}

/// [script] of [layer] (each of [CASES]) replayed over the files under [root]: its transcript, or a `!` line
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
        _ => board_cases(layer).unwrap_or_default().iter().map(|(name, _)| golden::case(root, name)).collect(),
    }
}

/// FNV-1a, 64 bits: a transcript's mark in the report, the same on every platform.
pub fn fnv64(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3))
}

// the first line that differs
fn difference(expected: &str, got: &str) -> String {
    let (mut e, mut g) = (expected.lines(), got.lines());
    for i in 1.. {
        let (a, b) = (e.next(), g.next());
        if a != b {
            return format!("line {i}: want {:?} got {:?}", a.unwrap_or(""), b.unwrap_or(""));
        }
        if a.is_none() {
            break;
        }
    }
    // the same lines, but not the same bytes: a last newline
    "differs at the end".into()
}

#[derive(Default)]
struct Report {
    text: String,
    total: usize,
    failed: usize,
    absent: Vec<&'static str>,
}

impl Report {
    fn add(&mut self, layer: &str, name: &str, expected: &str, got: &str) {
        self.total += 1;
        let _ = write!(self.text, "{layer}\t{name}\t{}\t{:016x}\t", got.len(), fnv64(got.as_bytes()));
        if got == expected {
            self.text.push_str("ok\n");
        } else {
            self.failed += 1;
            let _ = writeln!(self.text, "{}", difference(expected, got));
        }
    }

    fn layers(&mut self, root: &Path, data: &PinyinData<'_>) {
        for (layer, want) in CASES {
            let cases = cases(root, layer);
            if cases.len() != *want {
                let _ = writeln!(self.text, "{layer}\t-\t{} cases, not {want}", cases.len());
                self.failed += 1;
            }
            for (name, script, expected) in cases {
                let got = catch_unwind(AssertUnwindSafe(|| run(root, Some(data), layer, &script)))
                    .unwrap_or_else(|p| format!("! panic: {}\n", panic_text(&*p)));
                self.add(layer, &name, &expected, &got);
            }
        }
    }

    fn doors(&mut self, root: &Path, doors: &dyn Doors) {
        for (door, script, expected) in doors::cases(root) {
            let played = catch_unwind(AssertUnwindSafe(|| doors.play(door, &script)))
                .unwrap_or_else(|p| Some(format!("! panic: {}\n", panic_text(&*p))));
            match played {
                Some(got) => self.add("door", door, &expected, &got),
                None => {
                    self.absent.push(door);
                    let _ =
                        writeln!(self.text, "door\t{door}\t-\t-\tNOT CONNECTED: this platform has no such door yet");
                }
            }
        }
    }
}

/// Every case replayed against its golden file: a line per case (`layer name bytes fnv64 ok`, or the first line that
/// differs), then `replay <n> cases, <m> failed`. A platform's test asserts that last line. [doors]: the binding's own,
/// played too; those it lacks end the last line (`, not connected: touch bar`), so connecting or losing one changes the
/// line asserted. None for Android, whose doors are called from Kotlin alone: its tests play the same scripts
/// (RustReplayTest, BoardReplayTest, CandidateFramesParityTest).
pub fn check(root: &Path, doors: Option<&dyn Doors>) -> String {
    report(|r| {
        with_data(root, |data| r.layers(root, data));
        if let Some(doors) = doors {
            r.doors(root, doors);
        }
    })
}

/// [check]'s doors alone, for the host tests of a binding: the cases are this crate's own test there.
pub fn check_doors(root: &Path, doors: &dyn Doors) -> String {
    report(|r| r.doors(root, doors))
}

fn report(checks: impl FnOnce(&mut Report)) -> String {
    let mut report = Report::default();
    if let Err(p) = catch_unwind(AssertUnwindSafe(|| checks(&mut report))) {
        let _ = writeln!(report.text, "! panic: {}", panic_text(&*p));
        report.failed += 1;
    }
    let Report { mut text, total, failed, absent } = report;
    let _ = write!(text, "replay {total} cases, {failed} failed");
    if !absent.is_empty() {
        let _ = write!(text, ", not connected: {}", absent.join(" "));
    }
    text
}
