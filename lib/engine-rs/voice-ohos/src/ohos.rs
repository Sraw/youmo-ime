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
}

// Taken by address only, to be linked in: the voice door declares them as they are when it calls them.
macro_rules! entry_points {
    ($($name:ident),* $(,)?) => {
        unsafe extern "C" { $(fn $name();)* }
        static ENTRY_POINTS: &[unsafe extern "C" fn()] = &[$($name),*];
    };
}
entry_points!(
    YoumoSherpaLastError,
    YoumoSherpaCreateRecognizer,
    YoumoSherpaDestroyRecognizer,
    YoumoSherpaCreateStream,
    YoumoSherpaDestroyStream,
    YoumoSherpaAcceptWaveform,
    YoumoSherpaInputFinished,
    YoumoSherpaIsReady,
    YoumoSherpaDecode,
    YoumoSherpaIsEndpoint,
    YoumoSherpaReset,
    YoumoSherpaGetResult,
    YoumoSherpaDestroyResult,
    YoumoSherpaCreateVadFromBytes,
    YoumoSherpaDestroyVad,
    YoumoSherpaVadAcceptWaveform,
    YoumoSherpaVadCompute,
    YoumoSherpaVadEmpty,
    YoumoSherpaVadDetected,
    YoumoSherpaVadClear,
    YoumoSherpaVadReset,
    SherpaOnnxDestroySpeechSegment,
    fa_open,
    fa_close,
    fa_tick,
    fa_part_end,
    fa_threads,
    fa_decode_whole,
    fa_decode_seam,
    fa_abort,
    fa_reset_abort,
);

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
    std::hint::black_box(ENTRY_POINTS);
    let mut cpu = [0 as c_char; 256];
    // SAFETY: plain calls into the linked libraries; fa_cpu_info writes at most cap bytes with the NUL
    let (sherpa, ort, missing) = unsafe {
        fa_cpu_info(cpu.as_mut_ptr(), cpu.len() as i32);
        (text(SherpaOnnxGetVersionStr()), text(((*OrtGetApiBase()).get_version_string)()), fa_cpu_missing())
    };
    format!("sherpa-onnx {sherpa}, onnxruntime {ort}, ggml CPU: {} (missing {missing:#x})", text(cpu.as_ptr()))
}
