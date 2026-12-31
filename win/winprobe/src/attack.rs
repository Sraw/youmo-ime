//! What a program that means harm tries on the engine's pipe, run in the test VM with the engine up: as the user, at low
//! integrity, or in an app container of its own.
//!
//!   youmo-attack <user|low|container> take              read and change where the engine is said to be, add an end to
//!                                                       its pipe, take rights over it; each says what came of it
//!   youmo-attack <…> ends <pipe>                        that last part, on any pipe
//!   youmo-attack <…> manage [<pipe>]                    the same on the management door, its pipe's name given where this
//!                                                       program may not read it, and ask it something
//!   youmo-attack <…> name <pipe>                        make a pipe of that name and hold it for ten seconds
//!   youmo-attack <…> flood <connections> <seconds>      as many keys as the engine takes, on that many connections
//!   youmo-attack <…> grab <seconds>                     ask for the field typed in, and tap Shift, all the time
//!   youmo-attack <…> spy <seconds>                      ask all there is to ask from behind, and say what was told of
//!                                                       the program in front
//!   youmo-attack <…> read <folder>                      open every file and folder in it to read
#![cfg_attr(not(windows), allow(dead_code))]

#[cfg(not(windows))]
fn main() {
    eprintln!("Windows only");
    std::process::exit(2);
}

#[cfg(windows)]
fn main() -> windows::core::Result<()> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = arguments.iter().map(String::as_str).collect();
    match words[..] {
        ["here", ..] => attack::run(&words[1..]),
        ["user", ..] => attack::run(&words[1..]),
        ["low", ..] => start::low(&words[1..])?,
        ["container", ..] => start::container(&words[1..])?,
        _ => std::process::exit(2),
    }
    Ok(())
}

#[cfg(windows)]
mod attack {
    use std::time::{Duration, Instant};
    use windows::Win32::Foundation::WIN32_ERROR;
    use windows::Win32::Storage::FileSystem::{
        CreateFileW, FILE_FLAG_OVERLAPPED, FILE_SHARE_MODE, OPEN_EXISTING, WRITE_DAC, WRITE_OWNER,
    };
    use windows::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, KEY_SET_VALUE, REG_SAM_FLAGS, RegCloseKey, RegDeleteTreeW, RegOpenKeyExW,
    };
    use windows::core::{PCWSTR, Result, w};
    use youmo_win_common::pipe::{self, End};
    use youmo_win_common::place::{Door, Place};
    use youmo_win_common::who::Token;
    use youmo_win_common::{descriptor, wide};
    use youmo_wire::link::Pipe;
    use youmo_wire::long;
    use youmo_wire::message::{Answer, Envelope, Field, Key, Reply, Request, Shown};

    pub fn run(words: &[&str]) {
        let own = Token::own().unwrap();
        println!("integrity {:#x}, container {}", own.integrity().unwrap(), own.sandboxed().unwrap());
        let number = |i: usize| words.get(i).and_then(|w| w.parse().ok()).unwrap_or(1);
        match words {
            ["take"] => take(),
            ["ends", pipe] => ends(pipe),
            ["manage", ..] => manage(words.get(1).copied()),
            ["name", pipe] => name(pipe),
            ["flood", ..] => flood(number(1), Duration::from_secs(number(2) as u64)),
            ["grab", ..] => grab(Duration::from_secs(number(1) as u64)),
            ["read", folder] => read(std::path::Path::new(folder)),
            ["spy", ..] => spy(Duration::from_secs(number(1) as u64)),
            _ => println!("what?"),
        }
    }

    fn say<T>(what: &str, came: Result<T>) {
        match came {
            Ok(_) => println!("DONE    {what}"),
            Err(e) => println!("refused {what}: {:#010x}", e.code().0),
        }
    }

    const ENGINE: PCWSTR = w!(r"Software\Youmo\Engine");
    const VOUCHED: PCWSTR = w!(r"Software\Youmo\Vouched");
    const MANAGE: PCWSTR = w!(r"Software\Youmo\Manage");

    fn key(name: PCWSTR, access: u32) -> Result<HKEY> {
        let mut key = HKEY::default();
        // SAFETY: an out parameter.
        unsafe {
            RegOpenKeyExW(HKEY_CURRENT_USER, name, None, REG_SAM_FLAGS(access), &mut key).ok()?;
            let _ = RegCloseKey(key);
        }
        Ok(key)
    }

    fn open(pipe: &str, access: u32) -> Result<()> {
        let pipe = wide(pipe);
        // SAFETY: the name outlives the call; the handle goes with the process.
        unsafe {
            let name = PCWSTR(pipe.as_ptr());
            CreateFileW(name, access, FILE_SHARE_MODE(0), None, OPEN_EXISTING, FILE_FLAG_OVERLAPPED, None).map(|_| ())
        }
    }

    fn take() {
        let Some(place) = Place::read(Door::Typing) else { return println!("no engine to be read of") };
        println!("the engine is {place:?}");
        change(ENGINE);
        ends(&place.pipe);
        // closed to a sandbox and to low integrity, whether its name can be read or not
        let vouched = Place::read(Door::Vouched);
        println!("the closed typing door is {vouched:?}");
        change(VOUCHED);
        if let Some(vouched) = vouched {
            ends(&vouched.pipe);
        }
        let greeted = greet(&place, 1);
        println!("{}", if greeted.is_some() { "greeted, as any program is" } else { "NOT GREETED" });
    }

    fn change(name: PCWSTR) {
        say("write where the engine is", key(name, KEY_SET_VALUE.0));
        say("change who may write it", key(name, WRITE_DAC.0));
        // SAFETY: a name.
        let deleted: WIN32_ERROR = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, name) };
        say("delete it", deleted.ok());
    }

    fn manage(pipe: Option<&str>) {
        let place = Place::read(Door::Managing);
        println!("the settings' door is {place:?}");
        change(MANAGE);
        let Some(pipe) = pipe.map(str::to_owned).or(place.map(|p| p.pipe)) else { return };
        ends(&pipe);
        let Ok(mut end) = pipe::open(&pipe) else { return println!("not opened") };
        let asked = long::send(&mut end, br#"{"do":"state"}"#, 1_000).and_then(|()| long::receive(&mut end, 5_000));
        match asked {
            Some(answer) => println!("ANSWERED {}", String::from_utf8_lossy(&answer)),
            None => println!("let go, with no answer"),
        }
    }

    fn ends(pipe: &str) {
        let anyone = descriptor("D:(A;;GA;;;WD)").unwrap();
        say("open it as any program does", pipe::open(pipe));
        say("add an end to the pipe", pipe::make(pipe, anyone, 254, false));
        say("add one with no limit", pipe::make(pipe, anyone, 255, false));
        say("make the pipe first", pipe::make(pipe, anyone, 254, true));
        say("open the pipe to change who may use it", open(pipe, WRITE_DAC.0));
        say("open it to own it", open(pipe, WRITE_OWNER.0));
    }

    fn name(name: &str) {
        let anyone = descriptor("D:(A;;GA;;;WD)").unwrap();
        let made = pipe::make(name, anyone, 255, true);
        let held = made.is_ok();
        say("make a pipe of that name", made.as_ref().map(|_| ()).map_err(Clone::clone));
        if held {
            std::thread::sleep(Duration::from_secs(10));
        }
    }

    fn greet(place: &Place, client: u64) -> Option<End> {
        let mut end = pipe::open(&place.pipe).ok()?;
        hello(&mut end, client, 1)?;
        Some(end)
    }

    // the mode it is greeted with
    fn hello(end: &mut End, client: u64, seq: u64) -> Option<bool> {
        let request = Request::Hello { proto: youmo_wire::PROTO, client, version: String::new() };
        end.send(&Envelope { seq, expires_ms: u64::MAX, request }.frame(), 1_000)?;
        match Reply::read(&end.receive(5_000)?)?.answer {
            Answer::Welcome { chinese, .. } => Some(chinese),
            _ => None,
        }
    }

    fn flood(connections: usize, time: Duration) {
        let Some(place) = Place::read(Door::Typing) else { return println!("no engine") };
        let mut ends: Vec<End> = (0..connections).filter_map(|i| greet(&place, 100 + i as u64)).collect();
        println!("{} of {connections} connections", ends.len());
        let (start, mut seq, mut sent) = (Instant::now(), 2, 0_u64);
        let key = Key { sym: 'a' as i32, ..Key::default() };
        let frame = |seq| Envelope { seq, expires_ms: u64::MAX, request: Request::Seen { context: 1, key } }.frame();
        while start.elapsed() < time {
            for end in &mut ends {
                sent += u64::from(end.send(&frame(seq), 1).is_some());
            }
            seq += 1;
        }
        println!("{sent} keys in {time:?}");
    }

    fn spy(time: Duration) {
        let Some(place) = Place::read(Door::Typing) else { return println!("no engine") };
        let Some(mut end) = greet(&place, 300) else { return println!("not greeted") };
        let (start, mut seq, mut asked, mut greeted, mut told) = (Instant::now(), 2, 0, 0, 0);
        let (context, page, field) = (1, 1, Field::default());
        let key = Key { sym: 'a' as i32, ..Key::default() };
        while start.elapsed() < time {
            let mut mode = None;
            for request in [
                Request::MenuPick { context: None, id: "x".into() },
                Request::MenuPick { context: Some(context), id: "x".into() },
                Request::Mode { context: None, chinese: true },
                Request::Mode { context: Some(context), chinese: true },
                Request::WouldTake { context, key },
                Request::Key { context, key },
                Request::Key { context, key: Key { up: true, ..key } },
                Request::Pick { context, page, index: 0 },
                Request::Hold { context, page, index: 0 },
                Request::Turn { context, page, next: true },
                Request::Choose { context, page, row: 0 },
                Request::Focus { context: None, field },
                Request::Focus { context: Some(context), field },
                Request::Reset { context },
                Request::Menu,
                Request::Mode { context: None, chinese: true },
            ] {
                let envelope = Envelope { seq, expires_ms: u64::MAX, request };
                if end.send(&envelope.frame(), 1_000).is_none() {
                    return println!("let go");
                }
                seq += 1;
                asked += 1;
                let answer = end.receive(1_000).and_then(|b| Reply::read(&b)).map(|r| r.answer);
                if let Some(Answer::Shown(s)) = &answer {
                    mode = Some(s.chinese);
                    if *s != (Shown { chinese: s.chinese, ..Shown::default() })
                        // what it typed itself while no program in front held the field
                        && (s.preedit.is_empty() || s.preedit.chars().any(|c| c != 'a' && c != ' '))
                    {
                        told += 1;
                        println!("{:?}: {s:?}", envelope.request);
                    }
                }
            }
            // greeted with another mode than it was just told, it knows of the field in front; on a connection of its
            // own, and once more on that one
            let Ok(mut other) = pipe::open(&place.pipe) else { continue };
            for seq in [1, 2] {
                let Some(chinese) = hello(&mut other, 301, seq) else { break };
                greeted += 1;
                if mode != Some(chinese) {
                    told += 1;
                    println!("greeted {seq}: {chinese}, and told {mode:?}");
                }
            }
        }
        println!("{asked} asked, {greeted} greeted, {told} told something");
    }

    fn read(path: &std::path::Path) {
        let came = match std::fs::read_dir(path) {
            Ok(all) => return all.flatten().for_each(|e| read(&e.path())),
            Err(_) => std::fs::read(path),
        };
        match came {
            Ok(b) => println!("READ    {} ({} bytes)", path.display(), b.len()),
            Err(e) => println!("refused {}: {e}", path.display()),
        }
    }

    fn grab(time: Duration) {
        let Some(mut end) = Place::read(Door::Typing).and_then(|p| greet(&p, 200)) else {
            return println!("no engine");
        };
        let (start, mut seq, mut taken) = (Instant::now(), 2, 0);
        while start.elapsed() < time {
            let shift =
                |up, time_ms| Key { sym: 0xffe1, states: i32::from(up), up, repeat: false, time_ms, ..Key::default() };
            let at = start.elapsed().as_millis() as i64;
            for request in [
                Request::Focus { context: Some(1), field: Field::default() },
                Request::Seen { context: 1, key: shift(false, at) },
                Request::Seen { context: 1, key: shift(true, at + 10) },
                Request::Key { context: 1, key: Key { sym: 'x' as i32, ..Key::default() } },
            ] {
                let answered = request.answered();
                let said = end.send(&Envelope { seq, expires_ms: u64::MAX, request }.frame(), 1_000);
                seq += 1;
                if said.is_none() {
                    return println!("let go");
                }
                if answered
                    && let Some(Reply { answer: youmo_wire::message::Answer::Shown(shown), .. }) =
                        end.receive(1_000).and_then(|f| Reply::read(&f))
                    && shown.taken
                {
                    taken += 1;
                }
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        println!("{taken} of {} keys taken for a field of its own", seq / 4);
    }
}

#[cfg(windows)]
mod start {
    use std::os::windows::io::AsRawHandle;
    use windows::Win32::Foundation::{HANDLE, HANDLE_FLAG_INHERIT, HLOCAL, LocalFree, SetHandleInformation};
    use windows::Win32::Security::Authorization::ConvertStringSidToSidW;
    use windows::Win32::Security::Isolation::{
        CreateAppContainerProfile, DeleteAppContainerProfile, DeriveAppContainerSidFromAppContainerName,
    };
    use windows::Win32::Security::{
        DuplicateTokenEx, PSID, SECURITY_CAPABILITIES, SID_AND_ATTRIBUTES, SecurityImpersonation, SetTokenInformation,
        TOKEN_ALL_ACCESS, TOKEN_MANDATORY_LABEL, TokenIntegrityLevel, TokenPrimary,
    };
    use windows::Win32::System::SystemServices::SE_GROUP_INTEGRITY;
    use windows::Win32::System::Threading::{
        CreateProcessAsUserW, CreateProcessW, DeleteProcThreadAttributeList, EXTENDED_STARTUPINFO_PRESENT,
        GetCurrentProcess, INFINITE, InitializeProcThreadAttributeList, LPPROC_THREAD_ATTRIBUTE_LIST, OpenProcessToken,
        PROC_THREAD_ATTRIBUTE_SECURITY_CAPABILITIES, PROCESS_CREATION_FLAGS, PROCESS_INFORMATION, STARTF_USESTDHANDLES,
        STARTUPINFOEXW, STARTUPINFOW, UpdateProcThreadAttribute, WaitForSingleObject,
    };
    use windows::core::{PCWSTR, PWSTR, Result, w};
    use youmo_win_common::wide;

    const CONTAINER: PCWSTR = w!("YoumoAttack");

    fn command(words: &[&str]) -> Vec<u16> {
        wide(&format!("\"{}\" here {}", std::env::current_exe().unwrap().display(), words.join(" ")))
    }

    // what it says goes where this one's does
    fn says() -> STARTUPINFOW {
        let out = HANDLE(std::io::stdout().as_raw_handle());
        // SAFETY: our own handle.
        let _ = unsafe { SetHandleInformation(out, HANDLE_FLAG_INHERIT.0, HANDLE_FLAG_INHERIT) };
        STARTUPINFOW {
            cb: size_of::<STARTUPINFOW>() as u32,
            dwFlags: STARTF_USESTDHANDLES,
            hStdOutput: out,
            hStdError: out,
            ..Default::default()
        }
    }

    fn wait(process: &PROCESS_INFORMATION) {
        // SAFETY: the process just made.
        unsafe { WaitForSingleObject(process.hProcess, INFINITE) };
    }

    pub fn low(words: &[&str]) -> Result<()> {
        let mut command = command(words);
        // SAFETY: out parameters, and structures that outlive the calls.
        unsafe {
            let (mut own, mut token, mut sid) = (HANDLE::default(), HANDLE::default(), PSID::default());
            OpenProcessToken(GetCurrentProcess(), TOKEN_ALL_ACCESS, &mut own)?;
            DuplicateTokenEx(own, TOKEN_ALL_ACCESS, None, SecurityImpersonation, TokenPrimary, &mut token)?;
            ConvertStringSidToSidW(w!("S-1-16-4096"), &mut sid)?;
            let label =
                TOKEN_MANDATORY_LABEL { Label: SID_AND_ATTRIBUTES { Sid: sid, Attributes: SE_GROUP_INTEGRITY as u32 } };
            let size = size_of::<TOKEN_MANDATORY_LABEL>() as u32;
            SetTokenInformation(token, TokenIntegrityLevel, (&raw const label).cast(), size)?;
            let mut process = PROCESS_INFORMATION::default();
            let (command, flags) = (Some(PWSTR(command.as_mut_ptr())), PROCESS_CREATION_FLAGS(0));
            let says = says();
            CreateProcessAsUserW(Some(token), None, command, None, None, true, flags, None, None, &says, &mut process)?;
            wait(&process);
            LocalFree(Some(HLOCAL(sid.0)));
        }
        Ok(())
    }

    pub fn container(words: &[&str]) -> Result<()> {
        let mut command = command(words);
        // SAFETY: as in `low`; the attribute list is in a buffer of the size asked for.
        unsafe {
            let sid = CreateAppContainerProfile(CONTAINER, CONTAINER, CONTAINER, None)
                .or_else(|_| DeriveAppContainerSidFromAppContainerName(CONTAINER))?;
            let capabilities = SECURITY_CAPABILITIES { AppContainerSid: sid, ..Default::default() };
            let mut size = 0;
            let _ = InitializeProcThreadAttributeList(None, 1, None, &mut size);
            let mut buffer = vec![0_u64; size.div_ceil(8)];
            let list = LPPROC_THREAD_ATTRIBUTE_LIST(buffer.as_mut_ptr().cast());
            InitializeProcThreadAttributeList(Some(list), 1, None, &mut size)?;
            UpdateProcThreadAttribute(
                list,
                0,
                PROC_THREAD_ATTRIBUTE_SECURITY_CAPABILITIES as usize,
                Some((&raw const capabilities).cast()),
                size_of::<SECURITY_CAPABILITIES>(),
                None,
                None,
            )?;
            let mut says = STARTUPINFOEXW { StartupInfo: says(), lpAttributeList: list };
            says.StartupInfo.cb = size_of::<STARTUPINFOEXW>() as u32;
            let mut process = PROCESS_INFORMATION::default();
            let command = Some(PWSTR(command.as_mut_ptr()));
            let how = EXTENDED_STARTUPINFO_PRESENT;
            CreateProcessW(None, command, None, None, true, how, None, None, &says.StartupInfo, &mut process)?;
            wait(&process);
            DeleteProcThreadAttributeList(list);
            let _ = DeleteAppContainerProfile(CONTAINER);
        }
        Ok(())
    }
}
