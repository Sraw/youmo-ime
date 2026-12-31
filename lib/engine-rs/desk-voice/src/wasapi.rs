//! Windows' microphone: the system's input device in shared mode, brought to the recognizers' format by the system.

use std::sync::mpsc::channel;
use std::thread::JoinHandle;

use windows::Win32::Foundation::{CloseHandle, E_ACCESSDENIED, HANDLE, WAIT_OBJECT_0};
use windows::Win32::Media::Audio::{
    AUDCLNT_BUFFERFLAGS_SILENT, AUDCLNT_E_DEVICE_IN_USE, AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM,
    AUDCLNT_STREAMFLAGS_EVENTCALLBACK, AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY, IAudioCaptureClient, IAudioClient,
    IMMDeviceEnumerator, MMDeviceEnumerator, WAVE_FORMAT_PCM, WAVEFORMATEX, eCapture, eConsole,
};
use windows::Win32::System::Com::{CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize};
use windows::Win32::System::Threading::{CreateEventW, SetEvent, WaitForMultipleObjects};
use windows::core::{Error, Result as Windows};

use crate::mic::{Device, Lost, Sink};

const DENIED: &str = "麦克风被系统关着：设置 → 隐私和安全性 → 麦克风";
const TAKEN: &str = "麦克风被别的程序占着";
const NONE: &str = "没有找到麦克风";

const RATE: u32 = 16_000;
/// The system's own buffer, in 100 ns: sound waits there while this program does not get to run.
const BUFFER: i64 = 2_000_000;
/// A device that is gone may signal nothing any more: looked at anyway.
const LOOK_MS: u32 = 100;

pub struct Microphone;

struct Event(HANDLE);

// SAFETY: an event is any thread's
unsafe impl Send for Event {}
// SAFETY: as above
unsafe impl Sync for Event {}

impl Event {
    fn new() -> Windows<Event> {
        // SAFETY: no name and no descriptor
        unsafe { CreateEventW(None, false, false, None) }.map(Event)
    }
}

impl Drop for Event {
    fn drop(&mut self) {
        // SAFETY: made in [Event::new]
        let _ = unsafe { CloseHandle(self.0) };
    }
}

struct Recording {
    stop: std::sync::Arc<Event>,
    thread: Option<JoinHandle<()>>,
}

impl Drop for Recording {
    // back once it is closed
    fn drop(&mut self) {
        // SAFETY: the event is held here
        let _ = unsafe { SetEvent(self.stop.0) };
        let _ = self.thread.take().map(JoinHandle::join);
    }
}

impl Device for Microphone {
    fn open(&self, to: Sink, lost: Lost, _: &dyn Fn() -> bool) -> Result<Box<dyn Send>, String> {
        let stop = std::sync::Arc::new(Event::new().map_err(|e| why(&e))?);
        let (opened, answer) = channel();
        let stops = stop.clone();
        let thread = std::thread::spawn(move || {
            // SAFETY: this thread's own, let go as it ends
            let com = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
            let was = std::cell::Cell::new(false);
            let opens = || {
                was.set(true);
                let _ = opened.send(Ok(()));
            };
            if let Err(e) = record(&to, &stops, opens) {
                eprintln!("the microphone: {e}");
                if was.get() {
                    lost(why(&e));
                } else {
                    let _ = opened.send(Err(why(&e)));
                }
            }
            if com.is_ok() {
                // SAFETY: what was made with it is gone
                unsafe { CoUninitialize() };
            }
        });
        let recording = Recording { stop, thread: Some(thread) };
        answer.recv().unwrap_or(Err(NONE)).map(|()| Box::new(recording) as Box<dyn Send>).map_err(str::to_owned)
    }
}

fn why(e: &Error) -> &'static str {
    match e.code() {
        E_ACCESSDENIED => DENIED,
        AUDCLNT_E_DEVICE_IN_USE => TAKEN,
        _ => NONE,
    }
}

fn record(to: &Sink, stop: &Event, opened: impl FnOnce()) -> Windows<()> {
    let format = WAVEFORMATEX {
        wFormatTag: WAVE_FORMAT_PCM as u16,
        nChannels: 1,
        nSamplesPerSec: RATE,
        nAvgBytesPerSec: RATE * 2,
        nBlockAlign: 2,
        wBitsPerSample: 16,
        cbSize: 0,
    };
    let sound = Event::new()?;
    // SAFETY: on a thread that has COM; the format and the event outlive the calls that take them
    unsafe {
        let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let client: IAudioClient = devices.GetDefaultAudioEndpoint(eCapture, eConsole)?.Activate(CLSCTX_ALL, None)?;
        let flags = AUDCLNT_STREAMFLAGS_EVENTCALLBACK
            | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM
            | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;
        client.Initialize(AUDCLNT_SHAREMODE_SHARED, flags, BUFFER, 0, &format, None)?;
        client.SetEventHandle(sound.0)?;
        let captured: IAudioCaptureClient = client.GetService()?;
        client.Start()?;
        opened();
        // it ends with an error where the device is gone, and the sound with it, which is what is watched for
        let ended = loop {
            if WaitForMultipleObjects(&[stop.0, sound.0], false, LOOK_MS) == WAIT_OBJECT_0 {
                break Ok(());
            }
            if let Err(e) = take(&captured, to) {
                break Err(e);
            }
        };
        let _ = client.Stop();
        ended
    }
}

/// All that is there.
///
/// # Safety
/// `captured` is of a client in [record]'s format, on its thread.
unsafe fn take(captured: &IAudioCaptureClient, to: &Sink) -> Windows<()> {
    // SAFETY: the caller's
    unsafe {
        while captured.GetNextPacketSize()? > 0 {
            let (mut data, mut frames, mut flags) = (std::ptr::null_mut(), 0, 0);
            captured.GetBuffer(&mut data, &mut frames, &mut flags, None, None)?;
            if flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || data.is_null() {
                to(&vec![0; frames as usize]);
            } else {
                to(std::slice::from_raw_parts(data.cast::<i16>(), frames as usize));
            }
            captured.ReleaseBuffer(frames)?;
        }
    }
    Ok(())
}
