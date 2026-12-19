fn main() {
    // cargo does not see the NDK change: without this a new one keeps the library the old linker made
    println!("cargo:rerun-if-env-changed=ANDROID_NDK_HOME");
}
