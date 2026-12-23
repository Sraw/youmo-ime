fn main() {
    // elsewhere there is no tauri to build for, only this workspace's tests
    if std::env::var_os("CARGO_CFG_WINDOWS").is_some() {
        tauri_build::build();
    }
}
