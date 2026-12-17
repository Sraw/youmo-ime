//! One end of a pipe of the engine's: whole frames, each read or write with its own time limit.

use crate::wide;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use windows::Win32::Foundation::{ERROR_IO_PENDING, HANDLE, WAIT_OBJECT_0};
use windows::Win32::Security::{PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_FLAG_FIRST_PIPE_INSTANCE, FILE_FLAG_OVERLAPPED, FILE_SHARE_MODE, OPEN_EXISTING,
    PIPE_ACCESS_DUPLEX, ReadFile, SECURITY_ANONYMOUS, SECURITY_SQOS_PRESENT, WriteFile,
};
use windows::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};
use windows::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, GetNamedPipeClientProcessId, PIPE_READMODE_BYTE,
    PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_WAIT,
};
use windows::Win32::System::Threading::{CreateEventW, INFINITE, ResetEvent, WaitForSingleObject};
use windows::core::{Error, PCWSTR, Result};
use youmo_wire::link::Pipe;
use youmo_wire::message::{MAX_FRAME, frame_length};

/// Waits as long as it takes.
pub const FOREVER: u64 = u64::MAX;

/// What the pipe lets a program in an app container have: to read, write, and see whose it is.
pub const ACCESS: u32 = 0x12019b;

/// The longest message in parts.
pub const MOST: usize = 16 << 20;

// either way, a page of candidates several times over
const BUFFER: u32 = 8192;

/// The engine's end of one connection: one of `most` there can be of `name`, the `first` one failing where any is there.
pub fn make(name: &str, access: PSECURITY_DESCRIPTOR, most: u32, first: bool) -> Result<End> {
    let name = wide(name);
    let attributes = SECURITY_ATTRIBUTES {
        nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: access.0,
        bInheritHandle: false.into(),
    };
    let mut open = PIPE_ACCESS_DUPLEX | FILE_FLAG_OVERLAPPED;
    if first {
        open |= FILE_FLAG_FIRST_PIPE_INSTANCE;
    }
    let mode = PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS;
    // SAFETY: the name and the attributes outlive the call; the handle is owned from here.
    let pipe = unsafe {
        let h = CreateNamedPipeW(PCWSTR(name.as_ptr()), open, mode, most, BUFFER, BUFFER, 0, Some(&attributes));
        if h.is_invalid() {
            return Err(Error::from_thread());
        }
        OwnedHandle::from_raw_handle(h.0)
    };
    End::new(pipe)
}

/// The other end, for a program.
pub fn open(name: &str) -> Result<End> {
    let name = wide(name);
    // whoever answers may not act as this program
    let flags = FILE_FLAG_OVERLAPPED | SECURITY_SQOS_PRESENT | SECURITY_ANONYMOUS;
    // SAFETY: the name outlives the call; the handle is owned from here.
    let pipe = unsafe {
        let h = CreateFileW(PCWSTR(name.as_ptr()), ACCESS, FILE_SHARE_MODE(0), None, OPEN_EXISTING, flags, None)?;
        OwnedHandle::from_raw_handle(h.0)
    };
    End::new(pipe)
}

pub struct End {
    pipe: OwnedHandle,
    event: OwnedHandle,
    // read past the last frame: two one-way messages can come in one read
    read: Vec<u8>,
}

impl End {
    /// `pipe` opened for overlapped I/O.
    pub fn new(pipe: OwnedHandle) -> Result<End> {
        // SAFETY: an unnamed event, owned from here.
        let event = unsafe { OwnedHandle::from_raw_handle(CreateEventW(None, true, false, PCWSTR::null())?.0) };
        Ok(End { pipe, event, read: Vec::new() })
    }

    pub fn handle(&self) -> HANDLE {
        HANDLE(self.pipe.as_raw_handle())
    }

    /// Waits for a caller, on the engine's end.
    pub fn accept(&self) {
        // one that came before the wait began is an error here, and there all the same, as the first read tells
        let _ = self.run(FOREVER, |pipe, o| unsafe { ConnectNamedPipe(pipe, Some(o)) });
    }

    /// The process that called, on the engine's end.
    pub fn caller(&self) -> Result<u32> {
        let mut process = 0;
        // SAFETY: an out parameter.
        unsafe { GetNamedPipeClientProcessId(self.handle(), &mut process)? };
        Ok(process)
    }

    /// A message of any length up to [MOST], in as many frames as it takes: each begins with whether more follow.
    pub fn send_long(&mut self, message: &[u8], wait_ms: u64) -> Option<()> {
        let parts = message.chunks(MAX_FRAME - 1).count().max(1);
        for (i, part) in message.chunks(MAX_FRAME - 1).chain(message.is_empty().then_some(&[][..])).enumerate() {
            let length = u32::try_from(part.len() + 1).ok()?.to_le_bytes();
            let frame = [&length[..], &[u8::from(i + 1 < parts)], part].concat();
            self.send(&frame, wait_ms)?;
        }
        Some(())
    }

    /// One [End::send_long] sent, its first frame waited for `wait_ms` and each other one for a second.
    pub fn receive_long(&mut self, wait_ms: u64) -> Option<Vec<u8>> {
        let (mut out, mut wait) = (Vec::new(), wait_ms);
        loop {
            let frame = self.receive(wait)?;
            let (more, part) = frame.split_first()?;
            out.extend(part);
            if *more == 0 {
                return Some(out);
            }
            if out.len() > MOST {
                return None;
            }
            wait = 1_000;
        }
    }

    /// The engine's end let go by its caller, to wait for another.
    pub fn disconnect(&mut self) {
        self.read.clear();
        // SAFETY: our own end. One nobody was at is as free.
        let _ = unsafe { DisconnectNamedPipe(self.handle()) };
    }

    // Runs one overlapped operation to its end or the time limit; the bytes it moved. What it reads or writes must
    // outlive the call, which is done with it on return.
    fn run(&self, wait_ms: u64, start: impl FnOnce(HANDLE, *mut OVERLAPPED) -> Result<()>) -> Option<u32> {
        let (pipe, event) = (self.handle(), HANDLE(self.event.as_raw_handle()));
        let mut overlapped = OVERLAPPED { hEvent: event, ..Default::default() };
        let mut moved = 0;
        // SAFETY: the OVERLAPPED lives until the operation has ended: cancelled, it is waited for all the same.
        unsafe {
            ResetEvent(event).ok()?;
            if let Err(e) = start(pipe, &mut overlapped)
                && e.code() != ERROR_IO_PENDING.to_hresult()
            {
                return None;
            }
            let wait = u32::try_from(wait_ms).unwrap_or(INFINITE);
            let in_time = WaitForSingleObject(event, wait) == WAIT_OBJECT_0;
            if !in_time {
                let _ = CancelIoEx(pipe, Some(&overlapped));
            }
            GetOverlappedResult(pipe, &overlapped, &mut moved, true).ok()?;
            in_time.then_some(moved)
        }
    }

    fn left(until: Option<u64>) -> Option<u64> {
        until.map_or(Some(FOREVER), |u| u.checked_sub(crate::now_ms()))
    }
}

fn until(wait_ms: u64) -> Option<u64> {
    (wait_ms != FOREVER).then(|| crate::now_ms() + wait_ms)
}

impl Pipe for End {
    fn send(&mut self, frame: &[u8], wait_ms: u64) -> Option<()> {
        let until = until(wait_ms);
        let mut rest = frame;
        while !rest.is_empty() {
            // SAFETY: `rest` outlives the operation, which `run` waits for.
            let sent = self.run(End::left(until)?, |pipe, o| unsafe { WriteFile(pipe, Some(rest), None, Some(o)) })?;
            rest = rest.get(sent as usize..).filter(|_| sent > 0)?;
        }
        Some(())
    }

    fn receive(&mut self, wait_ms: u64) -> Option<Vec<u8>> {
        let until = until(wait_ms);
        loop {
            if let Some(head) = self.read.first_chunk::<4>() {
                let end = 4 + frame_length(*head)?;
                if self.read.len() >= end {
                    let rest = self.read.split_off(end);
                    let frame = std::mem::replace(&mut self.read, rest);
                    return Some(frame[4..].to_vec());
                }
            }
            let mut buffer = [0; 4096];
            let read = {
                let room = &mut buffer;
                // SAFETY: `buffer` outlives the operation, which `run` waits for.
                self.run(End::left(until)?, |pipe, o| unsafe { ReadFile(pipe, Some(room), None, Some(o)) })?
            };
            self.read.extend(buffer.get(..read as usize).filter(|b| !b.is_empty())?);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::descriptor;
    use std::time::{Duration, Instant};

    fn ends(name: &str) -> (End, End) {
        let name = format!(r"\\.\pipe\youmo-test-{name}-{}", std::process::id());
        let access = descriptor("D:(A;;GA;;;WD)").unwrap();
        let engine = make(&name, access, 1, true).unwrap();
        assert!(make(&name, access, 1, true).is_err(), "there already");
        let program = open(&name).unwrap();
        (engine, program)
    }

    fn frame(bytes: &[u8]) -> Vec<u8> {
        [&(bytes.len() as u32).to_le_bytes()[..], bytes].concat()
    }

    #[test]
    fn two_frames_come_out_of_one_read_and_one_out_of_several() {
        let (mut engine, mut program) = ends("frames");
        program.send(&[frame(b"one"), frame(b"two")].concat(), 1_000).unwrap();
        assert_eq!(engine.receive(1_000).unwrap(), b"one");
        assert_eq!(engine.receive(0).unwrap(), b"two", "read along with the first");
        let long = vec![7; 20_000];
        let (head, rest) = (frame(&long)[..10_000].to_vec(), frame(&long)[10_000..].to_vec());
        let sends = std::thread::spawn(move || {
            program.send(&head, 1_000).unwrap();
            std::thread::sleep(Duration::from_millis(50));
            program.send(&rest, 1_000).unwrap();
            program
        });
        assert_eq!(engine.receive(1_000).unwrap(), long);
        sends.join().unwrap();
    }

    #[test]
    fn a_message_longer_than_a_frame_comes_whole() {
        let (mut engine, mut program) = ends("long");
        for length in [0, 1, MAX_FRAME - 1, MAX_FRAME, 300_000] {
            let sent: Vec<u8> = (0..length).map(|n| n as u8).collect();
            let message = sent.clone();
            let sends = std::thread::spawn(move || {
                program.send_long(&message, 2_000).unwrap();
                program
            });
            assert!(engine.receive_long(2_000).unwrap() == sent, "{length}");
            program = sends.join().unwrap();
        }
    }

    #[test]
    fn a_wait_ends_at_its_limit_and_what_comes_later_is_whole() {
        let (mut engine, mut program) = ends("limit");
        let half = frame(b"late");
        program.send(&half[..6], 1_000).unwrap();
        let start = Instant::now();
        assert!(engine.receive(100).is_none());
        let took = start.elapsed();
        assert!((80..1_000).contains(&took.as_millis()), "{took:?}");
        program.send(&half[6..], 1_000).unwrap();
        assert_eq!(engine.receive(1_000).unwrap(), b"late");
        // nobody reads it: the write waits no longer than it may
        assert!(program.send(&vec![0; 1 << 20], 100).is_none());
    }

    #[test]
    fn an_end_whose_other_is_gone_says_so_at_once_and_is_used_again() {
        let (mut engine, mut program) = ends("gone");
        program.send(&frame(b"half")[..5], 1_000).unwrap();
        drop(program);
        assert!(engine.receive(FOREVER).is_none());
        assert!(engine.send(&frame(b"x"), FOREVER).is_none());
        engine.disconnect();
        assert!(engine.read.is_empty());
        let (engine, mut program) = ends("engine-gone");
        drop(engine);
        assert!(program.receive(FOREVER).is_none());
    }

    #[test]
    fn a_frame_longer_than_any_message_ends_it() {
        let (mut engine, mut program) = ends("long");
        program.send(&u32::MAX.to_le_bytes(), 1_000).unwrap();
        assert!(engine.receive(1_000).is_none());
    }
}
