//! The scheduled task a user's engine is started by: at logon, and by the text service where there is none. A process
//! started by a program itself would take after it, its sandbox or its rights. The installer has programs run as the user
//! the same way.

use crate::who;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{
    E_FAIL, ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND, SCHED_S_TASK_HAS_NOT_RUN, SCHED_S_TASK_RUNNING,
};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
};
use windows::Win32::System::TaskScheduler::{
    IRegisteredTask, ITaskFolder, ITaskService, TASK_CREATE_OR_UPDATE, TASK_ENUM_HIDDEN, TASK_LOGON_INTERACTIVE_TOKEN,
    TASK_STATE_RUNNING, TaskScheduler,
};
use windows::Win32::System::Variant::VARIANT;
use windows::core::{BSTR, Result};

const FOLDER: &str = "Youmo";
const ENGINE: &str = "Engine-";

const STARTS: Duration = Duration::from_secs(10);
// a task's last result before it has run, and while it does
const NOT_RUN: i32 = SCHED_S_TASK_HAS_NOT_RUN.0;
const RUNS: i32 = SCHED_S_TASK_RUNNING.0;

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

/// Starts the engine of `user`, a SID.
pub fn start(user: &str) -> Result<()> {
    // SAFETY: plain COM calls.
    with(|service| unsafe { task(service, &who::engine_task(user))?.Run(&VARIANT::default()).map(|_| ()) })
}

/// The program `user`'s task starts; None where there is no task.
pub fn engine_of(user: &str) -> Option<PathBuf> {
    // SAFETY: plain COM calls.
    let xml = with(|service| unsafe { Ok(text(&task(service, &who::engine_task(user))?.Xml()?)) }).ok()?;
    let (_, from) = xml.split_once("<Command>")?;
    Some(unescaped(from.split_once("</Command>")?.0).into())
}

/// Makes `user`'s task anew, whatever there was: `engine` with the user's ordinary rights, and nothing of an older one kept,
/// as that one is the user's to write and this may run as an administrator.
pub fn make(user: &str, engine: &Path) -> Result<()> {
    put(&who::engine_task(user), &described(user, engine, None))
}

fn put(name: &str, xml: &str) -> Result<()> {
    // SAFETY: plain COM calls.
    with(|service| unsafe {
        let (name, xml, none) = (BSTR::from(name), BSTR::from(xml), VARIANT::default());
        let how = TASK_LOGON_INTERACTIVE_TOKEN;
        root(service)?.RegisterTask(&name, &xml, TASK_CREATE_OR_UPDATE.0, &none, &none, how, &none).map(|_| ())
    })
}

/// Runs `program` with `words` as `user`, where that is logged on, with the user's ordinary rights. `wait`: how long for its
/// end, whose exit code is given; None: it is not waited for.
pub fn run_once(user: &str, program: &Path, words: &str, wait: Option<Duration>) -> Result<Option<i32>> {
    let name = format!(r"\{FOLDER}\Once-{user}");
    put(&name, &described(user, program, Some(words)))?;
    // SAFETY: plain COM calls.
    let ran = with(|service| unsafe {
        let task = task(service, &name)?;
        task.Run(&VARIANT::default())?;
        let until = Instant::now() + wait.unwrap_or(STARTS);
        loop {
            std::thread::sleep(Duration::from_millis(50));
            let (runs, result) = (task.State()? == TASK_STATE_RUNNING, task.LastTaskResult()?);
            match wait {
                None if runs || result != NOT_RUN => return Ok(None),
                Some(_) if !runs && result != NOT_RUN && result != RUNS => return Ok(Some(result)),
                _ if Instant::now() > until => return Err(E_FAIL.into()),
                _ => {}
            }
        }
    });
    // what runs goes on
    // SAFETY: as above.
    let _ = with(|service| unsafe { root(service)?.DeleteTask(&BSTR::from(&name), 0) });
    ran
}

/// The users that have one.
pub fn users() -> Result<Vec<String>> {
    // SAFETY: plain COM calls.
    with(|service| unsafe {
        let Some(folder) = there(service.GetFolder(&BSTR::from(format!("\\{FOLDER}"))))? else { return Ok(Vec::new()) };
        let all = folder.GetTasks(TASK_ENUM_HIDDEN.0)?;
        let name = |n: i32| all.get_Item(&VARIANT::from(n)).and_then(|t| t.Name()).map(|n| text(&n));
        let names: Vec<String> = (1..=all.Count()?).map(name).collect::<Result<_>>()?;
        Ok(names.iter().filter_map(|n| n.strip_prefix(ENGINE)).map(str::to_owned).collect())
    })
}

/// Where the tasks are, made before any user puts one there, whose folder it would be then.
pub fn make_folder() -> Result<()> {
    // SAFETY: plain COM calls.
    with(|service| unsafe {
        if there(service.GetFolder(&BSTR::from(format!("\\{FOLDER}"))))?.is_none() {
            root(service)?.CreateFolder(&BSTR::from(FOLDER), &VARIANT::default())?;
        }
        Ok(())
    })
}

pub fn remove_all() -> Result<()> {
    let users = users()?;
    // SAFETY: plain COM calls.
    with(|service| unsafe {
        let root = root(service)?;
        for user in &users {
            there(root.DeleteTask(&BSTR::from(who::engine_task(user)), 0))?;
        }
        there(root.DeleteFolder(&BSTR::from(FOLDER), 0)).map(|_| ())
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
// it ended and only programs that may not start it are typed in, as a sandboxed one or an elevated one, nothing else would
// bring it back. Not at a task's default priority, which is below the programs'.
fn described(user: &str, program: &Path, words: Option<&str>) -> String {
    let (user, program) = (escaped(user), escaped(&program.to_string_lossy()));
    let triggers = if words.is_some() {
        String::new()
    } else {
        format!(
            "<LogonTrigger><UserId>{user}</UserId></LogonTrigger>
    <TimeTrigger>
      <Repetition><Interval>PT1M</Interval></Repetition><StartBoundary>2026-01-01T00:00:00</StartBoundary>
    </TimeTrigger>"
        )
    };
    let words = words.map(|w| format!("<Arguments>{}</Arguments>", escaped(w))).unwrap_or_default();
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
  <Actions Context="User"><Exec><Command>{program}</Command>{words}</Exec></Actions>
</Task>"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_users_task_is_made_read_made_anew_and_taken_away() {
        let user = who::Token::own().unwrap().user().unwrap();
        // not the user's own engine's
        let name = format!("{user}-test");
        assert_eq!(engine_of(&name), None);
        for engine in [r"C:\Program Files\R&D <1>\youmo-engine.exe", r"C:\Program Files\Youmo\2\youmo-engine.exe"] {
            put(&who::engine_task(&name), &described(&user, Path::new(engine), None)).unwrap();
            assert_eq!(engine_of(&name).as_deref(), Some(Path::new(engine)));
        }
        assert!(users().unwrap().contains(&name));
        // SAFETY: plain COM calls.
        with(|service| unsafe { root(service)?.DeleteTask(&BSTR::from(who::engine_task(&name)), 0) }).unwrap();
        assert!(!users().unwrap().contains(&name));
    }

    #[test]
    fn a_program_runs_once_as_the_user_and_says_how_it_ended() {
        let user = who::Token::own().unwrap().user().unwrap();
        let cmd = Path::new(r"C:\Windows\System32\cmd.exe");
        // a runner's user is not logged on at a desktop
        match run_once(&user, cmd, "/c exit 7", Some(Duration::from_secs(20))) {
            Ok(code) => assert_eq!(code, Some(7)),
            Err(e) => println!("not run: {e}"),
        }
        assert!(with(|s| task(s, &format!(r"\{FOLDER}\Once-{user}")).map(|_| ())).is_err());
    }
}
