//! Learning set aside unread (Android's `RecordStore.KeptAside`) or refused by the disk, for the keyboard to tell the
//! user once.
use crate::ohos::Engine;
use napi_derive_ohos::napi;

#[napi]
impl Engine {
    /// Whether learning was set aside unread since the last ask.
    #[napi(catch_unwind)]
    pub fn take_kept_aside(&self) -> bool {
        self.typist.take_kept_aside()
    }

    /// Whether the disk refused something learned or a list since the last ask.
    #[napi(catch_unwind)]
    pub fn take_unkept(&self) -> bool {
        self.typist.take_unkept()
    }

    /// The keyboard was put away: what was learned is given a moment to be written.
    #[napi(catch_unwind)]
    pub fn hidden(&self) {
        self.typist.hidden();
    }

    /// The changes the disk did not take so far: more after one than before it, and that one was not saved.
    #[napi(catch_unwind)]
    pub fn refused(&self) -> i32 {
        self.typist.refused()
    }
}
