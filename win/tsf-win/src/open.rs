//! The system's own word for whether an input method is on: Ctrl+Space turns it, and so may a program. Here it is 中 or 英.

use crate::guard;
use crate::module::{Alive, Here};
use crate::switch;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, GetKeyState, VIRTUAL_KEY, VK_CONTROL, VK_SPACE};
use windows::Win32::UI::TextServices::{
    GUID_COMPARTMENT_KEYBOARD_INPUTMODE_CONVERSION, GUID_COMPARTMENT_KEYBOARD_OPENCLOSE, ITfCompartment,
    ITfCompartmentEventSink, ITfCompartmentEventSink_Impl, ITfCompartmentMgr, ITfSource, ITfThreadMgr,
    TF_CONVERSIONMODE_NATIVE,
};
use windows::Win32::UI::WindowsAndMessaging::{KillTimer, SetTimer};
use windows::core::{GUID, Interface, Result, implement};

type Changed = Box<dyn Fn()>;

#[implement(ITfCompartmentEventSink, Agile = false)]
struct Hears {
    changed: Here<Changed>,
    _alive: Alive,
}

impl ITfCompartmentEventSink_Impl for Hears_Impl {
    fn OnChange(&self, _: *const GUID) -> Result<()> {
        guard(|| {
            (self.changed)();
            Ok(())
        })
    }
}

/// One thread's.
#[derive(Clone)]
pub struct Open {
    open: ITfCompartment,
    mode: ITfCompartment,
    client: u32,
    heard: u32,
    now: Rc<Now>,
}

#[derive(Default)]
struct Now {
    // the switch as last heard of
    was: Cell<Option<bool>>,
    // it is being set here
    own: Cell<bool>,
    // closed by the user or a program: what opening it goes back to
    closed: Cell<Option<bool>>,
}

thread_local! {
    // what could not be set at once, and the timer that sets it
    static LATER: RefCell<Option<(usize, Open, bool)>> = const { RefCell::new(None) };
}

impl Open {
    /// `changed` runs at every change, this side's too.
    pub fn new(manager: &ITfThreadMgr, client: u32, changed: impl Fn() + 'static) -> Result<Open> {
        let sink: ITfCompartmentEventSink =
            Hears { changed: Here::new(Box::new(changed)), _alive: Alive::new() }.into();
        // SAFETY: plain calls; the sink is let go in `close`.
        unsafe {
            let all: ITfCompartmentMgr = manager.cast()?;
            let open = all.GetCompartment(&GUID_COMPARTMENT_KEYBOARD_OPENCLOSE)?;
            let mode = all.GetCompartment(&GUID_COMPARTMENT_KEYBOARD_INPUTMODE_CONVERSION)?;
            let heard = open.cast::<ITfSource>()?.AdviseSink(&ITfCompartmentEventSink::IID, &sink)?;
            let now = Rc::new(Now { was: Cell::new(number(&open).map(|v| v != 0)), ..Now::default() });
            Ok(Open { open, mode, client, heard, now })
        }
    }

    /// The switch as someone else has just turned it. None: this side did, or it is as it was.
    pub fn turned(&self) -> Option<bool> {
        let is = number(&self.open).map(|v| v != 0);
        let was = self.now.was.replace(is);
        is.filter(|_| was != is && !self.now.own.get())
    }

    /// What that says of 中 and 英, `shown` till now, and kept for the next.
    pub fn says(&self, open: bool, keys: bool, shown: bool) -> bool {
        let says = switch::says(open, keys, shown, self.now.closed.get());
        self.now.closed.set(says.closed);
        says.chinese
    }

    /// As the engine has it: open in both, but for one the user or a program closed, which is 英 already.
    pub fn set(&self, chinese: bool) {
        LATER.with_borrow_mut(|later| later.take().inspect(|l| stop(l.0)));
        if !self.put(chinese) {
            // Windows lets nothing be set while a change is being told of
            // SAFETY: a timer of this thread, stopped as it fires or as the switch is let go.
            let timer = unsafe { SetTimer(None, 0, 0, Some(put_later)) };
            LATER.set(Some((timer, self.clone(), chinese)));
        }
    }

    fn put(&self, chinese: bool) -> bool {
        if chinese {
            self.now.closed.set(None);
        }
        let mode = number(&self.mode).unwrap_or(0) & !(TF_CONVERSIONMODE_NATIVE as i32);
        let to = |of: &ITfCompartment, v: i32| {
            // SAFETY: a number, as these two take.
            number(of) == Some(v) || unsafe { of.SetValue(self.client, &VARIANT::from(v)) }.is_ok()
        };
        let own = self.now.own.replace(true);
        let told = to(&self.mode, mode | i32::from(chinese));
        let open = self.now.closed.get().is_some() || to(&self.open, 1);
        self.now.own.set(own);
        // where the change is told to nobody, the next one is not taken for none
        self.now.was.set(number(&self.open).map(|v| v != 0));
        told && open
    }

    pub fn close(&self) {
        LATER.with_borrow_mut(|later| later.take().inspect(|l| stop(l.0)));
        if let Ok(source) = self.open.cast::<ITfSource>() {
            // SAFETY: the cookie this source gave.
            let _ = unsafe { source.UnadviseSink(self.heard) };
        }
    }
}

fn stop(timer: usize) {
    // SAFETY: a timer of this thread.
    let _ = unsafe { KillTimer(None, timer) };
}

// once: one that still does not take it is left for the engine's next answer
extern "system" fn put_later(_: HWND, _: u32, timer: usize, _: u32) {
    let _ = guard(|| {
        stop(timer);
        if let Some((_, open, chinese)) = LATER.with_borrow_mut(|later| later.take_if(|l| l.0 == timer)) {
            open.put(chinese);
        }
        Ok(())
    });
}

/// Whether Ctrl+Space is held as the switch is turned: as of the message the thread is at, or by now.
pub fn by_keys() -> bool {
    // SAFETY: plain questions.
    let of_message = |key: VIRTUAL_KEY| unsafe { GetKeyState(key.0.into()) } < 0;
    // SAFETY: as above.
    let of_now = |key: VIRTUAL_KEY| unsafe { GetAsyncKeyState(key.0.into()) } < 0;
    let (message, now) =
        ([VK_CONTROL, VK_SPACE].into_iter().all(of_message), [VK_CONTROL, VK_SPACE].into_iter().all(of_now));
    youmo_win_common::diag::note(|| format!("the system's switch: Ctrl+Space held {message}, now {now}"));
    message || now
}

fn number(of: &ITfCompartment) -> Option<i32> {
    // SAFETY: a plain read.
    let value = unsafe { of.GetValue() }.ok()?;
    if value.is_empty() { None } else { i32::try_from(&value).ok() }
}
