//! N-API for `fx`: a theme's key sounds and the particles' flights.
use crate::fx::{self, SoundChoice, ThemeSound};
use crate::ohos::SceneTheme;
use napi_derive_ohos::napi;
use napi_ohos::bindgen_prelude::AsyncTask;
use napi_ohos::{Env, Error, Result, Task};
use std::panic::catch_unwind;

pub struct CheckingSounds(Vec<(String, String)>);

impl Task for CheckingSounds {
    type Output = Vec<ThemeSound>;
    type JsValue = Vec<ThemeSound>;

    fn compute(&mut self) -> Result<Self::Output> {
        let sounds = std::mem::take(&mut self.0);
        catch_unwind(|| fx::checked_sounds(sounds)).map_err(|_| Error::from_reason("the sounds' check panicked"))
    }

    fn resolve(&mut self, _env: Env, sounds: Self::Output) -> Result<Self::JsValue> {
        Ok(sounds)
    }
}

#[napi]
impl SceneTheme {
    /// The theme's key sounds by class, each with whether its file may be loaded, its files read off the calling thread.
    #[napi(catch_unwind)]
    pub fn sounds(&self) -> AsyncTask<CheckingSounds> {
        AsyncTask::new(CheckingSounds(fx::theme_sounds(&self.0)))
    }
}

/// What a press of a key of layout `sound=` [layoutSound] and kind [kind] plays, and how loud; [own] whether its own
/// sound is loaded, none where the theme gives it none.
#[napi(catch_unwind)]
pub fn key_sound(
    own: Option<bool>,
    layout_sound: String,
    kind: String,
    given: Vec<String>,
    loaded: Vec<String>,
    percent: i32,
) -> SoundChoice {
    fx::key_sound(own, &layout_sound, &kind, &given, &loaded, percent)
}

/// Each particle's flight, x then y in px.
#[napi(catch_unwind)]
pub fn particle_ends(count: i32, spread: f64, seed: i32) -> Vec<f64> {
    fx::particle_ends(count, spread, seed)
}
