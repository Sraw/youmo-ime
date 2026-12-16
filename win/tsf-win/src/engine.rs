//! Reaching the engine's process: its pipe, whether it is the engine's indeed, and starting it.

use crate::module;
use std::hash::{BuildHasher, RandomState};
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_PIPE_BUSY, HANDLE, HLOCAL, LocalFree};
use windows::Win32::Security::Authorization::{GetSecurityInfo, SE_KERNEL_OBJECT};
use windows::Win32::Security::{
    ACL, GetAce, LABEL_SECURITY_INFORMATION, OWNER_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, PSID,
    SYSTEM_MANDATORY_LABEL_ACE,
};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_FLAG_OVERLAPPED, FILE_SHARE_MODE, OPEN_EXISTING, SECURITY_ANONYMOUS, SECURITY_SQOS_PRESENT,
};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
};
use windows::Win32::System::Pipes::GetNamedPipeServerProcessId;
use windows::Win32::System::SystemServices::SYSTEM_MANDATORY_LABEL_ACE_TYPE;
use windows::Win32::System::TaskScheduler::{ITaskService, TaskScheduler};
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::Win32::System::Variant::VARIANT;
use windows::core::{BSTR, PCWSTR, PWSTR, Result};
use youmo_win_common::pipe::End;
use youmo_win_common::who::{self, Token};
use youmo_win_common::{now_ms, wide};
use youmo_wire::link::{Ports, Welcome, hello};

// what the pipe lets a program in an app container have: to read, write, and see whose it is
const ACCESS: u32 = 0x12019b;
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

// The engine's pipe, started if nothing has it. The start is the task scheduler's: a process made here would take after
// the program it was made in, its sandbox or its rights. A program with less or more than a user's own leaves it to the
// next one.
fn connect() -> Result<End> {
    let token = Token::own()?;
    let user = token.user()?;
    let name = who::pipe_name(&user)?;
    let sandboxed = token.sandboxed()?;
    let may_start = !sandboxed && token.integrity()? == who::MEDIUM && !token.elevated()?;
    let until = now_ms() + START_MS;
    let mut start_at = 0;
    loop {
        match open(&name) {
            Ok(end) => return whose(&end, &user, sandboxed).map(|()| end),
            Err(e) if e.code() == ERROR_PIPE_BUSY.to_hresult() && now_ms() < until => {}
            Err(e) if e.code() == ERROR_FILE_NOT_FOUND.to_hresult() && may_start && now_ms() < until => {
                if now_ms() >= start_at {
                    start(&user)?;
                    start_at = now_ms() + RESTART_MS;
                }
            }
            Err(e) => return Err(e),
        }
        std::thread::sleep(Duration::from_millis(30));
    }
}

fn open(name: &str) -> Result<End> {
    let name = wide(name);
    // whoever answers may not act as this program
    let flags = FILE_FLAG_OVERLAPPED | SECURITY_SQOS_PRESENT | SECURITY_ANONYMOUS;
    // SAFETY: the name outlives the call; the handle is owned from here.
    let pipe = unsafe {
        let h = CreateFileW(PCWSTR(name.as_ptr()), ACCESS, FILE_SHARE_MODE(0), None, OPEN_EXISTING, flags, None)?;
        OwnedHandle::from_raw_handle(h.0)
    };
    End::new(pipe)
}

fn refused() -> windows::core::Error {
    windows::Win32::Foundation::E_ACCESSDENIED.into()
}

// Any program may make a pipe of this name first. The engine's is this user's, made by a process no less trusted than an
// ordinary one, and where this process may look, from a build that lies beside this DLL's.
fn whose(end: &End, user: &str, sandboxed: bool) -> Result<()> {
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
    if sandboxed { Ok(()) } else { server(end) }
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

fn server(end: &End) -> Result<()> {
    let mut id = 0;
    let mut buffer = [0_u16; 1024];
    let mut length = buffer.len() as u32;
    // SAFETY: out parameters and a buffer with its length.
    let process = unsafe {
        GetNamedPipeServerProcessId(end.handle(), &mut id)?;
        let process = OwnedHandle::from_raw_handle(OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, id)?.0);
        let to = PWSTR(buffer.as_mut_ptr());
        QueryFullProcessImageNameW(HANDLE(process.as_raw_handle()), PROCESS_NAME_WIN32, to, &mut length)?;
        process
    };
    if Token::of(HANDLE(process.as_raw_handle()))?.integrity()? < who::MEDIUM {
        return Err(refused());
    }
    let engine = PathBuf::from(String::from_utf16_lossy(&buffer[..length as usize]));
    if beside(&engine, &module::path()?) { Ok(()) } else { Err(refused()) }
}

// …\<a build>\engine.exe and …\<a build>\tip.dll: the two need not be of one build, as a program keeps the DLL it has
// loaded over an update
fn beside(engine: &Path, dll: &Path) -> bool {
    let builds = |file: &Path| file.parent()?.parent().map(|p| p.as_os_str().to_ascii_lowercase());
    builds(engine).is_some_and(|b| builds(dll) == Some(b))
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
