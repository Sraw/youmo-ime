//! What the engine's process asks of the system it runs on: all that differs between the desktops, answered by each.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use youmo_backup::Platform;
use youmo_pack::shelf::Checker;
use youmo_settings::schema::{LINUX, MACOS, WINDOWS};
use youmo_wire::message::Program;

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
            Computer::Windows => "还没有文字包：右键点任务栏的「中」，在设置里导入",
            Computer::Mac => "还没有文字包：点菜单栏的输入法图标 › 设置…，在那里导入",
            Computer::Linux => "还没有文字包：点 fcitx5（或 IBus）的图标 › 设置…，在那里导入",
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

pub trait System {
    /// Milliseconds on the clock callers' deadlines are told by, one for every process of the machine.
    fn now_ms(&self) -> u64;

    /// Asked at most once a message. What is typed in a program the user is not in teaches nothing.
    fn front(&self) -> Front;

    /// The program a process runs, for the fields that do not say ([Field::program](youmo_wire::message::Field)).
    fn program(&self, process: u32) -> Result<Program, String>;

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

    /// No engine will serve, told on its thread before the process ends or goes on without one; `code` is the exit
    /// code. For the user to be told that nothing can be typed.
    fn ended(&self, _code: i32) {}

    /// Whether [System::note] keeps anything.
    fn notes(&self) -> bool {
        false
    }

    /// For the log of a build that has one: times, sizes and errors, never what is typed.
    fn note(&self, _line: String) {}
}

/// Where an engine's process has its things.
pub struct Setup {
    pub computer: Computer,
    /// The user's folder ([crate::home]).
    pub data: PathBuf,
    /// Where what the app has and the pack lacks lies ([crate::home::LENT]).
    pub app: PathBuf,
    pub checker: Checker,
}
