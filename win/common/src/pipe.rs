//! One end of the typing pipe: whole frames, each read or write with its own time limit.

use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use windows::Win32::Foundation::{ERROR_IO_PENDING, HANDLE, WAIT_OBJECT_0};
use windows::Win32::Storage::FileSystem::{ReadFile, WriteFile};
use windows::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};
use windows::Win32::System::Threading::{CreateEventW, INFINITE, ResetEvent, WaitForSingleObject};
use windows::core::{PCWSTR, Result};
use youmo_wire::link::Pipe;
use youmo_wire::message::frame_length;

/// Waits as long as it takes.
pub const FOREVER: u64 = u64::MAX;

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

    /// Runs one overlapped operation to its end or the time limit; the bytes it moved. What it reads or writes must
    /// outlive the call, which is done with it on return.
    pub fn run(&self, wait_ms: u64, start: impl FnOnce(HANDLE, *mut OVERLAPPED) -> Result<()>) -> Option<u32> {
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
