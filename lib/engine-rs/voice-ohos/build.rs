// The static libraries harmony/tools/build-voice.sh builds (YOUMO_VOICE_NATIVE: the directory it puts them in), linked
// into the HarmonyOS library; the host's build links nothing.
fn main() {
    println!("cargo:rerun-if-env-changed=YOUMO_VOICE_NATIVE");
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("ohos") {
        return;
    }
    napi_build_ohos::setup();
    let Ok(dir) = std::env::var("YOUMO_VOICE_NATIVE") else {
        panic!("YOUMO_VOICE_NATIVE is not set: build with harmony/tools/build-voice.sh");
    };
    println!("cargo:rustc-link-search=native={dir}");
    // a library before those it calls: the door's table and the tagger, the C door, sherpa-onnx and its parts, Fun-ASR's runtime on llama.cpp and ggml,
    // then onnxruntime, which sherpa-onnx and the tagger both run on
    for lib in [
        "youmo-voice-door",
        "sherpa-onnx-c-api",
        "sherpa-onnx-core",
        "kaldi-decoder-core",
        "sherpa-onnx-kaldifst-core",
        "sherpa-onnx-fstfar",
        "sherpa-onnx-fst",
        "kaldi-native-fbank-core",
        "kissfft-float",
        "ssentencepiece_core",
        "utf8proc",
        "funasr-core",
        "llama",
        "ggml",
        "ggml-cpu",
        "ggml-base",
        "onnxruntime",
    ] {
        println!("cargo:rustc-link-lib=static={lib}");
        println!("cargo:rerun-if-changed={dir}/lib{lib}.a");
    }
    // the C++ runtime inside, as libyoumo_ink.so has it: no libc++_shared.so to ship beside
    println!("cargo:rustc-link-lib=static=c++_static");
    println!("cargo:rustc-link-lib=static=c++abi");
    // sherpa-onnx logs through hilog and reads models from rawfile; a symbol left undefined fails here, not at dlopen
    println!("cargo:rustc-link-lib=dylib=hilog_ndk.z");
    println!("cargo:rustc-link-lib=dylib=rawfile.z");
    println!("cargo:rustc-cdylib-link-arg=-Wl,--no-undefined");
    // protobuf's section bounds (onnxruntime's) would be exported otherwise, as for libyoumo_ink.so
    println!("cargo:rustc-cdylib-link-arg=-Wl,-z,start-stop-visibility=hidden");
}
