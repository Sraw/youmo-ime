//! This DLL among the program's: how many of its objects are in use, and threads that keep it loaded while they run.

use std::ffi::c_void;
use std::mem::ManuallyDrop;
use std::ops::Deref;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use windows::Win32::Foundation::{CloseHandle, HMODULE};
use windows::Win32::System::LibraryLoader::{
    FreeLibraryAndExitThread, GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
    GetModuleFileNameW, GetModuleHandleExW,
};
use windows::Win32::System::Threading::{CreateThread, GetCurrentThreadId, THREAD_CREATION_FLAGS};
use windows::core::{PCWSTR, Result};

static IN_USE: AtomicUsize = AtomicUsize::new(0);

/// Held by each COM object of ours.
pub struct Alive;

impl Alive {
    pub fn new() -> Alive {
        IN_USE.fetch_add(1, Ordering::AcqRel);
        Alive
    }
}

impl Drop for Alive {
    fn drop(&mut self) {
        IN_USE.fetch_sub(1, Ordering::AcqRel);
    }
}

pub fn in_use() -> bool {
    IN_USE.load(Ordering::Acquire) > 0
}

/// What belongs to the thread it was made on, as all of a text service does: TSF calls it there alone. COM types have to
/// be fit for any thread, so a use on another one is a panic, stopped at the method it came in by.
pub struct Here<T> {
    thread: u32,
    value: ManuallyDrop<T>,
}

// SAFETY: the value is reached, and dropped, on its own thread only.
unsafe impl<T> Send for Here<T> {}
// SAFETY: as above.
unsafe impl<T> Sync for Here<T> {}

fn thread_id() -> u32 {
    // SAFETY: no arguments.
    unsafe { GetCurrentThreadId() }
}

impl<T> Here<T> {
    pub fn new(value: T) -> Here<T> {
        Here { thread: thread_id(), value: ManuallyDrop::new(value) }
    }
}

impl<T> Deref for Here<T> {
    type Target = T;

    fn deref(&self) -> &T {
        assert_eq!(self.thread, thread_id(), "another thread's");
        &self.value
    }
}

impl<T> Drop for Here<T> {
    fn drop(&mut self) {
        // let go on another thread it is left behind
        if self.thread == thread_id() {
            // SAFETY: dropped once, here.
            unsafe { ManuallyDrop::drop(&mut self.value) };
        }
    }
}

fn get(flags: u32) -> Result<HMODULE> {
    let mut module = HMODULE::default();
    let here = PCWSTR(get as *const () as *const u16);
    // SAFETY: the address is this function's own.
    unsafe { GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | flags, here, &mut module)? };
    Ok(module)
}

pub fn handle() -> Result<HMODULE> {
    get(GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT)
}

/// This DLL's file.
pub fn path() -> Result<PathBuf> {
    let mut buffer = [0; 1024];
    // SAFETY: the buffer's length goes with it.
    let n = unsafe { GetModuleFileNameW(Some(handle()?), &mut buffer) } as usize;
    if n == 0 || n == buffer.len() {
        return Err(windows::core::Error::from_thread());
    }
    Ok(String::from_utf16_lossy(&buffer[..n]).into())
}

struct Job {
    run: Box<dyn FnOnce() + Send>,
    module: HMODULE,
}

/// Runs `job` on a thread of its own. The thread holds the DLL and lets it go as it ends, which one of std's could not:
/// its last instructions would be in a DLL no longer there.
pub fn spawn(job: impl FnOnce() + Send + 'static) -> Result<()> {
    // SAFETY: the job is taken back by the thread, or here if there is none.
    unsafe {
        let job = Box::into_raw(Box::new(Job { run: Box::new(job), module: get(0)? }));
        match CreateThread(None, 0, Some(thread), Some(job.cast()), THREAD_CREATION_FLAGS(0), None) {
            Ok(thread) => CloseHandle(thread),
            Err(e) => {
                let job = Box::from_raw(job);
                let _ = windows::Win32::Foundation::FreeLibrary(job.module);
                Err(e)
            }
        }
    }
}

unsafe extern "system" fn thread(job: *mut c_void) -> u32 {
    // SAFETY: `spawn`'s box; all of it is dropped before the DLL may go.
    unsafe {
        let Job { run, module } = *Box::from_raw(job.cast::<Job>());
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(run));
        FreeLibraryAndExitThread(module, 0)
    }
}
