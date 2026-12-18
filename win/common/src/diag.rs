//! A test build's logs (the feature `diag`): each program's in `%LOCALAPPDATA%\Youmo\logs`, the installer's beside the
//! builds, for the testers to send back. Times, sizes, codes and errors only: never what is typed, which a panic's message
//! may hold, so where a panic or a crash was is written and not what it said. Nothing at all in a release.

use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use windows::Win32::Foundation::{HMODULE, MAX_PATH};
use windows::Win32::System::Diagnostics::Debug::{
    EXCEPTION_CONTINUE_SEARCH, EXCEPTION_POINTERS, RtlCaptureStackBackTrace, SetUnhandledExceptionFilter,
};
use windows::Win32::System::LibraryLoader::{
    GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT, GetModuleFileNameW,
    GetModuleHandleExW,
};
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::System::Threading::{GetCurrentProcessId, GetCurrentThreadId};
use windows::core::PCWSTR;

pub const ON: bool = cfg!(feature = "diag");

// a log this long is moved to `<name>.1.log`, the one before that gone
const MOST: u64 = 2 << 20;
const FRAMES: usize = 48;

/// A file of lines, several processes' at once where they have one name.
pub struct Log {
    path: PathBuf,
    file: File,
}

impl Log {
    pub fn open(path: PathBuf) -> Option<Log> {
        let file = File::options().create(true).append(true).open(&path).ok()?;
        Some(Log { path, file })
    }

    pub fn line(&mut self, line: &str) {
        if self.file.metadata().is_ok_and(|m| m.len() > MOST) {
            let old = self.path.with_extension("1.log");
            let _ = fs::rename(&self.path, &old);
            match File::options().create(true).append(true).open(&self.path) {
                Ok(file) => self.file = file,
                Err(_) => return,
            }
        }
        let _ = self.file.write_all(format!("{} {line}\n", stamp()).as_bytes());
    }
}

// local time to the millisecond, the process and the thread
fn stamp() -> String {
    // SAFETY: no arguments.
    let (t, process, thread) = unsafe { (GetLocalTime(), GetCurrentProcessId(), GetCurrentThreadId()) };
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}.{:03} [{process}:{thread}]",
        t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond, t.wMilliseconds
    )
}

static LOG: Mutex<Option<Log>> = Mutex::new(None);

/// Where the user's programs write theirs.
pub fn folder() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("LOCALAPPDATA").filter(|l| !l.is_empty())?).join("Youmo").join("logs"))
}

/// This process's log from here on, `<name>.log` in `dir`, where it can be written: a sandboxed program cannot. `whole`:
/// the process is ours, and a crash of any of it is written down too; a DLL in another's writes only its own panics.
pub fn begin_in(dir: &Path, name: &str, whole: bool) {
    if !ON {
        return;
    }
    let _ = fs::create_dir_all(dir);
    let Some(log) = Log::open(dir.join(format!("{name}.log"))) else { return };
    *LOG.lock().unwrap_or_else(|e| e.into_inner()) = Some(log);
    let earlier = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic| {
        let at = panic.location().map(ToString::to_string).unwrap_or_default();
        note(|| format!("PANIC at {at}\n{}", stack()));
        earlier(panic);
    }));
    if whole {
        // SAFETY: a function that lives as long as the process.
        unsafe { SetUnhandledExceptionFilter(Some(crashed)) };
    }
}

pub fn begin(name: &str, whole: bool) {
    if let Some(dir) = folder().filter(|_| ON) {
        begin_in(&dir, name, whole);
    }
}

/// A line in this process's log, where it has one.
pub fn note(line: impl FnOnce() -> String) {
    if !ON {
        return;
    }
    if let Some(log) = LOG.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
        log.line(&line());
    }
}

/// Whether this process has a log.
pub fn on() -> bool {
    ON && LOG.lock().is_ok_and(|l| l.is_some())
}

unsafe extern "system" fn crashed(pointers: *const EXCEPTION_POINTERS) -> i32 {
    // SAFETY: the system's, for the length of the call.
    let (code, address) = unsafe {
        let record = pointers.as_ref().and_then(|p| p.ExceptionRecord.as_ref());
        record.map_or((0, 0), |r| (r.ExceptionCode.0 as u32, r.ExceptionAddress as usize))
    };
    note(|| format!("CRASH {code:08x} at {}\n{}", place(address), stack()));
    EXCEPTION_CONTINUE_SEARCH
}

/// Where this thread is, a frame a line, each as its file and the offset in it: a build's symbols tell the rest.
pub fn stack() -> String {
    let mut frames = [std::ptr::null_mut(); FRAMES];
    // SAFETY: room for as many frames as asked.
    let got = unsafe { RtlCaptureStackBackTrace(1, &mut frames, None) } as usize;
    frames[..got].iter().map(|f| format!("  {}", place(*f as usize))).collect::<Vec<_>>().join("\n")
}

fn place(address: usize) -> String {
    let mut module = HMODULE::default();
    let how = GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT;
    // SAFETY: an address only looked up, and an out parameter.
    if unsafe { GetModuleHandleExW(how, PCWSTR(address as *const u16), &mut module) }.is_err() {
        return format!("{address:#x}");
    }
    let mut name = [0_u16; MAX_PATH as usize];
    // SAFETY: a buffer with its length.
    let length = unsafe { GetModuleFileNameW(Some(module), &mut name) } as usize;
    let path = String::from_utf16_lossy(&name[..length]);
    // the file's name alone: a path can have the user's name in it
    let file = path.rsplit('\\').next().unwrap_or_default();
    format!("{file}+{:#x}", address - module.0 as usize)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_log_moves_aside_and_starts_anew() {
        let dir = std::env::temp_dir().join(format!("youmo-diag-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let mut log = Log::open(dir.join("t.log")).unwrap();
        let line = "x".repeat(1 << 20);
        (0..5).for_each(|_| log.line(&line));
        let (now, before) =
            (dir.join("t.log").metadata().unwrap().len(), dir.join("t.1.log").metadata().unwrap().len());
        assert!(now <= MOST + (2 << 20) && before > MOST, "{now} {before}");
        assert!(fs::read_to_string(dir.join("t.log")).unwrap().starts_with("20"), "a time first");
        drop(log);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn a_place_is_a_file_and_an_offset() {
        let here = place(a_place_is_a_file_and_an_offset as fn() as usize);
        assert!(here.contains(".exe+0x") || here.contains(".dll+0x"), "{here}");
        assert!(stack().lines().count() > 1);
    }
}
