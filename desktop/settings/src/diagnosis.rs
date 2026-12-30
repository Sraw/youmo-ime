//! A test build's 「导出诊断信息」: one zip on the desktop with the logs and what the machine says of the input method. No
//! word learned or added, no pack, nothing typed: the logs have none, and the user's data folder is not read.

use crate::engine::Engine;
use crate::system;
use serde_json::json;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
use windows::Win32::System::SystemInformation::GetLocalTime;
use youmo_win_common::registry::{Key, View};
use youmo_win_common::{diag, installed, task, tip};
use youmo_zip::ZipWriter;

// files of a log folder no larger than this go in
const MOST: u64 = 8 << 20;

/// The zip written, or why not.
pub fn export(engine: &Engine) -> Result<PathBuf, String> {
    let desktop =
        system::known(&windows::Win32::UI::Shell::FOLDERID_Desktop).ok_or("no desktop folder")?;
    // SAFETY: no arguments.
    let t = unsafe { GetLocalTime() };
    let name = format!(
        "幽默输入法诊断信息-{:04}{:02}{:02}-{:02}{:02}{:02}.zip",
        t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond
    );
    let path = desktop.join(name);
    let made = (|| -> std::io::Result<()> {
        let mut zip = ZipWriter::new(File::create(&path)?);
        zip.deflated("info.txt", about(engine).as_bytes())?;
        if let Some(logs) = diag::folder() {
            logs_into(&mut zip, &logs, "logs")?;
        }
        if let Some(root) = installed::folder().and_then(|f| Some(f.parent()?.join("logs"))) {
            logs_into(&mut zip, &root, "setup-logs")?;
        }
        zip.finish()?.flush()
    })();
    // the file's name alone: the desktop's path has the user's name in it
    diag::note(|| {
        format!(
            "diagnosis exported: {:?} {made:?}",
            path.file_name().unwrap_or_default()
        )
    });
    made.map(|()| path.clone()).map_err(|e| {
        let _ = fs::remove_file(&path);
        e.to_string()
    })
}

fn logs_into(zip: &mut ZipWriter<File>, dir: &Path, into: &str) -> std::io::Result<()> {
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        let (path, name) = (
            entry.path(),
            entry.file_name().to_string_lossy().into_owned(),
        );
        let small = entry
            .metadata()
            .is_ok_and(|m| m.is_file() && m.len() <= MOST);
        if small && name.ends_with(".log") {
            // a log another process is writing is read as far as it is
            if let Ok(bytes) = fs::read(&path) {
                zip.deflated(&format!("{into}/{name}"), bytes.as_slice())?;
            }
        }
    }
    Ok(())
}

// Windows 11 still names itself Windows 10 there; its builds start at 22000
fn product(name: &str, build: &str) -> String {
    match build.parse::<u32>() {
        Ok(22000..) => name.replacen("Windows 10", "Windows 11", 1),
        _ => name.to_owned(),
    }
}

fn about(engine: &Engine) -> String {
    let windows = Key::open(
        HKEY_LOCAL_MACHINE,
        r"SOFTWARE\Microsoft\Windows NT\CurrentVersion",
        View::Bits64,
    )
    .ok();
    let read = |name: &str| {
        windows
            .as_ref()
            .and_then(|k| k.text(name))
            .unwrap_or_default()
    };
    let ubr = windows
        .as_ref()
        .and_then(|k| k.number("UBR"))
        .unwrap_or_default();
    let state = engine.ask(&json!({"do": "state"}));
    let mut lines = vec![
        format!("settings program {}", env!("CARGO_PKG_VERSION")),
        format!(
            "engine {}",
            serde_json::to_string(&state).unwrap_or_default()
        ),
        format!(
            "windows {} {} build {}.{ubr} ({})",
            product(&read("ProductName"), &read("CurrentBuild")),
            read("DisplayVersion"),
            read("CurrentBuild"),
            std::env::var("PROCESSOR_ARCHITECTURE").unwrap_or_default()
        ),
        format!("ui language {}", system::locale()),
        cpu(),
        format!("input method in the user's list: {:?}", system::enabled()),
        format!(
            "installed: {:?}, floor {:?}",
            installed::folder(),
            installed::floor()
        ),
    ];
    lines.extend(installed::records().into_iter().map(|build| {
        let (place, pack) = (installed::place_of(&build), installed::pack_of(&build));
        format!(
            "build {build}: in {place:?}, on {:?}, pack {pack:?}",
            installed::volume_of(&build)
        )
    }));
    for (view, which) in [
        (View::Bits64, "64-bit programs"),
        (View::Bits32, "32-bit programs"),
    ] {
        lines.push(format!(
            "text service for {which}: {:?}",
            tip::registered(view)
        ));
    }
    let languages = r"Control Panel\International\User Profile";
    if let Ok(all) = Key::open(HKEY_CURRENT_USER, languages, View::Own) {
        for language in all.keys() {
            let key = Key::open(
                HKEY_CURRENT_USER,
                &format!(r"{languages}\{language}"),
                View::Own,
            );
            let values = key.map(|k| k.values()).unwrap_or_default();
            lines.push(format!("language {language}: {}", values.join(", ")));
        }
    }
    lines.push(format!("tasks:\n{}", task::report()));
    lines.join("\n") + "\n"
}

fn cpu() -> String {
    #[cfg(target_arch = "x86_64")]
    let has: Vec<&str> = [
        ("sse4.1", std::arch::is_x86_feature_detected!("sse4.1")),
        ("avx2", std::arch::is_x86_feature_detected!("avx2")),
        ("fma", std::arch::is_x86_feature_detected!("fma")),
        ("avxvnni", std::arch::is_x86_feature_detected!("avxvnni")),
        (
            "avx512vnni",
            std::arch::is_x86_feature_detected!("avx512vnni"),
        ),
    ]
    .into_iter()
    .filter_map(|(name, has)| has.then_some(name))
    .collect();
    #[cfg(not(target_arch = "x86_64"))]
    let has: Vec<&str> = Vec::new();
    let path = youmo_engine_kernel::Simd::best().kind().name();
    let cores = std::thread::available_parallelism().map_or(0, |n| n.get());
    format!(
        "cpu {cores} cores, has [{}], best loop the engine has here: {path}",
        has.join(" ")
    )
}

#[cfg(test)]
mod tests {
    use super::product;

    #[test]
    fn windows_11_is_called_so() {
        assert_eq!(
            product("Windows 10 Enterprise", "26100"),
            "Windows 11 Enterprise"
        );
        assert_eq!(product("Windows 10 Pro", "19045"), "Windows 10 Pro");
        assert_eq!(product("Windows 10 Pro", ""), "Windows 10 Pro");
    }
}
