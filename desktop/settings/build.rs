fn main() {
    // elsewhere there is no tauri to build for, only this workspace's tests
    if std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "windows" || os == "macos") {
        tauri_build::build();
    }
}
