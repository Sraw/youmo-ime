fn main() {
    // elsewhere there is no window, only this workspace's tests
    if std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "linux") {
        tauri_build::build();
    }
}
