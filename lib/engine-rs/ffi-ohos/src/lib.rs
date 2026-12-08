//! The Rust engine bound for HarmonyOS: `youmo-typist`, the board's editing session (`editing`) and the Scene exported
//! through N-API (`ohos`), conversions and the hilog sink only. `ohos` is built for HarmonyOS alone; the typing's tests
//! are the shared crate's; `editing`, handwriting (`ink`), the Scene's conversions (`scene`), the text pack's import
//! (`packs`) and the backup's are tested here on the host.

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
pub mod editing;
pub mod ink;
#[cfg(test)]
mod ink_tests;
pub mod layouts;
#[cfg(target_env = "ohos")]
mod ohos;
pub mod packs;
pub mod scene;
#[cfg(test)]
mod slow_field_tests;
