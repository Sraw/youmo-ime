//! A program of ours ends when this process does, however this one ends.

use std::os::windows::io::AsRawHandle;
use std::process::Child;
use std::sync::OnceLock;
use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation, SetInformationJobObject,
};
use windows::core::Result;
use youmo_win_common::diag;

struct Job(HANDLE);
// SAFETY: a kernel object's handle, for any thread, and never closed: Windows closes it with this process.
unsafe impl Send for Job {}
// SAFETY: the same.
unsafe impl Sync for Job {}

/// What records sees to its own end where it can; this is for where it hangs.
pub fn ends_with_us(child: &Child) {
    static JOB: OnceLock<Result<Job>> = OnceLock::new();
    let put = match JOB.get_or_init(made) {
        // SAFETY: both handles are open.
        Ok(job) => unsafe { AssignProcessToJobObject(job.0, HANDLE(child.as_raw_handle())) },
        Err(e) => Err(e.clone()),
    };
    if let Err(e) = put {
        diag::note(|| format!("the process that listens is in no job: {e}"));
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
    use std::time::{Duration, Instant};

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

    fn lives(id: u32) -> bool {
        use windows::Win32::Foundation::{CloseHandle, WAIT_TIMEOUT};
        use windows::Win32::System::Threading::{OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject};
        // SAFETY: a process's number; its handle is closed again.
        unsafe {
            let Ok(process) = OpenProcess(PROCESS_SYNCHRONIZE, false, id) else { return false };
            let still = WaitForSingleObject(process, 0) == WAIT_TIMEOUT;
            let _ = CloseHandle(process);
            still
        }
    }
}
