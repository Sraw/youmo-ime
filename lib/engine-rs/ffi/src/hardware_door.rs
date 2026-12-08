//! A hardware keyboard's shortcuts and taken keys (the board crate's `hardware_keys`) for Android, through plain JNI on
//! Kotlin's `RustHardwareKeys` and `RustTakenKey`. Nothing calls back.

use jni_sys::{JNIEnv, jboolean, jclass, jint, jlong, jobject, jobjectArray, jstring};
use std::cell::RefCell;
use std::ffi::c_void;
use std::sync::{Mutex, PoisonError};
use youmo_board::hardware_keys::{HardwareKeys, Switching, TakenKey};
use youmo_board::hardware_shortcuts::{Action, Key, Press};

use crate::board_door::{string, units};
use crate::board_touch_door::{boxed, release};
use crate::jni_door::method;
use crate::touch_door::{bind, guarded};

/// The keys the main thread's alone, the switching the host thread's.
struct Hardware {
    keys: RefCell<HardwareKeys>,
    switching: Mutex<Switching>,
}

// what RustHardwareKeys says of a key
const CTRL: jint = 1;
const SHIFT: jint = 1 << 1;
const OTHERS: jint = 1 << 2;
const REPEAT: jint = 1 << 3;
const UP: jint = 1 << 4;
const APPLIES: jint = 1 << 5;

/// # Safety
/// [env] the calling thread's, [texts] a live String[].
pub(crate) unsafe fn strings(env: *mut JNIEnv, texts: jobjectArray) -> Vec<String> {
    // SAFETY: as above; each element's local reference let go as read
    unsafe {
        let f = &**env;
        let read = |i| {
            let s = (f.GetObjectArrayElement.unwrap())(env, texts, i);
            let text = String::from_utf16_lossy(&units(env, s));
            (f.DeleteLocalRef.unwrap())(env, s);
            text
        };
        (0..(f.GetArrayLength.unwrap())(env, texts)).map(read).collect()
    }
}

unsafe extern "system" fn make(_: *mut JNIEnv, _: jclass) -> jlong {
    crate::error::hook_panics();
    let keys = HardwareKeys::default();
    let switching = Mutex::new(keys.switching());
    boxed(Hardware { keys: RefCell::new(keys), switching })
}

/// Answers the action (1 toggle, 2 next) and whether the key goes no further (bit 2).
///
/// # Safety
/// [handle] [make]'s, which Kotlin releases once its object is no more; main thread only.
unsafe extern "system" fn key(
    env: *mut JNIEnv,
    _: jobject,
    handle: jlong,
    key: jint,
    flags: jint,
    time: jlong,
) -> jint {
    // SAFETY: as above
    let keys = unsafe { &(*(handle as usize as *const Hardware)).keys };
    let on = |flag| flags & flag != 0;
    let run = || {
        let key = [Key::Shift, Key::Ctrl, Key::Space, Key::Other][key as usize];
        let decision = if on(UP) {
            keys.borrow_mut().up(key, time, on(APPLIES))
        } else {
            let press =
                Press { key, ctrl: on(CTRL), shift: on(SHIFT), others: on(OTHERS), repeat: on(REPEAT), time_ms: time };
            keys.borrow_mut().down(press, on(APPLIES))
        };
        let action = match decision.action {
            None => 0,
            Some(Action::Toggle) => 1,
            Some(Action::Next) => 2,
        };
        action | (decision.consumed as jint) << 2
    };
    // SAFETY: the calling thread's env
    unsafe { guarded(env, 0, run) }
}

/// [op] 0: the input methods as they are now, [changed] the one just changed to or null; 1 and 2: where a toggle or the
/// next goes, null for nowhere.
///
/// # Safety
/// [handle] as [key]'s, any thread; the texts live.
unsafe extern "system" fn switching(
    env: *mut JNIEnv,
    _: jobject,
    handle: jlong,
    op: jint,
    changed: jstring,
    current: jstring,
    enabled: jobjectArray,
) -> jstring {
    // SAFETY: as above
    let (hardware, changed, current, enabled) = unsafe {
        let text = |s| String::from_utf16_lossy(&units(env, s));
        let changed = (!changed.is_null()).then(|| text(changed));
        (&(*(handle as usize as *const Hardware)).switching, changed, text(current), strings(env, enabled))
    };
    let run = || {
        let mut s = hardware.lock().unwrap_or_else(PoisonError::into_inner);
        let to = match (op, changed) {
            (1, _) => s.switch(Action::Toggle, &current, &enabled),
            (2, _) => s.switch(Action::Next, &current, &enabled),
            (_, Some(im)) => {
                s.input_method_changed(&im, &current, &enabled);
                None
            }
            (_, None) => {
                s.see(&current, &enabled);
                None
            }
        };
        to.map(|im| im.encode_utf16().collect::<Vec<_>>())
    };
    // SAFETY: the calling thread's env
    unsafe { string(env, guarded(env, None, run).as_deref()) }
}

unsafe extern "system" fn taken_make(_: *mut JNIEnv, _: jclass) -> jlong {
    boxed(TakenKey::default())
}

/// [took]: what the keyboard answered as it was asked, which a repeat is not.
///
/// # Safety
/// [handle] [taken_make]'s, which Kotlin releases once its object is no more; main thread only.
unsafe extern "system" fn taken_down(
    _: *mut JNIEnv,
    _: jobject,
    handle: jlong,
    key: jint,
    repeat: jboolean,
    took: jboolean,
) -> jboolean {
    // SAFETY: as above
    unsafe { (*(handle as usize as *mut TakenKey)).down(key, repeat != 0, || took != 0) as jboolean }
}

/// # Safety
/// As [taken_down].
unsafe extern "system" fn taken_up(_: *mut JNIEnv, _: jobject, handle: jlong, key: jint) -> jboolean {
    // SAFETY: as above
    unsafe { (*(handle as usize as *mut TakenKey)).up(key) as jboolean }
}

/// # Safety
/// As [crate::touch_door::register].
pub(crate) unsafe fn register(env: *mut JNIEnv) -> bool {
    let keys = [
        method(b"make\0", b"()J\0", make as *mut c_void),
        method(b"release\0", b"(J)V\0", release::<Hardware> as *mut c_void),
        method(b"key\0", b"(JIIJ)I\0", key as *mut c_void),
        method(
            b"switching\0",
            b"(JILjava/lang/String;Ljava/lang/String;[Ljava/lang/String;)Ljava/lang/String;\0",
            switching as *mut c_void,
        ),
    ];
    let taken = [
        method(b"make\0", b"()J\0", taken_make as *mut c_void),
        method(b"release\0", b"(J)V\0", release::<TakenKey> as *mut c_void),
        method(b"down\0", b"(JIZZ)Z\0", taken_down as *mut c_void),
        method(b"up\0", b"(JI)Z\0", taken_up as *mut c_void),
    ];
    // SAFETY: as above
    unsafe {
        bind(env, c"org/fcitx/fcitx5/android/engine/rs/RustHardwareKeys", &keys).is_some()
            && bind(env, c"org/fcitx/fcitx5/android/engine/rs/RustTakenKey", &taken).is_some()
    }
}
