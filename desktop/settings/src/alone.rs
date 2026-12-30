//! One settings window a session: a second start only tells the first which page was asked for. The first holds a file of
//! the user's data folder, which a program of low integrity can neither open nor make; the events' names are in it, so
//! that none can be there before.

use std::collections::hash_map::RandomState;
use std::fs::{self, File};
use std::hash::BuildHasher;
use std::io::{Read, Seek, Write};
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::Path;
use std::time::Duration;
use windows::Win32::Foundation::{ERROR_SHARING_VIOLATION, HANDLE, WAIT_OBJECT_0};
use windows::Win32::Storage::FileSystem::FILE_SHARE_READ;
use windows::Win32::System::Threading::{
    CreateEventW, EVENT_MODIFY_STATE, INFINITE, OpenEventW, SetEvent, WaitForMultipleObjects,
};
use windows::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow;
use windows::core::{HSTRING, Result};
use youmo_win_common::{diag, installed, label, who};

/// Those that can be asked for from outside, the first where none is.
pub const PAGES: [&str; 3] = ["home", "quick", "add"];

// for the first to have written who it is
const TRIES: u32 = 50;
const TRY: Duration = Duration::from_millis(20);

/// Held by the first for as long as it runs.
pub struct Alone {
    // None where the folder takes no file: two windows are better than none
    _held: Option<File>,
    pages: Vec<OwnedHandle>,
}

fn event_name(name: &str, page: &str) -> HSTRING {
    HSTRING::from(format!(r"Local\Youmo.Settings.{name}.{page}"))
}

// one for each page, set by a program started for it
fn events(name: &str) -> Result<Vec<OwnedHandle>> {
    let event = |page| {
        // SAFETY: the name outlives the call; the handle is owned from here.
        unsafe {
            Ok(OwnedHandle::from_raw_handle(
                CreateEventW(None, false, false, &event_name(name, page))?.0,
            ))
        }
    };
    PAGES.into_iter().map(event).collect()
}

/// None: another has the window, and was told of `page`.
pub fn begin(data: &Path, page: &str) -> Option<Alone> {
    let session = who::session().unwrap_or_default();
    let _ = fs::create_dir_all(data);
    let path = data.join(format!("settings-{session}.lock"));
    let mut open = File::options();
    open.read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .share_mode(FILE_SHARE_READ.0);
    for _ in 0..TRIES {
        match open.open(&path) {
            Ok(mut held) => {
                let _ = label::one(&path);
                let name = format!(
                    "{:016x}{:016x}",
                    RandomState::new().hash_one(0),
                    RandomState::new().hash_one(1)
                );
                let pages = events(&name).unwrap_or_default();
                let _ = held.set_len(0);
                let _ = held.rewind();
                let _ = writeln!(held, "{} {name}", std::process::id());
                return Some(Alone {
                    _held: Some(held),
                    pages,
                });
            }
            Err(e) if e.raw_os_error() == Some(ERROR_SHARING_VIOLATION.0.cast_signed()) => {
                if told(&path, page).is_some() {
                    return None;
                }
            }
            Err(_) => break,
        }
        // it has not written yet, or ended just now
        std::thread::sleep(TRY);
    }
    Some(Alone {
        _held: None,
        pages: Vec::new(),
    })
}

// the one that holds the file, told of `page`
fn told(path: &Path, page: &str) -> Option<()> {
    let mut text = String::new();
    // shared as the holder has it, and not to be in its way
    let mut open = File::options();
    open.read(true)
        .share_mode(windows::Win32::Storage::FileSystem::FILE_SHARE_WRITE.0 | FILE_SHARE_READ.0);
    open.open(path)
        .ok()?
        .take(256)
        .read_to_string(&mut text)
        .ok()?;
    let (process, name) = text.strip_suffix('\n')?.split_once(' ')?;
    // SAFETY: the name outlives the call, the handle is owned from here and ours. This program was started by the user
    // and may come to the front, so it lets that one.
    unsafe {
        let event = OwnedHandle::from_raw_handle(
            OpenEventW(EVENT_MODIFY_STATE, false, &event_name(name, page))
                .ok()?
                .0,
        );
        let leave = AllowSetForegroundWindow(process.parse().ok()?);
        let told = SetEvent(HANDLE(event.as_raw_handle()));
        diag::note(|| {
            format!(
                "told {process}, which has the window: {told:?}, its leave to the front: {leave:?}"
            )
        });
        told.ok()
    }
}

// this program again, at `page`
fn again(page: &'static str) {
    let child = installed::command("settings", installed::SETTINGS)
        .ok_or(std::io::ErrorKind::NotFound.into())
        .and_then(|mut start| start.arg(page).spawn());
    // SAFETY: a process's number; this one was let come to the front by the one that told it.
    let leave = child
        .as_ref()
        .map(|c| unsafe { AllowSetForegroundWindow(c.id()) });
    diag::note(|| {
        format!("no window here any more, another started, its leave to the front: {leave:?}")
    });
}

impl Alone {
    /// Calls `show` with each page asked for, for as long as the program lives. False from it: the window is gone and the
    /// program about to be, so another is started for the page.
    pub fn listen(self, show: impl Fn(&'static str) -> bool + Send + 'static) {
        self.listen_or(show, again);
    }

    fn listen_or(
        self,
        show: impl Fn(&'static str) -> bool + Send + 'static,
        again: impl Fn(&'static str) + Send + 'static,
    ) {
        std::thread::spawn(move || {
            // both of them: a closure takes only what it names, and the file would be let go here
            let Alone { _held, pages } = self;
            let handles: Vec<HANDLE> = pages.iter().map(|e| HANDLE(e.as_raw_handle())).collect();
            loop {
                // SAFETY: handles this thread owns.
                let set = unsafe { WaitForMultipleObjects(&handles, false, INFINITE) };
                match PAGES.get(set.0.wrapping_sub(WAIT_OBJECT_0.0) as usize) {
                    Some(page) if show(page) => {}
                    Some(page) => {
                        // first, or the other would tell this one
                        drop((_held, pages));
                        return again(page);
                    }
                    // nothing can be asked of this one; the file stays held
                    None => std::thread::park(),
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::channel;

    #[test]
    fn the_second_tells_the_first_whatever_names_others_took() {
        let data = std::env::temp_dir().join(format!("youmo-alone-{}", std::process::id()));
        // the names a program could know before
        let _taken = events("").unwrap();
        let first = begin(&data, "home").expect("the first");
        assert!(first._held.is_some() && first.pages.len() == PAGES.len());
        let (to, asked) = channel();
        first.listen(move |page| to.send(page).is_ok());
        for page in ["quick", "home", "add"] {
            assert!(begin(&data, page).is_none());
            assert_eq!(asked.recv_timeout(Duration::from_secs(5)), Ok(page));
        }
        // held by one that tells nothing of itself: a window all the same
        let other = data.join("other");
        fs::create_dir_all(&other).unwrap();
        let path = other.join(format!("settings-{}.lock", who::session().unwrap()));
        let silent = File::options()
            .write(true)
            .create(true)
            .share_mode(FILE_SHARE_READ.0)
            .open(path)
            .unwrap();
        assert!(begin(&other, "home").is_some_and(|a| a._held.is_none()));
        drop(silent);
        assert!(begin(&other, "home").is_some_and(|a| a._held.is_some()));
    }

    #[test]
    fn a_page_asked_for_of_one_whose_window_is_gone_opens_in_another() {
        let data = std::env::temp_dir().join(format!("youmo-gone-{}", std::process::id()));
        let (to, asked) = channel();
        let first = begin(&data, "home").expect("the first");
        first.listen_or(|_| false, move |page| to.send(page).unwrap());
        assert!(begin(&data, "add").is_none());
        assert_eq!(asked.recv_timeout(Duration::from_secs(5)), Ok("add"));
        assert!(begin(&data, "add").is_some_and(|a| a._held.is_some()));
    }
}
