// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! What last went into a field ([LastCommit]) for Android, through plain JNI on Kotlin's `RustLastCommit`.

use jni_sys::{JNIEnv, jboolean, jclass, jint, jlong, jobject, jstring};
use std::ffi::c_void;
use youmo_board::last_commit::LastCommit;

use crate::board_door::{string, units};
use crate::board_touch_door::{boxed, release};
use crate::jni_door::method;
use crate::touch_door::bind;

/// # Safety
/// [handle] [make]'s, which Kotlin releases once its object is no more; main thread only, nothing called back.
unsafe fn last<'a>(handle: jlong) -> &'a mut LastCommit {
    // SAFETY: as above
    unsafe { &mut *(handle as usize as *mut LastCommit) }
}

unsafe extern "system" fn make(_: *mut JNIEnv, _: jclass) -> jlong {
    crate::error::hook_panics();
    boxed(LastCommit::default())
}

unsafe extern "system" fn told(
    env: *mut JNIEnv,
    _: jobject,
    handle: jlong,
    text: jstring,
    talk: jint,
    hidden: jboolean,
) {
    // SAFETY: as [last]; [text] a live String
    let (last, text) = unsafe { (last(handle), String::from_utf16_lossy(&units(env, text))) };
    last.told(&text, (talk >= 0).then_some(talk), hidden);
}

unsafe extern "system" fn repeat(
    env: *mut JNIEnv,
    _: jobject,
    handle: jlong,
    password: jboolean,
    typing: jboolean,
) -> jstring {
    // SAFETY: as [last]
    let text = unsafe { last(handle) }.repeat(password, typing).map(|t| t.encode_utf16().collect::<Vec<_>>());
    // SAFETY: the calling thread's env
    unsafe { string(env, text.as_deref()) }
}

unsafe extern "system" fn forget(_: *mut JNIEnv, _: jobject, handle: jlong) {
    // SAFETY: as [last]
    unsafe { last(handle) }.forget();
}

/// # Safety
/// As [crate::touch_door::register].
pub(crate) unsafe fn register(env: *mut JNIEnv) -> bool {
    let methods = [
        method(b"make\0", b"()J\0", make as *mut c_void),
        method(b"release\0", b"(J)V\0", release::<LastCommit> as *mut c_void),
        method(b"told\0", b"(JLjava/lang/String;IZ)V\0", told as *mut c_void),
        method(b"repeat\0", b"(JZZ)Ljava/lang/String;\0", repeat as *mut c_void),
        method(b"forget\0", b"(J)V\0", forget as *mut c_void),
    ];
    // SAFETY: as above
    unsafe { bind(env, c"org/fcitx/fcitx5/android/engine/rs/RustLastCommit", &methods) }.is_some()
}
