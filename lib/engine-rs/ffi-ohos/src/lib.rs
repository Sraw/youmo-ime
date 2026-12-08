//! The Rust engine bound for HarmonyOS: `youmo-typist` and the Scene exported through N-API (`ohos`), conversions and
//! the hilog sink only. `ohos` is built for HarmonyOS alone; the typing's tests are the shared crate's, the Scene's
//! conversions (`scene`) are tested here on the host.

pub mod layouts;
#[cfg(target_env = "ohos")]
mod ohos;
pub mod scene;
