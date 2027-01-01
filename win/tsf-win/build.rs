//! The DLL's icon, which the input method is registered with, its name and its version.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=icon.ico");
    if std::env::var_os("CARGO_CFG_WINDOWS").is_some() {
        let mut resource = tauri_winres::WindowsResource::new();
        resource.set_icon("icon.ico");
        resource.set("ProductName", "幽默输入法").set("FileDescription", "幽默输入法 文本服务");
        // into the DLL: `compile` links it into programs alone
        resource.compile_for_everything().expect("the resources");
    }
}
