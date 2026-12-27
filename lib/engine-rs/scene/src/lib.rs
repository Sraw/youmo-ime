//! youmo-ime's keyboard drawing engine in Rust: a port of `lib/keyboard-scene` (Kotlin Multiplatform), item for item, so
//! Android, HarmonyOS, iOS and the web draw one `Scene` from one layout and one theme.
//! Every item names the Kotlin one it ports; `SceneText` comes out byte for byte as the Kotlin one's.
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
// its catch of a hostile skin's panics needs an unwind, which wasm has none of; the page converts skins in Kotlin/JS
#[cfg(not(target_arch = "wasm32"))]
pub mod skin;
pub mod theme;
pub mod wire;
pub mod xml;

/// The Android version whose themes and layouts this build reads: what their `min-app` is held to where the platform's
/// own version is not Android's to compare (iOS, HarmonyOS).
pub const APP_VERSION: &str = "0.8.1";
