//! 英文词库 and 恢复码表顺序 for ArkTS, on the keyboard's engine, which alone holds the learning; the app asks through
//! the settings (common/Words.ets).

use crate::ohos::{Engine, failed};
use napi_derive_ohos::napi;
use napi_ohos::Result;

/// typist's EnglishRow.
#[napi(object)]
pub struct EnglishWord {
    pub text: String,
    pub count: f64,
    pub never_corrected: bool,
    pub added: bool,
}

#[napi]
impl Engine {
    #[napi(catch_unwind)]
    pub fn english_words(&self) -> Result<Vec<EnglishWord>> {
        let rows = self.typist.english_words().map_err(failed)?;
        Ok(rows
            .into_iter()
            .map(|w| EnglishWord {
                text: w.text,
                count: f64::from(w.count),
                never_corrected: w.never_corrected,
                added: w.added,
            })
            .collect())
    }

    /// False for what English cannot type.
    #[napi(catch_unwind)]
    pub fn add_english_word(&self, text: String) -> Result<bool> {
        self.typist.add_english_word(&text).map_err(failed)
    }

    #[napi(catch_unwind)]
    pub fn forget_english_words(&self, texts: Vec<String>) -> Result<()> {
        self.typist.forget_english_words(&texts).map_err(failed)
    }

    #[napi(catch_unwind)]
    pub fn restore_english_correction(&self, texts: Vec<String>) -> Result<()> {
        self.typist.restore_english_correction(&texts).map_err(failed)
    }

    /// 恢复码表顺序 of [im]; false where it was not done.
    #[napi(catch_unwind)]
    pub fn reset_table_order(&self, im: String) -> Result<bool> {
        self.typist.reset_table_order(&im).map_err(failed)
    }
}
