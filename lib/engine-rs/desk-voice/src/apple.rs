//! macOS's microphone: an audio queue of the system's input device, in the recognizers' format.

use std::ffi::{CStr, c_char, c_void};
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use crate::mic::{Device, Lost, Sink};

type Id = *mut c_void;

#[repr(C)]
struct Format {
    rate: f64,
    id: u32,
    flags: u32,
    packet_bytes: u32,
    packet_frames: u32,
    frame_bytes: u32,
    channels: u32,
    bits: u32,
    reserved: u32,
}

#[repr(C)]
struct Buffer {
    capacity: u32,
    data: *const i16,
    bytes: u32,
    // its user's, and the packets'
}

type Heard = extern "C" fn(*mut c_void, Id, *mut Buffer, *const c_void, u32, *const c_void);

#[link(name = "AudioToolbox", kind = "framework")]
unsafe extern "C" {
    fn AudioQueueNewInput(
        f: *const Format,
        heard: Heard,
        user: *mut c_void,
        run: Id,
        mode: Id,
        flags: u32,
        to: *mut Id,
    ) -> i32;
    fn AudioQueueAllocateBuffer(queue: Id, bytes: u32, to: *mut *mut Buffer) -> i32;
    fn AudioQueueEnqueueBuffer(queue: Id, buffer: *mut Buffer, packets: u32, of: *const c_void) -> i32;
    fn AudioQueueStart(queue: Id, at: *const c_void) -> i32;
    fn AudioQueueDispose(queue: Id, now: u8) -> i32;
}

#[link(name = "AVFoundation", kind = "framework")]
unsafe extern "C" {
    static AVMediaTypeAudio: Id;
}

#[link(name = "objc")]
unsafe extern "C" {
    static _NSConcreteStackBlock: [Id; 32];
    fn objc_getClass(name: *const c_char) -> Id;
    fn sel_registerName(name: *const c_char) -> Id;
    fn objc_msgSend();
}

// a block that takes a BOOL and holds one pointer
#[repr(C)]
struct Block {
    isa: *const c_void,
    flags: i32,
    reserved: i32,
    call: extern "C" fn(*const Block, i8),
    about: *const [usize; 2],
    to: *const Sink2,
}
type Sink2 = std::sync::mpsc::Sender<bool>;
static ABOUT: [usize; 2] = [0, size_of::<Block>()];

extern "C" fn answered(block: *const Block, yes: i8) {
    // SAFETY: made in [ask], called once
    let to = unsafe { Box::from_raw((*block).to.cast_mut()) };
    let _ = to.send(yes != 0);
}

fn send(name: &CStr) -> (Id, Id, unsafe extern "C" fn()) {
    // SAFETY: a class of the framework linked above
    unsafe { (objc_getClass(c"AVCaptureDevice".as_ptr()), sel_registerName(name.as_ptr()), objc_msgSend) }
}

const DENIED: &str = "没有允许用麦克风：系统设置 → 隐私与安全性 → 麦克风，打开幽默输入法";
const NONE: &str = "没有找到麦克风";
const ASKING: &str = "允许用麦克风后再按一次";

// the system asks the user where nobody did
fn allowed(on: &dyn Fn() -> bool) -> Result<(), String> {
    let (class, status, call) = send(c"authorizationStatusForMediaType:");
    // SAFETY: the method's own signature
    let status = unsafe {
        std::mem::transmute::<unsafe extern "C" fn(), unsafe extern "C" fn(Id, Id, Id) -> isize>(call)(
            class,
            status,
            AVMediaTypeAudio,
        )
    };
    match status {
        3 => return Ok(()),
        0 => {}
        _ => return Err(DENIED.into()),
    }
    let (to, answer) = channel::<bool>();
    let (class, request, call) = send(c"requestAccessForMediaType:completionHandler:");
    let block = Block {
        isa: (&raw const _NSConcreteStackBlock).cast(),
        flags: 0,
        reserved: 0,
        call: answered,
        about: &ABOUT,
        to: Box::into_raw(Box::new(to)),
    };
    // SAFETY: the method's own signature; it copies the block, which needs no more than its bytes copied
    unsafe {
        std::mem::transmute::<unsafe extern "C" fn(), unsafe extern "C" fn(Id, Id, Id, *const Block)>(call)(
            class,
            request,
            AVMediaTypeAudio,
            &block,
        );
    }
    while on() {
        match answer.recv_timeout(Duration::from_millis(100)) {
            Ok(true) => return Ok(()),
            Ok(false) | Err(RecvTimeoutError::Disconnected) => return Err(DENIED.into()),
            Err(RecvTimeoutError::Timeout) => {}
        }
    }
    // let go before the answer, which this talk cannot use any more
    Err(ASKING.into())
}

// the queue's number, and where its sound goes: the queue is given the number alone, which a call that comes late may have
static OPEN: Mutex<(usize, Option<Sink>)> = Mutex::new((0, None));

fn opened() -> MutexGuard<'static, (usize, Option<Sink>)> {
    OPEN.lock().unwrap_or_else(PoisonError::into_inner)
}

extern "C" fn heard(number: *mut c_void, queue: Id, buffer: *mut Buffer, _: *const c_void, _: u32, _: *const c_void) {
    // held to the end: the queue is disposed of only after its sink is taken away
    let open = opened();
    let (_, Some(sink)) = &*open else { return };
    if open.0 != number.addr() {
        return;
    }
    // SAFETY: so the queue is there, and the buffer is the callback's
    unsafe {
        let b = &*buffer;
        sink(std::slice::from_raw_parts(b.data, b.bytes as usize / 2));
        AudioQueueEnqueueBuffer(queue, buffer, 0, std::ptr::null());
    }
}

pub struct Microphone;

struct Recording {
    queue: Id,
}

// SAFETY: an audio queue may be disposed of on any thread
unsafe impl Send for Recording {}

impl Drop for Recording {
    fn drop(&mut self) {
        opened().1 = None;
        // SAFETY: made in [open]; a call still to come finds no sink
        unsafe { AudioQueueDispose(self.queue, 1) };
    }
}

impl Device for Microphone {
    fn open(&self, to: Sink, _: Lost, on: &dyn Fn() -> bool) -> Result<Box<dyn Send>, String> {
        allowed(on)?;
        const RATE: u32 = 16_000;
        let format = Format {
            rate: f64::from(RATE),
            id: u32::from_be_bytes(*b"lpcm"),
            // signed whole numbers, packed
            flags: 4 | 8,
            packet_bytes: 2,
            packet_frames: 1,
            frame_bytes: 2,
            channels: 1,
            bits: 16,
            reserved: 0,
        };
        let number = {
            let mut open = opened();
            *open = (open.0 + 1, Some(to));
            open.0
        };
        let mut queue = std::ptr::null_mut();
        // SAFETY: with no run loop given it calls on a thread of its own, and has a number for its user
        unsafe {
            let none = std::ptr::null_mut();
            if AudioQueueNewInput(&format, heard, std::ptr::without_provenance_mut(number), none, none, 0, &mut queue)
                != 0
            {
                opened().1 = None;
                return Err(NONE.into());
            }
            let recording = Recording { queue };
            for _ in 0..4 {
                let mut buffer = std::ptr::null_mut();
                // 40 ms
                if AudioQueueAllocateBuffer(queue, RATE / 25 * 2, &mut buffer) != 0
                    || AudioQueueEnqueueBuffer(queue, buffer, 0, std::ptr::null()) != 0
                {
                    return Err(NONE.into());
                }
            }
            if AudioQueueStart(queue, std::ptr::null()) != 0 {
                return Err(NONE.into());
            }
            Ok(Box::new(recording))
        }
    }
}
