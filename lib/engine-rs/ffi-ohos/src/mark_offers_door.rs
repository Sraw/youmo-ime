//! What the bar offers in place of the mark the nine keys' 1 typed: board's `mark_offers`.
use napi_derive_ohos::napi;
use std::collections::HashMap;

/// [text] in place of [replacing], where that is still before the cursor.
#[napi(object)]
pub struct MarkReplaced {
    pub text: String,
    pub replacing: String,
}

/// The keyboard's thread alone.
#[derive(Default)]
#[napi]
pub struct MarkOffers {
    offers: youmo_board::mark_offers::MarkOffers,
}

#[napi]
impl MarkOffers {
    #[napi(constructor, catch_unwind)]
    pub fn new() -> Self {
        Self::default()
    }

    /// The key typed [mark]; [lists] the user's, [marks] as the punctuation maps them.
    #[napi(catch_unwind)]
    pub fn typed(&mut self, mark: String, lists: String, marks: HashMap<String, String>) {
        self.offers.typed(&mark, &lists, marks.into_iter().collect());
    }

    #[napi(catch_unwind)]
    pub fn shown(&self) -> Vec<String> {
        self.offers.shown()
    }

    #[napi(catch_unwind)]
    pub fn pick(&self, index: u32) -> Option<MarkReplaced> {
        self.offers.pick(index as usize).map(|p| MarkReplaced { text: p.text, replacing: p.replacing })
    }

    /// Anything else pressed or written, the cursor moved, another field. False: none were offered.
    #[napi(catch_unwind)]
    pub fn end(&mut self) -> bool {
        self.offers.end()
    }
}
