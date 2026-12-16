//! Reaching the engine's process: its pipe, whether it is the engine's indeed, and starting it.

use crate::module;
use std::hash::{BuildHasher, RandomState};
use std::os::windows::io::AsRawHandle;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_PIPE_BUSY, HANDLE, HLOCAL, LocalFree};
use windows::Win32::Security::Authorization::{GetSecurityInfo, SE_KERNEL_OBJECT};
use windows::Win32::Security::{
    ACL, GetAce, LABEL_SECURITY_INFORMATION, OWNER_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, PSID,
    SYSTEM_MANDATORY_LABEL_ACE,
};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
};
use windows::Win32::System::Pipes::GetNamedPipeServerProcessId;
use windows::Win32::System::SystemServices::SYSTEM_MANDATORY_LABEL_ACE_TYPE;
use windows::Win32::System::TaskScheduler::{ITaskService, TaskScheduler};
use windows::Win32::System::Threading::{PROCESS_NAME_WIN32, QueryFullProcessImageNameW};
use windows::Win32::System::Variant::VARIANT;
use windows::core::{BSTR, PWSTR, Result};
use youmo_win_common::now_ms;
use youmo_win_common::pipe::{self, End};
use youmo_win_common::place::Place;
use youmo_win_common::who::{self, Token};
use youmo_wire::link::{Ports, Welcome, hello};

const ENGINE: &str = "youmo-engine.exe";
// from the task's start to the engine's pipe, the process loaded cold
const START_MS: u64 = 5_000;
// a start just after the engine's end does nothing, the scheduler still taking it for running
const RESTART_MS: u64 = 500;

type Outcome = Option<(End, Welcome)>;

/// A text service's way to the engine: each connection is made on a thread of its own, so no key waits for it.
pub struct Dialer {
    client: u64,
    dialled: Arc<Mutex<Option<Outcome>>>,
}

impl Dialer {
    pub fn new() -> Dialer {
        Dialer { client: RandomState::new().hash_one(()), dialled: Arc::default() }
    }
}

impl Ports for Dialer {
    type Pipe = End;

    fn now_ms(&self) -> u64 {
        now_ms()
    }

    fn dial(&mut self, seq: u64) {
        self.dialled = Arc::default();
        let (client, dialled) = (self.client, self.dialled.clone());
        let started = module::spawn(move || {
            // told even where it panics, or no later key would dial again
            struct Told(Arc<Mutex<Option<Outcome>>>, Outcome);
            impl Drop for Told {
                fn drop(&mut self) {
                    *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(self.1.take());
                }
            }
            let mut told = Told(dialled, None);
            told.1 = connect().ok().and_then(|mut end| {
                let welcome = hello(&mut end, client, seq, env!("CARGO_PKG_VERSION"))?;
                Some((end, welcome))
            });
        });
        if started.is_err() {
            *self.dialled.lock().unwrap_or_else(PoisonError::into_inner) = Some(None);
        }
    }

    fn dialled(&mut self) -> Option<Outcome> {
        self.dialled.lock().unwrap_or_else(PoisonError::into_inner).take()
    }
}

// The engine's pipe, started if there is none. The start is the task scheduler's: a process made here would take after
// the program it was made in, its sandbox or its rights.
fn connect() -> Result<End> {
    #[cfg(test)]
    if let Some(name) = crate::service::tests::engine() {
        return pipe::open(&name);
    }
    let token = Token::own()?;
    let user = token.user()?;
    let sandboxed = token.sandboxed()?;
    let may_start = !sandboxed && token.integrity()? == who::MEDIUM && !token.elevated()?;
    let until = now_ms() + START_MS;
    let mut start_at = 0;
    loop {
        // read anew each time: another engine has another name
        let place = Place::read();
        let opened = place.as_ref().map_or(Err(ERROR_FILE_NOT_FOUND.into()), |p| pipe::open(&p.pipe));
        match (opened, place) {
            (Ok(end), Some(place)) => return whose(&end, &place, &user, sandboxed).map(|()| end),
            (Err(e), _) if e.code() == ERROR_PIPE_BUSY.to_hresult() && now_ms() < until => {}
            (Err(e), _) if e.code() == ERROR_FILE_NOT_FOUND.to_hresult() && may_start && now_ms() < until => {
                if now_ms() >= start_at {
                    start(&user)?;
                    start_at = now_ms() + RESTART_MS;
                }
            }
            (Err(e), _) => return Err(e),
            (Ok(_), None) => return Err(refused()),
        }
        std::thread::sleep(Duration::from_millis(30));
    }
}

fn refused() -> windows::core::Error {
    windows::Win32::Foundation::E_ACCESSDENIED.into()
}

// The process at the other end is the one the registry names, the pipe this user's and made by one no less trusted than an
// ordinary program; where this process may look, that is the engine of a build beside this DLL's.
fn whose(end: &End, place: &Place, user: &str, sandboxed: bool) -> Result<()> {
    let mut process = 0;
    // SAFETY: an out parameter.
    unsafe { GetNamedPipeServerProcessId(end.handle(), &mut process)? };
    if process != place.process {
        return Err(refused());
    }
    let (mut owner, mut labels) = (PSID::default(), std::ptr::null_mut::<ACL>());
    let mut descriptor = PSECURITY_DESCRIPTOR::default();
    // SAFETY: out parameters; what they point to lives in the descriptor, freed once read.
    let (owned, trusted) = unsafe {
        GetSecurityInfo(
            end.handle(),
            SE_KERNEL_OBJECT,
            OWNER_SECURITY_INFORMATION | LABEL_SECURITY_INFORMATION,
            Some(&mut owner),
            None,
            None,
            Some(&mut labels),
            Some(&mut descriptor),
        )
        .ok()?;
        let owned = !owner.is_invalid() && who::sid_text(owner).is_ok_and(|s| s == user);
        let trusted = label(labels).is_some_and(|level| level >= who::MEDIUM);
        LocalFree(Some(HLOCAL(descriptor.0)));
        (owned, trusted)
    };
    if !owned || !trusted {
        return Err(refused());
    }
    if sandboxed { Ok(()) } else { server(place) }
}

// SAFETY: for the caller: `labels` is null or a valid list.
unsafe fn label(labels: *const ACL) -> Option<u32> {
    if labels.is_null() {
        return None;
    }
    let mut ace = std::ptr::null_mut();
    // SAFETY: the first entry, read as its type says.
    unsafe {
        GetAce(labels, 0, &mut ace).ok()?;
        let ace = ace.cast::<SYSTEM_MANDATORY_LABEL_ACE>();
        if u32::from((*ace).Header.AceType) != SYSTEM_MANDATORY_LABEL_ACE_TYPE {
            return None;
        }
        Some(who::level(PSID((&raw mut (*ace).SidStart).cast())))
    }
}

fn server(place: &Place) -> Result<()> {
    let process = who::process(place.process)?;
    let mut buffer = [0_u16; 1024];
    let mut length = buffer.len() as u32;
    // SAFETY: a buffer with its length.
    unsafe {
        let to = PWSTR(buffer.as_mut_ptr());
        QueryFullProcessImageNameW(HANDLE(process.as_raw_handle()), PROCESS_NAME_WIN32, to, &mut length)?;
    }
    if !place.is(&process) || Token::of(HANDLE(process.as_raw_handle()))?.integrity()? < who::MEDIUM {
        return Err(refused());
    }
    let engine = PathBuf::from(String::from_utf16_lossy(&buffer[..length as usize]));
    if beside(&engine, &module::path()?) { Ok(()) } else { Err(refused()) }
}

// …\<a build>\youmo-engine.exe and …\<a build>\tip.dll: the two need not be of one build, as a program keeps the DLL it
// has loaded over an update
fn beside(engine: &Path, dll: &Path) -> bool {
    let builds = |file: &Path| file.parent()?.parent().map(|p| p.as_os_str().to_ascii_lowercase());
    engine.file_name().is_some_and(|n| n.eq_ignore_ascii_case(ENGINE))
        && builds(engine).is_some_and(|b| builds(dll) == Some(b))
}

fn start(user: &str) -> Result<()> {
    // SAFETY: COM is this thread's own, and every object of it is gone before it ends.
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
        let run = || -> Result<()> {
            let none = VARIANT::default();
            let service: ITaskService = CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER)?;
            service.Connect(&none, &none, &none, &none)?;
            let task = service.GetFolder(&BSTR::from("\\"))?.GetTask(&BSTR::from(who::engine_task(user)))?;
            task.Run(&none).map(|_| ())
        };
        let ran = run();
        CoUninitialize();
        ran
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_engine_of_a_build_beside_this_one_is_it() {
        let dll = Path::new(r"C:\Program Files\Youmo\2\youmo_tip.dll");
        let is = |engine: &str| beside(Path::new(engine), dll);
        assert!(is(r"C:\Program Files\Youmo\1\youmo-engine.exe"));
        assert!(is(r"c:\program files\youmo\2\YOUMO-ENGINE.EXE"));
        assert!(!is(r"C:\Program Files\Youmo\1\other.exe"));
        assert!(!is(r"C:\Program Files\Other\1\youmo-engine.exe"));
        assert!(!is("youmo-engine.exe"));
    }
}
