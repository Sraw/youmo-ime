//! What the self-test program breaks on purpose. A build without the feature `faults` has none of it.

#[cfg(not(feature = "faults"))]
pub(crate) fn at_the_clock() {}

#[cfg(feature = "faults")]
pub(crate) use on::at_the_clock;

#[cfg(feature = "faults")]
mod on {
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::time::Duration;

    static STALL: AtomicU32 = AtomicU32::new(0);
    static PANICS: AtomicU32 = AtomicU32::new(0);

    pub(crate) fn at_the_clock() {
        std::thread::sleep(Duration::from_millis(STALL.swap(0, Ordering::AcqRel).into()));
        if PANICS.swap(0, Ordering::AcqRel) > 0 {
            panic!("asked to");
        }
    }

    /// The engine's thread stands still for so long at its next message.
    #[uniffi::export]
    pub fn mac_fault_stall(ms: u32) {
        STALL.store(ms, Ordering::Release);
    }

    /// It panics at its next message.
    #[uniffi::export]
    pub fn mac_fault_panic() {
        PANICS.store(1, Ordering::Release);
    }
}
