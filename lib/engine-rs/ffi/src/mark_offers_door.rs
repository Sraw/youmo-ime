// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! What the bar offers after the nine keys' 1 ([MarkOffers]) for Android, through plain JNI on Kotlin's `RustMarkOffers`.

use jni_sys::{JNIEnv, jboolean, jclass, jint, jlong, jobject, jobjectArray, jstring};
use std::ffi::c_void;
use youmo_board::mark_offers::MarkOffers;

use crate::board_door::{string, units};
use crate::board_touch_door::{boxed, release};
use crate::hardware_door::strings;
use crate::jni_door::method;
use crate::touch_door::bind;

/// # Safety
/// [handle] [make]'s, which Kotlin releases once its object is no more; main thread only, nothing called back.
unsafe fn offers<'a>(handle: jlong) -> &'a mut MarkOffers {
    // SAFETY: as above
    unsafe { &mut *(handle as usize as *mut MarkOffers) }
}

unsafe extern "system" fn make(_: *mut JNIEnv, _: jclass) -> jlong {
    crate::error::hook_panics();
    boxed(MarkOffers::default())
}

// between the texts of an answer
const NEXT: &str = "\u{1f}";

// [marks]: a key and what it types, one after the other
unsafe extern "system" fn typed(
    env: *mut JNIEnv,
    _: jobject,
    handle: jlong,
    mark: jstring,
    lists: jstring,
    marks: jobjectArray,
) {
    // SAFETY: as [offers]; live Strings, a live array of them
    unsafe {
        let text = |s| String::from_utf16_lossy(&units(env, s));
        let marks = strings(env, marks).as_chunks::<2>().0.iter().map(|[k, v]| (k.clone(), v.clone())).collect();
        offers(handle).typed(&text(mark), &text(lists), marks);
    }
}

unsafe extern "system" fn shown(env: *mut JNIEnv, _: jobject, handle: jlong) -> jstring {
    // SAFETY: as [offers]; the calling thread's env
    unsafe {
        let shown = offers(handle).shown();
        let text = (!shown.is_empty()).then(|| shown.join(NEXT).encode_utf16().collect::<Vec<_>>());
        string(env, text.as_deref())
    }
}

/// What to put in, then what goes for it; null for none.
unsafe extern "system" fn pick(env: *mut JNIEnv, _: jobject, handle: jlong, index: jint) -> jstring {
    // SAFETY: as [offers]; the calling thread's env
    unsafe {
        let picked = offers(handle).pick(index as usize);
        let text = picked.map(|p| [p.text, p.replacing].join(NEXT).encode_utf16().collect::<Vec<_>>());
        string(env, text.as_deref())
    }
}

unsafe extern "system" fn end(_: *mut JNIEnv, _: jobject, handle: jlong) -> jboolean {
    // SAFETY: as [offers]
    unsafe { offers(handle) }.end()
}

/// # Safety
/// As [crate::touch_door::register].
pub(crate) unsafe fn register(env: *mut JNIEnv) -> bool {
    let methods = [
        method(b"make\0", b"()J\0", make as *mut c_void),
        method(b"release\0", b"(J)V\0", release::<MarkOffers> as *mut c_void),
        method(b"typed\0", b"(JLjava/lang/String;Ljava/lang/String;[Ljava/lang/String;)V\0", typed as *mut c_void),
        method(b"shown\0", b"(J)Ljava/lang/String;\0", shown as *mut c_void),
        method(b"pick\0", b"(JI)Ljava/lang/String;\0", pick as *mut c_void),
        method(b"end\0", b"(J)Z\0", end as *mut c_void),
    ];
    // SAFETY: as above
    unsafe { bind(env, c"org/fcitx/fcitx5/android/engine/rs/RustMarkOffers", &methods) }.is_some()
}
