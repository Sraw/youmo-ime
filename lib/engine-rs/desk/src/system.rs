//! What the engine's process asks of the system it runs on: all that differs between the desktops, answered by each.

use crate::manage::Answered;
use serde_json::Value as Json;

use crate::bindings::Combo;
use crate::voice::Listener;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use youmo_backup::Platform;
use youmo_pack::shelf::Checker;
use youmo_settings::schema::{LINUX, MACOS, WINDOWS};
use youmo_wire::message::{Look, Program};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Computer {
    Windows,
    Mac,
    Linux,
}

impl Computer {
    /// As the settings' schema has it.
    pub fn name(self) -> &'static str {
        match self {
            Computer::Windows => WINDOWS,
            Computer::Mac => MACOS,
            Computer::Linux => LINUX,
        }
    }

    pub(crate) fn platform(self) -> Platform {
        match self {
            Computer::Windows => Platform::Windows,
            Computer::Mac => Platform::Mac,
            Computer::Linux => Platform::Linux,
        }
    }

    pub(crate) fn no_pack(self) -> &'static str {
        match self {
            Computer::Windows => "还没有文字包：右键点任务栏的「中」，在设置里下载（GitHub 或 123 云盘）、导入",
            Computer::Mac => "还没有文字包：点菜单栏的输入法图标 › 设置…，在那里下载（GitHub 或 123 云盘）、导入",
            Computer::Linux => {
                "还没有文字包：点 fcitx5（或 IBus）的图标 › 设置…，在那里下载（GitHub 或 123 云盘）、导入"
            }
        }
    }

    pub(crate) fn bad_pack(self) -> &'static str {
        match self {
            Computer::Windows => "文字包打不开：右键点任务栏的「中」，在设置里重新导入",
            Computer::Mac => "文字包打不开：点菜单栏的输入法图标 › 设置…，在那里重新导入",
            Computer::Linux => "文字包打不开：点 fcitx5（或 IBus）的图标 › 设置…，在那里重新导入",
        }
    }
}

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

/// Why no engine serves, as far as the user can do another thing about each.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ended {
    /// The data folder is another user's.
    NotOurs,
    /// The data folder cannot be made, or not be shut to others.
    Folder,
    /// The lock's file cannot be made or opened, in the data folder or among the sockets.
    NoLock,
    /// The disk has no locks, as some over a network.
    NoLocks,
    /// Another engine has the folder or the sockets, and did not leave.
    Taken,
    /// The sockets cannot be had, and the shells come over one.
    NoSockets,
    /// The engine itself.
    Failed,
}

pub trait System {
    /// Milliseconds on the clock callers' deadlines are told by, one for every process of the machine.
    fn now_ms(&self) -> u64;

    /// Asked at most once a message. What is typed in a program the user is not in teaches nothing.
    fn front(&self) -> Front;

    /// The program a process runs, for the fields that do not say ([Field::program](youmo_wire::message::Field)).
    fn program(&self, process: u32) -> Result<Program, String>;

    /// Whether the system's own colours for programs are dark; light where it does not say.
    fn dark(&self) -> bool;

    /// The candidate window's look as the settings have it from now on, by whether the system is dark: for a system whose
    /// own window draws the candidates.
    fn looks(&self, _at: &dyn Fn(bool) -> Look) {}

    /// The time zone's offset now.
    fn offset_ms(&self) -> i32;

    /// What tells the bytes the user may still write where a path is.
    fn free(&self) -> fn(&Path) -> Option<u64>;

    /// What puts a text on the clipboard, for the row of a candidate's card that copies: false where it was not put there.
    /// None: the engine's process cannot, and the row is left out.
    fn clipboard(&self) -> Option<fn(&str) -> bool> {
        None
    }

    /// The shortcuts pressed with Alt, at the start and whenever they changed, for a text service that has to ask its
    /// programs for them ahead.
    fn keys_with_alt(&self, _keys: &[Combo]) {}

    /// What listens to a talk; None: this system has no voice.
    fn listener(&self) -> Option<Listener> {
        None
    }

    /// What tells whether the key of a keysym is down, where the text services' word is not to be taken for it.
    fn holds(&self) -> Option<fn(i32) -> bool> {
        None
    }

    /// Whether a screen reader is on: its users tap Control to silence it.
    fn reads_aloud(&self) -> bool {
        false
    }

    /// Starts the settings program on `page`, or brings the one there to the front.
    fn open_settings(&self, page: &str) -> Result<(), String>;

    /// What the settings program asks of this system alone; None: nothing here does it.
    fn asked(&self, _ask: &Json) -> Option<Answered> {
        None
    }

    /// Keeps the folder from those the user does not trust, as far as the system can.
    fn shut(&self, _data: &Path) -> Result<(), String> {
        Ok(())
    }

    /// No engine will serve, told on its thread before the process ends or goes on without one; `code` is the exit
    /// code. For the user to be told that nothing can be typed, and what to do.
    fn ended(&self, _code: i32, _why: Ended) {}

    /// Whether [System::note] keeps anything.
    fn notes(&self) -> bool {
        false
    }

    /// For the log of a build that has one: times, sizes and errors, never what is typed.
    fn note(&self, _line: String) {}

    /// An error: what an engine did not start or ended by, and what went wrong in one that goes on. For a system whose log
    /// is always kept; as [System::note]'s, never what is typed.
    fn failed(&self, line: String) {
        self.note(line);
    }
}

/// Where an engine's process has its things.
pub struct Setup {
    pub computer: Computer,
    /// The user's folder ([crate::home]).
    pub data: PathBuf,
    /// Where what the app has and the pack lacks lies ([crate::home::LENT]).
    pub app: PathBuf,
    /// The text pack that came with the program ([Home::shared](crate::home::Home::shared)).
    pub shared: Option<PathBuf>,
    pub checker: Checker,
}

/// A [Setup] that more than one engine can start from, one after the other.
#[derive(Clone)]
pub struct Again {
    pub(crate) computer: Computer,
    pub(crate) data: PathBuf,
    pub(crate) app: PathBuf,
    pub(crate) shared: Option<PathBuf>,
    pub(crate) checker: Arc<Checker>,
}

impl From<Setup> for Again {
    fn from(Setup { computer, data, app, shared, checker }: Setup) -> Again {
        Again { computer, data, app, shared, checker: Arc::new(checker) }
    }
}
