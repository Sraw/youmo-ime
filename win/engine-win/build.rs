//! The program's icon, name and version, as the task manager shows them.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=../tsf-win/icon.ico");
    if std::env::var_os("CARGO_CFG_WINDOWS").is_some() {
        let mut resource = tauri_winres::WindowsResource::new();
        resource.set_icon("../tsf-win/icon.ico");
        resource.set("ProductName", "幽默输入法").set("FileDescription", "幽默输入法 引擎");
        resource.compile().expect("the resources");
    }
}
