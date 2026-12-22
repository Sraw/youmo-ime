//! N-API for `fx`: a theme's key sounds and the particles' flights.
use crate::fx::{self, SoundChoice, ThemeSound};
use crate::ohos::SceneTheme;
use napi_derive_ohos::napi;

#[napi]
impl SceneTheme {
    /// The theme's key sounds by class, each with whether its file may be loaded.
    #[napi(catch_unwind)]
    pub fn sounds(&self) -> Vec<ThemeSound> {
        fx::theme_sounds(&self.0)
    }
}

/// [own] whether the key's own sound is loaded, none where the theme gives it none. What a press of a key of layout `sound=` [layoutSound] and kind [kind] plays, and how loud.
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
