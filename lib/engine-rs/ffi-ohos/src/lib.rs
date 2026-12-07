//! The Rust engine bound for HarmonyOS: `youmo-typist` exported through N-API (`ohos`), conversions and the hilog
//! sink only. `ohos` is built for HarmonyOS alone; the typing's tests are the shared crate's.

#[cfg(target_env = "ohos")]
mod ohos;
