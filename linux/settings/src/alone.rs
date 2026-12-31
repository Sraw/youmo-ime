//! One settings window a session: the first has the program's name on the bus, and a second start only tells it which page
//! was asked for.

use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Mutex, PoisonError};
use youmo_settings_linux::fcitx5::session;
use zbus::blocking::{Connection, Proxy, connection::Builder};
use zbus::fdo::RequestNameFlags;

const NAME: &str = "io.github.sraw.youmo.Settings";
const PATH: &str = "/io/github/sraw/youmo/Settings";
/// Those that can be asked for from outside, the first where none is.
const PAGES: [&str; 3] = ["home", "quick", "add"];
// what lets a program take the front, given by the desktop to the one the user started
const TOKENS: [&str; 2] = ["XDG_ACTIVATION_TOKEN", "DESKTOP_STARTUP_ID"];

pub fn page(asked: &str) -> &'static str {
    PAGES.into_iter().find(|p| *p == asked).unwrap_or(PAGES[0])
}

pub struct Asked {
    pub page: &'static str,
    /// Empty: the one that asked had none.
    pub token: String,
}

struct Shows(Mutex<Sender<Asked>>);

#[zbus::interface(name = "io.github.sraw.youmo.Settings")]
impl Shows {
    fn show(&self, asked: &str, token: String) {
        let _ = self.0.lock().unwrap_or_else(PoisonError::into_inner).send(Asked { page: page(asked), token });
    }
}

/// Held by the first for as long as it runs.
pub struct Alone {
    // None with no bus: two windows are better than none
    _bus: Option<Connection>,
    asked: Receiver<Asked>,
}

/// None: another has the window, and was told of `page`.
pub fn begin(page: &str) -> Option<Alone> {
    let (to, asked) = channel();
    let first = Builder::session().and_then(|b| b.serve_at(PATH, Shows(Mutex::new(to)))).and_then(|b| b.build());
    // else it would only wait for the name
    let first = first.and_then(|bus| {
        bus.request_name_with_flags(NAME, RequestNameFlags::DoNotQueue.into())?;
        Ok(bus)
    });
    if let Err(zbus::Error::NameTaken) = first
        && told(page).is_ok()
    {
        return None;
    }
    Some(Alone { _bus: first.ok(), asked })
}

fn told(page: &str) -> zbus::Result<()> {
    let token = TOKENS.iter().find_map(|name| std::env::var(name).ok()).unwrap_or_default();
    let bus = session()?;
    Proxy::new(&bus, NAME, PATH, NAME)?.call("Show", &(page, token))
}

impl Alone {
    /// Calls `show` with each page asked for, for as long as the program lives.
    pub fn listen(self, show: impl Fn(Asked) + Send + 'static) {
        std::thread::spawn(move || {
            // both of them: a closure takes only what it names, and the name would be let go here
            let Alone { _bus, asked } = self;
            asked.iter().for_each(show);
            std::thread::park();
        });
    }
}
