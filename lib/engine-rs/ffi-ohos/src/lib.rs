//! The Rust engine bound for HarmonyOS: `youmo-typist`, the board's editing session (`editing`) and the Scene exported
//! through N-API (`ohos`), conversions and the hilog sink only. `ohos` is built for HarmonyOS alone; the typing's tests
//! are the shared crate's; `editing`, handwriting (`ink`), the Scene's conversions (`scene`), the text pack's import
//! (`packs`) and the backup's are tested here on the host; the quick phrases and the clipboard (`kept_door`) in `youmo-kept`.

macro_rules! object {
    ($($t:tt)*) => {
        #[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(object))]
        $($t)*
    };
}
macro_rules! choice {
    ($($t:tt)*) => {
        #[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(string_enum))]
        $($t)*
    };
}
// thrown by its name (`backups`)
macro_rules! failure {
    ($($t:tt)*) => {
        $($t)*
    };
}
#[path = "../../backup/door/door.rs"]
pub mod backup;
#[cfg(target_env = "ohos")]
mod backups;
pub mod bar;
#[cfg(target_env = "ohos")]
mod bar_door;
pub mod boards;
#[cfg(target_env = "ohos")]
mod boards_door;
#[cfg(target_env = "ohos")]
mod card_door;
pub mod clears;
pub mod editing;
pub mod ink;
#[cfg(test)]
mod ink_tests;
#[cfg(target_env = "ohos")]
mod kept_door;
pub mod layouts;
#[cfg(target_env = "ohos")]
mod ohos;
pub mod packs;
#[cfg(test)]
mod pairs_tests;
#[cfg(target_env = "ohos")]
mod picker;
#[cfg(target_env = "ohos")]
mod popups_door;
#[cfg(feature = "replay")]
pub mod replay_doors;
pub mod scene;
pub use youmo_kept::{clips, files as kept, phrases};
#[cfg(test)]
mod slow_field_tests;
pub mod speech;
pub mod swipe_selects;
pub mod theme_shown;
#[cfg(target_env = "ohos")]
mod themes;
#[cfg(target_env = "ohos")]
mod toolbar;
#[cfg(target_env = "ohos")]
mod touch_door;
#[cfg(target_env = "ohos")]
mod trad_simp_door;
