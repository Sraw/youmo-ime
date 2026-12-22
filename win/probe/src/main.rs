//! Windows file-semantics probe (design 080 §1.2, S0 ①): what happens to rename, delete and locks while a file is
//! mapped or open. Prints one line per case with the exact Win32 error, so the engine's rename handling is designed
//! from measurements, not from the documentation's "generally".
//!
//! Usage: youmo-fileprobe [dir]   (default: %TEMP%); `hold-lock <file>` is the child side of the lock cases.

#[cfg(not(windows))]
fn main() {
    eprintln!("Windows only");
    std::process::exit(2);
}

#[cfg(windows)]
fn main() {
    win::main();
}

#[cfg(windows)]
mod win {
    use std::ffi::OsStr;
    use std::fs::{self, File, OpenOptions, TryLockError};
    use std::io::{self, BufRead, BufReader, Write};
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::fs::OpenOptionsExt;
    use std::os::windows::io::AsRawHandle;
    use std::path::{Path, PathBuf};
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};

    use memmap2::Mmap;
    use windows_sys::Win32::Foundation::HANDLE;
    use windows_sys::Win32::Storage::FileSystem::{
        DELETE, DeleteFileW, FILE_RENAME_INFO, FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE,
        FileDispositionInfoEx, FileRenameInfoEx, MOVEFILE_REPLACE_EXISTING, MoveFileExW, SetFileInformationByHandle,
    };

    const RENAME_REPLACE_IF_EXISTS: u32 = 0x1;
    const RENAME_POSIX_SEMANTICS: u32 = 0x2;
    const DISPOSITION_DELETE: u32 = 0x1;
    const DISPOSITION_POSIX_SEMANTICS: u32 = 0x2;
    const SHARE_ALL: u32 = FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE;
    const SHARE_RW: u32 = FILE_SHARE_READ | FILE_SHARE_WRITE;

    fn code_name(code: i32) -> &'static str {
        match code {
            2 => "ERROR_FILE_NOT_FOUND",
            3 => "ERROR_PATH_NOT_FOUND",
            5 => "ERROR_ACCESS_DENIED",
            6 => "ERROR_INVALID_HANDLE",
            17 => "ERROR_NOT_SAME_DEVICE",
            32 => "ERROR_SHARING_VIOLATION",
            33 => "ERROR_LOCK_VIOLATION",
            50 => "ERROR_NOT_SUPPORTED",
            87 => "ERROR_INVALID_PARAMETER",
            145 => "ERROR_DIR_NOT_EMPTY",
            183 => "ERROR_ALREADY_EXISTS",
            1224 => "ERROR_USER_MAPPED_FILE",
            _ => "?",
        }
    }

    fn show(r: &io::Result<()>) -> String {
        match r {
            Ok(()) => "OK".into(),
            Err(e) => match e.raw_os_error() {
                Some(c) => format!("FAIL {c} {}", code_name(c)),
                None => format!("FAIL {e}"),
            },
        }
    }

    fn report(case: &str, r: &io::Result<()>) {
        println!("{case:<64} {}", show(r));
    }

    fn wide(p: &Path) -> Vec<u16> {
        OsStr::new(p).encode_wide().chain(Some(0)).collect()
    }

    /// `\\?\`-prefixed absolute path, as std hands to FileRenameInfoEx.
    fn verbatim(p: &Path) -> PathBuf {
        let abs = std::path::absolute(p).unwrap();
        let s = abs.as_os_str().to_string_lossy();
        if s.starts_with(r"\\?\") { abs } else { PathBuf::from(format!(r"\\?\{s}")) }
    }

    fn win32(ok: i32) -> io::Result<()> {
        if ok != 0 { Ok(()) } else { Err(io::Error::last_os_error()) }
    }

    fn put(p: &Path, bytes: &[u8]) {
        let _ = fs::remove_file(p);
        fs::write(p, bytes).unwrap();
    }

    fn open_share(p: &Path, share: u32) -> io::Result<File> {
        OpenOptions::new().read(true).share_mode(share).open(p)
    }

    fn map(f: &File) -> Mmap {
        // SAFETY: probe files are written once before mapping; changes behind the map are what is being measured.
        unsafe { Mmap::map(f) }.unwrap()
    }

    fn old_bytes(m: &Mmap) -> String {
        format!("mapping reads {:?}", String::from_utf8_lossy(&m[..]))
    }

    fn move_file_ex(from: &Path, to: &Path) -> io::Result<()> {
        // SAFETY: both strings are NUL-terminated and live across the call.
        win32(unsafe { MoveFileExW(wide(from).as_ptr(), wide(to).as_ptr(), MOVEFILE_REPLACE_EXISTING) })
    }

    fn delete_file_w(p: &Path) -> io::Result<()> {
        // SAFETY: NUL-terminated path.
        win32(unsafe { DeleteFileW(wide(p).as_ptr()) })
    }

    fn posix_rename(from: &Path, to: &Path) -> io::Result<()> {
        let src = OpenOptions::new().access_mode(DELETE).share_mode(SHARE_ALL).open(from)?;
        let name: Vec<u16> = OsStr::new(&verbatim(to)).encode_wide().collect();
        let head = std::mem::offset_of!(FILE_RENAME_INFO, FileName);
        let size = head + name.len() * 2;
        let mut buf = vec![0u64; size.div_ceil(8) + 1];
        let info = buf.as_mut_ptr().cast::<FILE_RENAME_INFO>();
        // SAFETY: buf is 8-aligned and large enough for the header plus the name.
        unsafe {
            (*info).Anonymous.Flags = RENAME_REPLACE_IF_EXISTS | RENAME_POSIX_SEMANTICS;
            (*info).RootDirectory = std::ptr::null_mut();
            (*info).FileNameLength = (name.len() * 2) as u32;
            std::ptr::copy_nonoverlapping(name.as_ptr(), (*info).FileName.as_mut_ptr(), name.len());
            win32(SetFileInformationByHandle(src.as_raw_handle() as HANDLE, FileRenameInfoEx, info.cast(), size as u32))
        }
    }

    fn posix_delete(p: &Path) -> io::Result<()> {
        let f = OpenOptions::new().access_mode(DELETE).share_mode(SHARE_ALL).open(p)?;
        let flags: u32 = DISPOSITION_DELETE | DISPOSITION_POSIX_SEMANTICS;
        // SAFETY: FILE_DISPOSITION_INFO_EX is a single u32.
        win32(unsafe {
            SetFileInformationByHandle(f.as_raw_handle() as HANDLE, FileDispositionInfoEx, (&raw const flags).cast(), 4)
        })
    }

    type Op = fn(&Path, &Path) -> io::Result<()>;

    fn std_rename(a: &Path, b: &Path) -> io::Result<()> {
        fs::rename(a, b)
    }

    fn std_remove(_: &Path, b: &Path) -> io::Result<()> {
        fs::remove_file(b)
    }

    fn delete_w(_: &Path, b: &Path) -> io::Result<()> {
        delete_file_w(b)
    }

    fn posix_del(_: &Path, b: &Path) -> io::Result<()> {
        posix_delete(b)
    }

    const OPS: [(&str, Op); 6] = [
        ("std::fs::rename over", std_rename),
        ("MoveFileExW(REPLACE_EXISTING) over", move_file_ex),
        ("FileRenameInfoEx POSIX|REPLACE over", posix_rename),
        ("std::fs::remove_file", std_remove),
        ("DeleteFileW", delete_w),
        ("FileDispositionInfoEx DELETE|POSIX", posix_del),
    ];

    #[derive(Clone, Copy)]
    enum Hold {
        /// mapped, the file handle still open (ffi/owner.rs)
        MappedOpen(u32),
        /// mapped, the handle closed right after mapping (ffi/mapped.rs `map`)
        MappedClosed,
        /// open, not mapped
        Open(u32),
    }

    fn hold_name(h: Hold) -> String {
        let share = |s: u32| {
            if s == SHARE_ALL {
                "share R|W|D"
            } else if s == SHARE_RW {
                "share R|W"
            } else {
                "share ?"
            }
        };
        match h {
            Hold::MappedOpen(s) => format!("mapped+open({})", share(s)),
            Hold::MappedClosed => "mapped, handle closed".into(),
            Hold::Open(s) => format!("open({})", share(s)),
        }
    }

    /// Target holds "OLD"; a fresh "NEW" file is the rename source. Returns what the old view reads afterwards.
    fn file_cases(dir: &Path) {
        println!("\n== rename/delete while the target is mapped or open ==");
        let holds = [
            Hold::MappedOpen(SHARE_ALL),
            Hold::MappedOpen(SHARE_RW),
            Hold::MappedClosed,
            Hold::Open(SHARE_RW),
            Hold::Open(SHARE_ALL),
        ];
        for h in holds {
            for (i, (op_name, op)) in OPS.iter().enumerate() {
                let target = dir.join(format!("t{i}.bin"));
                let src = dir.join(format!("s{i}.bin"));
                put(&target, b"OLD");
                put(&src, b"NEW");
                let (file, view) = match h {
                    Hold::MappedOpen(s) => {
                        let f = open_share(&target, s).unwrap();
                        let m = map(&f);
                        (Some(f), Some(m))
                    }
                    Hold::MappedClosed => {
                        let f = open_share(&target, SHARE_ALL).unwrap();
                        let m = map(&f);
                        drop(f);
                        (None, Some(m))
                    }
                    Hold::Open(s) => (Some(open_share(&target, s).unwrap()), None),
                };
                let r = op(&src, &target);
                let mut line = format!("{:<28} {op_name}", hold_name(h));
                if r.is_ok() {
                    let now = fs::read(&target).map(|b| String::from_utf8_lossy(&b).into_owned());
                    line = format!("{line} [path now {:?}", now.unwrap_or_else(|e| format!("<{e}>")));
                    if let Some(m) = &view {
                        line = format!("{line}; {}", old_bytes(m));
                    }
                    line.push(']');
                }
                report(&line, &r);
                // (h) once the view and handle are gone the same replace goes through
                if r.is_err() {
                    drop(view);
                    drop(file);
                    let again = op(&src, &target);
                    report(&format!("{:<28} {op_name} after unmap+close", ""), &again);
                }
                let _ = fs::remove_file(&target);
                let _ = fs::remove_file(&src);
            }
        }
    }

    fn truncate_cases(dir: &Path) {
        println!("\n== writing to a mapped file ==");
        let p = dir.join("w.bin");
        put(&p, b"OLDOLDOLD");
        let f = open_share(&p, SHARE_ALL).unwrap();
        let m = map(&f);
        drop(f);
        let shrink = OpenOptions::new().write(true).open(&p).and_then(|f| f.set_len(3));
        report("mapped, handle closed: set_len(3) shrink", &shrink);
        let grow = OpenOptions::new().write(true).open(&p).and_then(|f| f.set_len(64));
        report("mapped, handle closed: set_len(64) grow", &grow);
        let append = OpenOptions::new().append(true).open(&p).and_then(|mut f| f.write_all(b"MORE"));
        report("mapped, handle closed: append write", &append);
        let create = File::create(&p).map(|_| ());
        report("mapped, handle closed: File::create (truncate to 0)", &create);
        println!("{:<64} {}", "  view afterwards", old_bytes(&m));
        drop(m);
        let _ = fs::remove_file(&p);
    }

    fn dir_cases(dir: &Path) {
        println!("\n== renaming the directory that holds a mapped/open file ==");
        let cases: [(&str, Option<Hold>); 5] = [
            ("nothing open inside", None),
            ("file inside mapped+open(share R|W|D)", Some(Hold::MappedOpen(SHARE_ALL))),
            ("file inside mapped, handle closed", Some(Hold::MappedClosed)),
            ("file inside open(share R|W|D)", Some(Hold::Open(SHARE_ALL))),
            ("file inside open(share R|W)", Some(Hold::Open(SHARE_RW))),
        ];
        for (i, (name, h)) in cases.iter().enumerate() {
            let a = dir.join(format!("d{i}"));
            let b = dir.join(format!("d{i}-renamed"));
            let _ = fs::remove_dir_all(&a);
            let _ = fs::remove_dir_all(&b);
            fs::create_dir(&a).unwrap();
            let inner = a.join("x.bin");
            put(&inner, b"OLD");
            let mut keep: (Option<File>, Option<Mmap>) = (None, None);
            match h {
                Some(Hold::MappedOpen(s)) => {
                    let f = open_share(&inner, *s).unwrap();
                    keep.1 = Some(map(&f));
                    keep.0 = Some(f);
                }
                Some(Hold::MappedClosed) => keep.1 = Some(map(&open_share(&inner, SHARE_ALL).unwrap())),
                Some(Hold::Open(s)) => keep.0 = Some(open_share(&inner, *s).unwrap()),
                None => {}
            }
            report(&format!("dir rename, {name}"), &fs::rename(&a, &b));
            let posix = if a.exists() { posix_rename(&a, &b) } else { Ok(()) };
            if a.exists() || posix.is_err() {
                report(&format!("dir FileRenameInfoEx POSIX, {name}"), &posix);
            }
            drop(keep);
            let _ = fs::remove_dir_all(&a);
            let _ = fs::remove_dir_all(&b);
        }
    }

    fn try_lock(f: &File) -> io::Result<()> {
        match f.try_lock() {
            Ok(()) => Ok(()),
            Err(TryLockError::WouldBlock) => Err(io::Error::new(io::ErrorKind::WouldBlock, "WouldBlock")),
            Err(TryLockError::Error(e)) => Err(e),
        }
    }

    fn lock_cases(dir: &Path) {
        println!("\n== File::try_lock (LockFileEx) ==");
        let p = dir.join("lock");
        put(&p, b"");
        let h1 = OpenOptions::new().read(true).write(true).open(&p).unwrap();
        let h2 = OpenOptions::new().read(true).write(true).open(&p).unwrap();
        report("handle 1 try_lock", &try_lock(&h1));
        report("handle 2 (same process) try_lock while 1 holds", &try_lock(&h2));
        report("handle 1 try_lock again (already holds)", &try_lock(&h1));
        drop(h1);
        report("handle 2 try_lock after handle 1 closed", &try_lock(&h2));
        drop(h2);

        let me = std::env::current_exe().unwrap();
        for round in 1..=5 {
            let mut child = Command::new(&me).arg("hold-lock").arg(&p).stdout(Stdio::piped()).spawn().unwrap();
            let mut line = String::new();
            BufReader::new(child.stdout.take().unwrap()).read_line(&mut line).unwrap();
            assert_eq!(line.trim(), "locked");
            let mine = OpenOptions::new().read(true).write(true).open(&p).unwrap();
            let blocked = try_lock(&mine);
            let t0 = Instant::now();
            child.kill().unwrap(); // TerminateProcess
            let mut tries = 0u32;
            let released = loop {
                tries += 1;
                if try_lock(&mine).is_ok() {
                    break Some(t0.elapsed());
                }
                if t0.elapsed() > Duration::from_secs(30) {
                    break None;
                }
                std::thread::sleep(Duration::from_micros(200));
            };
            let waited = child.wait().map(|_| t0.elapsed());
            println!(
                "lock held by child #{round}: parent try_lock {}; killed -> parent gets it after {} ({tries} tries; child reaped at {:?})",
                show(&blocked),
                released.map_or("NEVER (30 s)".into(), |d| format!("{:.3} ms", d.as_secs_f64() * 1e3)),
                waited.ok()
            );
        }
        let _ = fs::remove_file(&p);
    }

    fn hold_lock(p: &str) {
        let f = OpenOptions::new().read(true).write(true).open(p).unwrap();
        f.lock().unwrap();
        println!("locked");
        io::stdout().flush().unwrap();
        std::thread::sleep(Duration::from_secs(600));
    }

    pub fn main() {
        let args: Vec<String> = std::env::args().collect();
        if args.get(1).map(String::as_str) == Some("hold-lock") {
            hold_lock(&args[2]);
            return;
        }
        let base = args.get(1).map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
        let dir = base.join(format!("youmo-fileprobe-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        println!("youmo-fileprobe in {}", dir.display());
        println!("std::fs::File::open share mode: FILE_SHARE_READ|WRITE|DELETE (std's OpenOptions default)");
        // An open with no FILE_SHARE_DELETE fails while a std handle with DELETE access is open, and vice versa:
        // confirms std's default includes FILE_SHARE_DELETE.
        let p = dir.join("share.bin");
        put(&p, b"x");
        let std_handle = File::open(&p).unwrap();
        let del = OpenOptions::new().access_mode(DELETE).share_mode(SHARE_ALL).open(&p).map(|_| ());
        report("open DELETE access while a std File::open handle is open", &del);
        drop(std_handle);
        let _ = fs::remove_file(&p);
        file_cases(&dir);
        truncate_cases(&dir);
        dir_cases(&dir);
        lock_cases(&dir);
        let _ = fs::remove_dir_all(&dir);
        println!("\ndone");
    }
}
