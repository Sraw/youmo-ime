//! youmo-ime's keyboard drawing engine in Rust: Android, HarmonyOS, iOS and the web draw one
//! `Scene` from one layout and one theme. Written first in Kotlin, whose rounding and text rules it keeps ([kt]).
pub mod built_in;
pub mod canvas;
pub mod categories;
pub mod clusters;
pub mod engine;
pub mod icons;
pub mod json;
pub mod keys;
pub mod kt;
pub mod layout;
pub mod look;
pub mod parsed;
pub mod pat;
pub mod pet;
pub mod rules;
pub mod scene;
pub mod scene_text;
pub mod shape;
pub mod skin;
pub mod theme;
pub mod wire;
pub mod xml;

/// The Android version whose themes and layouts this build reads: what their `min-app` is held to where the platform's
/// own version is not Android's to compare (iOS, HarmonyOS).
pub const APP_VERSION: &str = "0.8.1";
