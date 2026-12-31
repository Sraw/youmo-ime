//! fcitx5 on the session's bus, for the engine and the settings: never started by asking, and never waited for without end.

use std::time::Duration;
use zbus::blocking::{Connection, Proxy, connection::Builder};
use zbus::zvariant::{DynamicDeserialize, DynamicType};

pub const NAME: &str = "org.fcitx.Fcitx5";
const WAIT: Duration = Duration::from_secs(5);

pub fn session() -> zbus::Result<Connection> {
    Builder::session()?.method_timeout(WAIT).build()
}

// the bus's own word on who has its name
fn who<R>(bus: &Connection, what: &'static str) -> zbus::Result<R>
where
    R: for<'d> DynamicDeserialize<'d>,
{
    Proxy::new(bus, "org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus")?.call(what, &NAME)
}

/// The number of the process that has its name; None: none runs.
pub fn process(bus: &Connection) -> Option<u32> {
    who(bus, "GetConnectionUnixProcessID").ok()
}

pub struct Controller(Proxy<'static>);

impl Controller {
    pub fn new(bus: &Connection) -> zbus::Result<Controller> {
        // By its number, which starts none: zbus's flag against that has no timeout, and one that hangs would hang us.
        let owner: String = who(bus, "GetNameOwner")?;
        Proxy::new(bus, owner, "/controller", "org.fcitx.Fcitx.Controller1").map(Controller)
    }

    pub fn call<B, R>(&self, what: &'static str, body: &B) -> zbus::Result<R>
    where
        B: zbus::export::serde::ser::Serialize + DynamicType,
        R: for<'d> DynamicDeserialize<'d>,
    {
        self.0.call(what, body)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::net::UnixStream;
    use std::sync::mpsc::{Receiver, Sender, channel};
    use std::time::Instant;

    struct Names;

    #[zbus::interface(name = "org.freedesktop.DBus")]
    impl Names {
        fn get_name_owner(&self, _name: &str) -> String {
            ":1.7".into()
        }
    }

    // answers once it is let go
    struct Hangs(std::sync::Mutex<Receiver<()>>);

    #[zbus::interface(name = "org.fcitx.Fcitx.Controller1")]
    impl Hangs {
        fn current_input_method_group(&self) -> String {
            let _ = self.0.lock().unwrap().recv();
            "Default".into()
        }
    }

    fn bus(wait: Duration) -> (Connection, Connection, Sender<()>) {
        let (ours, theirs) = UnixStream::pair().unwrap();
        let (go, held) = channel();
        let fcitx5 = std::thread::spawn(move || {
            let serves = Builder::async_io_unix_stream(theirs).server(zbus::Guid::generate()).unwrap().p2p();
            let names = serves.serve_at("/org/freedesktop/DBus", Names).unwrap();
            names.serve_at("/controller", Hangs(held.into())).unwrap().build().unwrap()
        });
        let ours = Builder::async_io_unix_stream(ours).p2p().method_timeout(wait).build().unwrap();
        (ours, fcitx5.join().unwrap(), go)
    }

    #[test]
    fn one_that_hangs_is_given_up() {
        let (bus, _fcitx5, go) = bus(Duration::from_millis(300));
        let begun = Instant::now();
        let (said, answer) = channel();
        std::thread::spawn(move || {
            let group: zbus::Result<String> =
                Controller::new(&bus).and_then(|c| c.call("CurrentInputMethodGroup", &()));
            let _ = said.send(group.is_err());
        });
        assert_eq!(answer.recv_timeout(Duration::from_secs(20)), Ok(true), "still waited for");
        assert!(begun.elapsed() >= Duration::from_millis(300));
        drop(go);
    }

    #[test]
    fn one_that_answers_is_heard() {
        let (bus, _fcitx5, go) = bus(WAIT);
        go.send(()).unwrap();
        let group: String = Controller::new(&bus).unwrap().call("CurrentInputMethodGroup", &()).unwrap();
        assert_eq!(group, "Default");
    }
}
