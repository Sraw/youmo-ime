//! A program of ours ends when this process does, however this one ends.

use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::AsRawHandle;
use std::process::Child;
use std::sync::OnceLock;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
use windows::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation, SetInformationJobObject,
};
use windows::Win32::System::Threading::{
    BELOW_NORMAL_PRIORITY_CLASS, CREATE_NO_WINDOW, CreateProcessW, PROCESS_INFORMATION, STARTUPINFOW, TerminateProcess,
    WaitForSingleObject,
};
use windows::core::{PCWSTR, PWSTR, Result};
use youmo_desk::voice::Listener;
use youmo_win_common::diag;

struct Job(HANDLE);
// SAFETY: a kernel object's handle, for any thread, and never closed: Windows closes it with this process.
unsafe impl Send for Job {}
// SAFETY: the same.
unsafe impl Sync for Job {}

/// What records sees to its own end where it can; this is for where it hangs.
pub fn ends_with_us(child: &Child) {
    put(HANDLE(child.as_raw_handle()));
}

fn put(process: HANDLE) {
    static JOB: OnceLock<Result<Job>> = OnceLock::new();
    let put = match JOB.get_or_init(made) {
        // SAFETY: both handles are open.
        Ok(job) => unsafe { AssignProcessToJobObject(job.0, process) },
        Err(e) => Err(e.clone()),
    };
    if let Err(e) = put {
        diag::note(|| format!("the process that listens is in no job: {e}"));
    }
}

/// `youmo_desk::voice::run_once`. Not by the standard library, which has a process's starts wait for each other: Windows
/// may look this program through for seconds, and the settings are started on the thread the keys go through.
pub fn run_once(listener: &Listener, most: Duration) {
    let name: Vec<u16> = listener.program.as_os_str().encode_wide().chain([0]).collect();
    let mut line: Vec<u16> = "\"".encode_utf16().chain(listener.program.as_os_str().encode_wide()).collect();
    line.extend("\"\0".encode_utf16());
    let start = STARTUPINFOW { cb: size_of::<STARTUPINFOW>() as u32, ..Default::default() };
    let mut made = PROCESS_INFORMATION::default();
    // no window, and behind what the user does
    let how = CREATE_NO_WINDOW | BELOW_NORMAL_PRIORITY_CLASS;
    let began = Instant::now();
    // SAFETY: both strings end in a 0 and outlive the call, nothing is inherited, and the handles are this function's.
    unsafe {
        let (name, line) = (PCWSTR(name.as_ptr()), PWSTR(line.as_mut_ptr()));
        if let Err(e) = CreateProcessW(name, Some(line), None, None, false, how, None, None, &start, &mut made) {
            let took = began.elapsed().as_millis();
            return diag::note(|| format!("the program that listens did not run ahead: {e}, after {took} ms"));
        }
        let started = began.elapsed().as_millis();
        put(made.hProcess);
        let ended = WaitForSingleObject(made.hProcess, most.as_millis() as u32) == WAIT_OBJECT_0;
        if !ended {
            let _ = TerminateProcess(made.hProcess, 1);
        }
        let (took, how) = (began.elapsed().as_millis(), if ended { "gone by itself" } else { "hung and ended" });
        diag::note(|| format!("the program that listens ran ahead: started in {started} ms, {how} after {took} ms"));
        let _ = CloseHandle(made.hThread);
        let _ = CloseHandle(made.hProcess);
    }
}

fn made() -> Result<Job> {
    let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
    limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
    // SAFETY: a job of no name, and its limits with their size.
    unsafe {
        let job = CreateJobObjectW(None, None)?;
        let (at, size) = (std::ptr::from_ref(&limits).cast(), size_of_val(&limits) as u32);
        SetInformationJobObject(job, JobObjectExtendedLimitInformation, at, size)?;
        Ok(Job(job))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::{Command, Stdio};

    // the test program again, as the engine: it starts a ping, says its number and is killed
    const ENGINE: &str = "YOUMO_JOB_TEST_ENGINE";

    #[test]
    fn a_child_ends_with_an_engine_that_was_killed() {
        if std::env::var_os(ENGINE).is_some() {
            let mut ping = Command::new(r"C:\Windows\System32\ping.exe");
            let mut child = ping.args(["-n", "60", "127.0.0.1"]).stdout(Stdio::null()).spawn().unwrap();
            ends_with_us(&child);
            std::fs::write(std::env::var_os(ENGINE).unwrap(), child.id().to_string()).unwrap();
            child.wait().unwrap();
            return;
        }
        let file = std::env::temp_dir().join(format!("youmo-job-{}", std::process::id()));
        let mut engine = Command::new(std::env::current_exe().unwrap())
            .args(["a_child_ends_with_an_engine_that_was_killed", "--test-threads=1"])
            .env(ENGINE, &file)
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        let until = Instant::now() + Duration::from_secs(20);
        let id = loop {
            match std::fs::read_to_string(&file).ok().and_then(|s| s.parse::<u32>().ok()) {
                Some(id) => break id,
                None => assert!(Instant::now() < until, "it started none"),
            }
            std::thread::sleep(Duration::from_millis(50));
        };
        assert!(lives(id), "till its engine is gone");
        engine.kill().unwrap();
        engine.wait().unwrap();
        while lives(id) {
            assert!(Instant::now() < until, "it lives on");
            std::thread::sleep(Duration::from_millis(50));
        }
        let _ = std::fs::remove_file(file);
    }

    #[test]
    fn run_once_one_that_ends_is_not_waited_for_longer_and_one_that_hangs_is_ended() {
        let took = |program: &str, most: u64| {
            let listener = Listener::new(program.into(), Vec::new(), std::sync::mpsc::channel().0);
            let began = Instant::now();
            run_once(&listener, Duration::from_millis(most));
            began.elapsed()
        };
        // tells how it is used
        assert!(took(r"C:\Windows\System32\ping.exe", 60_000) < Duration::from_secs(30));
        // waits for a line at a console nobody sees
        let hung = took(r"C:\Windows\System32\cmd.exe", 1_000);
        assert!((Duration::from_millis(900)..Duration::from_secs(30)).contains(&hung), "{hung:?}");
    }

    fn lives(id: u32) -> bool {
        use windows::Win32::Foundation::WAIT_TIMEOUT;
        use windows::Win32::System::Threading::{OpenProcess, PROCESS_SYNCHRONIZE};
        // SAFETY: a process's number; its handle is closed again.
        unsafe {
            let Ok(process) = OpenProcess(PROCESS_SYNCHRONIZE, false, id) else { return false };
            let still = WaitForSingleObject(process, 0) == WAIT_TIMEOUT;
            let _ = CloseHandle(process);
            still
        }
    }
}
