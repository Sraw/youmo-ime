//! The Rust engine bound for HarmonyOS: `youmo-typist`, the board's editing session (`editing`) and the Scene exported
//! through N-API (`ohos`), conversions and the hilog sink only. `ohos` is built for HarmonyOS alone; the typing's tests
//! are the shared crate's; `editing`, handwriting (`ink`), the Scene's conversions (`scene`), the text pack's import
//! (`packs`) and the backup's are tested here on the host; the quick phrases and the clipboard (`kept_door`) in `youmo-kept`.

macro_rules! object {
    ($($t:tt)*) => {
        #[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(object))]
        $($t)*
    };
}
macro_rules! choice {
    ($($t:tt)*) => {
        #[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(string_enum))]
        $($t)*
    };
}
// thrown by its name (`backups`)
macro_rules! failure {
    ($($t:tt)*) => {
        $($t)*
    };
}
#[cfg(target_env = "ohos")]
mod address_backups_door;
#[cfg(any(target_env = "ohos", test))]
mod address_lists_door;
pub mod addresses;
#[cfg(target_env = "ohos")]
mod addresses_door;
#[cfg(target_env = "ohos")]
mod aside_door;
#[cfg(target_env = "ohos")]
mod aux_code_door;
#[path = "../../backup/door/door.rs"]
pub mod backup;
#[cfg(target_env = "ohos")]
mod backups;
#[cfg(target_env = "ohos")]
mod backups_door;
pub mod bar;
#[cfg(target_env = "ohos")]
mod bar_door;
#[cfg(target_env = "ohos")]
mod base_door;
pub mod boards;
#[cfg(target_env = "ohos")]
mod boards_door;
mod caps;
#[cfg(target_env = "ohos")]
mod card_door;
// what ArkTS calls, and only that, is HarmonyOS's alone: its tests run on the host
#[cfg_attr(not(target_env = "ohos"), allow(dead_code))]
mod clear_urls_door;
pub mod clears;
#[cfg(target_env = "ohos")]
mod clip_door;
#[cfg_attr(not(target_env = "ohos"), allow(dead_code))]
mod clock_door;
#[cfg_attr(not(target_env = "ohos"), allow(dead_code))]
mod device_door;
#[cfg(any(target_env = "ohos", test))]
#[cfg_attr(not(target_env = "ohos"), allow(dead_code))]
mod dictionaries_door;
pub mod editing;
#[cfg(target_env = "ohos")]
mod english_door;
pub mod field_code;
#[cfg_attr(not(target_env = "ohos"), allow(dead_code))]
mod float_door;
pub mod fx;
#[cfg(target_env = "ohos")]
mod fx_door;
#[cfg(any(target_env = "ohos", test))]
#[cfg_attr(not(target_env = "ohos"), allow(dead_code))]
mod guide_door;
pub mod hard_keys;
#[cfg(target_env = "ohos")]
mod hardware_door;
pub mod ink;
#[cfg(test)]
mod ink_tests;
#[cfg_attr(not(target_env = "ohos"), allow(dead_code))]
pub mod journal;
#[cfg(target_env = "ohos")]
mod kept_door;
#[cfg(any(target_env = "ohos", test))]
mod key_resolving;
#[cfg(target_env = "ohos")]
mod key_resolving_door;
#[cfg(target_env = "ohos")]
mod last_commit_door;
#[cfg(any(target_env = "ohos", test))]
mod layout_page;
#[cfg(target_env = "ohos")]
mod layout_page_door;
pub mod layouts;
#[cfg(test)]
mod left_method_tests;
#[cfg(target_env = "ohos")]
mod live_texts_door;
#[cfg(target_env = "ohos")]
mod mark_offers_door;
#[cfg_attr(not(target_env = "ohos"), allow(dead_code))]
mod newline;
#[cfg(target_env = "ohos")]
mod ohos;
#[cfg(target_env = "ohos")]
mod opened_file_door;
pub mod packs;
#[cfg(test)]
mod pairs_tests;
pub mod pet;
#[cfg(target_env = "ohos")]
mod pet_door;
#[cfg(target_env = "ohos")]
mod picker;
#[cfg(target_env = "ohos")]
mod popups_door;
#[cfg(feature = "replay")]
pub mod replay_doors;
pub mod scene;
#[cfg(target_env = "ohos")]
mod scheme_door;
#[cfg(any(target_env = "ohos", test))]
#[cfg_attr(not(target_env = "ohos"), allow(dead_code))]
mod search_door;
pub use youmo_kept::{clips, files as kept, phrases};
#[cfg_attr(not(target_env = "ohos"), allow(dead_code))]
mod double_space_door;
#[cfg_attr(not(target_env = "ohos"), allow(dead_code))]
mod floating_moves;
#[cfg(any(target_env = "ohos", test))]
mod nine_letters_door;
#[cfg_attr(not(target_env = "ohos"), allow(dead_code))]
mod pending_input_door;
#[cfg(any(target_env = "ohos", test))]
mod pet_actions_door;
#[cfg_attr(not(target_env = "ohos"), allow(dead_code))]
mod resized_door;
#[cfg(any(target_env = "ohos", test))]
mod scroll_menu;
#[cfg(any(target_env = "ohos", test))]
mod size_levels;
#[cfg(test)]
mod slow_field_tests;
pub mod speech;
#[cfg_attr(not(target_env = "ohos"), allow(dead_code))]
mod sticky_door;
#[cfg_attr(not(target_env = "ohos"), allow(dead_code))]
mod style_door;
#[cfg(target_env = "ohos")]
mod sum_door;
#[cfg(any(target_env = "ohos", test))]
mod swipe_page;
#[cfg(target_env = "ohos")]
mod swipe_page_door;
pub mod swipe_selects;
#[cfg(any(target_env = "ohos", test))]
mod text_variables_door;
pub mod theme_shown;
#[cfg(target_env = "ohos")]
mod themes;
#[cfg(any(target_env = "ohos", test))]
#[cfg_attr(not(target_env = "ohos"), allow(dead_code))]
mod toolbar;
#[cfg(target_env = "ohos")]
mod touch_door;
#[cfg(target_env = "ohos")]
mod trad_simp_door;
#[cfg(any(target_env = "ohos", test))]
mod two_finger_door;
#[cfg_attr(not(target_env = "ohos"), allow(dead_code))]
mod unicode_door;
pub mod voice;
#[cfg(target_env = "ohos")]
mod voice_ask_door;
#[cfg(any(target_env = "ohos", test))]
#[cfg_attr(not(target_env = "ohos"), allow(dead_code))]
mod voice_board_door;
#[cfg(target_env = "ohos")]
mod voice_models;
#[cfg(target_env = "ohos")]
mod voice_napi;
pub mod voice_room;
pub mod voice_watch;
#[cfg(any(target_env = "ohos", test))]
mod word_rows;
#[cfg(target_env = "ohos")]
mod word_rows_door;
#[cfg(any(target_env = "ohos", test))]
#[cfg_attr(not(target_env = "ohos"), allow(dead_code))]
mod zones_door;

/// What the sink keeps of a line for the user to share ([journal]): [class] alone, as hilog has it in public.
#[cfg_attr(not(target_env = "ohos"), allow(dead_code))]
pub(crate) fn logged(level: youmo_typist::typist::Level, class: &str, _message: &str) {
    journal::note(level, class, "");
}

/// The table of the recognizers' library (harmony/voice/door.h), which is loaded for it.
#[cfg(target_env = "ohos")]
pub(crate) fn voice_door() -> Result<*const std::ffi::c_void, String> {
    use std::ffi::{CStr, c_char, c_int, c_void};
    unsafe extern "C" {
        fn dlopen(name: *const c_char, flags: c_int) -> *mut c_void;
        fn dlsym(lib: *mut c_void, name: *const c_char) -> *mut c_void;
        fn dlerror() -> *const c_char;
    }
    const RTLD_NOW: c_int = 2;
    // SAFETY: the symbol is door.h's, a function without arguments; the message is read before the next call
    unsafe {
        let lib = dlopen(c"libyoumo_voice.so".as_ptr(), RTLD_NOW);
        if lib.is_null() {
            let why = dlerror();
            let why = if why.is_null() { "".into() } else { CStr::from_ptr(why).to_string_lossy() };
            return Err(format!("libyoumo_voice.so: {why}"));
        }
        let table = dlsym(lib, c"youmo_voice_door".as_ptr());
        if table.is_null() {
            return Err("libyoumo_voice.so: no youmo_voice_door".into());
        }
        Ok(std::mem::transmute::<*mut c_void, unsafe extern "C" fn() -> *const c_void>(table)())
    }
}

/// What failed in a talk, for the log: private, as a model's message may name a file.
pub(crate) fn voice_log(line: &str) {
    #[cfg(target_env = "ohos")]
    ohos::hilog(youmo_typist::typist::Level::Info, "voice", line);
    #[cfg(not(target_env = "ohos"))]
    let _ = line;
}

/// A talk's numbers (`voice talk:`, `voice timing:`, `voice load:`), nothing said in them: public, so a phone's log
/// tells where a slow talk's time went.
pub(crate) fn voice_numbers(line: &str) {
    #[cfg(target_env = "ohos")]
    ohos::hilog_numbers("voice", line);
    #[cfg(not(target_env = "ohos"))]
    let _ = line;
}

/// The calling thread's work is what the user waits on (HarmonyOS's QoS, as Android's FunHints tell ADPF): an input
/// method's threads at their default run on the small cores. Its QoS level after, -1 where it did not take (the
/// emulator): then nothing changes.
pub(crate) fn voice_user_waits() -> i32 {
    qos::user_interactive()
}

/// The calling thread back to its default QoS, so an idle keyboard holds no big core.
pub(crate) fn voice_idle() {
    qos::reset();
}

/// [voice_user_waits] for a thread a recognizer makes, which only the thread itself may ask.
pub(crate) extern "C" fn voice_thread_busy() {
    voice_user_waits();
}

/// [voice_idle] for a thread a recognizer made.
pub(crate) extern "C" fn voice_thread_idle() {
    voice_idle();
}

/// The calling thread at the voice's QoS while held, back to the default when dropped: on the same thread, as only a
/// thread itself may set its own, hence not Send.
pub(crate) struct VoiceBusy(std::marker::PhantomData<*const ()>);

impl VoiceBusy {
    pub(crate) fn new() -> VoiceBusy {
        voice_user_waits();
        VoiceBusy(std::marker::PhantomData)
    }
}

impl Drop for VoiceBusy {
    fn drop(&mut self) {
        voice_idle();
    }
}

/// The calling thread's QoS level, -1 if unknown.
#[cfg(any(target_env = "ohos", test))]
pub(crate) fn voice_qos() -> i32 {
    qos::level()
}

#[cfg(target_env = "ohos")]
mod qos {
    use std::ffi::c_int;

    #[link(name = "qos")]
    unsafe extern "C" {
        fn OH_QoS_SetThreadQoS(level: c_int) -> c_int;
        fn OH_QoS_ResetThreadQoS() -> c_int;
        fn OH_QoS_GetThreadQoS(level: *mut c_int) -> c_int;
    }

    // qos.h's QoS_Level: BACKGROUND, UTILITY, DEFAULT, USER_INITIATED, DEADLINE_REQUEST, USER_INTERACTIVE
    const USER_INTERACTIVE: c_int = 5;

    pub(super) fn user_interactive() -> i32 {
        // SAFETY: sets the calling thread's own level
        if unsafe { OH_QoS_SetThreadQoS(USER_INTERACTIVE) } != 0 {
            return -1;
        }
        level()
    }

    pub(super) fn reset() {
        // SAFETY: resets the calling thread's own level; one never set fails, as nothing to undo
        unsafe { OH_QoS_ResetThreadQoS() };
    }

    pub(super) fn level() -> i32 {
        let mut l: c_int = -1;
        // SAFETY: writes one int it is given
        if unsafe { OH_QoS_GetThreadQoS(&mut l) } == 0 { l } else { -1 }
    }
}

// the host's stand-in, a level per thread, for the tests of who asks and when
#[cfg(not(target_env = "ohos"))]
mod qos {
    use std::cell::Cell;

    thread_local!(static LEVEL: Cell<i32> = const { Cell::new(-1) });

    pub(super) fn user_interactive() -> i32 {
        LEVEL.with(|l| l.set(5));
        level()
    }

    pub(super) fn reset() {
        LEVEL.with(|l| l.set(-1));
    }

    pub(super) fn level() -> i32 {
        LEVEL.with(Cell::get)
    }
}
