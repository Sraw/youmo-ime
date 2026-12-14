//! A key's touch for Android (the board crate's `KeyGesture`), through plain JNI on Kotlin's `RustKeyGesture`, which the
//! callbacks come back to. A key's action runs inside the touch that made it and may come back into the same gesture: a
//! keyboard made again cancels the key under the finger. As Kotlin's did, such a call goes on with the same state at
//! once ([Lent]).

use jni_sys::{
    JNI_FALSE, JNI_TRUE, JNIEnv, JNINativeMethod, jboolean, jclass, jfloat, jint, jlong, jmethodID, jobject, jvalue,
};
use std::cell::{Cell, UnsafeCell};
use std::ffi::{CStr, c_void};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, OnceLock};
use youmo_board::hold::BackspaceHold;
use youmo_board::key_gesture::{Action, Event, GestureType, Key, KeyGesture};

use crate::jni_door::method;

const GESTURE: &CStr = c"org/fcitx/fcitx5/android/engine/rs/RustKeyGesture";
const LIBRARY: &CStr = c"org/fcitx/fcitx5/android/engine/rs/TouchLibrary";
const HOLD: &CStr = c"org/fcitx/fcitx5/android/engine/rs/RustBackspaceHold";

// RustKeyGesture's: a call from inside a callback that lends nothing, to be made again as the call it came inside ends
const REFUSED: jint = 2;
const WAKE_REFUSED: jlong = jlong::MIN;

/// A value a callback may come back to: lent to the callback while it runs.
pub(crate) struct Lent<T> {
    own: UnsafeCell<T>,
    now: Cell<Now<T>>,
}

enum Now<T> {
    Free,
    Busy,
    Lent(*mut T),
}

impl<T> Lent<T> {
    pub(crate) fn new(own: T) -> Self {
        Self { own: UnsafeCell::new(own), now: Cell::new(Now::Free) }
    }

    /// None inside a call that has not lent it.
    pub(crate) fn with<R>(&self, f: impl FnOnce(&mut T) -> R) -> Option<R> {
        let (at, was) = match self.now.replace(Now::Busy) {
            Now::Free => (self.own.get(), Now::Free),
            Now::Lent(at) => (at, Now::Lent(at)),
            Now::Busy => return None,
        };
        // put back by a panic too
        let _back = Back(&self.now, Some(was));
        // SAFETY: no other reference is in use: Free has none out, and the one lent waits for its callback's return
        Some(f(unsafe { &mut *at }))
    }

    /// [f] run with [value], which [Lent::with] gave, for the calls from inside it.
    pub(crate) fn lend<R>(&self, value: &mut T, f: impl FnOnce() -> R) -> R {
        let _back = Back(&self.now, Some(self.now.replace(Now::Lent(value))));
        f()
    }
}

struct Back<'a, T>(&'a Cell<Now<T>>, Option<Now<T>>);

impl<T> Drop for Back<'_, T> {
    fn drop(&mut self) {
        self.0.set(self.1.take().unwrap());
    }
}

/// Whether Kotlin threw inside the call: nothing more is asked of it, and the exception is thrown on as the door returns.
///
/// # Safety
/// [env] is the calling thread's.
pub(crate) unsafe fn thrown(env: *mut JNIEnv) -> bool {
    // SAFETY: the env's table, on this thread
    unsafe { ((**env).ExceptionCheck.unwrap())(env) != JNI_FALSE }
}

/// [f]'s answer; a panic is told to Kotlin's `TouchLibrary`, which counts it and throws, and is answered [failed].
///
/// # Safety
/// [env] is the calling thread's, in a native method of the app's.
pub(crate) unsafe fn guarded<R>(env: *mut JNIEnv, failed: R, f: impl FnOnce() -> R) -> R {
    catch_unwind(AssertUnwindSafe(f)).unwrap_or_else(|payload| {
        let trace: Vec<u16> = crate::error::caught(&*payload).1.encode_utf16().collect();
        // SAFETY: the env's table, on this thread; nothing is called with an exception pending
        unsafe {
            let (f, trace) = (&**env, crate::board_door::string(env, Some(&trace)));
            if trace.is_null() {
                return failed;
            }
            let class = (f.FindClass.unwrap())(env, LIBRARY.as_ptr());
            if class.is_null() {
                return failed;
            }
            let told =
                (f.GetStaticMethodID.unwrap())(env, class, c"panicked".as_ptr(), c"(Ljava/lang/String;)V".as_ptr());
            if !told.is_null() {
                (f.CallStaticVoidMethodA.unwrap())(env, class, told, [jvalue { l: trace }].as_ptr());
            }
        }
        failed
    })
}

fn int(i: i32) -> jvalue {
    jvalue { i }
}

fn float(f: f32) -> jvalue {
    jvalue { f }
}

/// A class's methods the doors call, looked up as the library loads: the class then lives as long as its loader, whose
/// library this is.
macro_rules! ids {
    ($($field:ident: $name:literal, $sig:literal;)*) => {
        struct Ids {
            $($field: jmethodID,)*
        }

        // SAFETY: method ids are the VM's, good on any thread
        unsafe impl Send for Ids {}
        // SAFETY: as above
        unsafe impl Sync for Ids {}

        impl Ids {
            /// None with one missing, its error pending.
            ///
            /// # Safety
            /// [env] is the calling thread's, [class] a live class.
            unsafe fn of(env: *mut JNIEnv, class: jclass) -> Option<Self> {
                // SAFETY: as above
                unsafe {
                    Some(Self {
                        $($field: {
                            let id = ((**env).GetMethodID.unwrap())(env, class, $name.as_ptr(), $sig.as_ptr());
                            if id.is_null() {
                                return None;
                            }
                            id
                        },)*
                    })
                }
            }
        }
    };
}
pub(crate) use ids;

ids! {
    ask: c"ask", c"(I)Z";
    uptime: c"uptime", c"()J";
    wake_at: c"wakeAt", c"(J)V";
    feel: c"feel", c"(I)V";
    act: c"act", c"(I)Z";
    gesture: c"gesture", c"(IFFIIIII)Z";
    hold: c"holdBegan", c"(J)V";
    across: c"swipeAcross", c"()F";
}

static IDS: OnceLock<Ids> = OnceLock::new();

const ASK_ENABLED: i32 = 0;
const ASK_LONG_PRESS: i32 = 1;
const ASK_SWIPES_OFF: i32 = 2;

const FEEL_BUZZ: i32 = 0;
const FEEL_LONG_BUZZ: i32 = 1;
const FEEL_SOUND: i32 = 2;
const FEEL_RELEASED: i32 = 3;
const FEEL_PRESSED: i32 = 4;

const ACT_CLICK: i32 = 0;
const ACT_LONG_CLICK: i32 = 1;
const ACT_DOUBLE_TAP: i32 = 2;
const ACT_REPEAT: i32 = 3;

/// The Kotlin gesture a call came from, for that call alone.
struct Caller<'a> {
    env: *mut JNIEnv,
    this: jobject,
    ids: &'static Ids,
    gesture: &'a Lent<KeyGesture>,
    size: (i32, i32),
    long_press_delay_ms: i64,
    // what the call said, till something ran that may have changed it
    enabled: Cell<Option<bool>>,
}

impl Caller<'_> {
    fn boolean(&self, id: jmethodID, args: &[jvalue]) -> bool {
        // SAFETY: the env is the calling thread's; the method is the class's, its signature the one [args] are made for
        unsafe {
            !thrown(self.env)
                && ((**self.env).CallBooleanMethodA.unwrap())(self.env, self.this, id, args.as_ptr()) != JNI_FALSE
                && !thrown(self.env)
        }
    }

    fn void(&self, id: jmethodID, args: &[jvalue]) {
        // SAFETY: as [boolean]
        unsafe {
            if !thrown(self.env) {
                ((**self.env).CallVoidMethodA.unwrap())(self.env, self.this, id, args.as_ptr());
            }
        }
    }

    fn ask(&self, what: i32) -> bool {
        self.boolean(self.ids.ask, &[int(what)])
    }

    fn lent(&self, gesture: &mut KeyGesture, id: jmethodID, args: &[jvalue]) -> bool {
        self.enabled.set(None);
        self.gesture.lend(gesture, || self.boolean(id, args))
    }

    fn act(&self, gesture: &mut KeyGesture, what: i32) -> bool {
        self.lent(gesture, self.ids.act, &[int(what)])
    }
}

impl Key for Caller<'_> {
    fn size(&self) -> (i32, i32) {
        self.size
    }

    fn enabled(&self) -> bool {
        self.enabled.get().unwrap_or_else(|| self.ask(ASK_ENABLED))
    }

    fn uptime_ms(&self) -> i64 {
        // SAFETY: as [boolean]
        unsafe {
            if thrown(self.env) {
                return 0;
            }
            ((**self.env).CallLongMethodA.unwrap())(self.env, self.this, self.ids.uptime, std::ptr::null())
        }
    }

    fn long_press_delay_ms(&self) -> i64 {
        self.long_press_delay_ms
    }

    fn wake_at(&mut self, at_ms: i64) {
        self.void(self.ids.wake_at, &[jvalue { j: at_ms }]);
    }

    fn buzz(&mut self, long_press: bool) {
        self.void(self.ids.feel, &[int(if long_press { FEEL_LONG_BUZZ } else { FEEL_BUZZ })]);
    }

    fn sound(&mut self) {
        self.void(self.ids.feel, &[int(FEEL_SOUND)]);
    }

    fn show_pressed(&mut self, pressed: bool) {
        self.void(self.ids.feel, &[int(if pressed { FEEL_PRESSED } else { FEEL_RELEASED })]);
    }

    fn click(&mut self, gesture: &mut KeyGesture) {
        self.act(gesture, ACT_CLICK);
    }

    fn long_click(&mut self, gesture: &mut KeyGesture) -> bool {
        self.act(gesture, ACT_LONG_CLICK)
    }

    fn double_tap(&mut self, gesture: &mut KeyGesture) {
        self.act(gesture, ACT_DOUBLE_TAP);
    }

    fn repeat(&mut self, gesture: &mut KeyGesture) {
        self.act(gesture, ACT_REPEAT);
    }

    fn on_gesture(&mut self, gesture: &mut KeyGesture, e: &Event) -> bool {
        let kind = match e.kind {
            GestureType::Down => 0,
            GestureType::Move => 1,
            GestureType::Up => 2,
        };
        let flags = [e.consumed, e.cancelled, e.swiped_y, e.tap_gone, e.last_finger, e.swiped_x];
        let flags = flags.iter().enumerate().fold(kind, |f, (i, on)| f | (*on as i32) << (i + 2));
        let args = [
            int(flags),
            float(e.x),
            float(e.y),
            int(e.count_x),
            int(e.count_y),
            int(e.total_x),
            int(e.total_y),
            int(e.count_cross_y),
        ];
        self.lent(gesture, self.ids.gesture, &args)
    }

    fn long_press_now(&self) -> bool {
        self.ask(ASK_LONG_PRESS)
    }

    fn swipes_off(&self) -> bool {
        self.ask(ASK_SWIPES_OFF)
    }

    /// NaN from Kotlin: none.
    fn swipe_across(&self) -> Option<f32> {
        // SAFETY: as [Caller::boolean]
        let across = unsafe {
            if thrown(self.env) {
                return None;
            }
            ((**self.env).CallFloatMethodA.unwrap())(self.env, self.this, self.ids.across, [].as_ptr())
        };
        // SAFETY: as above
        (!unsafe { thrown(self.env) } && !across.is_nan()).then_some(across)
    }

    fn hold_began(&mut self, gesture: &mut KeyGesture) {
        // SAFETY: as [boolean]; not handed over where the call is not made
        if unsafe { thrown(self.env) } {
            return;
        }
        // Kotlin's from the call on: a throw after it wrapped the count would free it twice if taken back here, so one
        // thrown before that leaks one hold instead
        let hold = Arc::into_raw(gesture.hold().clone()) as usize as jlong;
        self.enabled.set(None);
        self.gesture.lend(gesture, || self.void(self.ids.hold, &[jvalue { j: hold }]));
    }
}

/// # Safety
/// [env] and [this] the call's; [handle] [make]'s, which Kotlin releases once [this] is no more; main thread only.
unsafe fn door<R: Copy>(
    env: *mut JNIEnv,
    this: jobject,
    handle: jlong,
    of: (i32, i32, i64, Option<bool>),
    refused: R,
    f: impl FnOnce(&mut KeyGesture, &mut dyn Key) -> R,
) -> R {
    let (Some(ids), (width, height, long_press_delay_ms, enabled)) = (IDS.get(), of) else { return refused };
    // SAFETY: Box::into_raw's, alive while [this] is
    let gesture = unsafe { &*(handle as usize as *const Lent<KeyGesture>) };
    let enabled = Cell::new(enabled);
    let mut key = Caller { env, this, ids, gesture, size: (width, height), long_press_delay_ms, enabled };
    // SAFETY: the calling thread's env
    unsafe { guarded(env, refused, || gesture.with(|g| f(g, &mut key)).unwrap_or(refused)) }
}

unsafe extern "system" fn make(_: *mut JNIEnv, _: jclass, touch_slop: jfloat) -> jlong {
    crate::error::hook_panics();
    Box::into_raw(Box::new(Lent::new(KeyGesture::new(touch_slop)))) as usize as jlong
}

/// # Safety
/// [handle] [make]'s, released once.
unsafe extern "system" fn release(_: *mut JNIEnv, _: jclass, handle: jlong) {
    // SAFETY: Box::into_raw's, not used after
    drop(unsafe { Box::from_raw(handle as usize as *mut Lent<KeyGesture>) });
}

/// # Safety
/// As [door].
#[allow(clippy::too_many_arguments)]
unsafe extern "system" fn touch(
    env: *mut JNIEnv,
    this: jobject,
    handle: jlong,
    action: jint,
    x: jfloat,
    y: jfloat,
    pointer_id: jint,
    event_time: jlong,
    width: jint,
    height: jint,
    long_press_delay_ms: jlong,
    enabled: jboolean,
) -> jint {
    let action = match action {
        0 => Action::Down,
        1 => Action::Up,
        2 => Action::Move,
        3 => Action::Cancel,
        // another finger's on a view of its own: not its touch
        _ => return 1,
    };
    let of = (width, height, long_press_delay_ms, Some(enabled != JNI_FALSE));
    // SAFETY: as above
    unsafe {
        door(env, this, handle, of, REFUSED, |g, key| g.on_touch(key, action, x, y, pointer_id, event_time) as jint)
    }
}

/// # Safety
/// As [door].
unsafe extern "system" fn tap(
    env: *mut JNIEnv,
    this: jobject,
    handle: jlong,
    x: jfloat,
    y: jfloat,
    width: jint,
    height: jint,
) -> jint {
    // SAFETY: as above
    unsafe {
        door(env, this, handle, (width, height, 0, None), REFUSED, |g, key| {
            g.tap(key, x, y);
            1
        })
    }
}

/// # Safety
/// As [door].
unsafe extern "system" fn cancel(env: *mut JNIEnv, this: jobject, handle: jlong) -> jint {
    // SAFETY: as above
    unsafe {
        door(env, this, handle, (0, 0, 0, None), REFUSED, |g, key| {
            g.cancel_gestures(key);
            1
        })
    }
}

/// # Safety
/// As [door].
unsafe extern "system" fn wake(env: *mut JNIEnv, this: jobject, handle: jlong, now_ms: jlong) -> jlong {
    // SAFETY: as above
    unsafe { door(env, this, handle, (0, 0, 0, None), WAKE_REFUSED, |g, key| g.wake(key, now_ms)) }
}

/// `flags`: long press, its feedback, repeat, swipe, swipe repeat, double tap, axis lock, from the lowest bit up.
///
/// # Safety
/// As [door].
#[allow(clippy::too_many_arguments)]
unsafe extern "system" fn configure(
    env: *mut JNIEnv,
    this: jobject,
    handle: jlong,
    flags: jint,
    swipe_threshold_x: jfloat,
    swipe_threshold_y: jfloat,
    cross_step_y: jfloat,
    cancel_distance_keys: jfloat,
) -> jint {
    let on = |bit: u32| flags >> bit & 1 != 0;
    let set = |g: &mut KeyGesture| {
        g.long_press_feedback = on(1);
        let s = g.settings();
        (s.long_press, s.repeat, s.swipe, s.swipe_repeat) = (on(0), on(2), on(3), on(4));
        (s.double_tap, s.axis_lock) = (on(5), on(6));
        (s.swipe_threshold_x, s.swipe_threshold_y) = (swipe_threshold_x, swipe_threshold_y);
        (s.cross_step_y, s.cancel_distance_keys) = (cross_step_y, cancel_distance_keys);
        1
    };
    // SAFETY: as above
    unsafe { door(env, this, handle, (0, 0, 0, None), REFUSED, |g, _| set(g)) }
}

/// The click's place across and down, then where the finger fell.
///
/// # Safety
/// As [door].
unsafe extern "system" fn place(env: *mut JNIEnv, this: jobject, handle: jlong, which: jint) -> jfloat {
    // SAFETY: as above
    unsafe {
        door(env, this, handle, (0, 0, 0, None), f32::NAN, |g, _| match which {
            0 => g.click_at().across,
            1 => g.click_at().down,
            2 => g.fell_at().across,
            3 => g.fell_at().down,
            _ => panic!("no place {which}"),
        })
    }
}

/// # Safety
/// [handle] an Arc's the Kotlin hold has till [hold_release]; any thread.
unsafe fn hold<'a>(handle: jlong) -> &'a BackspaceHold {
    // SAFETY: as above
    unsafe { &*(handle as usize as *const BackspaceHold) }
}

unsafe extern "system" fn hold_make(_: *mut JNIEnv, _: jclass) -> jlong {
    Arc::into_raw(Arc::<BackspaceHold>::default()) as usize as jlong
}

unsafe extern "system" fn hold_press(_: *mut JNIEnv, _: jobject, handle: jlong, composing: jboolean) {
    // SAFETY: as [hold]
    unsafe { hold(handle) }.press(composing != JNI_FALSE);
}

unsafe extern "system" fn hold_repeat(_: *mut JNIEnv, _: jobject, handle: jlong, composing: jboolean) -> jboolean {
    // SAFETY: as [hold]
    if unsafe { hold(handle) }.repeat(composing != JNI_FALSE) { JNI_TRUE } else { JNI_FALSE }
}

unsafe extern "system" fn hold_release(_: *mut JNIEnv, _: jclass, handle: jlong) {
    // SAFETY: Arc::into_raw's, not used after
    drop(unsafe { Arc::from_raw(handle as usize as *const BackspaceHold) });
}

/// As the library loads.
///
/// # Safety
/// [env] is the calling thread's, the loading class's loader finding the classes.
pub(crate) unsafe fn register(env: *mut JNIEnv) -> bool {
    let gesture = [
        method(b"make\0", b"(F)J\0", make as *mut c_void),
        method(b"release\0", b"(J)V\0", release as *mut c_void),
        method(b"touch\0", b"(JIFFIJIIJZ)I\0", touch as *mut c_void),
        method(b"tap\0", b"(JFFII)I\0", tap as *mut c_void),
        method(b"cancel\0", b"(J)I\0", cancel as *mut c_void),
        method(b"wake\0", b"(JJ)J\0", wake as *mut c_void),
        method(b"configure\0", b"(JIFFFF)I\0", configure as *mut c_void),
        method(b"place\0", b"(JI)F\0", place as *mut c_void),
    ];
    let hold = [
        method(b"make\0", b"()J\0", hold_make as *mut c_void),
        method(b"press\0", b"(JZ)V\0", hold_press as *mut c_void),
        method(b"repeat\0", b"(JZ)Z\0", hold_repeat as *mut c_void),
        method(b"release\0", b"(J)V\0", hold_release as *mut c_void),
    ];
    // SAFETY: as above
    unsafe {
        let Some(class) = bind(env, GESTURE, &gesture) else { return false };
        let Some(ids) = Ids::of(env, class) else { return false };
        let _ = IDS.set(ids);
        bind(env, HOLD, &hold).is_some()
    }
}

/// # Safety
/// As [register].
pub(crate) unsafe fn bind(env: *mut JNIEnv, class: &CStr, methods: &[JNINativeMethod]) -> Option<jclass> {
    // SAFETY: as above
    unsafe {
        let class = ((**env).FindClass.unwrap())(env, class.as_ptr());
        let bound = !class.is_null()
            && ((**env).RegisterNatives.unwrap())(env, class, methods.as_ptr(), methods.len() as jint) == 0;
        bound.then_some(class)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_call_from_inside_goes_on_with_what_was_lent() {
        let n = Lent::new(1);
        let inner = n.with(|outer| {
            assert_eq!(n.with(|_| ()), None, "not lent");
            let inner = n.lend(outer, || {
                n.with(|again| {
                    *again += 1;
                    assert_eq!(n.with(|_| ()), None, "the inner call has not lent it on");
                    n.lend(again, || n.with(|third| *third += 1)).is_some()
                })
            });
            *outer *= 10;
            inner
        });
        assert_eq!(inner, Some(Some(true)));
        assert_eq!(n.with(|v| *v), Some(30));
    }

    #[test]
    fn a_panic_leaves_it_free() {
        let n = Lent::new(1);
        let panicked = catch_unwind(AssertUnwindSafe(|| n.with(|v| n.lend(v, || panic!("a test's")))));
        assert!(panicked.is_err());
        assert_eq!(n.with(|v| *v), Some(1));
    }
}
