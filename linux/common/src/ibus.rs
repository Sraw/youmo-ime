//! Where IBus listens: it has a bus of its own, and writes a file for each display. fcitx5 writes one too, in its place.

use std::ffi::OsString;
use std::os::unix::process::parent_id;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

fn var(name: &str) -> Option<OsString> {
    std::env::var_os(name).filter(|v| !v.is_empty())
}

fn folder() -> Option<PathBuf> {
    let config = var("XDG_CONFIG_HOME").map(PathBuf::from);
    Some(config.or_else(|| Some(PathBuf::from(var("HOME")?).join(".config")))?.join("ibus/bus"))
}

/// For a program that IBus itself started.
pub fn address() -> Option<String> {
    if let Some(address) = var("IBUS_ADDRESS") {
        return address.into_string().ok().filter(|a| is_a_socket(a));
    }
    if let Some(file) = var("IBUS_ADDRESS_FILE") {
        return read(Path::new(&file)).map(|said| said.0);
    }
    find(&folder()?, parent_id(), |pid| Path::new(&format!("/proc/{pid}")).exists())
}

/// Of the IBus that runs, and no other program in its place.
pub fn running() -> Option<String> {
    find(&folder()?, 0, |pid| {
        std::fs::read_to_string(format!("/proc/{pid}/comm")).is_ok_and(|name| name.trim() == "ibus-daemon")
    })
}

// The one that started this program, or else the last that runs.
fn find(folder: &Path, starter: u32, runs: impl Fn(u32) -> bool) -> Option<String> {
    let mut all: Vec<(bool, SystemTime, String)> = Vec::new();
    for file in std::fs::read_dir(folder).ok()?.flatten() {
        let Some((address, pid)) = read(&file.path()).filter(|said| said.1 == starter || runs(said.1)) else {
            continue;
        };
        let written = file.metadata().and_then(|m| m.modified()).unwrap_or(SystemTime::UNIX_EPOCH);
        all.push((pid == starter, written, address));
    }
    all.into_iter().max().map(|one| one.2)
}

fn read(file: &Path) -> Option<(String, u32)> {
    let text = std::fs::read_to_string(file).ok()?;
    let of = |key: &str| text.lines().filter_map(|l| l.strip_prefix(key)).next_back();
    let address = of("IBUS_ADDRESS=").filter(|a| is_a_socket(a))?;
    Some((address.to_owned(), of("IBUS_DAEMON_PID=")?.trim().parse().ok()?))
}

// One, and here: D-Bus has addresses too that run a program or lead to another computer.
fn is_a_socket(address: &str) -> bool {
    address.starts_with("unix:") && !address.contains(';')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ibus_that_started_us_is_found_among_others_and_none_that_ended() {
        let folder = std::env::temp_dir().join(format!("youmo-ibus-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let put = |name: &str, pid: u32| {
            let text = format!("# comment\nIBUS_ADDRESS=unix:path=/run/{pid},guid=a\nIBUS_DAEMON_PID={pid}\n");
            std::fs::write(folder.join(name), text).unwrap();
        };
        put("m-unix-0", 7);
        put("m-unix-wayland-0", 8);
        std::fs::write(folder.join("m-unix-1"), "IBUS_ADDRESS=half\n").unwrap();
        for (at, other) in ["unixexec:path=/x", "tcp:host=x,port=1", "unix:path=/x;unixexec:path=/x"].iter().enumerate()
        {
            let text = format!("IBUS_ADDRESS={other}\nIBUS_DAEMON_PID=7\n");
            std::fs::write(folder.join(format!("m-unix-9{at}")), text).unwrap();
        }
        let all = [find(&folder, 7, |_| true), find(&folder, 1, |pid| pid == 8), find(&folder, 1, |_| false)];
        std::fs::remove_dir_all(&folder).unwrap();
        assert_eq!(all, [Some("unix:path=/run/7,guid=a".into()), Some("unix:path=/run/8,guid=a".into()), None]);
        assert_eq!(find(&folder, 7, |_| true), None);
    }
}
