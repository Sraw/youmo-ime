//! IBus and the desktop's own list of input sources, asked by the programs they come with.

use crate::fcitx5::program;
use serde_json::Value as Json;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::channel;
use std::time::Duration;
use youmo_linux_common::ibus::running;
use zbus::blocking::{Connection, Proxy, connection::Builder};
use zbus::zvariant::OwnedValue;

const WAIT: Duration = Duration::from_secs(3);
static ASKING: AtomicBool = AtomicBool::new(false);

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
    // the first page asks again and again, and one that hangs answers none of them
    if ASKING.swap(true, Ordering::SeqCst) {
        return (None, None);
    }
    let (to, answer) = channel();
    // it may not get past the greeting, for which zbus waits as long as it takes
    std::thread::spawn(move || {
        let bus = Builder::address(&*address).and_then(|b| b.method_timeout(WAIT).build());
        let known = bus.and_then(|bus| knows_us(&bus)).ok();
        ASKING.store(false, Ordering::SeqCst);
        to.send(known)
    });
    let known = answer.recv_timeout(WAIT).ok().flatten();
    let [schema, key, ours] = if gnome() { GNOME } else { OTHERS };
    let list = known.and_then(|_| said(Command::new("gsettings").args(["get", schema, key])));
    (known, list.map(|all| all.contains(ours)))
}

fn knows_us(bus: &Connection) -> zbus::Result<bool> {
    let ibus = Proxy::new(bus, "org.freedesktop.IBus", "/org/freedesktop/IBus", "org.freedesktop.IBus")?;
    let ours: Vec<OwnedValue> = ibus.call("GetEnginesByNames", &(vec!["youmo"],))?;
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::net::UnixStream;

    // as IBus has it: engines by their names, those it knows
    struct Ibus(&'static [&'static str]);

    #[zbus::interface(name = "org.freedesktop.IBus")]
    impl Ibus {
        fn get_engines_by_names(&self, names: Vec<String>) -> Vec<OwnedValue> {
            let known = names.into_iter().filter(|n| self.0.contains(&&**n));
            known.map(|n| zbus::zvariant::Str::from(n).into()).collect()
        }
    }

    #[test]
    fn ibus_is_asked_for_us_by_name_in_the_words_it_has() {
        for (has, knows) in [(&["libpinyin", "youmo"][..], true), (&["libpinyin"], false)] {
            let (ours, theirs) = UnixStream::pair().unwrap();
            let serves = std::thread::spawn(move || {
                let bus = Builder::async_io_unix_stream(theirs).server(zbus::Guid::generate()).unwrap().p2p();
                bus.serve_at("/org/freedesktop/IBus", Ibus(has)).unwrap().build().unwrap()
            });
            let bus = Builder::async_io_unix_stream(ours).p2p().method_timeout(WAIT).build().unwrap();
            let _serves = serves.join().unwrap();
            assert_eq!(knows_us(&bus).unwrap(), knows);
        }
    }
}
