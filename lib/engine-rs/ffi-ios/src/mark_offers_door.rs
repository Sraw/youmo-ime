//! What the bar offers in place of the mark the nine keys' 1 typed, for Swift: board's `mark_offers`.

use crate::panics::calm;
use std::collections::HashMap;
use std::sync::Mutex;

/// [text] in place of [replacing], where that is still before the cursor.
#[derive(uniffi::Record, Debug, PartialEq)]
pub struct MarkReplaced {
    pub text: String,
    pub replacing: String,
}

#[derive(uniffi::Object, Default)]
pub struct MarkOffers {
    offers: Mutex<youmo_board::mark_offers::MarkOffers>,
}

#[uniffi::export]
impl MarkOffers {
    #[uniffi::constructor]
    pub fn new() -> Self {
        Self::default()
    }

    /// The key typed [mark]; [lists] the user's, [marks] as the punctuation maps them.
    pub fn typed(&self, mark: String, lists: String, marks: HashMap<String, String>) {
        self.of((), |o| o.typed(&mark, &lists, marks.into_iter().collect()));
    }

    pub fn shown(&self) -> Vec<String> {
        self.of(Vec::new(), |o| o.shown())
    }

    pub fn pick(&self, index: u32) -> Option<MarkReplaced> {
        self.of(None, |o| o.pick(index as usize).map(|p| MarkReplaced { text: p.text, replacing: p.replacing }))
    }

    /// Anything else pressed or written, the cursor moved, another field. False: none were offered.
    pub fn end(&self) -> bool {
        self.of(false, |o| o.end())
    }
}

impl MarkOffers {
    fn of<T>(&self, none: T, f: impl FnOnce(&mut youmo_board::mark_offers::MarkOffers) -> T) -> T {
        calm(|| none, || f(&mut self.offers.lock().unwrap_or_else(|p| p.into_inner())))
    }
}
