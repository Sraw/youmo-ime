//! The program IBus starts for the input method (`../data/youmo.xml`), and ends with it. It types nothing itself: the
//! one engine of the user's does, as for fcitx5.

mod ibus;
mod shell;
#[cfg(test)]
mod toy;

use shell::Shell;
use std::time::Duration;
use youmo_desk_socket::system::now_ms;
use youmo_door::doors::{Doors, ports};
use zbus::blocking::{Connection, Proxy, connection::Builder};

// in `../data/youmo.xml` too
const NAME: &str = "io.github.sraw.youmo.IBus";
// longer than the engine waits for one that is leaving
const STARTING: Duration = Duration::from_secs(15);

fn main() {
    youmo_linux_common::leaves_no_core();
    youmo_linux_common::panics_say_where();
    if let Err(why) = run() {
        eprintln!("ibus-engine-youmo: {why}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let address = youmo_linux_common::ibus::address().ok_or("no IBus runs; it starts this program by itself")?;
    let bus = Builder::address(&*address).and_then(Builder::build).map_err(|e| format!("IBus: {e}"))?;
    let shell = Shell::new(Doors::new(|starts| ports(start_engine, starts)), now_ms);
    ibus::serve(&bus, shell, || bus.request_name(NAME)).map_err(|e| format!("IBus: {e}"))
}

// The session's bus starts it, once for all who ask, and answers when it is there or has ended.
fn start_engine() -> bool {
    let ask = |bus: &Connection| -> zbus::Result<u32> {
        let names = Proxy::new(bus, "org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus")?;
        names.call("StartServiceByName", &(youmo_linux_common::NAME, 0u32))
    };
    let bus = Builder::session().and_then(|b| b.method_timeout(STARTING).build());
    bus.and_then(|bus| ask(&bus)).is_ok()
}
