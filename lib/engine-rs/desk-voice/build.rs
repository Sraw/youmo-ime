// The static library mac/tools/build-voice.sh makes (YOUMO_VOICE_NATIVE: its folder), linked into youmo-voice; built
// without it, as for tests, the program has no recognizer and says so at a talk.
fn main() {
    println!("cargo:rerun-if-env-changed=YOUMO_VOICE_NATIVE");
    println!("cargo:rustc-check-cfg=cfg(voice_native)");
    let Ok(dir) = std::env::var("YOUMO_VOICE_NATIVE") else { return };
    println!("cargo:rustc-cfg=voice_native");
    println!("cargo:rerun-if-changed={dir}/libyoumo_voice.a");
    println!("cargo:rustc-link-arg-bins={dir}/libyoumo_voice.a");
    println!("cargo:rustc-link-arg-bins=-lc++");
    for framework in ["Foundation", "Accelerate"] {
        println!("cargo:rustc-link-arg-bins=-framework");
        println!("cargo:rustc-link-arg-bins={framework}");
    }
}
