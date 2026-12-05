//! The engine is the fcitx thread's alone: [ThreadBound] lets the exported object be `Send + Sync` for UniFFI while
//! refusing every other thread. [Door] is the one way in, and lends the engine back to a candidate's act, whose
//! host answers through the doors again while the outer call still holds it.

use crate::error::EngineError;
use crate::owner::L3;
use std::cell::{Cell, RefCell, RefMut};
use std::thread::ThreadId;
use youmo_engine::runtime::Engines;

/// [T] reachable on the thread that made it only; dropped elsewhere (a cleaner's thread), it is leaked, not dropped.
pub struct ThreadBound<T> {
    owner: ThreadId,
    value: Option<T>,
}

// SAFETY: the value is reached through `get` alone, which answers on the owner's thread only, and dropped there only
unsafe impl<T> Send for ThreadBound<T> {}
// SAFETY: as Send
unsafe impl<T> Sync for ThreadBound<T> {}

impl<T> ThreadBound<T> {
    pub fn new(value: T) -> Self {
        ThreadBound { owner: std::thread::current().id(), value: Some(value) }
    }

    pub fn get(&self) -> Result<&T, EngineError> {
        if std::thread::current().id() != self.owner {
            return Err(EngineError::OffThread);
        }
        self.value.as_ref().ok_or(EngineError::Closed)
    }

    pub fn on_owner(&self) -> bool {
        std::thread::current().id() == self.owner
    }
}

impl<T> Drop for ThreadBound<T> {
    fn drop(&mut self) {
        if !self.on_owner() {
            std::mem::forget(self.value.take());
        }
    }
}

/// The engine and the latch over it: the outermost call borrows it, an act's callback finds it lent.
#[derive(Default)]
pub struct Door {
    pub cell: RefCell<Option<L3>>,
    // the engine an act lends while the host answers it, else null; an Engines of the cell's lifetime, erased
    lent: Cell<*mut ()>,
    depth: Cell<u32>,
    // an inner call panicked: the outermost resets the sessions when it ends, not under the outer's feet
    panicked: Cell<bool>,
}

// restores the depth and what was lent however the call ends, then lets the borrow go
struct Entered<'s> {
    door: &'s Door,
    depth: u32,
    lent: *mut (),
    _borrow: Option<RefMut<'s, Option<L3>>>,
}

impl Drop for Entered<'_> {
    fn drop(&mut self) {
        self.door.depth.set(self.depth);
        self.door.lent.set(self.lent);
    }
}

impl Door {
    pub fn new(l3: Option<L3>) -> Self {
        Door { cell: RefCell::new(l3), ..Door::default() }
    }

    pub fn depth(&self) -> u32 {
        self.depth.get()
    }

    /// [f] with the engine: the cell's borrowed at the outermost call, the lent one inside an act. Reentry when
    /// called back with none lent; Closed when there is none.
    pub fn with<R>(&self, f: impl for<'a> FnOnce(&mut Engines<'a>) -> R) -> Result<R, EngineError> {
        let depth = self.depth.get();
        if depth == 0 {
            let borrow = self.cell.try_borrow_mut().map_err(|_| EngineError::Reentry)?;
            let mut entered = Entered { door: self, depth, lent: self.lent.get(), _borrow: Some(borrow) };
            self.depth.set(1);
            let l3 = entered._borrow.as_mut().and_then(|b| b.as_mut()).ok_or(EngineError::Closed)?;
            return Ok(l3.with_dependent_mut(|_, live| f(&mut live.engines)));
        }
        let lent = self.lent.get();
        if lent.is_null() {
            return Err(EngineError::Reentry);
        }
        let _entered = Entered { door: self, depth, lent, _borrow: None };
        self.depth.set(depth + 1);
        // taken while in use: a callback under this call finds none lent, unless an act lends it again
        self.lent.set(std::ptr::null_mut());
        // SAFETY: lent by `lend` from the `&mut Engines` an act was given, alive and unused until the act returns,
        // on this thread alone; `f` is generic over the lifetime, so the 'static here cannot leak out of it
        let engines = unsafe { &mut *(lent as *mut Engines<'static>) };
        Ok(f(engines))
    }

    /// [call] (the host's act) with [engines] lent to the doors it calls back; the earlier loan back after.
    pub fn lend<R>(&self, engines: &mut Engines<'_>, call: impl FnOnce() -> R) -> R {
        let _entered = Entered { door: self, depth: self.depth.get(), lent: self.lent.get(), _borrow: None };
        self.lent.set(engines as *mut Engines<'_> as *mut ());
        call()
    }

    /// After a panic caught at [depth] (the depth then restored): the outermost resets the sessions now, an inner
    /// call leaves it to the outermost's end.
    pub fn panicked_at(&self) {
        if self.depth.get() == 0 {
            self.reset();
        } else {
            self.panicked.set(true);
        }
    }

    /// At the outermost call's end: the sessions reset if an inner call panicked.
    pub fn settle(&self) {
        if self.depth.get() == 0 && self.panicked.replace(false) {
            self.reset();
        }
    }

    fn reset(&self) {
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            if let Ok(mut b) = self.cell.try_borrow_mut()
                && let Some(l3) = b.as_mut()
            {
                l3.with_dependent_mut(|_, live| live.engines.drop_sessions());
            }
        }));
    }
}
