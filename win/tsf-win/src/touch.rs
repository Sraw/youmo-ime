//! The keyboard on the screen: which of its layouts suits this input method, and where it is, so the candidates keep out
//! from under it.

use crate::guard;
use crate::module::{self, Alive};
use crate::register::SERVICE;
use crate::window::posted;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{E_INVALIDARG, E_NOINTERFACE, HWND, LPARAM, RECT, WPARAM};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyboardState, ToUnicode, VK_NEXT, VK_PACKET, VK_PRIOR};
use windows::Win32::UI::Shell::{FrameworkInputPane, IFrameworkInputPane};
use windows::Win32::UI::TextServices::{
    ITfFnGetPreferredTouchKeyboardLayout, ITfFnGetPreferredTouchKeyboardLayout_Impl, ITfFunction, ITfFunction_Impl,
    ITfFunctionProvider, ITfFunctionProvider_Impl, ITfSourceSingle, ITfThreadMgr, TKBL_OPT_SIMPLIFIED_CHINESE_PINYIN,
    TKBLT_OPTIMIZED, TKBLayoutType,
};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;
use windows::core::{BSTR, GUID, IUnknown, IUnknownImpl, Interface, Result, implement};

// what its keys for the pages type
const NEXT_PAGE: u16 = 0xf003;
const PREVIOUS_PAGE: u16 = 0xf004;

#[implement(ITfFunctionProvider, ITfFnGetPreferredTouchKeyboardLayout, ITfFunction)]
struct Prefers {
    _alive: Alive,
}

/// Has Windows ask which layout the keyboard on the screen is to have; until [unadvise].
pub fn advise(manager: &ITfThreadMgr, client: u32) -> Result<()> {
    let provider = provider();
    // SAFETY: let go in [unadvise].
    unsafe { manager.cast::<ITfSourceSingle>()?.AdviseSingleSink(client, &ITfFunctionProvider::IID, &provider) }
}

pub fn unadvise(manager: &ITfThreadMgr, client: u32) {
    // SAFETY: what [advise] gave.
    let _ = manager
        .cast::<ITfSourceSingle>()
        .and_then(|s| unsafe { s.UnadviseSingleSink(client, &ITfFunctionProvider::IID) });
}

pub fn provider() -> ITfFunctionProvider {
    Prefers { _alive: Alive::new() }.into()
}

impl ITfFunctionProvider_Impl for Prefers_Impl {
    fn GetType(&self) -> Result<GUID> {
        Ok(SERVICE)
    }

    fn GetDescription(&self) -> Result<BSTR> {
        guard(|| Ok(BSTR::from("幽默输入法")))
    }

    fn GetFunction(&self, of: *const GUID, id: *const GUID) -> Result<IUnknown> {
        guard(|| {
            // SAFETY: null is refused.
            let (of, id) = unsafe { (of.as_ref().ok_or(E_INVALIDARG)?, id.as_ref().ok_or(E_INVALIDARG)?) };
            if *of == GUID::zeroed() && *id == ITfFnGetPreferredTouchKeyboardLayout::IID {
                Ok(self.to_interface::<ITfFnGetPreferredTouchKeyboardLayout>().into())
            } else {
                Err(E_NOINTERFACE.into())
            }
        })
    }
}

impl ITfFunction_Impl for Prefers_Impl {
    fn GetDisplayName(&self) -> Result<BSTR> {
        guard(|| Ok(BSTR::from("幽默输入法")))
    }
}

impl ITfFnGetPreferredTouchKeyboardLayout_Impl for Prefers_Impl {
    fn GetLayout(&self, kind: *mut TKBLayoutType, id: *const u16) -> Result<()> {
        guard(|| {
            // SAFETY: both out parameters, though the second is declared as none; null is refused.
            unsafe {
                *kind.as_mut().ok_or(E_INVALIDARG)? = TKBLT_OPTIMIZED;
                *id.cast_mut().as_mut().ok_or(E_INVALIDARG)? = TKBL_OPT_SIMPLIFIED_CHINESE_PINYIN as u16;
            }
            Ok(())
        })
    }
}

// no thread for every word begun
const OFTEN: Duration = Duration::from_secs(1);

/// Where it is, by Windows' word. The shell is another process, which takes a few ms to say and may hang, so it is asked
/// on a thread of its own and the window is put anew where that changes anything.
#[derive(Clone, Default)]
pub struct Pane(Arc<Mutex<Asked>>);

#[derive(Default)]
struct Asked {
    asking: bool,
    at: Option<Instant>,
    place: Option<(i32, i32, i32, i32)>,
}

impl Pane {
    fn asked(&self) -> MutexGuard<'_, Asked> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// As last told; None where it is not up.
    pub fn place(&self) -> Option<RECT> {
        self.asked().place.map(|(left, top, right, bottom)| RECT { left, top, right, bottom })
    }

    /// `window` gets [posted]'s `moved` where it is in another place than [place](Self::place) says.
    pub fn ask(&self, window: HWND) {
        {
            let mut asked = self.asked();
            if asked.asking || asked.at.is_some_and(|at| at.elapsed() < OFTEN) {
                return;
            }
            (asked.asking, asked.at) = (true, Some(Instant::now()));
        }
        let (pane, window) = (self.clone(), window.0 as usize);
        let asks = module::spawn(move || {
            let place = std::panic::catch_unwind(there).ok().flatten().map(|r| (r.left, r.top, r.right, r.bottom));
            let mut asked = pane.asked();
            asked.asking = false;
            if std::mem::replace(&mut asked.place, place) != place {
                // SAFETY: our window's message; one that is gone refuses it.
                let _ = unsafe { PostMessageW(Some(HWND(window as _)), posted().moved, WPARAM(0), LPARAM(0)) };
            }
        });
        if asks.is_err() {
            self.asked().asking = false;
        }
    }
}

fn there() -> Option<RECT> {
    // SAFETY: COM is let go as often as it is taken, after what was made with it; a plain question.
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED).ok().ok()?;
        let pane: Result<IFrameworkInputPane> = CoCreateInstance(&FrameworkInputPane, None, CLSCTX_INPROC_SERVER);
        let place = pane.and_then(|p| p.Location());
        CoUninitialize();
        place.ok().filter(|p| p.right > p.left && p.bottom > p.top)
    }
}

/// The key that turns a page in place of `key`, where that is one of the keyboard on the screen's for it.
pub fn page_key(key: u16) -> Option<u16> {
    if key != VK_PACKET.0 {
        return None;
    }
    let (mut state, mut typed) = ([0; 256], [0; 2]);
    // SAFETY: the thread's own keyboard; buffers with their lengths.
    let length = unsafe {
        GetKeyboardState(&mut state).ok()?;
        ToUnicode(key.into(), 0, Some(&state), &mut typed, 0)
    };
    match typed[0] {
        NEXT_PAGE if length == 1 => Some(VK_NEXT.0),
        PREVIOUS_PAGE if length == 1 => Some(VK_PRIOR.0),
        _ => None,
    }
}
