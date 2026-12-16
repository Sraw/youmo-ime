//! The system's own word for whether an input method is on: Ctrl+Space turns it, and so may a program. Here it is 中 or 英.

use crate::guard;
use crate::module::{Alive, Here};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::TextServices::{
    GUID_COMPARTMENT_KEYBOARD_INPUTMODE_CONVERSION, GUID_COMPARTMENT_KEYBOARD_OPENCLOSE, ITfCompartment,
    ITfCompartmentEventSink, ITfCompartmentEventSink_Impl, ITfCompartmentMgr, ITfSource, ITfThreadMgr,
    TF_CONVERSIONMODE_NATIVE,
};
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
            Ok(Open { open, mode, client, heard })
        }
    }

    /// None: nobody has said yet.
    pub fn is(&self) -> Option<bool> {
        number(&self.open).map(|v| v != 0)
    }

    pub fn set(&self, chinese: bool) {
        let mode = number(&self.mode).unwrap_or(0) & !(TF_CONVERSIONMODE_NATIVE as i32);
        let to = |of: &ITfCompartment, v: i32| {
            if number(of) != Some(v) {
                // SAFETY: a number, as these two take.
                let _ = unsafe { of.SetValue(self.client, &VARIANT::from(v)) };
            }
        };
        to(&self.mode, mode | i32::from(chinese));
        to(&self.open, chinese.into());
    }

    pub fn close(&self) {
        if let Ok(source) = self.open.cast::<ITfSource>() {
            // SAFETY: the cookie this source gave.
            let _ = unsafe { source.UnadviseSink(self.heard) };
        }
    }
}

fn number(of: &ITfCompartment) -> Option<i32> {
    // SAFETY: a plain read.
    let value = unsafe { of.GetValue() }.ok()?;
    if value.is_empty() { None } else { i32::try_from(&value).ok() }
}
