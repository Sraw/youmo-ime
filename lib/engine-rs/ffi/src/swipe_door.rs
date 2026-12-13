//! The swipes up and down on a keyboard's keys and the bubble over one (the board crate's `KeySwipeTouch`) for Android,
//! through plain JNI on Kotlin's `RustKeySwipes`. A callback that runs something finds the swipes lent to it, as a key's
//! touch ([crate::touch_door]). No text crosses for a move: a key is a number, its long press's first and what its bubble
//! says stay with Kotlin, which reads a swipe's shortcut once a touch ([slot]).

use jni_sys::{
    JNI_FALSE, JNI_TRUE, JNIEnv, jboolean, jclass, jfloat, jfloatArray, jint, jlong, jmethodID, jobject, jstring,
    jvalue,
};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::{Arc, OnceLock};
use youmo_board::glide::Ways;
use youmo_board::key_gesture::{Event, GestureType, KeyGesture};
use youmo_board::key_swipe::{self, Preview};
use youmo_board::key_swipe_touch::{
    Bubble, FirstKind, HeldKey, KeyRef, KeySwipeTouch, Port, SwipeKey, Target, Thresholds, own_ways,
};
use youmo_board::shortcut::{KeyCommand, KeyShortcut};
use youmo_board::space_cursor::Line;
use youmo_board::swipe_slots::SwipeSlots;
use youmo_engine::phrase::Now;
use youmo_scene::keys::KeyId;

use crate::board_door::{string, units};
use crate::board_touch_door::{boxed, release};
use crate::jni_door::method;
use crate::touch_door::{Lent, bind, guarded, ids, thrown};

// RustKeySwipes' codes
const REFUSED: jint = -1;

// a call's flags
const KIND: jint = 3;
const SAME_KEY: jint = 1 << 2;
const OWN_SWIPE: jint = 1 << 3;
const LONG_POPUP: jint = 1 << 4;
const CONSUMED: jint = 1 << 5;
const CANCELLED: jint = 1 << 6;
const SWIPED: jint = 1 << 7;
const TAP_GONE: jint = 1 << 8;
const WAYS_SHIFT: i32 = 9;
const PASSWORD: jint = 1 << 11;
const GUARDED: jint = 1 << 12;

const ASK_WAYS: i32 = 0;
const ASK_PASSWORD: i32 = 1;
const ASK_PLACED: i32 = 2;
const ASK_FIRST: i32 = 3;
const ASK_GUARDED: i32 = 4;

const ACT_CLICK: i32 = 0;
const ACT_TYPE_FIRST: i32 = 1;
const ACT_EDIT_MENU: i32 = 2;
const ACT_INPUT_METHOD_MENU: i32 = 3;
const ACT_BEGIN_SELECT: i32 = 4;
const ACT_END_SELECT: i32 = 5;
const ACT_RUN: i32 = 6;
const ACT_TRIGGER: i32 = 7;
const ACT_SWALLOWED: i32 = 8;
// [ways_of]'s `on`: the key guarded, its swipes that edit given no way
const WAYS_GUARDED: jint = 4;
// [ways_of]'s `on`: asks instead whether the key's swipe down is a command or text (只从没有下滑命令的键起笔)
const WAYS_DOWN_COMMAND: jint = 8;

const FEEL_BUZZ: i32 = 0;
const FEEL_DISMISS: i32 = 1;
const FEEL_FOCUS: i32 = 2;

// a bubble's answer
const STAYS_GONE: jint = 0;
const DISMISS: jint = 1;
const SHOWS_OWN: jint = 2;
const SHOWS_FIRST: jint = 3;
const SHOWS_SHORTCUT: jint = 4;
const SHOWS_SELECT: jint = 5;
const SHOWN_AGAIN: jint = 1 << 3;

ids! {
    ask: c"ask", c"(ILjava/lang/Object;)I";
    name: c"name", c"(Ljava/lang/Object;)Ljava/lang/String;";
    slots: c"slots", c"()Ljava/lang/String;";
    now: c"now", c"()J";
    lines: c"lines", c"(I)I";
    act: c"act", c"(ILjava/lang/Object;ZZ)Z";
    select: c"select", c"(II)V";
    feel: c"feel", c"(ILjava/lang/Object;FF)V";
}

static IDS: OnceLock<Ids> = OnceLock::new();

struct Swipes {
    touch: Lent<KeySwipeTouch>,
    // as Kotlin last sent them
    slots: RefCell<Arc<SwipeSlots>>,
    // the keys the touches' swipes were worked out for
    keys: RefCell<HashMap<u32, Arc<SwipeKey>>>,
}

/// The Kotlin swipes a call came from and the key it is about, for that call alone.
struct Caller<'a> {
    env: *mut JNIEnv,
    this: jobject,
    ids: &'static Ids,
    swipes: &'a Swipes,
    target: jobject,
    key: u32,
    held: u32,
    flags: jint,
    /// The flags have the ways and the password field.
    told: bool,
    def: RefCell<Option<Arc<SwipeKey>>>,
    shown_again: Cell<bool>,
}

pub(crate) fn int(i: i32) -> jvalue {
    jvalue { i }
}

pub(crate) fn boolean(on: bool) -> jvalue {
    jvalue { z: if on { JNI_TRUE } else { JNI_FALSE } }
}

fn ways(bits: i32) -> Ways {
    Ways { up: bits & 1 != 0, down: bits & 2 != 0 }
}

/// Kotlin's `clockNumber`: yyyyMMddHHmmss.
pub(crate) fn now_of(now: i64) -> Now {
    let two = |from: i64| (now / from % 100) as i32;
    Now::new((now / 10_000_000_000) as i32, two(100_000_000), two(1_000_000), two(10_000), two(100), two(1))
}

impl Caller<'_> {
    fn target(&self) -> jvalue {
        jvalue { l: self.target }
    }

    fn number(&self, id: jmethodID, args: &[jvalue]) -> i32 {
        // SAFETY: the env is the calling thread's; the method is the class's, its signature the one [args] are made for
        unsafe {
            if thrown(self.env) {
                return 0;
            }
            ((**self.env).CallIntMethodA.unwrap())(self.env, self.this, id, args.as_ptr())
        }
    }

    fn void(&self, id: jmethodID, args: &[jvalue]) {
        // SAFETY: as [number]
        unsafe {
            if !thrown(self.env) {
                ((**self.env).CallVoidMethodA.unwrap())(self.env, self.this, id, args.as_ptr());
            }
        }
    }

    fn text(&self, id: jmethodID, args: &[jvalue]) -> Option<String> {
        // SAFETY: as [number]; the answer a String or null, its reference let go
        unsafe {
            if thrown(self.env) {
                return None;
            }
            let s = ((**self.env).CallObjectMethodA.unwrap())(self.env, self.this, id, args.as_ptr());
            if s.is_null() || thrown(self.env) {
                return None;
            }
            let text = String::from_utf16_lossy(&units(self.env, s));
            ((**self.env).DeleteLocalRef.unwrap())(self.env, s);
            Some(text)
        }
    }

    fn ask(&self, what: i32) -> i32 {
        self.number(self.ids.ask, &[int(what), self.target()])
    }

    fn act(&self, touch: &mut KeySwipeTouch, what: i32, a: bool, b: bool) -> bool {
        let args = [int(what), self.target(), boolean(a), boolean(b)];
        // SAFETY: as [number]
        self.swipes.touch.lend(touch, || unsafe {
            !thrown(self.env)
                && ((**self.env).CallBooleanMethodA.unwrap())(self.env, self.this, self.ids.act, args.as_ptr())
                    != JNI_FALSE
        })
    }

    fn feel(&self, what: i32, x: f32, y: f32) {
        self.void(self.ids.feel, &[int(what), self.target(), jvalue { f: x }, jvalue { f: y }]);
    }
}

impl Port for &Caller<'_> {
    fn now(&self) -> Now {
        // SAFETY: as [number]
        let now = unsafe {
            if thrown(self.env) {
                0
            } else {
                ((**self.env).CallLongMethodA.unwrap())(self.env, self.this, self.ids.now, std::ptr::null())
            }
        };
        now_of(now)
    }

    fn in_password_field(&self) -> bool {
        if self.told { self.flags & PASSWORD != 0 } else { self.ask(ASK_PASSWORD) != 0 }
    }

    fn slots(&self) -> Arc<SwipeSlots> {
        if let Some(text) = self.text(self.ids.slots, &[]) {
            self.swipes.slots.replace(Arc::new(SwipeSlots::parse(&text)));
        }
        self.swipes.slots.borrow().clone()
    }

    fn ways(&self) -> Ways {
        ways(if self.told { self.flags >> WAYS_SHIFT } else { self.ask(ASK_WAYS) })
    }

    fn lines(&self, steps: i32) -> Vec<Line> {
        let lines = self.number(self.ids.lines, &[int(steps)]);
        vec![if lines < 0 { Line::Up } else { Line::Down }; lines.unsigned_abs() as usize]
    }

    fn swipe_select(&mut self, touch: &mut KeySwipeTouch, steps: i32, lines: &[Line]) {
        let n = lines.len() as i32;
        let lines = if lines.first() == Some(&Line::Up) { -n } else { n };
        self.swipes.touch.lend(touch, || self.void(self.ids.select, &[int(steps), int(lines)]));
    }

    fn begin_swipe_select(&mut self, touch: &mut KeySwipeTouch) {
        self.act(touch, ACT_BEGIN_SELECT, false, false);
    }

    fn end_swipe_select(&mut self, touch: &mut KeySwipeTouch) {
        self.act(touch, ACT_END_SELECT, false, false);
    }

    fn run_shortcut(&mut self, touch: &mut KeySwipeTouch, _: &KeyShortcut, up: bool) {
        self.act(touch, ACT_RUN, up, false);
    }

    fn dismiss(&mut self, _: KeyRef) {
        self.feel(FEEL_DISMISS, 0.0, 0.0);
    }

    fn popup_change_focus(&mut self, _: KeyRef, x: f32, y: f32) {
        self.feel(FEEL_FOCUS, x, y);
    }

    fn popup_trigger(&mut self, touch: &mut KeySwipeTouch, _: KeyRef, cancelled: bool) -> bool {
        self.act(touch, ACT_TRIGGER, cancelled, false)
    }

    fn guarded(&self) -> bool {
        if self.told { self.flags & GUARDED != 0 } else { self.ask(ASK_GUARDED) != 0 }
    }

    fn swallowed(&mut self) {
        let args = [int(ACT_SWALLOWED), self.target(), boolean(false), boolean(false)];
        // SAFETY: as [number]; nothing it runs reaches the touch
        unsafe {
            if !thrown(self.env) {
                ((**self.env).CallBooleanMethodA.unwrap())(self.env, self.this, self.ids.act, args.as_ptr());
            }
        }
    }
}

impl Target for &Caller<'_> {
    fn key_ref(&self) -> KeyRef {
        KeyRef(self.key)
    }

    fn held(&self) -> HeldKey {
        HeldKey(self.held)
    }

    fn key(&self) -> Arc<SwipeKey> {
        let mut def = self.def.borrow_mut();
        let known = || self.swipes.keys.borrow().get(&self.key).filter(|_| self.flags & SAME_KEY != 0).cloned();
        let made = || {
            let shortcut = self.text(self.ids.name, &[self.target()]);
            Arc::new(SwipeKey { shortcut, own_swipe: self.flags & OWN_SWIPE != 0, both_ways: false })
        };
        def.get_or_insert_with(|| known().unwrap_or_else(made)).clone()
    }

    fn first(&mut self) -> FirstKind {
        let def = self.key();
        self.swipes.keys.borrow_mut().insert(self.key, def);
        match self.ask(ASK_FIRST) {
            0 => FirstKind::BuiltIn,
            1 => FirstKind::None,
            _ => FirstKind::Output,
        }
    }

    fn buzz(&mut self) {
        self.feel(FEEL_BUZZ, 0.0, 0.0);
    }

    fn click(&mut self, touch: &mut KeySwipeTouch) {
        self.act(touch, ACT_CLICK, false, false);
    }

    fn show_bubble(&mut self) {
        self.shown_again.set(true);
    }

    fn show_edit_menu(&mut self, touch: &mut KeySwipeTouch, password: bool, down: bool) -> bool {
        self.act(touch, ACT_EDIT_MENU, down, password)
    }

    fn show_input_method_menu(&mut self, touch: &mut KeySwipeTouch, down: bool) -> bool {
        self.act(touch, ACT_INPUT_METHOD_MENU, down, false)
    }

    fn placed(&self) -> bool {
        self.ask(ASK_PLACED) != 0
    }

    fn type_first(&mut self, touch: &mut KeySwipeTouch) {
        self.act(touch, ACT_TYPE_FIRST, false, false);
    }
}

/// # Safety
/// [handle] [make]'s, which Kotlin releases once the object a call is on is no more; main thread only.
unsafe fn swipes<'a>(handle: jlong) -> &'a Swipes {
    // SAFETY: as above
    unsafe { &*(handle as usize as *const Swipes) }
}

unsafe extern "system" fn make(
    _: *mut JNIEnv,
    _: jclass,
    swipe: jfloat,
    disabled: jfloat,
    select: jfloat,
    line: jfloat,
) -> jlong {
    crate::error::hook_panics();
    let touch = Lent::new(KeySwipeTouch::new(Thresholds { swipe, disabled, select, line }));
    boxed(Swipes { touch, slots: RefCell::default(), keys: RefCell::default() })
}

/// # Safety
/// As [swipes].
unsafe extern "system" fn began(env: *mut JNIEnv, _: jobject, handle: jlong, key: jint) -> jint {
    // SAFETY: as above
    unsafe { guarded(env, 0, || swipes(handle).touch.with(|t| t.began(KeyRef(key as u32))).map_or(REFUSED, |()| 0)) }
}

/// # Safety
/// As [swipes]; [target] a live Target.
unsafe extern "system" fn bubble(
    env: *mut JNIEnv,
    this: jobject,
    handle: jlong,
    target: jobject,
    key: jint,
    flags: jint,
    total_y: jint,
) -> jint {
    let Some(ids) = IDS.get() else { return STAYS_GONE };
    // SAFETY: as above
    let swipes = unsafe { swipes(handle) };
    let (def, shown_again) = (RefCell::default(), Cell::default());
    let caller =
        Caller { env, this, ids, swipes, target, key: key as u32, held: 0, flags, told: true, def, shown_again };
    let shown = |t: &mut KeySwipeTouch| {
        let shows = t.bubble(&&caller, &mut &caller, total_y, flags & TAP_GONE != 0, flags & LONG_POPUP != 0);
        let shows = match shows {
            Bubble::StaysGone => STAYS_GONE,
            Bubble::Dismiss => DISMISS,
            Bubble::Shows(Preview::Own) => SHOWS_OWN,
            Bubble::Shows(Preview::Symbol) => SHOWS_FIRST,
            Bubble::Shows(Preview::Shortcut(KeyShortcut::Command(KeyCommand::SwipeSelect))) => SHOWS_SELECT,
            Bubble::Shows(Preview::Shortcut(_)) => SHOWS_SHORTCUT,
        };
        if caller.shown_again.get() { shows | SHOWN_AGAIN } else { shows }
    };
    // SAFETY: the calling thread's env
    unsafe { guarded(env, STAYS_GONE, || swipes.touch.with(shown).unwrap_or(REFUSED)) }
}

/// # Safety
/// As [bubble].
#[allow(clippy::too_many_arguments)]
unsafe extern "system" fn touched(
    env: *mut JNIEnv,
    this: jobject,
    handle: jlong,
    target: jobject,
    key: jint,
    held: jint,
    flags: jint,
    x: jfloat,
    y: jfloat,
    count_y: jint,
    total_y: jint,
) -> jint {
    let Some(ids) = IDS.get() else { return 0 };
    // SAFETY: as above
    let swipes = unsafe { swipes(handle) };
    let (key, held, def, shown_again) = (key as u32, held as u32, RefCell::default(), Cell::default());
    let caller = Caller { env, this, ids, swipes, target, key, held, flags, told: false, def, shown_again };
    let event = Event {
        kind: match flags & KIND {
            0 => GestureType::Down,
            1 => GestureType::Move,
            _ => GestureType::Up,
        },
        consumed: flags & CONSUMED != 0,
        x,
        y,
        count_x: 0,
        count_y,
        total_x: 0,
        total_y,
        cancelled: flags & CANCELLED != 0,
        swiped_y: flags & SWIPED != 0,
        count_cross_y: 0,
        tap_gone: flags & TAP_GONE != 0,
        last_finger: false,
    };
    // Kotlin clears its own at a down
    let mut long_popup = flags & LONG_POPUP != 0;
    let mut touched = |t: &mut KeySwipeTouch| t.touched(&mut &caller, &mut &caller, &event, &mut long_popup) as jint;
    // SAFETY: the calling thread's env
    unsafe { guarded(env, 0, || swipes.touch.with(&mut touched).unwrap_or(REFUSED)) }
}

/// Whether some key's swipe holds its touch: none while a call into the crate is under way.
///
/// # Safety
/// As [swipes].
unsafe extern "system" fn holds(env: *mut JNIEnv, _: jobject, handle: jlong) -> jboolean {
    // SAFETY: as above
    let held = unsafe { guarded(env, false, || swipes(handle).touch.with(|t| t.holds()).unwrap_or(false)) };
    if held { JNI_TRUE } else { JNI_FALSE }
}

/// What [key]'s swipe up or down runs, as its touch has it: `c` and a command's name, `t` and a text, or `v` and one
/// with variables; null for neither.
///
/// # Safety
/// As [swipes].
unsafe extern "system" fn slot(env: *mut JNIEnv, _: jobject, handle: jlong, key: jint, up: jboolean) -> jstring {
    let shortcut = |t: &mut KeySwipeTouch| match t.slot(KeyRef(key as u32), up != JNI_FALSE)?.shortcut() {
        KeyShortcut::Command(command) => Some(format!("c{}", command.key())),
        KeyShortcut::Text { text, variables } => Some(format!("{}{text}", if variables { 'v' } else { 't' })),
        KeyShortcut::None => None,
    };
    // SAFETY: as above
    unsafe {
        guarded(env, std::ptr::null_mut(), || {
            let text: Option<Vec<u16>> =
                swipes(handle).touch.with(shortcut).flatten().map(|s| s.encode_utf16().collect());
            string(env, text.as_deref())
        })
    }
}

/// The ways a stroke drawn on the key of [name] gives way to, up then down from the lowest bit; [on] the ways that are.
/// With [WAYS_DOWN_COMMAND] in [on], 1 where its swipe down is a command or text ([key_swipe::has_down_command]).
///
/// # Safety
/// As [swipes]; [name] a live String.
unsafe extern "system" fn ways_of(env: *mut JNIEnv, this: jobject, handle: jlong, name: jstring, on: jint) -> jint {
    let Some(ids) = IDS.get() else { return 0 };
    // SAFETY: as above
    let (swipes, name) = unsafe { (swipes(handle), String::from_utf16_lossy(&units(env, name))) };
    let (target, flags, def, shown_again) =
        (std::ptr::null_mut(), (on & 3) << WAYS_SHIFT, RefCell::default(), Cell::default());
    let caller = Caller { env, this, ids, swipes, target, key: 0, held: 0, flags, told: true, def, shown_again };
    let key = SwipeKey { shortcut: Some(name), own_swipe: false, both_ways: false };
    // SAFETY: the calling thread's env
    unsafe {
        guarded(env, 0, || {
            if on & WAYS_DOWN_COMMAND != 0 {
                let id = KeyId::of(key.shortcut.as_deref().unwrap_or_default());
                return key_swipe::has_down_command(&Port::slots(&&caller), id.name(), on & 2 != 0) as jint;
            }
            let own = own_ways(&&caller, Some(&key), on & WAYS_GUARDED != 0);
            own.up as jint | (own.down as jint) << 1
        })
    }
}

/// `settings`: the tap's reach, the thresholds across and down and the axis lock of a key's gesture, set up for its
/// swipes; whether it has any.
///
/// # Safety
/// As [swipes]; [name] a live String or null, [settings] a float[] of 4.
unsafe extern "system" fn attach(
    env: *mut JNIEnv,
    _: jobject,
    handle: jlong,
    name: jstring,
    own_swipe: jboolean,
    both_ways: jboolean,
    settings: jfloatArray,
) -> jboolean {
    // SAFETY: as above
    unsafe {
        let shortcut = (!name.is_null()).then(|| String::from_utf16_lossy(&units(env, name)));
        let key = SwipeKey { shortcut, own_swipe: own_swipe != JNI_FALSE, both_ways: both_ways != JNI_FALSE };
        let mut f = [0f32; 4];
        ((**env).GetFloatArrayRegion.unwrap())(env, settings, 0, 4, f.as_mut_ptr());
        let taken = guarded(env, false, || {
            let mut gesture = KeyGesture::new(0.0);
            let s = gesture.settings();
            (s.swipe_threshold_x, s.swipe_threshold_y, s.axis_lock) = (f[1], f[2], f[3] != 0.0);
            let taken = swipes(handle).touch.with(|t| t.attach(s, &key)).unwrap_or(false);
            f = [s.cancel_distance_keys, s.swipe_threshold_x, s.swipe_threshold_y, s.axis_lock as u8 as f32];
            taken
        });
        if thrown(env) {
            return JNI_FALSE;
        }
        ((**env).SetFloatArrayRegion.unwrap())(env, settings, 0, 4, f.as_ptr());
        if taken { JNI_TRUE } else { JNI_FALSE }
    }
}

/// # Safety
/// As [crate::touch_door::register].
pub(crate) unsafe fn register(env: *mut JNIEnv) -> bool {
    let methods = [
        method(b"make\0", b"(FFFF)J\0", make as *mut c_void),
        method(b"release\0", b"(J)V\0", release::<Swipes> as *mut c_void),
        method(b"began\0", b"(JI)I\0", began as *mut c_void),
        method(b"bubble\0", b"(JLjava/lang/Object;III)I\0", bubble as *mut c_void),
        method(b"touched\0", b"(JLjava/lang/Object;IIIFFII)I\0", touched as *mut c_void),
        method(b"slot\0", b"(JIZ)Ljava/lang/String;\0", slot as *mut c_void),
        method(b"holds\0", b"(J)Z\0", holds as *mut c_void),
        method(b"ownWays\0", b"(JLjava/lang/String;I)I\0", ways_of as *mut c_void),
        method(b"attach\0", b"(JLjava/lang/String;ZZ[F)Z\0", attach as *mut c_void),
    ];
    // SAFETY: as above
    unsafe {
        let Some(class) = bind(env, c"org/fcitx/fcitx5/android/engine/rs/RustKeySwipes", &methods) else {
            return false;
        };
        let Some(ids) = Ids::of(env, class) else { return false };
        let _ = IDS.set(ids);
        true
    }
}
