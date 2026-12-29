// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! 悬浮语音键盘's rules ([Board]) for Android, through plain JNI on Kotlin's `RustVoiceBoard`.

use jni_sys::{JNIEnv, jboolean, jclass, jfloat, jint, jlong, jobject, jstring};
use std::ffi::c_void;
use youmo_board::field::EditorTraits;
use youmo_board::floating::Spot;
use youmo_board::shortcut::KeyCommand;
use youmo_board::voice_board::{self, Board, Situation};

use crate::board_door::{string, units};
use crate::board_touch_door::{boxed, release};
use crate::jni_door::method;
use crate::touch_door::bind;

/// # Safety
/// [handle] [make]'s, which Kotlin releases once its object is no more; main thread only, nothing called back.
unsafe fn board<'a>(handle: jlong) -> &'a mut Board {
    // SAFETY: as above
    unsafe { &mut *(handle as usize as *mut Board) }
}

/// # Safety
/// [env] the calling thread's, [s] a live String or null.
unsafe fn read(env: *mut JNIEnv, s: jstring) -> String {
    // SAFETY: as above
    String::from_utf16_lossy(&unsafe { units(env, s) })
}

/// # Safety
/// [env] the calling thread's.
unsafe fn given(env: *mut JNIEnv, text: &str) -> jstring {
    let text: Vec<u16> = text.encode_utf16().collect();
    // SAFETY: as above
    unsafe { string(env, Some(&text)) }
}

fn pack(x: f32, y: f32) -> jlong {
    ((u64::from(x.to_bits()) << 32) | u64::from(y.to_bits())) as i64
}

unsafe extern "system" fn make(_: *mut JNIEnv, _: jclass) -> jlong {
    crate::error::hook_panics();
    boxed(Board::default())
}

// a char an act, by its number
unsafe extern "system" fn told(
    env: *mut JNIEnv,
    _: jobject,
    handle: jlong,
    event: jint,
    now: jlong,
    dy: jfloat,
    key: jint,
) -> jstring {
    // SAFETY: as [board]
    let acts = unsafe { board(handle) }.told(event, now, dy, key);
    // SAFETY: the calling thread's env
    unsafe { given(env, &acts.into_iter().map(|a| char::from(a.code())).collect::<String>()) }
}

unsafe extern "system" fn state(_: *mut JNIEnv, _: jobject, handle: jlong) -> jint {
    // SAFETY: as [board]
    unsafe { board(handle) }.talk.state() as jint
}

unsafe extern "system" fn began(env: *mut JNIEnv, _: jobject, handle: jlong, selected: jstring) {
    // SAFETY: as [board]; a live String
    unsafe { board(handle).said.began(&read(env, selected)) };
}

unsafe extern "system" fn wrote(env: *mut JNIEnv, _: jobject, handle: jlong, text: jstring) {
    // SAFETY: as [board]; a live String
    unsafe { board(handle).said.told(&read(env, text)) };
}

unsafe extern "system" fn forget(_: *mut JNIEnv, _: jobject, handle: jlong) {
    // SAFETY: as [board]
    unsafe { board(handle) }.said.forget();
}

// how much was said, -1 none; the units to read before the cursor in the high half
unsafe extern "system" fn count(_: *mut JNIEnv, _: jobject, handle: jlong) -> jlong {
    // SAFETY: as [board]
    let said = &unsafe { board(handle) }.said;
    said.count().map_or(-1, |n| (said.units() as i64) << 32 | n as i64)
}

// the units to delete, a newline, then what goes in; null where it is not taken back
unsafe extern "system" fn undo(env: *mut JNIEnv, _: jobject, handle: jlong, before: jstring) -> jstring {
    // SAFETY: as [board]; a live String, the calling thread's env
    unsafe {
        match board(handle).said.undo(&read(env, before)) {
            Some(u) => given(env, &format!("{}\n{}", u.delete, u.put)),
            None => std::ptr::null_mut(),
        }
    }
}

unsafe extern "system" fn mark(
    env: *mut JNIEnv,
    _: jobject,
    handle: jlong,
    slot: jstring,
    before: jstring,
) -> jboolean {
    // SAFETY: as [board]; live Strings
    unsafe { board(handle).said.mark(&read(env, slot), &read(env, before)) }
}

// bits: on, aside, voice pack, text pack, on screen; password, number
unsafe extern "system" fn shown(_: *mut JNIEnv, _: jclass, bits: jint) -> jboolean {
    let bit = |i: i32| bits & (1 << i) != 0;
    let s = Situation { on: bit(0), aside: bit(1), voice_pack: bit(2), text_pack: bit(3), on_screen: bit(4) };
    voice_board::shown(s, &EditorTraits { is_password: bit(5), is_number: bit(6), ..EditorTraits::default() })
}

// a NUL between two
unsafe extern "system" fn slots(env: *mut JNIEnv, _: jclass, raw: jstring) -> jstring {
    // SAFETY: a live String, the calling thread's env
    unsafe { given(env, &voice_board::slots(&read(env, raw)).map(|s| voice_board::slot_text(&s)).join("\0")) }
}

unsafe extern "system" fn with_slot(env: *mut JNIEnv, _: jclass, raw: jstring, at: jint, slot: jstring) -> jstring {
    // SAFETY: live Strings, the calling thread's env
    unsafe {
        let raw = read(env, raw);
        let made = voice_board::slot_of(&read(env, slot)).map(|s| voice_board::with_slot(&raw, at.max(0) as usize, s));
        given(env, &made.unwrap_or(raw))
    }
}

// 1 a slot may have it, 2 it opens in the ordinary keyboard's place
unsafe extern "system" fn command(env: *mut JNIEnv, _: jclass, key: jstring) -> jint {
    // SAFETY: a live String
    KeyCommand::of_key(&unsafe { read(env, key) })
        .map_or(0, |c| i32::from(voice_board::offered(c)) | i32::from(voice_board::stands_aside(c)) << 1)
}

unsafe extern "system" fn width(_: *mut JNIEnv, _: jclass, screen: jint) -> jint {
    voice_board::width_dp(screen)
}

// `caret` from and to, NaN for none
unsafe extern "system" fn first_spot(
    _: *mut JNIEnv,
    _: jclass,
    w: jfloat,
    h: jfloat,
    room_w: jfloat,
    room_h: jfloat,
    density: jfloat,
    from: jfloat,
    to: jfloat,
) -> jlong {
    let caret = (!from.is_nan() && !to.is_nan()).then_some((from, to));
    let s = voice_board::first_spot((w, h), (room_w, room_h), density, caret);
    pack(s.x, s.y)
}

unsafe extern "system" fn stepped(_: *mut JNIEnv, _: jclass, x: jfloat, y: jfloat, dx: jint, dy: jint) -> jlong {
    let s = voice_board::stepped(Spot { x, y }, dx, dy);
    pack(s.x, s.y)
}

/// # Safety
/// As [crate::touch_door::register].
pub(crate) unsafe fn register(env: *mut JNIEnv) -> bool {
    let methods = [
        method(b"make\0", b"()J\0", make as *mut c_void),
        method(b"release\0", b"(J)V\0", release::<Board> as *mut c_void),
        method(b"told\0", b"(JIJFI)Ljava/lang/String;\0", told as *mut c_void),
        method(b"state\0", b"(J)I\0", state as *mut c_void),
        method(b"began\0", b"(JLjava/lang/String;)V\0", began as *mut c_void),
        method(b"wrote\0", b"(JLjava/lang/String;)V\0", wrote as *mut c_void),
        method(b"forget\0", b"(J)V\0", forget as *mut c_void),
        method(b"count\0", b"(J)J\0", count as *mut c_void),
        method(b"undo\0", b"(JLjava/lang/String;)Ljava/lang/String;\0", undo as *mut c_void),
        method(b"mark\0", b"(JLjava/lang/String;Ljava/lang/String;)Z\0", mark as *mut c_void),
        method(b"shown\0", b"(I)Z\0", shown as *mut c_void),
        method(b"slots0\0", b"(Ljava/lang/String;)Ljava/lang/String;\0", slots as *mut c_void),
        method(b"withSlot\0", b"(Ljava/lang/String;ILjava/lang/String;)Ljava/lang/String;\0", with_slot as *mut c_void),
        method(b"command\0", b"(Ljava/lang/String;)I\0", command as *mut c_void),
        method(b"width\0", b"(I)I\0", width as *mut c_void),
        method(b"firstSpot\0", b"(FFFFFFF)J\0", first_spot as *mut c_void),
        method(b"stepped0\0", b"(FFII)J\0", stepped as *mut c_void),
    ];
    // SAFETY: as above
    unsafe { bind(env, c"org/fcitx/fcitx5/android/engine/rs/RustVoiceBoard", &methods) }.is_some()
}
