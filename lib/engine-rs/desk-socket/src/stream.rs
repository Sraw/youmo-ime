//! A connection over a Unix socket, its other end this user's.

use crate::folder;
use crate::system::{now_ms, user};
use std::io::{self, Read};
use std::os::fd::AsRawFd;
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::time::Duration;
use youmo_wire::link::{FOREVER, Pipe};
use youmo_wire::message::frame_length;

pub struct Socket(UnixStream);

impl Socket {
    /// Connects to the engine's socket `name` in `dir`. Err: nobody listens there, or not one of this user's.
    pub fn connect(dir: &Path, name: &str) -> Result<Socket, String> {
        folder::ours(dir)?;
        let at = dir.join(name);
        Socket::of(UnixStream::connect(&at).map_err(|e| e.kind().to_string())?)
    }

    /// Connects to `name` in `run`, or else where the engine that has the folder `data` says its sockets are: a user in
    /// two sessions may have two of the first, and has one engine.
    pub fn reach(run: &Path, data: &Path, name: &str) -> Result<Socket, String> {
        Socket::connect(run, name).or_else(|why| match folder::told(data) {
            Some(other) if other != run => Socket::connect(&other, name),
            _ => Err(why),
        })
    }

    /// Err: the other end is another user's.
    pub(crate) fn of(stream: UnixStream) -> Result<Socket, String> {
        match peer(&stream) {
            Ok(uid) if uid == user() => Ok(Socket(stream)),
            Ok(uid) => Err(format!("user {uid}'s")),
            Err(e) => Err(e.kind().to_string()),
        }
    }
}

// a wait set on the socket: macOS refuses one whose other end is gone, and what that sent before is still to be read
fn set(done: io::Result<()>) -> Option<()> {
    match done {
        Err(e) if e.raw_os_error() == Some(libc::EINVAL) => Some(()),
        done => done.ok(),
    }
}

// what a call may still wait, or None as it is over
fn left(until: u64) -> Option<Option<Duration>> {
    if until == FOREVER {
        return Some(None);
    }
    until.checked_sub(now_ms()).filter(|&ms| ms > 0).map(|ms| Some(Duration::from_millis(ms)))
}

impl Pipe for Socket {
    fn send(&mut self, mut frame: &[u8], wait_ms: u64) -> Option<()> {
        let until = now_ms().saturating_add(wait_ms);
        while !frame.is_empty() {
            set(self.0.set_write_timeout(left(until)?))?;
            // SAFETY: the pointer and length are `frame`'s.
            let n = unsafe { libc::send(self.0.as_raw_fd(), frame.as_ptr().cast(), frame.len(), QUIET) };
            match usize::try_from(n) {
                Ok(n) => frame = &frame[n..],
                Err(_) if io::Error::last_os_error().kind() == io::ErrorKind::Interrupted => {}
                Err(_) => return None,
            }
        }
        Some(())
    }

    fn receive(&mut self, wait_ms: u64) -> Option<Vec<u8>> {
        let until = now_ms().saturating_add(wait_ms);
        let mut fill = |mut to: &mut [u8]| {
            while !to.is_empty() {
                set(self.0.set_read_timeout(left(until)?))?;
                match self.0.read(to) {
                    Ok(0) => return None,
                    Ok(n) => to = &mut to[n..],
                    Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                    Err(_) => return None,
                }
            }
            Some(())
        };
        let mut head = [0; 4];
        fill(&mut head)?;
        let mut bytes = vec![0; frame_length(head)?];
        fill(&mut bytes)?;
        Some(bytes)
    }
}

// no SIGPIPE where the other end is gone: a shell is in a program that may not have it ignored
#[cfg(not(target_vendor = "apple"))]
const QUIET: i32 = libc::MSG_NOSIGNAL;
// macOS has it of the socket, and std sets it on each it makes; one accepted has it from its door
#[cfg(target_vendor = "apple")]
const QUIET: i32 = 0;

#[cfg(target_vendor = "apple")]
fn peer(stream: &UnixStream) -> io::Result<u32> {
    let (mut uid, mut gid) = (0, 0);
    // SAFETY: a socket of this process, and two numbers the call writes.
    match unsafe { libc::getpeereid(stream.as_raw_fd(), &mut uid, &mut gid) } {
        0 => Ok(uid),
        _ => Err(io::Error::last_os_error()),
    }
}

#[cfg(not(target_vendor = "apple"))]
fn peer(stream: &UnixStream) -> io::Result<u32> {
    let mut who = libc::ucred { pid: 0, uid: 0, gid: 0 };
    let mut long = size_of::<libc::ucred>() as libc::socklen_t;
    // SAFETY: a socket of this process, and `who` with its own size.
    let done = unsafe {
        let to = (&raw mut who).cast();
        libc::getsockopt(stream.as_raw_fd(), libc::SOL_SOCKET, libc::SO_PEERCRED, to, &mut long)
    };
    if done == 0 { Ok(who.uid) } else { Err(io::Error::last_os_error()) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::time::Instant;

    fn pair() -> (Socket, UnixStream) {
        let (a, b) = UnixStream::pair().unwrap();
        (Socket::of(a).unwrap(), b)
    }

    #[test]
    fn the_other_end_is_known_by_its_user() {
        let (a, _b) = UnixStream::pair().unwrap();
        assert_eq!(peer(&a).unwrap(), user());
    }

    #[test]
    fn a_frame_in_pieces_is_one_and_one_that_never_ends_is_given_up_in_time() {
        let (mut mine, mut theirs) = pair();
        let long = vec![7_u8; 60_000];
        let frame = [&(long.len() as u32).to_le_bytes()[..], &long].concat();
        let sent = std::thread::spawn(move || {
            for part in frame.chunks(9_000) {
                theirs.write_all(part).unwrap();
                std::thread::sleep(Duration::from_millis(1));
            }
            theirs.write_all(&[9, 0, 0, 0, 1]).unwrap();
            theirs
        });
        assert_eq!(mine.receive(5_000), Some(long));
        let theirs = sent.join().unwrap();
        let start = Instant::now();
        assert_eq!(mine.receive(100), None);
        assert!((90..3_000).contains(&start.elapsed().as_millis()));
        drop(theirs);
    }

    #[test]
    fn what_one_that_is_gone_sent_before_is_read() {
        let (mut mine, mut theirs) = pair();
        theirs.write_all(&[2, 0, 0, 0, 7, 8]).unwrap();
        drop(theirs);
        assert_eq!(mine.receive(1_000), Some(vec![7, 8]));
        assert_eq!(mine.receive(1_000), None);
    }

    #[test]
    fn a_reader_that_reads_nothing_costs_a_sender_its_wait_and_one_gone_no_signal() {
        // accepted, as an engine's end is
        let dir = tempfile::tempdir_in("/tmp").unwrap();
        let door = std::os::unix::net::UnixListener::bind(dir.path().join("s")).unwrap();
        let theirs = UnixStream::connect(dir.path().join("s")).unwrap();
        let mut mine = Socket::of(door.accept().unwrap().0).unwrap();
        let start = Instant::now();
        let much = vec![0; 16 << 20];
        assert_eq!(mine.send(&much, 100), None);
        assert!(start.elapsed() < Duration::from_secs(3));
        drop(theirs);
        // SAFETY: the signal as it is for a program that never thought of it, put back after.
        unsafe {
            let was = libc::signal(libc::SIGPIPE, libc::SIG_DFL);
            assert_eq!(mine.send(b"gone", 100), None);
            libc::signal(libc::SIGPIPE, was);
        }
    }
}
