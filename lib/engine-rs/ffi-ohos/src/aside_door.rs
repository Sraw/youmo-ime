//! Learning set aside unread (Android's `RecordStore.KeptAside`), for the keyboard to tell the user once.
use crate::ohos::Engine;
use napi_derive_ohos::napi;

#[napi]
impl Engine {
    /// Whether learning was set aside unread since the last ask.
    #[napi(catch_unwind)]
    pub fn take_kept_aside(&self) -> bool {
        self.typist.take_kept_aside()
    }
}
