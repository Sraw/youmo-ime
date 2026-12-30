//! What Windows does with a folder and a program somebody holds open, asked before the installer's starter rests on it
//! (win/tools/probe-hold.ps1 runs all of it in the test VM).
//!
//!   youmo-hold hold <folder> <seconds>          open without letting anyone delete or rename it; its true path
//!   youmo-hold start <folder> <program> [word…] the same with a program in it, which is then started and waited for;
//!                                               ends with its exit code
//!   youmo-hold rename <from> <to>               the plain way, and then the POSIX way; each says what came of it, and
//!                                               what was moved is moved back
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
        ["hold", folder, seconds] => {
            let held = win::held(folder, true)?;
            println!("HELD    {}", win::true_path(&held)?);
            win::wait(seconds);
        }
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
    use std::time::Duration;
    use windows::Win32::Foundation::{GENERIC_READ, HANDLE};
    use windows::Win32::Storage::FileSystem::{
        DELETE, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_NAME_NORMALIZED, FILE_RENAME_INFO,
        FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE, FileRenameInfoEx, GetFinalPathNameByHandleW,
        MOVE_FILE_FLAGS, MoveFileExW, SetFileInformationByHandle,
    };
    use windows::Win32::System::IO::DeviceIoControl;
    use windows::Win32::System::Ioctl::{
        IOCTL_STORAGE_QUERY_PROPERTY, PropertyStandardQuery, STORAGE_DEVICE_DESCRIPTOR, STORAGE_PROPERTY_QUERY,
        StorageDeviceProperty,
    };
    use windows::core::{HSTRING, Result};

    // FILE_RENAME_FLAG_REPLACE_IF_EXISTS is 1: not asked for
    const POSIX: u32 = 2;

    pub fn wait(seconds: &str) {
        std::thread::sleep(Duration::from_secs(seconds.parse().unwrap_or(1)));
    }

    /// Others may read, run and list; a folder's files may be written, by who has the right.
    pub fn held(path: &str, folder: bool) -> Result<std::fs::File> {
        let share = if folder { FILE_SHARE_READ | FILE_SHARE_WRITE } else { FILE_SHARE_READ };
        let mut open = std::fs::File::options();
        open.access_mode(GENERIC_READ.0).share_mode(share.0);
        open.custom_flags((FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT).0);
        Ok(open.open(path)?)
    }

    pub fn true_path(file: &std::fs::File) -> Result<String> {
        let mut path = [0_u16; 1024];
        // SAFETY: an open file and a buffer.
        let length = unsafe {
            GetFinalPathNameByHandleW(HANDLE(file.as_raw_handle()), &mut path, FILE_NAME_NORMALIZED) as usize
        };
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
        writeln!(log, "{} {beside:?}", std::process::id())?;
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
