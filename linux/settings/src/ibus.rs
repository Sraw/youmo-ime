//! IBus and the desktop's own list of input sources, asked by the programs they come with.

use crate::checks::Ibus;
use crate::fcitx5::program;
use serde_json::Value as Json;
use std::process::{Command, Stdio};
use youmo_linux_common::ibus::running;

const OURS: &str = "youmo";

// Where the user's input methods are: the schema, the key and ours as it is written there.
const GNOME: [&str; 3] = ["org.gnome.desktop.input-sources", "sources", "('ibus', 'youmo')"];
const OTHERS: [&str; 3] = ["org.freedesktop.ibus.general", "preload-engines", "'youmo'"];

fn gnome() -> bool {
    std::env::var("XDG_CURRENT_DESKTOP").is_ok_and(|all| all.split(':').any(|d| d.eq_ignore_ascii_case("GNOME")))
}

fn said(command: &mut Command) -> Option<String> {
    let done = command.stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
    done.status.success().then(|| String::from_utf8_lossy(&done.stdout).trim().to_owned())
}

pub(crate) fn now(component: bool) -> Ibus {
    let address = running();
    let known = address.as_ref().filter(|_| component).and_then(|address| {
        Some(lists_us(&said(Command::new("ibus").arg("list-engine").env("IBUS_ADDRESS", address))?))
    });
    let [schema, key, ours] = if gnome() { GNOME } else { OTHERS };
    let on =
        known.and_then(|_| said(Command::new("gsettings").args(["get", schema, key]))).map(|all| all.contains(ours));
    Ibus { component, runs: address.is_some(), known, on }
}

// "  youmo - 幽默输入法" under its language's name
fn lists_us(engines: &str) -> bool {
    engines.lines().any(|line| line.split_whitespace().next() == Some(OURS))
}

/// The desktop's own settings of its input sources, opened; false where there are none.
pub fn configure() -> Json {
    let all: [(&str, &[&str]); 2] = [("gnome-control-center", &["keyboard"]), ("ibus-setup", &[])];
    let open = |(name, more): &(&str, &[&str])| {
        let mut child = Command::new(program(name)?).args(*more).spawn().ok()?;
        std::thread::spawn(move || child.wait());
        Some(())
    };
    Json::Bool(all.iter().skip(usize::from(!gnome())).find_map(open).is_some())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ibus_lists_us_by_our_name_alone() {
        assert!(lists_us("language: Chinese\n  libpinyin - Intelligent Pinyin\n  youmo - 幽默输入法\n"));
        assert!(!lists_us("language: Chinese\n  youmo-old - 幽默输入法\n  rime - youmo\n"));
    }
}
