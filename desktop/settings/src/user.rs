//! What is the user's own of an installation, which the installer leaves to this program: run as an administrator, it may
//! not even be the same user's.

use crate::system;
use std::path::Path;
use std::time::{Duration, Instant};
use windows::Win32::System::Registry::HKEY_CURRENT_USER;
use windows::core::Result;
use youmo_win_common::engine::ENGINE;
use youmo_win_common::place::{Door, Place};
use youmo_win_common::registry::{Key, View};
use youmo_win_common::who::Token;
use youmo_win_common::{installed, task};

const SOFTWARE: &str = "Software";
const OURS: &str = "Youmo";
// that the input method was put into the list once: whoever takes it out again wants it out
const LISTED: &str = "Listed";

const ENDS: Duration = Duration::from_secs(20);
const TRY: Duration = Duration::from_millis(100);

/// At each start of an installed build: the engine's task, and the first time the input method in the user's list. What
/// fails is on the first page, or tried at the next start.
pub fn arrive() {
    let (Some(own), true) = (installed::own(), installed::here()) else {
        return;
    };
    let _ = tasked(&own.join(ENGINE));
    let _ = listed();
}

fn tasked(engine: &Path) -> Result<()> {
    let user = Token::own()?.user()?;
    // the installer's for a user who had not taken it yet starts the engine only where a program asks
    let ready = |(e, at_logon): (std::path::PathBuf, bool)| {
        at_logon && e.as_os_str().eq_ignore_ascii_case(engine.as_os_str())
    };
    if !task::engine_of(&user).is_some_and(ready) {
        task::make(&user, engine)?;
    }
    if Place::read(Door::Typing).is_some_and(|p| p.lives()) {
        Ok(())
    } else {
        task::start(&user)
    }
}

fn listed() -> Result<()> {
    let ours = Key::create(HKEY_CURRENT_USER, &format!(r"{SOFTWARE}\{OURS}"), View::Own)?;
    if ours.number(LISTED).is_none() {
        system::enable()?;
        ours.set_number(LISTED, 1)?;
    }
    Ok(())
}

/// The other way; `forgets`: with the words, the settings and the pack. Whether all of it is gone.
pub fn leave(data: &Path, forgets: bool) -> bool {
    // it ends by itself and writes down what was learned, unless that is to go
    within(|| !Place::read(Door::Typing).is_some_and(|p| p.lives()));
    let off = system::enabled().is_none() || system::disable().is_ok();
    let untold = Key::open_to_change(HKEY_CURRENT_USER, SOFTWARE, View::Own)
        .and_then(|k| k.delete(OURS))
        .is_ok();
    // the browser of a settings window that was open lets its files go a little later
    let forgot = !forgets || within(|| std::fs::remove_dir_all(data).is_ok() || !data.exists());
    off && untold && forgot
}

fn within(done: impl Fn() -> bool) -> bool {
    let until = Instant::now() + ENDS;
    while !done() {
        if Instant::now() > until {
            return false;
        }
        std::thread::sleep(TRY);
    }
    true
}
