//! What is on screen filled in from variables, to redraw as it changes (the board crate's `LiveTexts`): `clock`
//! yyyyMMddHHmmss, `ms` since the epoch.
use napi_derive_ohos::napi;
use youmo_engine::phrase::Phrase;

/// A custom phrase's value as its editor shows it: 使用变量 ticked or not.
#[napi(object)]
pub struct PhraseForm {
    pub text: String,
    pub ticked: bool,
}

#[napi(catch_unwind)]
pub fn phrase_form(value: String) -> PhraseForm {
    let (text, ticked) = Phrase::form_of(&value);
    PhraseForm { text, ticked }
}

/// What it is stored as again.
#[napi(catch_unwind)]
pub fn phrase_value(text: String, ticked: bool) -> String {
    Phrase::value_of(&text, ticked)
}

#[napi]
#[derive(Default)]
pub struct LiveTexts(youmo_board::live_texts::LiveTexts);

#[napi]
impl LiveTexts {
    #[napi(constructor, catch_unwind)]
    pub fn new() -> Self {
        Self::default()
    }

    #[napi(catch_unwind)]
    pub fn show(&mut self, by: String, templates: Vec<String>, clock: f64) {
        self.0.show(&by, templates, clock as i64);
    }

    #[napi(catch_unwind)]
    pub fn seen(&mut self, seen: bool) {
        self.0.seen(seen);
    }

    /// Those to draw again.
    #[napi(catch_unwind)]
    pub fn turn(&mut self, clock: f64) -> Vec<String> {
        self.0.turn(clock as i64)
    }

    /// -1: no timer.
    #[napi(catch_unwind)]
    pub fn wait(&self, ms: f64) -> f64 {
        self.0.wait(ms as i64).map_or(-1.0, |w| w as f64)
    }
}
