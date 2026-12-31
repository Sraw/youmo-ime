//! The scheduled task a user's engine is started by: at logon, and by the text service where there is none. A process
//! started by a program itself would take after it, its sandbox or its rights. The installer has programs run as the user
//! the same way.

use crate::installed::STARTER;
use crate::who;
use std::os::windows::io::OwnedHandle;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{
    E_ACCESSDENIED, E_FAIL, ERROR_ALREADY_EXISTS, ERROR_DIR_NOT_EMPTY, ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND,
    SCHED_E_TASK_NOT_RUNNING, SCHED_S_TASK_HAS_NOT_RUN, SCHED_S_TASK_QUEUED, SCHED_S_TASK_RUNNING,
};
use windows::Win32::Security::OWNER_SECURITY_INFORMATION;
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
};
use windows::Win32::System::TaskScheduler::{
    IRegisteredTask, IRunningTask, ITaskFolder, ITaskService, TASK_CREATE, TASK_CREATE_OR_UPDATE, TASK_ENUM_HIDDEN,
    TASK_LOGON_INTERACTIVE_TOKEN, TaskScheduler,
};
use windows::Win32::System::Variant::VARIANT;
use windows::core::{BSTR, HRESULT, Result};

/// What the settings program run to take the user's own part away ends with where all of it went: a code the scheduler
/// itself never has for a task, as its 0 may be of a run that has not begun.
pub const LEFT: i32 = 77;

const FOLDER: &str = "Youmo";
const ENGINE: &str = "Engine-";
// what the starter is told
const ENGINE_WORD: &str = "engine";

const STARTS: Duration = Duration::from_secs(10);
// how long after a run's end its code may still be on its way into the record
const RECORDED: Duration = Duration::from_millis(500);
// a task's last result before it has run, and while it does
const NOT_RUN: i32 = SCHED_S_TASK_HAS_NOT_RUN.0;
const RUNS: i32 = SCHED_S_TASK_RUNNING.0;
const QUEUED: i32 = SCHED_S_TASK_QUEUED.0;
// ERROR_REQUEST_REFUSED: what each minute's trigger leaves while the engine already runs (IgnoreNew), not a failure
const IGNORED: i32 = 0x8007_10e0_u32 as i32;

/// `work` on a thread that has COM: the caller's may have it another way.
fn with<T: Send>(work: impl FnOnce(&ITaskService) -> Result<T> + Send) -> Result<T> {
    std::thread::scope(|s| {
        let done = s.spawn(|| {
            // SAFETY: COM is this thread's own, and every object of it is gone before it ends.
            unsafe {
                CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
                let begin = || -> Result<ITaskService> {
                    let none = VARIANT::default();
                    let service: ITaskService = CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER)?;
                    service.Connect(&none, &none, &none, &none)?;
                    Ok(service)
                };
                let done = begin().and_then(|service| work(&service));
                CoUninitialize();
                done
            }
        });
        done.join().unwrap_or_else(|_| Err(E_FAIL.into()))
    })
}

fn root(service: &ITaskService) -> Result<ITaskFolder> {
    // SAFETY: a plain call.
    unsafe { service.GetFolder(&BSTR::from("\\")) }
}

fn task(service: &ITaskService, name: &str) -> Result<IRegisteredTask> {
    // SAFETY: a plain call.
    unsafe { root(service)?.GetTask(&BSTR::from(name)) }
}

fn text(text: &BSTR) -> String {
    String::from_utf16_lossy(text)
}

// Whether `user` or the installer put it there: any user may put a task of any name into the folder, for one who first
// signs in after the installation too, and it would run as its maker.
fn theirs(task: &IRegisteredTask, user: &str) -> bool {
    // SAFETY: a plain COM call.
    let sddl = unsafe { task.GetSecurityDescriptor(OWNER_SECURITY_INFORMATION.0 as i32) };
    let owner = sddl.ok().and_then(|s| who::owner_of(&text(&s)));
    owner.is_some_and(|o| admins(&o) || o == user)
}

// `user`'s, and no other's of that name
fn own(service: &ITaskService, name: &str, user: &str) -> Result<IRegisteredTask> {
    let task = task(service, name)?;
    if theirs(&task, user) { Ok(task) } else { Err(E_ACCESSDENIED.into()) }
}

/// Starts the engine of `user`, a SID.
pub fn start(user: &str) -> Result<()> {
    start_of(&who::engine_task(user), user)
}

fn start_of(name: &str, user: &str) -> Result<()> {
    // SAFETY: plain COM calls.
    with(|service| unsafe { own(service, name, user)?.Run(&VARIANT::default()).map(|_| ()) })
}

/// The program `user`'s task runs, a build's starter or an older build's engine, and whether as the user signs in: false
/// for a user who has not taken the input method yet. None where there is no task of that user's.
pub fn starter_of(user: &str) -> Option<(PathBuf, bool)> {
    engine_in(&who::engine_task(user), user)
}

fn engine_in(name: &str, user: &str) -> Option<(PathBuf, bool)> {
    // SAFETY: plain COM calls.
    let xml = with(|service| unsafe { Ok(text(&own(service, name, user)?.Xml()?)) }).ok()?;
    let (_, from) = xml.split_once("<Command>")?;
    Some((unescaped(from.split_once("</Command>")?.0).into(), xml.contains("<LogonTrigger>")))
}

/// The user's own: makes or changes `user`'s task to run `starter`, which an installer's task keeps its rights through.
/// Another user's of the name goes first, or it is not made: its maker would keep the rights to it.
pub fn make(user: &str, starter: &Path) -> Result<()> {
    make_way(&who::engine_task(user), user)?;
    put(&who::engine_task(user), &described(user, starter, None, true), None)
}

// Another user's task of the name of `user`'s goes; the user's own or the installer's stays.
fn make_way(name: &str, user: &str) -> Result<()> {
    // SAFETY: plain COM calls.
    with(|service| unsafe {
        match there(task(service, name))? {
            Some(task) if !theirs(&task, user) => root(service)?.DeleteTask(&BSTR::from(name), 0),
            _ => Ok(()),
        }
    })
}

/// The installer's: `user`'s task made anew, whatever there was, as any user may have put one of that name there first.
/// Only the system, administrators and that user may change it. `at_logon`: false for a user who has not taken the
/// input method yet, whose engine then starts only where a program asks for it.
pub fn make_fresh(user: &str, starter: &Path, at_logon: bool) -> Result<()> {
    put(&who::engine_task(user), &described(user, starter, None, at_logon), Some(user))
}

/// A local or Entra ID user's SID, as a task's name may give it: never a service's or a group's, though anyone could name
/// a task so.
pub fn ordinary(user: &str) -> bool {
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit() || b == b'-');
    ["S-1-5-21-", "S-1-12-1-"].iter().any(|p| user.strip_prefix(p).is_some_and(digits)) && who::is_user(user)
}

// `fresh`: the user it is for, for a descriptor of its own, whatever was there deleted first; None: the caller's own,
// changed where it is there, which keeps the descriptor it has.
fn put(name: &str, xml: &str, fresh: Option<&str>) -> Result<()> {
    // SAFETY: plain COM calls.
    with(|service| unsafe {
        let (name, xml, none) = (BSTR::from(name), BSTR::from(xml), VARIANT::default());
        let how = TASK_LOGON_INTERACTIVE_TOKEN;
        let root = root(service)?;
        let Some(user) = fresh else {
            return root.RegisterTask(&name, &xml, TASK_CREATE_OR_UPDATE.0, &none, &none, how, &none).map(|_| ());
        };
        let sddl = VARIANT::from(BSTR::from(format!("O:BAD:P(A;;FA;;;SY)(A;;FA;;;BA)(A;;FRFWFX;;;{user})")));
        // another may put one of the name back between the two: deleted again
        let mut tries = 0;
        loop {
            there(root.DeleteTask(&name, 0))?;
            match root.RegisterTask(&name, &xml, TASK_CREATE.0, &none, &none, how, &sddl) {
                Err(e) if e.code() == ERROR_ALREADY_EXISTS.to_hresult() && tries < 5 => tries += 1,
                made => return made.map(|_| ()),
            }
        }
    })
}

// What a run whose process could not be opened ended with, by the task's record: `refreshed`, what the run answered with.
// The record reads 0 while the task is queued and again just before the exit code is written, so a 0 in it tells nothing.
fn recorded(refreshed: Option<HRESULT>, last: Option<i32>) -> Option<i32> {
    let ended = refreshed == Some(SCHED_E_TASK_NOT_RUNNING);
    last.filter(|last| ended && ![0, NOT_RUN, RUNS, QUEUED].contains(last))
}

/// Runs `program` with `words` as `user`, where that is logged on, with the user's ordinary rights. `wait`: how long for its
/// end, whose exit code is given; None: only for its start. Not knowing in time is an error, never an exit code.
/// A 0 is known only of a process this one may open, which another user's may refuse: what is waited for across users says
/// that it went well by another code.
/// `started`: told the process's number, where it is known.
pub fn run_once(
    user: &str,
    program: &Path,
    words: &str,
    wait: Option<Duration>,
    started: impl Fn(u32) + Send + Sync,
) -> Result<Option<i32>> {
    run_opened(user, program, words, wait, started, number, |pid| who::process(pid).ok())
}

fn number(running: &IRunningTask) -> Option<u32> {
    // SAFETY: a plain COM call.
    unsafe { running.EnginePID() }.ok().filter(|pid| *pid != 0)
}

fn run_opened(
    user: &str,
    program: &Path,
    words: &str,
    wait: Option<Duration>,
    started: impl Fn(u32) + Send + Sync,
    number: impl Fn(&IRunningTask) -> Option<u32> + Send + Sync,
    open: impl Fn(u32) -> Option<OwnedHandle> + Send + Sync,
) -> Result<Option<i32>> {
    let name = format!(r"\{FOLDER}\Once-{user}");
    put(&name, &described(user, program, Some(words), false), Some(user))?;
    // SAFETY: plain COM calls.
    let ran = with(|service| unsafe {
        let task = task(service, &name)?;
        let before = who::now();
        let (never, mut over) = (task.LastRunTime()?, None);
        let running = task.Run(&VARIANT::default())?;
        let until = Instant::now() + wait.unwrap_or(STARTS);
        let mut process = None;
        loop {
            let refreshed = running.Refresh().err().map(|e| e.code());
            if process.is_none()
                && refreshed.is_none()
                && let Some(pid) = number(&running)
            {
                started(pid);
                if wait.is_none() {
                    return Ok(None);
                }
                // one that began before is another, which has the number of a run already over
                process = open(pid).filter(|p| who::created(p).is_ok_and(|at| at >= before));
            }
            if let Some(process) = &process {
                if let Some(code) = who::exit_code(process)? {
                    return Ok(Some(code));
                }
            } else if let Some(code) = recorded(refreshed, task.LastTaskResult().ok()) {
                return if wait.is_some() { Ok(Some(code)) } else { Err(E_FAIL.into()) };
            } else if wait.is_none() && refreshed == Some(SCHED_E_TASK_NOT_RUNNING) && task.LastRunTime()? != never {
                // it began and is over, too soon to be seen; the code of one that failed is there within this
                if over.get_or_insert_with(Instant::now).elapsed() > RECORDED {
                    return Ok(None);
                }
            }
            if Instant::now() > until {
                return Err(E_FAIL.into());
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    });
    // what runs goes on
    // SAFETY: as above.
    let _ = with(|service| unsafe { root(service)?.DeleteTask(&BSTR::from(&name), 0) });
    ran
}

/// The users that have one, by the tasks' names.
pub fn users() -> Result<Vec<String>> {
    Ok(all()?.iter().filter_map(|n| n.strip_prefix(ENGINE)).filter(|u| ordinary(u)).map(str::to_owned).collect())
}

// the names of all tasks in the folder, whoever put them there
fn all() -> Result<Vec<String>> {
    all_in(FOLDER)
}

fn all_in(folder: &str) -> Result<Vec<String>> {
    // SAFETY: plain COM calls.
    with(|service| unsafe {
        let Some(folder) = there(service.GetFolder(&BSTR::from(format!("\\{folder}"))))? else { return Ok(Vec::new()) };
        let all = folder.GetTasks(TASK_ENUM_HIDDEN.0)?;
        let name = |n: i32| all.get_Item(&VARIANT::from(n)).and_then(|t| t.Name()).map(|n| text(&n));
        (1..=all.Count()?).map(name).collect()
    })
}

// the folders in `folder`, each as `folder\name`
fn folders_in(folder: &str) -> Result<Vec<String>> {
    // SAFETY: plain COM calls.
    with(|service| unsafe {
        let Some(it) = there(service.GetFolder(&BSTR::from(format!("\\{folder}"))))? else { return Ok(Vec::new()) };
        let all = it.GetFolders(0)?;
        let name =
            |n: i32| all.get_Item(&VARIANT::from(n)).and_then(|f| f.Name()).map(|n| format!(r"{folder}\{}", text(&n)));
        (1..=all.Count()?).map(name).collect()
    })
}

/// For a test build's report: each task in the folder, its state, its last result, what it starts and whether at logon.
pub fn report() -> String {
    // SAFETY: plain COM calls.
    let read = with(|service| unsafe {
        let Some(folder) = there(service.GetFolder(&BSTR::from(format!("\\{FOLDER}"))))? else {
            return Ok("no folder".to_owned());
        };
        let all = folder.GetTasks(TASK_ENUM_HIDDEN.0)?;
        let mut out = Vec::new();
        for n in 1..=all.Count()? {
            let t = all.get_Item(&VARIANT::from(n))?;
            let xml = t.Xml().map(|x| text(&x)).unwrap_or_default();
            let of = |tag: &str| {
                let (_, from) = xml.split_once(&format!("<{tag}>"))?;
                Some(unescaped(from.split_once(&format!("</{tag}>"))?.0))
            };
            let last = t.LastTaskResult().unwrap_or(-1);
            out.push(format!(
                "{} state {} last {:#x}{} enabled {} logon {} command {} {}",
                text(&t.Name()?),
                t.State().map_or(-1, |s| s.0),
                last,
                if last == IGNORED { " (a minute's start, not taken while it runs)" } else { "" },
                t.Enabled().is_ok_and(|e| e.0 != 0),
                xml.contains("<LogonTrigger>"),
                of("Command").unwrap_or_default(),
                of("Arguments").unwrap_or_default(),
            ));
        }
        Ok(out.join("\n"))
    });
    read.unwrap_or_else(|e| format!("the scheduler does not answer: {e}"))
}

/// Where the tasks are, made before any user puts one there, whose folder it would be then. One a user made first goes
/// with all in it: its maker may take away and put back any task in it, the ones made here too.
pub fn make_folder() -> Result<()> {
    // an administrator's own SID too, where policy makes the maker the owner
    make_folder_in(FOLDER, who::Token::own().and_then(|t| t.user()).ok().as_deref())
}

fn make_folder_in(folder: &str, me: Option<&str>) -> Result<()> {
    let owner = || {
        // SAFETY: plain COM calls.
        with(|service| unsafe {
            match there(service.GetFolder(&BSTR::from(format!(r"\{folder}"))))? {
                Some(f) => {
                    let sddl = f.GetSecurityDescriptor(OWNER_SECURITY_INFORMATION.0 as i32)?;
                    // one that cannot be read is nobody's here
                    Ok(Some(who::owner_of(&text(&sddl)).unwrap_or_default()))
                }
                None => Ok(None),
            }
        })
    };
    let ours = |o: &str| admins(o) || me == Some(o);
    if owner()?.is_some_and(|o| !ours(&o)) {
        let _ = remove_in(folder);
    }
    match owner()? {
        Some(o) if ours(&o) => Ok(()),
        Some(_) => Err(TAKEN.into()),
        // SAFETY: plain COM calls.
        None => {
            with(|service| unsafe { root(service)?.CreateFolder(&BSTR::from(folder), &VARIANT::default()).map(|_| ()) })
        }
    }
}

/// What [make_folder] fails with where a user's folder is there and will not go.
pub const TAKEN: HRESULT = ERROR_DIR_NOT_EMPTY.to_hresult();

fn admins(owner: &str) -> bool {
    matches!(owner, "S-1-5-32-544" | "S-1-5-18")
}

/// Every task in the folder, whoever put it there, then the folder: what will not go is left, and the rest goes still.
pub fn remove_all() -> Result<()> {
    remove_in(FOLDER)
}

fn remove_in(folder: &str) -> Result<()> {
    // a folder in it would keep it there
    for inner in folders_in(folder).unwrap_or_default() {
        let _ = remove_in(&inner);
    }
    let names = all_in(folder)?;
    // SAFETY: plain COM calls.
    with(|service| unsafe {
        let root = root(service)?;
        for name in &names {
            let _ = root.DeleteTask(&BSTR::from(format!(r"\{folder}\{name}")), 0);
        }
        let _ = root.DeleteFolder(&BSTR::from(folder), 0);
        Ok(())
    })
}

// None: what was asked for is not there
fn there<T>(found: Result<T>) -> Result<Option<T>> {
    match found {
        Err(e) if [ERROR_FILE_NOT_FOUND.to_hresult(), ERROR_PATH_NOT_FOUND.to_hresult()].contains(&e.code()) => {
            Ok(None)
        }
        found => found.map(Some),
    }
}

fn escaped(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

fn unescaped(text: &str) -> String {
    text.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&")
}

// `words`: for a program run once. The engine's has its triggers: each minute too, which does nothing while it runs. Where
// it ended and only programs that may not start it are typed in, as a sandboxed one, nothing else would
// bring it back. Not at a task's default priority, which is below the programs'.
fn described(user: &str, program: &Path, words: Option<&str>, at_logon: bool) -> String {
    // an engine that runs itself, as a build before the starter has it, takes no word
    let word = words.or(program.ends_with(STARTER).then_some(ENGINE_WORD));
    let word = word.map(|w| format!("<Arguments>{}</Arguments>", escaped(w))).unwrap_or_default();
    let (user, program) = (escaped(user), escaped(&program.to_string_lossy()));
    let triggers = if words.is_some() || !at_logon {
        String::new()
    } else {
        format!(
            "<LogonTrigger><UserId>{user}</UserId></LogonTrigger>
    <TimeTrigger>
      <Repetition><Interval>PT1M</Interval></Repetition><StartBoundary>2026-01-01T00:00:00</StartBoundary>
    </TimeTrigger>"
        )
    };
    format!(
        r#"<?xml version="1.0"?>
<Task version="1.4" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo><Description>幽默输入法（Youmo IME）</Description></RegistrationInfo>
  <Triggers>{triggers}</Triggers>
  <Principals>
    <Principal id="User">
      <UserId>{user}</UserId><LogonType>InteractiveToken</LogonType><RunLevel>LeastPrivilege</RunLevel>
    </Principal>
  </Principals>
  <Settings>
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <IdleSettings><StopOnIdleEnd>false</StopOnIdleEnd><RestartOnIdle>false</RestartOnIdle></IdleSettings>
    <ExecutionTimeLimit>PT0S</ExecutionTimeLimit>
    <Priority>4</Priority>
  </Settings>
  <Actions Context="User"><Exec><Command>{program}</Command>{word}</Exec></Actions>
</Task>"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::Ordering;
    use windows::Win32::Foundation::{CloseHandle, ERROR_SUCCESS, GetLastError, HANDLE, LUID};
    use windows::Win32::Security::{
        AdjustTokenPrivileges, LUID_AND_ATTRIBUTES, LookupPrivilegeValueW, SE_PRIVILEGE_ENABLED, SE_RESTORE_NAME,
        TOKEN_ADJUST_PRIVILEGES, TOKEN_PRIVILEGES, TOKEN_QUERY,
    };
    use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

    // the tests in the real folder, which making it may empty
    static REAL: std::sync::Mutex<()> = std::sync::Mutex::new(());

    // Whether this may do what only the installer does: give a task an owner of its choice, for which even an
    // administrator's process first has to put the privilege on. Said where it may not, and no answer at all in CI.
    fn installs() -> bool {
        // SAFETY: a token of this process, closed below, and a structure of one privilege.
        let on = unsafe {
            let mut token = HANDLE::default();
            OpenProcessToken(GetCurrentProcess(), TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY, &mut token).unwrap();
            let mut luid = LUID::default();
            LookupPrivilegeValueW(None, SE_RESTORE_NAME, &mut luid).unwrap();
            let one = LUID_AND_ATTRIBUTES { Luid: luid, Attributes: SE_PRIVILEGE_ENABLED };
            let all = TOKEN_PRIVILEGES { PrivilegeCount: 1, Privileges: [one] };
            // it succeeds too where the token has no such privilege, and tells so in the last error alone
            let set = AdjustTokenPrivileges(token, false, Some(&all), 0, None, None).map(|()| GetLastError());
            let _ = CloseHandle(token);
            set.unwrap() == ERROR_SUCCESS
        };
        assert!(on || std::env::var_os("CI").is_none(), "CI's user is an administrator");
        if !on {
            println!("the installer's part not run: this is no administrator's process");
        }
        on
    }

    // A task of a name of its own, in the real folder: none is there from a run that failed, nor after this one.
    struct Test(String);

    impl Test {
        fn named(name: &str, user: &str) -> Test {
            let test = Test(format!("{}-{name}", who::engine_task(user)));
            test.gone();
            test
        }

        fn gone(&self) {
            // SAFETY: plain COM calls.
            let _ = with(|service| unsafe { root(service)?.DeleteTask(&BSTR::from(self.0.as_str()), 0) });
        }
    }

    impl Drop for Test {
        fn drop(&mut self) {
            self.gone();
        }
    }

    #[test]
    fn a_starter_is_told_what_to_start_and_an_engine_that_runs_itself_nothing() {
        let of = |program: &str, words| described("S-1-5-21-1", Path::new(program), words, true);
        let starter = of(r"C:\Program Files\Youmo\1\youmo-start.exe", None);
        assert!(starter.contains("youmo-start.exe</Command><Arguments>engine</Arguments></Exec>"), "{starter}");
        let engine = of(r"C:\Program Files\Youmo\1\youmo-engine.exe", None);
        assert!(engine.contains("youmo-engine.exe</Command></Exec>"), "{engine}");
        let once = of(r"C:\Program Files\Youmo\1\youmo-start.exe", Some("settings leave"));
        assert!(once.contains("<Arguments>settings leave</Arguments>") && !once.contains("Trigger>"), "{once}");
    }

    #[test]
    fn a_users_task_is_made_read_made_anew_and_taken_away() {
        let _one = REAL.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let user = who::Token::own().unwrap().user().unwrap();
        // not the user's own engine's
        let test = Test::named("test", &user);
        let of = || engine_in(&test.0, &user);
        assert_eq!(of(), None);
        for engine in [r"C:\Program Files\R&D <1>\youmo-engine.exe", r"C:\Program Files\Youmo\2\youmo-engine.exe"] {
            put(&test.0, &described(&user, Path::new(engine), None, true), None).unwrap();
            assert_eq!(of(), Some((engine.into(), true)));
        }
        let name = test.0.rsplit_once('\\').unwrap().1;
        assert!(all().unwrap().iter().any(|n| n == name));
        assert!(!users().unwrap().iter().any(|u| u.ends_with("-test")), "no user's SID");
        // the installer's, over one that was there: kept by the user's own change after it
        if installs() {
            let engine = Path::new(r"C:\Program Files\Youmo\3\youmo-engine.exe");
            put(&test.0, &described(&user, engine, None, false), Some(&user)).unwrap();
            assert_eq!(of(), Some((engine.into(), false)));
            put(&test.0, &described(&user, engine, None, true), None).unwrap();
            assert_eq!(of(), Some((engine.into(), true)));
        }
        test.gone();
        assert_eq!(of(), None);
    }

    #[test]
    fn a_task_another_user_put_there_is_neither_read_nor_run_and_makes_way() {
        let _one = REAL.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if !installs() {
            return;
        }
        let user = who::Token::own().unwrap().user().unwrap();
        let engine = Path::new(r"C:\Program Files\Youmo\3\youmo-engine.exe");
        // no task is there yet for one who first signs in after the installation
        let test = Test::named("planted", &user);
        put(&test.0, &described(&user, engine, None, true), None).unwrap();
        let owned = |by: &str| {
            let sddl = format!("O:{by}D:(A;;FA;;;{user})(A;;FA;;;BA)(A;;FA;;;SY)");
            // SAFETY: plain COM calls.
            with(|s| unsafe { task(s, &test.0)?.SetSecurityDescriptor(&BSTR::from(sddl), 0) }).unwrap();
        };
        for (by, whose) in
            [("BA", true), ("SY", true), (user.as_str(), true), ("BG", false), ("S-1-5-21-1-2-3-1002", false)]
        {
            owned(by);
            assert_eq!(engine_in(&test.0, &user).is_some(), whose, "{by}");
        }
        assert!(start_of(&test.0, &user).is_err_and(|e| e.code() == E_ACCESSDENIED));
        make_way(&test.0, &user).unwrap();
        let there = || all_in(FOLDER).unwrap().iter().any(|t| test.0.ends_with(t.as_str()));
        assert!(!there());
        put(&test.0, &described(&user, engine, None, true), None).unwrap();
        make_way(&test.0, &user).unwrap();
        assert!(there());
    }

    #[test]
    fn only_a_users_sid_is_one_a_task_is_made_for() {
        let user = who::Token::own().unwrap().user().unwrap();
        assert!(ordinary(&user), "{user}");
        for not in
            ["S-1-5-18", "S-1-5-19", "S-1-5-20", "S-1-5-32-544", "S-1-1-0", "", "S-1-5-21-", &format!("{user}-x")]
        {
            assert!(!ordinary(not), "{not}");
        }
        // the domain's Users group: a SID of the same kind, but no user's
        let group = format!("{}-513", user.rsplit_once('-').unwrap().0);
        assert!(!ordinary(&group), "{group}");
    }

    #[test]
    fn every_task_in_the_folder_goes_with_it_whoever_made_it() {
        let user = who::Token::own().unwrap().user().unwrap();
        let folder = format!("Youmo-test-{}", std::process::id());
        let cmd = Path::new(r"C:\Windows\System32\cmd.exe");
        for name in ["Engine-x", "Once-y", "other"] {
            put(&format!(r"\{folder}\{name}"), &described(&user, cmd, None, false), None).unwrap();
        }
        assert_eq!(all_in(&folder).unwrap().len(), 3);
        remove_in(&folder).unwrap();
        assert_eq!(all_in(&folder).unwrap(), Vec::<String>::new());
        // SAFETY: a plain COM call.
        assert!(with(|s| unsafe { s.GetFolder(&BSTR::from(format!(r"\{folder}"))).map(|_| ()) }).is_err());
        remove_in(&folder).unwrap();
    }

    #[test]
    fn a_folder_a_user_made_first_is_made_anew() {
        if !installs() {
            return;
        }
        let user = who::Token::own().unwrap().user().unwrap();
        let folder = format!("Youmo-test-owner-{}", std::process::id());
        make_folder_in(&folder, None).unwrap();
        // as a standard user's would be: theirs, and they may do all in it
        let theirs = format!("O:{user}D:AI(A;;FA;;;{user})(A;CI;FA;;;BA)(A;CI;FA;;;SY)");
        // SAFETY: plain COM calls.
        with(|s| unsafe {
            s.GetFolder(&BSTR::from(format!(r"\{folder}")))?.SetSecurityDescriptor(&BSTR::from(theirs.as_str()), 0)
        })
        .unwrap();
        put(
            &format!(r"\{folder}\Engine-x"),
            &described(&user, Path::new(r"C:\Windows\System32\cmd.exe"), None, false),
            None,
        )
        .unwrap();
        // a folder in it, which would keep it there
        // SAFETY: plain COM calls.
        with(|s| unsafe {
            s.GetFolder(&BSTR::from(format!(r"\{folder}")))?
                .CreateFolder(&BSTR::from("in"), &VARIANT::default())
                .map(|_| ())
        })
        .unwrap();
        let cmd = described(&user, Path::new(r"C:\Windows\System32\cmd.exe"), None, false);
        put(&format!(r"\{folder}\in\t"), &cmd, None).unwrap();
        // the one installing's own, and the built-in Administrator's, whom the scheduler calls LA
        make_folder_in(&folder, Some(&user)).unwrap();
        assert_eq!(all_in(&folder).unwrap(), ["Engine-x"]);
        let short = theirs.replacen(&user, "LA", 1);
        // SAFETY: plain COM calls.
        with(|s| unsafe {
            s.GetFolder(&BSTR::from(format!(r"\{folder}")))?.SetSecurityDescriptor(&BSTR::from(short), 0)
        })
        .unwrap();
        make_folder_in(&folder, who::owner_of("O:LA").as_deref()).unwrap();
        assert_eq!(all_in(&folder).unwrap(), ["Engine-x"]);
        make_folder_in(&folder, None).unwrap();
        assert_eq!(all_in(&folder).unwrap(), Vec::<String>::new());
        assert_eq!(folders_in(&folder).unwrap(), Vec::<String>::new());
        // SAFETY: a plain COM call.
        let owner = with(|s| unsafe {
            let folder = s.GetFolder(&BSTR::from(format!(r"\{folder}")))?;
            Ok(String::from_utf16_lossy(&folder.GetSecurityDescriptor(OWNER_SECURITY_INFORMATION.0 as i32)?))
        });
        assert!(admins(&who::owner_of(&owner.unwrap()).unwrap()));
        remove_in(&folder).unwrap();
    }

    #[test]
    fn a_record_that_is_not_of_the_runs_end_is_no_exit_code() {
        let gone = Some(SCHED_E_TASK_NOT_RUNNING);
        // what the scheduler was seen to answer for `exit 7`, in this order
        for (refreshed, last) in
            [(None, NOT_RUN), (None, 0), (None, QUEUED), (None, RUNS), (None, 0), (gone, RUNS), (gone, 0)]
        {
            assert_eq!(recorded(refreshed, Some(last)), None, "{refreshed:?} {last:#x}");
        }
        assert_eq!(recorded(gone, Some(7)), Some(7));
        assert_eq!(recorded(None, Some(7)), None, "an earlier run's");
        assert_eq!(recorded(Some(E_FAIL), Some(7)), None);
        assert_eq!(recorded(gone, None), None);
    }

    #[test]
    fn a_program_that_is_not_there_or_does_not_end_in_time_is_no_success() {
        let _one = REAL.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if !installs() {
            return;
        }
        let user = who::Token::own().unwrap().user().unwrap();
        let none = Path::new(r"C:\Windows\System32\youmo-none.exe");
        let cmd = Path::new(r"C:\Windows\System32\cmd.exe");
        let soon = Duration::from_secs(20);
        assert!(!matches!(run_once(&user, none, "", Some(soon), |_| ()), Ok(None | Some(0))));
        assert!(run_once(&user, none, "", None, |_| ()).is_err());
        let slow = "/c ping -n 4 127.0.0.1 >nul";
        assert!(run_once(&user, cmd, slow, Some(Duration::from_millis(500)), |_| ()).is_err());
    }

    #[test]
    fn a_program_over_before_it_is_seen_was_started_all_the_same() {
        let _one = REAL.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if !installs() {
            return;
        }
        let user = who::Token::own().unwrap().user().unwrap();
        let cmd = Path::new(r"C:\Windows\System32\cmd.exe");
        let unseen = |words| run_opened(&user, cmd, words, None, |_| (), |_| None, |_| None);
        let start = Instant::now();
        assert_eq!(unseen("/c exit 0"), Ok(None));
        assert!(start.elapsed() < STARTS / 2, "{:?}", start.elapsed());
        assert!(unseen("/c exit 3").is_err());
    }

    // as an administrator's setup is refused by the process of the standard user whose password it was not
    #[test]
    fn a_program_that_may_not_be_opened_is_known_by_its_code_and_a_0_of_it_is_not() {
        let _one = REAL.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if !installs() {
            return;
        }
        let user = who::Token::own().unwrap().user().unwrap();
        let cmd = Path::new(r"C:\Windows\System32\cmd.exe");
        let run = |words: &str, most: u64| {
            let begun = Instant::now();
            let ended = run_opened(&user, cmd, words, Some(Duration::from_secs(most)), |_| (), number, |_| None);
            (ended, begun.elapsed())
        };
        let (left, took) = run(&format!("/c exit {LEFT}"), 60);
        assert_eq!(left.unwrap(), Some(LEFT));
        assert!(took < Duration::from_secs(30), "{took:?}");
        assert!(run("/c exit 0", 5).0.is_err());
    }

    #[test]
    fn a_program_runs_once_as_the_user_and_says_how_it_ended() {
        let _one = REAL.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let user = who::Token::own().unwrap().user().unwrap();
        let cmd = Path::new(r"C:\Windows\System32\cmd.exe");
        // a runner's user is not logged on at a desktop
        let pid = std::sync::atomic::AtomicU32::new(0);
        for ends in [7, 0] {
            let words = format!("/c exit {ends}");
            match run_once(&user, cmd, &words, Some(Duration::from_secs(20)), |p| pid.store(p, Ordering::Relaxed)) {
                Ok(code) => assert_eq!(code, Some(ends), "process {}", pid.load(Ordering::Relaxed)),
                Err(e) => println!("not run: {e}"),
            }
        }
        assert!(with(|s| task(s, &format!(r"\{FOLDER}\Once-{user}")).map(|_| ())).is_err());
    }
}
