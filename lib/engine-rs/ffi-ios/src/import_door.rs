//! An import's progress and its 取消 for Swift, which looks while another thread imports (`typist`'s [import_work]).

use std::sync::Arc;
use youmo_typist::import_work;

#[derive(Default, uniffi::Object)]
pub struct ImportWork(pub(crate) import_work::ImportWork);

/// What the page shows: [percent] of the step [said], none where it tells no share; [cancellable] while 取消 is offered.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ImportShown {
    pub said: String,
    pub percent: Option<u32>,
    pub cancellable: bool,
}

#[uniffi::export]
impl ImportWork {
    #[uniffi::constructor]
    pub fn new() -> Arc<Self> {
        Arc::default()
    }

    /// Of a file read already.
    #[uniffi::constructor]
    pub fn importing() -> Arc<Self> {
        Arc::new(ImportWork(import_work::ImportWork::importing()))
    }

    /// False where the import can no longer be left undone.
    pub fn cancel(&self) -> bool {
        self.0.cancel()
    }

    pub fn cancelled(&self) -> bool {
        self.0.cancelled()
    }

    pub fn shown(&self) -> ImportShown {
        ImportShown { said: self.0.said(), percent: self.0.percent(), cancellable: self.0.cancellable() }
    }
}
