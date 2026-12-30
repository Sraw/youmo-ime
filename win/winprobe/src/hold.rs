//! What Windows does with a folder and a program somebody holds open, asked before the installer's starter rests on it
//! (win/tools/probe-hold.ps1 runs all of it in the test VM).
//!
//!   youmo-hold hold <how> <folder> <seconds>    held, then its true path by letter and by volume; <how>:
//!                                               folder (read, written into by others), nowrite (not that either),
//!                                               attributes, traverse (these rights alone), file (one in it open to
//!                                               write, as NSIS has it), mapped (one in it, no handle left)
//!   youmo-hold start <folder> <program> [word…] the same with a program in it, which is then started and waited for;
//!                                               ends with its exit code
//!   youmo-hold rename <from> <to>               the plain way, and then the POSIX way; each says what came of it, and
//!                                               what was moved is moved back
//!   youmo-hold inside <folder>                  a file made in it, renamed, and renamed over another
//!   youmo-hold front <task> <pid file>          a window in front, which lets what the task starts take the front
//!   youmo-hold pass <pid file> <once|again>     what the task starts: passes that on to a program of its own
//!   youmo-hold window                           that program: whether its window comes to the front
//!   youmo-hold child <log> <seconds> <code>     a line into the log with this process and what `beside.txt` says in the
//!                                               program's folder, then that long, then that exit code
//!   youmo-hold bus <X:>                         what the drive hangs on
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
        ["hold", how, folder, seconds] => win::hold(how, folder, seconds)?,
        ["inside", folder] => win::inside(folder),
        ["front", task, file] => win::front(task, file)?,
        ["pass", file, how] => win::pass(file, how == "again")?,
        ["window"] => win::window()?,
        ["start", folder, program, ref words @ ..] => {
            let _held = (win::held(folder, true)?, win::held(&format!(r"{folder}\{program}"), false)?);
            let code = std::process::Command::new(format!(r"{folder}\{program}")).args(words).status()?.code();
            println!("ENDED   {code:?}");
            std::process::exit(code.unwrap_or(1));
        }
        ["rename", from, to] => win::rename(from, to),
        ["child", log, seconds, code] => {
            win::child(log)?;
            win::wait(seconds);
            std::process::exit(code.parse().unwrap_or(2));
        }
        ["bus", drive] => println!("BUS     {drive} {:?}", win::bus(drive)),
        _ => std::process::exit(2),
    }
    Ok(())
}

#[cfg(windows)]
mod win {
    use std::io::Write;
    use std::os::windows::fs::OpenOptionsExt;
    use std::os::windows::io::AsRawHandle;
    use std::time::{Duration, Instant};
    use windows::Win32::Foundation::{CloseHandle, GENERIC_READ, HANDLE, HWND};
    use windows::Win32::Storage::FileSystem::{
        DELETE, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_NAME_NORMALIZED, FILE_READ_ATTRIBUTES,
        FILE_RENAME_INFO, FILE_SHARE_DELETE, FILE_SHARE_MODE, FILE_SHARE_READ, FILE_SHARE_WRITE, FILE_TRAVERSE,
        FileRenameInfoEx, GETFINALPATHNAMEBYHANDLE_FLAGS, GetFinalPathNameByHandleW, MOVE_FILE_FLAGS, MoveFileExW,
        SetFileInformationByHandle, VOLUME_NAME_GUID,
    };
    use windows::Win32::System::IO::DeviceIoControl;
    use windows::Win32::System::Ioctl::{
        IOCTL_STORAGE_QUERY_PROPERTY, PropertyStandardQuery, STORAGE_DEVICE_DESCRIPTOR, STORAGE_PROPERTY_QUERY,
        StorageDeviceProperty,
    };
    use windows::Win32::System::Memory::{CreateFileMappingW, FILE_MAP_READ, MapViewOfFile, PAGE_READONLY};
    use windows::Win32::UI::WindowsAndMessaging::{
        AllowSetForegroundWindow, CreateWindowExW, DispatchMessageW, GetForegroundWindow, MSG, PM_REMOVE, PeekMessageW,
        SetForegroundWindow, WS_OVERLAPPEDWINDOW, WS_VISIBLE,
    };
    use windows::core::{HSTRING, Result, w};

    // FILE_RENAME_FLAG_REPLACE_IF_EXISTS is 1: not asked for
    const POSIX: u32 = 2;

    pub fn wait(seconds: &str) {
        std::thread::sleep(Duration::from_secs(seconds.parse().unwrap_or(1)));
    }

    /// Others may read, run and list; a folder's files may be written, by who has the right.
    pub fn held(path: &str, folder: bool) -> Result<std::fs::File> {
        let share = if folder { FILE_SHARE_READ | FILE_SHARE_WRITE } else { FILE_SHARE_READ };
        opened(path, GENERIC_READ.0, share)
    }

    pub fn hold(how: &str, folder: &str, seconds: &str) -> Result<()> {
        let within = format!(r"{folder}\within");
        let both = FILE_SHARE_READ | FILE_SHARE_WRITE;
        let held = match how {
            "folder" => held(folder, true)?,
            "nowrite" => held(folder, false)?,
            "attributes" => opened(folder, FILE_READ_ATTRIBUTES.0, both)?,
            "traverse" => opened(folder, FILE_TRAVERSE.0, both)?,
            "file" => std::fs::File::options().append(true).create(true).share_mode(FILE_SHARE_READ.0).open(&within)?,
            "mapped" => {
                std::fs::write(&within, [1; 4096])?;
                let file = std::fs::File::open(&within)?;
                // SAFETY: an open file; the view stays until the process ends.
                unsafe {
                    let mapping = CreateFileMappingW(HANDLE(file.as_raw_handle()), None, PAGE_READONLY, 0, 0, None)?;
                    let view = MapViewOfFile(mapping, FILE_MAP_READ, 0, 0, 0);
                    CloseHandle(mapping)?;
                    drop(file);
                    println!("MAPPED  {}", !view.Value.is_null());
                }
                wait(seconds);
                return Ok(());
            }
            _ => std::process::exit(2),
        };
        println!("HELD    {how} {:?}", path_by(&held, FILE_NAME_NORMALIZED));
        println!("VOLUME  {:?}", path_by(&held, VOLUME_NAME_GUID));
        wait(seconds);
        Ok(())
    }

    pub fn inside(folder: &str) {
        let [a, b] = ["part", "whole"].map(|n| format!(r"{folder}\{n}"));
        let done = std::fs::write(&a, "1").and_then(|()| std::fs::rename(&a, &b));
        println!("RENAMED INTO  {done:?}");
        let done = std::fs::write(&a, "2").and_then(|()| std::fs::rename(&a, &b));
        println!("RENAMED OVER  {done:?}");
        println!("DELETED       {:?}", std::fs::remove_file(&b));
    }

    fn shown() -> Result<HWND> {
        let style = WS_OVERLAPPEDWINDOW | WS_VISIBLE;
        // SAFETY: a class of the system's and strings that live for ever.
        unsafe {
            CreateWindowExW(
                Default::default(),
                w!("STATIC"),
                w!("youmo-hold"),
                style,
                100,
                100,
                500,
                200,
                None,
                None,
                None,
                None,
            )
        }
    }

    fn pump(time: Duration) {
        let until = Instant::now() + time;
        let mut message = MSG::default();
        while Instant::now() < until {
            // SAFETY: an out parameter.
            while unsafe { PeekMessageW(&mut message, None, 0, 0, PM_REMOVE) }.as_bool() {
                // SAFETY: what was just read.
                unsafe { DispatchMessageW(&message) };
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    pub fn front(task: &str, file: &str) -> Result<()> {
        let window = shown()?;
        // SAFETY: a window of its own.
        let first = unsafe { SetForegroundWindow(window) };
        pump(Duration::from_secs(1));
        // SAFETY: no arguments.
        let front = unsafe { GetForegroundWindow() } == window;
        println!("FRONT   the first window: {front} (asked: {})", first.as_bool());
        let _ = std::fs::remove_file(file);
        std::process::Command::new("schtasks.exe").args(["/run", "/tn", task]).status()?;
        let until = Instant::now() + Duration::from_secs(20);
        while Instant::now() < until {
            if let Some(process) = std::fs::read_to_string(file).ok().and_then(|p| p.parse().ok()) {
                // SAFETY: a process's number.
                println!("LET     {:?}", unsafe { AllowSetForegroundWindow(process) });
                break;
            }
            pump(Duration::from_millis(10));
        }
        pump(Duration::from_secs(6));
        Ok(())
    }

    pub fn pass(file: &str, again: bool) -> Result<()> {
        let part = format!("{file}.part");
        std::fs::write(&part, std::process::id().to_string())?;
        std::fs::rename(&part, file)?;
        let own = std::env::current_exe()?;
        let mut child = std::process::Command::new(own).arg("window").spawn()?;
        let since = Instant::now();
        let mut said = String::new();
        loop {
            // SAFETY: a process's number.
            let passed = unsafe { AllowSetForegroundWindow(child.id()) };
            if passed.is_ok() || !again || since.elapsed() > Duration::from_secs(2) {
                said += &format!("PASSED  {passed:?} after {} ms\n", since.elapsed().as_millis());
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        let code = child.wait()?.code();
        said += &format!("WINDOW  {}\n", if code == Some(0) { "came to the front" } else { "stayed behind" });
        Ok(std::fs::write(format!("{file}.said"), said)?)
    }

    pub fn window() -> Result<()> {
        // about what the settings window takes
        std::thread::sleep(Duration::from_millis(1000));
        let window = shown()?;
        // SAFETY: a window of its own.
        let _ = unsafe { SetForegroundWindow(window) };
        pump(Duration::from_secs(2));
        // SAFETY: no arguments.
        let front = unsafe { GetForegroundWindow() } == window;
        std::process::exit(if front { 0 } else { 1 })
    }

    fn opened(path: &str, access: u32, share: FILE_SHARE_MODE) -> Result<std::fs::File> {
        let mut open = std::fs::File::options();
        open.access_mode(access).share_mode(share.0);
        open.custom_flags((FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT).0);
        Ok(open.open(path)?)
    }

    fn path_by(file: &std::fs::File, name: GETFINALPATHNAMEBYHANDLE_FLAGS) -> Result<String> {
        let mut path = [0_u16; 1024];
        // SAFETY: an open file and a buffer.
        let length = unsafe { GetFinalPathNameByHandleW(HANDLE(file.as_raw_handle()), &mut path, name) as usize };
        if length == 0 || length > path.len() {
            return Err(windows::core::Error::from_thread());
        }
        Ok(String::from_utf16_lossy(&path[..length]))
    }

    pub fn rename(from: &str, to: &str) {
        let back = || {
            // SAFETY: strings that outlive the call.
            let _ = unsafe { MoveFileExW(&HSTRING::from(to), &HSTRING::from(from), MOVE_FILE_FLAGS(0)) };
        };
        // SAFETY: as above.
        let plain = || unsafe { MoveFileExW(&HSTRING::from(from), &HSTRING::from(to), MOVE_FILE_FLAGS(0)) };
        let ways: [(&str, &dyn Fn() -> Result<()>); 2] = [("plain", &plain), ("POSIX", &|| posix(from, to))];
        for (way, move_it) in ways {
            match move_it() {
                Ok(()) => println!("RENAMED {way} {from}"),
                Err(e) => println!("REFUSED {way} {from}: {e}"),
            }
            if std::path::Path::new(to).exists() {
                back();
            }
        }
    }

    fn posix(from: &str, to: &str) -> Result<()> {
        let mut open = std::fs::File::options();
        open.access_mode(DELETE.0).share_mode((FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE).0);
        let file = open.custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0).open(from)?;
        let name: Vec<u16> = to.encode_utf16().collect();
        let size = size_of::<FILE_RENAME_INFO>() + name.len() * 2;
        let mut buffer = vec![0_u64; size.div_ceil(8)];
        let info = buffer.as_mut_ptr().cast::<FILE_RENAME_INFO>();
        // SAFETY: the buffer has room for the structure and the name after it, and is aligned for it.
        unsafe {
            (*info).Anonymous.Flags = POSIX;
            (*info).FileNameLength = (name.len() * 2) as u32;
            std::ptr::copy_nonoverlapping(name.as_ptr(), (&raw mut (*info).FileName).cast(), name.len());
            SetFileInformationByHandle(HANDLE(file.as_raw_handle()), FileRenameInfoEx, info.cast(), size as u32)
        }
    }

    pub fn child(log: &str) -> Result<()> {
        let own = std::env::current_exe()?;
        let beside = std::fs::read_to_string(own.with_file_name("beside.txt"));
        let mut log = std::fs::File::options().create(true).append(true).open(log)?;
        writeln!(log, "{} {beside:?} raised: {}", std::process::id(), youmo_win_common::who::raised())?;
        Ok(())
    }

    /// STORAGE_BUS_TYPE: 7 is USB, 11 SATA, 17 NVMe.
    pub fn bus(drive: &str) -> Result<i32> {
        // no rights are needed to ask this, which a standard user has not for a drive
        let mut open = std::fs::File::options();
        open.access_mode(0).share_mode((FILE_SHARE_READ | FILE_SHARE_WRITE).0);
        let file = open.open(format!(r"\\.\{drive}"))?;
        let query = STORAGE_PROPERTY_QUERY {
            PropertyId: StorageDeviceProperty,
            QueryType: PropertyStandardQuery,
            ..Default::default()
        };
        let (mut out, mut got) = ([0_u64; 128], 0);
        // SAFETY: both buffers with their lengths, the second aligned for the structure it begins with.
        unsafe {
            DeviceIoControl(
                HANDLE(file.as_raw_handle()),
                IOCTL_STORAGE_QUERY_PROPERTY,
                Some((&raw const query).cast()),
                size_of_val(&query) as u32,
                Some(out.as_mut_ptr().cast()),
                size_of_val(&out) as u32,
                Some(&mut got),
                None,
            )?;
            Ok((*out.as_ptr().cast::<STORAGE_DEVICE_DESCRIPTOR>()).BusType.0)
        }
    }
}
