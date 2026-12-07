fn main() {
    // N-API's library and search paths for HarmonyOS; the host's build links nothing of it
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("ohos") {
        napi_build_ohos::setup();
    }
}
