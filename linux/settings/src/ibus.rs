//! IBus and the desktop's own list of input sources, asked by the programs they come with.

use crate::fcitx5::program;
use serde_json::Value as Json;
use std::process::{Command, Stdio};
use std::sync::mpsc::channel;
use std::time::Duration;
use youmo_linux_common::ibus::running;
use zbus::blocking::{Proxy, connection::Builder};
use zbus::zvariant::OwnedValue;

const WAIT: Duration = Duration::from_secs(3);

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

/// Whether the IBus that runs has read our component, and whether the user has us on; not asked of one that is hung.
pub(crate) fn asked() -> (Option<bool>, Option<bool>) {
    let Some(address) = running() else { return (None, None) };
    let (to, answer) = channel();
    // it may not get past the greeting, for which zbus waits as long as it takes
    std::thread::spawn(move || to.send(knows_us(&address).ok()));
    let known = answer.recv_timeout(WAIT).ok().flatten();
    let [schema, key, ours] = if gnome() { GNOME } else { OTHERS };
    let list = known.and_then(|_| said(Command::new("gsettings").args(["get", schema, key])));
    (known, list.map(|all| all.contains(ours)))
}

fn knows_us(address: &str) -> zbus::Result<bool> {
    let bus = Builder::address(address)?.method_timeout(WAIT).build()?;
    let ibus = Proxy::new(&bus, "org.freedesktop.IBus", "/org/freedesktop/IBus", "org.freedesktop.IBus")?;
    let ours: Vec<OwnedValue> = ibus.call("GetEnginesByNames", &(["youmo"],))?;
    Ok(!ours.is_empty())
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
