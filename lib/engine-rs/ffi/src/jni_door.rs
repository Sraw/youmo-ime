//! The doors of every key through plain JNI (`RegisterNatives` on Kotlin's `JniDoor`), as JNA's crossing costs a
//! phone 0.3–0.5 ms a call: onEvent, candidates, offers, inkEnded, tableKeyboard, withheld, context, make, glide, ink,
//! inkSent, tableKeys, withheldOf, and release; the rest go through JNA. The same [RustEngine] methods, answering the
//! bytes UniFFI writes into a RustBuffer, which the generated Kotlin converters read. The answer's first byte says
//! which: 0 the value, 1 an [EngineError].

use crate::host::RustHost;
use crate::{EngineError, RsAction, RsGlidePath, RustEngine, Time, UniFfiTag, Utf16};
use jni_sys::{
    JNI_ERR, JNI_OK, JNI_VERSION_1_6, JNIEnv, JNINativeMethod, JavaVM, jboolean, jbyteArray, jclass, jint, jlong,
    jobjectArray, jsize, jstring,
};
use std::ffi::{c_char, c_void};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use uniffi::{Lift, Lower};

const CLASS: &[u8] = b"org/fcitx/fcitx5/android/engine/rs/JniDoor\0";

/// What `JniDoor`'s calls are given: the engine's UniFFI handle, cloned for it (an `Arc` leaked once).
///
/// # Safety
/// [handle] is `RustEngine.uniffiCloneHandle()`'s, not yet released.
unsafe fn engine<'a>(handle: jlong) -> &'a RustEngine {
    // SAFETY: the handle is Arc::into_raw's of a live RustEngine, its count held by JniDoor till release
    unsafe { &*(handle as u64 as usize as *const RustEngine) }
}

fn answer<T: Lower<UniFfiTag>>(r: Result<T, EngineError>) -> Vec<u8> {
    let mut buf = Vec::with_capacity(64);
    match r {
        Ok(v) => {
            buf.push(0);
            T::write(v, &mut buf);
        }
        Err(e) => {
            buf.push(1);
            <EngineError as Lower<UniFfiTag>>::write(e, &mut buf);
        }
    }
    buf
}

/// # Safety
/// [env] is the calling thread's.
pub(crate) unsafe fn bytes_out(env: *mut JNIEnv, bytes: &[u8]) -> jbyteArray {
    // SAFETY: the env's table is the JVM's, valid on this thread
    unsafe {
        let f = &**env;
        let array = (f.v1_6.NewByteArray)(env, bytes.len() as jsize);
        if !array.is_null() {
            (f.v1_6.SetByteArrayRegion)(env, array, 0, bytes.len() as jsize, bytes.as_ptr().cast());
        }
        array
    }
}

/// # Safety
/// [env] is the calling thread's, [s] a live String or null.
unsafe fn units(env: *mut JNIEnv, s: jstring) -> Vec<u16> {
    if s.is_null() {
        return Vec::new();
    }
    // SAFETY: as above; the region is the string's own length
    unsafe {
        let f = &**env;
        let n = (f.v1_6.GetStringLength)(env, s);
        let mut out = vec![0u16; n as usize];
        (f.v1_6.GetStringRegion)(env, s, 0, n, out.as_mut_ptr());
        out
    }
}

/// # Safety
/// [env] is the calling thread's, [a] a live byte[] or null.
pub(crate) unsafe fn bytes_in(env: *mut JNIEnv, a: jbyteArray) -> Option<Vec<u8>> {
    if a.is_null() {
        return None;
    }
    // SAFETY: as above
    unsafe {
        let f = &**env;
        let n = (f.v1_6.GetArrayLength)(env, a);
        let mut out = vec![0u8; n as usize];
        (f.v1_6.GetByteArrayRegion)(env, a, 0, n, out.as_mut_ptr().cast());
        Some(out)
    }
}

// [f]'s answer; a panic outside the engine's own catch (reading the arguments, encoding the answer) answered as one
// and counted as the engine's are: none unwinds across `extern "system"`, where it would abort
fn guarded(engine: &RustEngine, f: impl FnOnce() -> Vec<u8>) -> Vec<u8> {
    catch_unwind(AssertUnwindSafe(f)).unwrap_or_else(|payload| {
        let (reason, trace) = crate::error::caught(&*payload);
        engine.panicked_outside(&trace);
        answer::<bool>(Err(EngineError::Panic { reason }))
    })
}

// the host's own panic answered as JNA's crossing answers it, not counted as the engine's: the engine counts its own
fn uncounted<T>(f: impl FnOnce() -> Result<T, EngineError>) -> Result<T, EngineError> {
    catch_unwind(AssertUnwindSafe(f))
        .unwrap_or_else(|payload| Err(EngineError::Panic { reason: crate::error::caught(&*payload).0 }))
}

/// [f]'s answer on the engine [handle] names, as a byte[]: see [guarded].
///
/// # Safety
/// [env] is the calling thread's; [handle] as [engine]'s.
unsafe fn door(env: *mut JNIEnv, handle: jlong, f: impl FnOnce(&RustEngine) -> Vec<u8>) -> jbyteArray {
    // SAFETY: the caller's handle
    let e = unsafe { engine(handle) };
    let bytes = guarded(e, || f(e));
    // SAFETY: the caller's env
    unsafe { bytes_out(env, &bytes) }
}

// an argument Kotlin wrote with the generated converter; one that does not read is a panic, counted as UniFFI's are
fn lifted<T: Lift<UniFfiTag>>(engine: &RustEngine, bytes: &[u8]) -> Result<T, EngineError> {
    T::try_read(&mut &bytes[..]).map_err(|e| {
        let reason = format!("payload: {e}");
        engine.panicked_outside(&reason);
        EngineError::Panic { reason }
    })
}

// a door answering nothing: read as a Boolean and dropped
fn done(r: Result<(), EngineError>) -> Vec<u8> {
    answer(r.map(|()| true))
}

fn im_of(units: Vec<u16>) -> String {
    String::from_utf16_lossy(&units)
}

#[allow(clippy::too_many_arguments)]
unsafe extern "system" fn on_event(
    env: *mut JNIEnv,
    _: jclass,
    handle: jlong,
    now: jlong,
    uptime: jlong,
    offset: jint,
    im: jstring,
    event: jint,
    arg: jint,
    learning: jboolean,
    payload: jbyteArray,
) -> jbyteArray {
    // SAFETY: JNI's arguments on JNI's thread; the handle JniDoor's
    unsafe {
        door(env, handle, |e| {
            let im = im_of(units(env, im));
            let payload = match bytes_in(env, payload).map(|b| lifted::<Option<RsAction>>(e, &b)).transpose() {
                Ok(p) => p.flatten(),
                Err(e) => return answer::<bool>(Err(e)),
            };
            let time = Time { now, uptime, offset };
            answer(e.on_event(time, im, event, arg, learning, payload))
        })
    }
}

unsafe extern "system" fn candidates(
    env: *mut JNIEnv,
    _: jclass,
    handle: jlong,
    im: jstring,
    from: jint,
    count: jint,
) -> jbyteArray {
    // SAFETY: as on_event
    unsafe { door(env, handle, |e| answer(e.candidates(im_of(units(env, im)), from, count))) }
}

unsafe extern "system" fn offers(env: *mut JNIEnv, _: jclass, handle: jlong, im: jstring, index: jint) -> jbyteArray {
    // SAFETY: as on_event
    unsafe { door(env, handle, |e| answer(e.offers(im_of(units(env, im)), index))) }
}

unsafe extern "system" fn ink_ended(env: *mut JNIEnv, _: jclass, handle: jlong) -> jbyteArray {
    // SAFETY: as on_event
    unsafe { door(env, handle, |e| answer(e.ink_ended())) }
}

unsafe extern "system" fn table_keyboard(env: *mut JNIEnv, _: jclass, handle: jlong, im: jstring) -> jbyteArray {
    // SAFETY: as on_event
    unsafe { door(env, handle, |e| answer(e.table_keyboard(im_of(units(env, im))))) }
}

unsafe extern "system" fn withheld(env: *mut JNIEnv, _: jclass, handle: jlong, text: jstring) -> jbyteArray {
    // SAFETY: as on_event
    unsafe { door(env, handle, |e| answer(e.withheld(Utf16(units(env, text))))) }
}

#[allow(clippy::too_many_arguments)]
unsafe extern "system" fn context(
    env: *mut JNIEnv,
    _: jclass,
    handle: jlong,
    now: jlong,
    uptime: jlong,
    offset: jint,
    im: jstring,
    before: jstring,
    flags: jint,
    after: jstring,
) -> jbyteArray {
    // SAFETY: as on_event
    unsafe {
        door(env, handle, |e| {
            let (im, before) = (im_of(units(env, im)), Utf16(units(env, before)));
            let after = (!after.is_null()).then(|| Utf16(units(env, after)));
            let on = |bit: jint| flags & bit != 0;
            let time = Time { now, uptime, offset };
            answer(e.context(time, im, before, on(1), on(2), on(4), after, on(8), on(16)))
        })
    }
}

unsafe extern "system" fn make(
    env: *mut JNIEnv,
    _: jclass,
    handle: jlong,
    now: jlong,
    uptime: jlong,
    offset: jint,
    im: jstring,
) -> jbyteArray {
    // SAFETY: as on_event
    unsafe { door(env, handle, |e| done(e.make(Time { now, uptime, offset }, im_of(units(env, im))))) }
}

#[allow(clippy::too_many_arguments)]
unsafe extern "system" fn glide(
    env: *mut JNIEnv,
    _: jclass,
    handle: jlong,
    now: jlong,
    uptime: jlong,
    offset: jint,
    im: jstring,
    path: jbyteArray,
) -> jbyteArray {
    // SAFETY: as on_event
    unsafe {
        door(env, handle, |e| {
            let im = im_of(units(env, im));
            match lifted::<RsGlidePath>(e, &bytes_in(env, path).unwrap_or_default()) {
                Ok(g) => answer(e.glide(Time { now, uptime, offset }, im, g)),
                Err(e) => answer::<bool>(Err(e)),
            }
        })
    }
}

#[allow(clippy::too_many_arguments)]
unsafe extern "system" fn ink(
    env: *mut JNIEnv,
    _: jclass,
    handle: jlong,
    now: jlong,
    uptime: jlong,
    offset: jint,
    piece: jbyteArray,
    shown: jboolean,
    im: jstring,
) -> jbyteArray {
    // SAFETY: as on_event
    unsafe {
        door(env, handle, |e| {
            let im = im_of(units(env, im));
            let time = Time { now, uptime, offset };
            match lifted::<RsAction>(e, &bytes_in(env, piece).unwrap_or_default()) {
                Ok(a) => done(e.ink(time, a, shown, im)),
                Err(e) => answer::<bool>(Err(e)),
            }
        })
    }
}

#[allow(clippy::too_many_arguments)]
unsafe extern "system" fn ink_sent(
    env: *mut JNIEnv,
    _: jclass,
    handle: jlong,
    now: jlong,
    uptime: jlong,
    offset: jint,
    piece: jbyteArray,
    im: jstring,
) -> jbyteArray {
    // SAFETY: as on_event
    unsafe {
        door(env, handle, |e| {
            let im = im_of(units(env, im));
            match lifted::<RsAction>(e, &bytes_in(env, piece).unwrap_or_default()) {
                Ok(a) => done(e.ink_sent(Time { now, uptime, offset }, a, im)),
                Err(e) => answer::<bool>(Err(e)),
            }
        })
    }
}

unsafe extern "system" fn table_keys(env: *mut JNIEnv, _: jclass, handle: jlong, im: jstring) -> jbyteArray {
    // SAFETY: as on_event
    unsafe { door(env, handle, |e| answer(e.table_keys(im_of(units(env, im))))) }
}

unsafe extern "system" fn withheld_of(env: *mut JNIEnv, _: jclass, handle: jlong, texts: jobjectArray) -> jbyteArray {
    // SAFETY: as on_event; each element a String of the array, its local reference let go as read
    unsafe {
        door(env, handle, |e| {
            let f = &**env;
            let n = if texts.is_null() { 0 } else { (f.v1_6.GetArrayLength)(env, texts) };
            let read = (0..n).map(|i| {
                let s = (f.v1_6.GetObjectArrayElement)(env, texts, i);
                let t = Utf16(units(env, s));
                (f.v1_6.DeleteLocalRef)(env, s);
                t
            });
            answer(e.withheld_of(read.collect()))
        })
    }
}

/// A key into the host [host] names (`RustHost.uniffiCloneHandle()`'s, held till [release_host]) through the engine
/// [handle]'s door: JNA's crossing at each key cost its time and two buffers' calls more. [flags]: release, virtual.
#[allow(clippy::too_many_arguments)]
unsafe extern "system" fn host_send_key(
    env: *mut JNIEnv,
    _: jclass,
    handle: jlong,
    host: jlong,
    now: jlong,
    uptime: jlong,
    offset: jint,
    sym: jint,
    states: jint,
    flags: jint,
    timestamp: jint,
    payload: jbyteArray,
) -> jbyteArray {
    // SAFETY: JNI's arguments on JNI's thread; the handles JniDoor's and RustHostDoor's
    unsafe {
        door(env, handle, |e| {
            let payload = match bytes_in(env, payload).map(|b| lifted::<Option<RsAction>>(e, &b)).transpose() {
                Ok(p) => p.flatten(),
                Err(e) => return answer::<bool>(Err(e)),
            };
            let host = &*(host as u64 as usize as *const RustHost);
            let time = Time { now, uptime, offset };
            answer(uncounted(|| host.send_key(time, sym, states, flags & 1 != 0, flags & 2 != 0, timestamp, payload)))
        })
    }
}

// on the host's thread after its close_host: what it still holds is let go there
unsafe extern "system" fn release_host(_: *mut JNIEnv, _: jclass, host: jlong) {
    // SAFETY: the count RustHostDoor held, given back once
    let h = unsafe { Arc::from_raw(host as u64 as usize as *const RustHost) };
    let _ = catch_unwind(AssertUnwindSafe(|| drop(h)));
}

unsafe extern "system" fn release(_: *mut JNIEnv, _: jclass, handle: jlong) {
    // SAFETY: the count JniDoor held, given back once
    let e = unsafe { Arc::from_raw(handle as u64 as usize as *const RustEngine) };
    released(e);
}

// the last count drops the whole engine here, maybe mid-door on the engine's thread: a panic in a Drop logged, not
// unwound across `extern "system"`
fn released(e: Arc<RustEngine>) {
    let listener = e.listener.clone();
    if let Err(payload) = catch_unwind(AssertUnwindSafe(|| drop(e))) {
        let (_, trace) = crate::error::caught(&*payload);
        listener.log(3, format!("the engine panicked as it was let go: {trace}"));
    }
}

pub(crate) fn method(name: &'static [u8], signature: &'static [u8], f: *mut c_void) -> JNINativeMethod {
    JNINativeMethod { name: name.as_ptr() as *mut c_char, signature: signature.as_ptr() as *mut c_char, fnPtr: f }
}

/// Run by `System.loadLibrary` (JniDoor's), not by JNA's load: the natives registered on the class that loads it.
///
/// # Safety
/// Called by the JVM with its own VM.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn JNI_OnLoad(vm: *mut JavaVM, _: *mut c_void) -> jint {
    let methods = [
        method(b"onEvent\0", b"(JJJILjava/lang/String;IIZ[B)[B\0", on_event as *mut c_void),
        method(b"candidates\0", b"(JLjava/lang/String;II)[B\0", candidates as *mut c_void),
        method(b"offers\0", b"(JLjava/lang/String;I)[B\0", offers as *mut c_void),
        method(b"inkEnded\0", b"(J)[B\0", ink_ended as *mut c_void),
        method(b"tableKeyboard\0", b"(JLjava/lang/String;)[B\0", table_keyboard as *mut c_void),
        method(b"withheld\0", b"(JLjava/lang/String;)[B\0", withheld as *mut c_void),
        method(
            b"context\0",
            b"(JJJILjava/lang/String;Ljava/lang/String;ILjava/lang/String;)[B\0",
            context as *mut c_void,
        ),
        method(b"make\0", b"(JJJILjava/lang/String;)[B\0", make as *mut c_void),
        method(b"glide\0", b"(JJJILjava/lang/String;[B)[B\0", glide as *mut c_void),
        method(b"ink\0", b"(JJJI[BZLjava/lang/String;)[B\0", ink as *mut c_void),
        method(b"inkSent\0", b"(JJJI[BLjava/lang/String;)[B\0", ink_sent as *mut c_void),
        method(b"tableKeys\0", b"(JLjava/lang/String;)[B\0", table_keys as *mut c_void),
        method(b"withheldOf\0", b"(J[Ljava/lang/String;)[B\0", withheld_of as *mut c_void),
        method(b"hostSendKey\0", b"(JJJJIIIII[B)[B\0", host_send_key as *mut c_void),
        method(b"releaseHost\0", b"(J)V\0", release_host as *mut c_void),
        method(b"release\0", b"(J)V\0", release as *mut c_void),
    ];
    // SAFETY: the VM's own table; FindClass by the loading class's loader, as JNI_OnLoad's is
    unsafe {
        let mut env: *mut c_void = std::ptr::null_mut();
        if ((**vm).v1_2.GetEnv)(vm, &mut env, JNI_VERSION_1_6) != JNI_OK {
            return JNI_ERR;
        }
        let env = env as *mut JNIEnv;
        let f = &**env;
        let class = (f.v1_6.FindClass)(env, CLASS.as_ptr().cast());
        if class.is_null() {
            // loaded by another class: no door to register, the exception left for the loader
            return JNI_ERR;
        }
        if (f.v1_6.RegisterNatives)(env, class, methods.as_ptr(), methods.len() as jint) != JNI_OK {
            return JNI_ERR;
        }
        let board = crate::board_door::methods();
        let class = (f.v1_6.FindClass)(env, crate::board_door::CLASS.as_ptr().cast());
        if class.is_null() || (f.v1_6.RegisterNatives)(env, class, board.as_ptr(), board.len() as jint) != JNI_OK {
            return JNI_ERR;
        }
        if !crate::touch_door::register(env)
            || !crate::board_touch_door::register(env)
            || !crate::swipe_door::register(env)
            || !crate::edit_door::register(env)
            || !crate::last_commit_door::register(env)
            || !crate::voice_board_door::register(env)
            || !crate::mark_offers_door::register(env)
            || !crate::hardware_door::register(env)
            || !crate::policy_door::register(env)
            || !crate::bar_door::register(env)
            || !crate::popup_door::register(env)
            || !crate::floating_door::register(env)
            || !crate::panel_door::register(env)
            || !crate::voice_door::register(env)
        {
            return JNI_ERR;
        }
    }
    JNI_VERSION_1_6
}

#[cfg(test)]
mod tests {
    use super::*;

    // contract: JniDoor.kt reads the first byte, 0 the value or 1 an error, then the rest with UniFFI's converters
    #[test]
    fn answers_carry_uniffis_bytes_after_which_one() {
        let ok = answer::<Option<u32>>(Ok(Some(7)));
        assert_eq!(ok[0], 0);
        assert_eq!(<Option<u32> as Lift<UniFfiTag>>::try_read(&mut &ok[1..]).unwrap(), Some(7));
        let mut uniffi = Vec::new();
        <Option<u32> as Lower<UniFfiTag>>::write(Some(7), &mut uniffi);
        assert_eq!(&ok[1..], &uniffi[..]);
        let err = answer::<bool>(Err(EngineError::Io { file: "f".into(), reason: "r".into() }));
        assert_eq!(err[0], 1);
        let back = <EngineError as Lift<UniFfiTag>>::try_read(&mut &err[1..]).unwrap();
        assert_eq!(back, EngineError::Io { file: "f".into(), reason: "r".into() });
    }

    #[test]
    fn a_payload_that_does_not_read_and_a_panic_at_the_door_answer_a_panic_counted() {
        let files = Arc::new(crate::tests::Files::default());
        let e = RustEngine::open(files.clone(), crate::tests::start(None));
        // a tag past the enum's, and an Option's tag with its value cut off
        let rows: [(&str, &[u8]); 2] = [("a tag of no action", &[0xff, 0xff, 0xff, 0xff]), ("cut off", &[1])];
        let failed: Vec<String> = rows
            .iter()
            .filter_map(|(why, bytes)| {
                let r = lifted::<Option<RsAction>>(&e, bytes);
                let ok = matches!(&r, Err(EngineError::Panic { reason }) if reason.starts_with("payload"));
                (!ok).then(|| format!("{why}: {r:?}"))
            })
            .collect();
        assert!(failed.is_empty(), "{failed:?}");
        assert_eq!(e.panics(), 2, "one counted for each row");
        let answered = guarded(&e, || panic!("reading an argument"));
        assert_eq!(answered[0], 1, "an error, not an unwinding");
        let back = <EngineError as Lift<UniFfiTag>>::try_read(&mut &answered[1..]).unwrap();
        assert!(matches!(&back, EngineError::Panic { reason } if reason.contains("reading an argument")), "{back:?}");
        assert_eq!(e.panics(), 3);
        assert!(files.logged().iter().any(|l| l.contains("reading an argument")));
    }

    #[test]
    fn the_hosts_own_panic_at_the_door_answers_a_panic_not_counted_as_the_engines() {
        let e = RustEngine::open(Arc::new(crate::tests::Files::default()), crate::tests::start(None));
        let answered = guarded(&e, || answer::<bool>(uncounted(|| panic!("inside the host"))));
        let back = <EngineError as Lift<UniFfiTag>>::try_read(&mut &answered[1..]).unwrap();
        assert!(matches!(&back, EngineError::Panic { reason } if reason.contains("inside the host")), "{back:?}");
        assert_eq!(e.panics(), 0, "JNA's crossing counts none either");
    }
}
