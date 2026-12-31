// The static library mac/tools/build-voice.sh or win/tools/build-voice.sh makes (YOUMO_VOICE_NATIVE: its folder), linked
// into youmo-voice; built without it, as for tests, the program has no recognizer and says so at a talk.
fn main() {
    println!("cargo:rerun-if-env-changed=YOUMO_VOICE_NATIVE");
    println!("cargo:rustc-check-cfg=cfg(voice_native)");
    // its icon, name and version on Windows, which win/tools/stage-release.sh compiles
    println!("cargo:rerun-if-env-changed=YOUMO_VOICE_RESOURCE");
    if let Ok(resource) = std::env::var("YOUMO_VOICE_RESOURCE") {
        println!("cargo:rerun-if-changed={resource}");
        println!("cargo:rustc-link-arg-bins={resource}");
    }
    let Ok(dir) = std::env::var("YOUMO_VOICE_NATIVE") else { return };
    let windows = std::env::var("CARGO_CFG_WINDOWS").is_ok();
    let library = format!("{dir}/{}", if windows { "youmo_voice.lib" } else { "libyoumo_voice.a" });
    println!("cargo:rustc-cfg=voice_native");
    println!("cargo:rerun-if-changed={library}");
    println!("cargo:rustc-link-arg-bins={library}");
    if windows {
        for system in ["advapi32", "ole32", "oleaut32", "shell32", "dxgi", "dbghelp", "setupapi"] {
            println!("cargo:rustc-link-arg-bins={system}.lib");
        }
        return;
    }
    println!("cargo:rustc-link-arg-bins=-lc++");
    for framework in ["Foundation", "Accelerate"] {
        println!("cargo:rustc-link-arg-bins=-framework");
        println!("cargo:rustc-link-arg-bins={framework}");
    }
}
