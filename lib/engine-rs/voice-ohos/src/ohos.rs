use std::ffi::{CStr, c_char};

use napi_derive_ohos::napi;

#[repr(C)]
struct OrtApiBase {
    get_api: unsafe extern "C" fn(u32) -> *const std::ffi::c_void,
    get_version_string: unsafe extern "C" fn() -> *const c_char,
}

unsafe extern "C" {
    fn SherpaOnnxGetVersionStr() -> *const c_char;
    fn OrtGetApiBase() -> *const OrtApiBase;
    fn fa_cpu_missing() -> u32;
    fn fa_cpu_info(out: *mut c_char, cap: i32) -> i32;
    fn youmo_voice_door_table() -> *const std::ffi::c_void;
}

/// harmony/voice/door.h's table, the one symbol libyoumo_ohos.so looks up: the static libraries' own stay hidden.
#[unsafe(no_mangle)]
pub extern "C" fn youmo_voice_door() -> *const std::ffi::c_void {
    // SAFETY: returns a pointer to a static table
    unsafe { youmo_voice_door_table() }
}

fn text(p: *const c_char) -> String {
    if p.is_null() {
        return String::new();
    }
    // SAFETY: the libraries return NUL-terminated static strings
    unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned()
}

/// What is linked in and what the CPU offers Fun-ASR: the library's load checked from ArkTS.
#[napi]
pub fn voice_libraries() -> String {
    let mut cpu = [0 as c_char; 256];
    // SAFETY: plain calls into the linked libraries; fa_cpu_info writes at most cap bytes and no NUL, the last zero kept
    let (sherpa, ort, missing) = unsafe {
        fa_cpu_info(cpu.as_mut_ptr(), cpu.len() as i32 - 1);
        (text(SherpaOnnxGetVersionStr()), text(((*OrtGetApiBase()).get_version_string)()), fa_cpu_missing())
    };
    format!("sherpa-onnx {sherpa}, onnxruntime {ort}, ggml CPU: {} (missing {missing:#x})", text(cpu.as_ptr()))
}
