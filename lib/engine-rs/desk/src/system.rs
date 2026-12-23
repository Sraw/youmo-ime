//! What the engine's process asks of the system it runs on: all that differs between the desktops, answered by each.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use youmo_pack::shelf::Checker;

/// The programs the user is in.
pub enum Front {
    /// Each that speaks: the system lets only the one the user is in have a field at all.
    Whoever,
    /// The processes, by their numbers.
    These(HashSet<u32>),
}

impl Front {
    pub fn has(&self, process: u32) -> bool {
        match self {
            Front::Whoever => true,
            Front::These(all) => all.contains(&process),
        }
    }
}

pub trait System {
    /// Milliseconds on the clock callers' deadlines are told by, one for every process of the machine.
    fn now_ms(&self) -> u64;

    /// Asked at most once a message. What is typed in a program the user is not in teaches nothing.
    fn front(&self) -> Front;

    /// The file of the program a process runs.
    fn program(&self, process: u32) -> Result<String, String>;

    /// Whether the system's own colours for programs are dark; light where it does not say.
    fn dark(&self) -> bool;

    /// The time zone's offset now.
    fn offset_ms(&self) -> i32;

    /// What tells the bytes the user may still write where a path is.
    fn free(&self) -> fn(&Path) -> Option<u64>;

    /// Starts the settings program on `page`, or brings the one there to the front.
    fn open_settings(&self, page: &str) -> Result<(), String>;

    /// Keeps the folder from those the user does not trust, as far as the system can.
    fn shut(&self, _data: &Path) -> Result<(), String> {
        Ok(())
    }

    /// Whether [System::note] keeps anything.
    fn notes(&self) -> bool {
        false
    }

    /// For the log of a build that has one: times, sizes and errors, never what is typed.
    fn note(&self, _line: String) {}
}

/// Where an engine's process has its things.
pub struct Setup {
    /// The user's folder ([crate::home]).
    pub data: PathBuf,
    /// Where what the app has and the pack lacks lies ([crate::home::LENT]).
    pub app: PathBuf,
    pub checker: Checker,
}
