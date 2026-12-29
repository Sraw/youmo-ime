//! The swipes up and down on a keyboard's keys and the bubble over one (the board crate's `KeySwipeTouch`) for Android,
//! through plain JNI on Kotlin's `RustKeySwipes`. A callback that runs something finds the swipes lent to it, as a key's
//! touch ([crate::touch_door]). No text crosses for a move: a key is a number, its long press's first and what its bubble
//! says stay with Kotlin, which reads a swipe's shortcut once a touch ([slot]).

use jni_sys::{
    JNI_FALSE, JNIEnv, jboolean, jclass, jfloat, jfloatArray, jint, jlong, jmethodID, jobject, jstring, jvalue,
};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use youmo_board::glide::Ways;
use youmo_board::key_gesture::{Event, GestureType, KeyGesture};
use youmo_board::key_swipe::{self, Lift, Preview};
use youmo_board::key_swipe_touch::{
    self, Bubble, FirstKind, HeldKey, KeyRef, KeySwipeTouch, Port, SwipeKey, Target, Thresholds, own_ways,
};
use youmo_board::live_texts::LiveTexts;
use youmo_board::shortcut::{KeyCommand, KeyShortcut};
use youmo_board::space_cursor::Line;
use youmo_board::swipe_slots::{SwipeSlot, SwipeSlots, Way};
use youmo_engine::phrase::{Now, Phrase, TextVariables};
use youmo_scene::keys::KeyId;

use crate::board_door::{string, units};
use crate::board_touch_door::{boxed, release};
use crate::jni_door::method;
use crate::policy_door::{In, Out};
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
// up, down, left, right from the lowest: bits 9 to 12
const WAYS_SHIFT: i32 = 9;
const PASSWORD: jint = 1 << 13;
const SWIPED_X: jint = 1 << 14;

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
// [ways_of]'s `on`, the four ways under it: the key guarded, its swipes that edit given no way
const WAYS_GUARDED: jint = 16;
// [ways_of]'s `on`: asks instead whether the key's swipe down, left or right is a command or text (只从没有下滑命令的键起笔)
const WAYS_DOWN_COMMAND: jint = 32;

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
// a shortcut's way ([Way::index]) above the answer
const SHOWS_WAY_SHIFT: i32 = 4;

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
    // the touch's, for [attach], which a key made inside a call to it needs (the touch busy then)
    // a copy that must stay equal to the touch's: neither is changed after new
    thresholds: Thresholds,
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
    /// The flags have the ways and the password field. Not the guard: [Port::guarded] asks Kotlin whatever this is.
    told: bool,
    def: RefCell<Option<Arc<SwipeKey>>>,
    shown_again: Cell<bool>,
}

pub(crate) fn int(i: i32) -> jvalue {
    jvalue { i }
}

pub(crate) fn boolean(on: bool) -> jvalue {
    jvalue { z: on }
}

fn ways(bits: i32) -> Ways {
    Ways { up: bits & 1 != 0, down: bits & 2 != 0, left: bits & 4 != 0, right: bits & 8 != 0 }
}

fn bits(ways: Ways) -> jint {
    ways.up as jint | (ways.down as jint) << 1 | (ways.left as jint) << 2 | (ways.right as jint) << 3
}

/// Kotlin's `clockNumber`: yyyyMMddHHmmss.
pub(crate) fn now_of(now: i64) -> Now {
    let two = |from: i64| (now / from % 100) as i32;
    Now::new((now / 10_000_000_000) as i32, two(100_000_000), two(1_000_000), two(10_000), two(100), two(1))
}

/// What a text of variables types at [clock] (Kotlin's `clockNumber`).
#[uniffi::export]
pub fn text_variables_expand(template: String, clock: i64) -> String {
    TextVariables::expand(&template, &now_of(clock))
}

/// A custom phrase's value as its editor shows it: 使用变量 ticked or not ([Phrase::form_of]).
#[derive(uniffi::Record)]
pub struct CustomPhraseForm {
    pub text: String,
    pub ticked: bool,
}

#[uniffi::export]
pub fn custom_phrase_form(value: String) -> CustomPhraseForm {
    let (text, ticked) = Phrase::form_of(&value);
    CustomPhraseForm { text, ticked }
}

/// What it is stored as again ([Phrase::value_of]).
#[uniffi::export]
pub fn custom_phrase_value(text: String, ticked: bool) -> String {
    Phrase::value_of(&text, ticked)
}

/// [youmo_board::live_texts::LiveTexts]: `clock` Kotlin's `clockNumber`, `ms` the wall clock's.
#[derive(uniffi::Object, Default)]
pub struct RustLiveTexts {
    texts: Mutex<LiveTexts>,
}

#[uniffi::export]
impl RustLiveTexts {
    #[uniffi::constructor]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn show(&self, by: String, templates: Vec<String>, clock: i64) {
        self.locked().show(&by, templates, clock);
    }

    pub fn seen(&self, seen: bool) {
        self.locked().seen(seen);
    }

    pub fn turn(&self, clock: i64) -> Vec<String> {
        self.locked().turn(clock)
    }

    /// -1: no timer.
    pub fn wait(&self, ms: i64) -> i64 {
        self.locked().wait(ms).unwrap_or(-1)
    }
}

impl RustLiveTexts {
    fn locked(&self) -> MutexGuard<'_, LiveTexts> {
        self.texts.lock().unwrap_or_else(PoisonError::into_inner)
    }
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
            ((**self.env).v1_6.CallIntMethodA)(self.env, self.this, id, args.as_ptr())
        }
    }

    fn void(&self, id: jmethodID, args: &[jvalue]) {
        // SAFETY: as [number]
        unsafe {
            if !thrown(self.env) {
                ((**self.env).v1_6.CallVoidMethodA)(self.env, self.this, id, args.as_ptr());
            }
        }
    }

    fn text(&self, id: jmethodID, args: &[jvalue]) -> Option<String> {
        // SAFETY: as [number]; the answer a String or null, its reference let go
        unsafe {
            if thrown(self.env) {
                return None;
            }
            let s = ((**self.env).v1_6.CallObjectMethodA)(self.env, self.this, id, args.as_ptr());
            if s.is_null() || thrown(self.env) {
                return None;
            }
            let text = String::from_utf16_lossy(&units(self.env, s));
            ((**self.env).v1_6.DeleteLocalRef)(self.env, s);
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
                && ((**self.env).v1_6.CallBooleanMethodA)(self.env, self.this, self.ids.act, args.as_ptr())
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
                ((**self.env).v1_6.CallLongMethodA)(self.env, self.this, self.ids.now, std::ptr::null())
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

    // up or left, then across: up and down as before left and right came
    fn run_shortcut(&mut self, touch: &mut KeySwipeTouch, _: &KeyShortcut, way: Way) {
        self.act(touch, ACT_RUN, matches!(way, Way::Up | Way::Left), !way.vertical());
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

    // once a touch of the key: at its down, or a bubble's move where the down never came here
    fn guarded(&self) -> bool {
        self.ask(ASK_GUARDED) != 0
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

/// RustSwipeThresholds'.
pub(crate) fn thresholds(i: &mut In) -> Out {
    let t = Thresholds::of(i.float());
    Out::default().all([t.swipe, t.disabled, t.select, t.line], |o, px| o.text(&px.to_string()))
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
    let thresholds = Thresholds { swipe, disabled, select, line };
    let touch = Lent::new(KeySwipeTouch::new(thresholds));
    boxed(Swipes { touch, thresholds, slots: RefCell::default(), keys: RefCell::default() })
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
    total_x: jint,
    total_y: jint,
) -> jint {
    let Some(ids) = IDS.get() else { return STAYS_GONE };
    // SAFETY: as above
    let swipes = unsafe { swipes(handle) };
    let (def, shown_again) = (RefCell::default(), Cell::default());
    let caller =
        Caller { env, this, ids, swipes, target, key: key as u32, held: 0, flags, told: true, def, shown_again };
    let shown = |t: &mut KeySwipeTouch| {
        let total = (total_x, total_y);
        let shows = t.bubble(&&caller, &mut &caller, total, flags & TAP_GONE != 0, flags & LONG_POPUP != 0);
        let lift = Lift { total_x, total_y, swiped: true, swiped_x: true, ..Lift::default() };
        let way = t.way(KeyRef(key as u32), Port::ways(&&caller), lift).index() << SHOWS_WAY_SHIFT;
        let shows = match shows {
            Bubble::StaysGone => STAYS_GONE,
            Bubble::Dismiss => DISMISS,
            Bubble::Shows(Preview::Own) => SHOWS_OWN,
            Bubble::Shows(Preview::Symbol) => SHOWS_FIRST,
            Bubble::Shows(Preview::Shortcut(KeyShortcut::Command(KeyCommand::SwipeSelect))) => SHOWS_SELECT,
            Bubble::Shows(Preview::Shortcut(_)) => SHOWS_SHORTCUT | way,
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
    count_x: jint,
    count_y: jint,
    total_x: jint,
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
        count_x,
        count_y,
        total_x,
        total_y,
        cancelled: flags & CANCELLED != 0,
        swiped_y: flags & SWIPED != 0,
        swiped_x: flags & SWIPED_X != 0,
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
    unsafe { guarded(env, false, || swipes(handle).touch.with(|t| t.holds()).unwrap_or(false)) }
}

fn code(shortcut: &KeyShortcut) -> Option<String> {
    match shortcut {
        KeyShortcut::Command(command) => Some(format!("c{}", command.key())),
        KeyShortcut::Text { text, variables } => Some(format!("{}{text}", if *variables { 'v' } else { 't' })),
        KeyShortcut::Press(c) => Some(format!("p{c}")),
        KeyShortcut::None => None,
    }
}

// [actions]' `on`, the four ways under it
const ACTIONS_PASSWORD: jint = 16;
// between an action's fields, and between actions: taken out of a label, an action whose text has one not offered
const FIELD: char = '\u{1E}';
const RECORD: char = '\u{1F}';

/// A screen reader's actions on the key of [name] ([key_swipe_touch::actions]): each as its way ([Way::index]), what the
/// key shows of it (显示为, else empty) and what it runs as [slot] writes it, the fields apart by U+1E, the actions by
/// U+1F; [on] the ways that are, with [ACTIONS_PASSWORD] in a password field.
///
/// # Safety
/// As [swipes]; [name] a live String or null.
unsafe extern "system" fn actions(
    env: *mut JNIEnv,
    this: jobject,
    handle: jlong,
    name: jstring,
    own_swipe: jboolean,
    both_ways: jboolean,
    on: jint,
) -> jstring {
    let Some(ids) = IDS.get() else { return std::ptr::null_mut() };
    // SAFETY: as above
    let (swipes, shortcut) =
        unsafe { (swipes(handle), (!name.is_null()).then(|| String::from_utf16_lossy(&units(env, name)))) };
    let flags = (on & 15) << WAYS_SHIFT | if on & ACTIONS_PASSWORD != 0 { PASSWORD } else { 0 };
    let (target, def, shown_again) = (std::ptr::null_mut(), RefCell::default(), Cell::default());
    let caller = Caller { env, this, ids, swipes, target, key: 0, held: 0, flags, told: true, def, shown_again };
    let key = SwipeKey { shortcut, own_swipe, both_ways };
    let said = |(way, slot): (Way, SwipeSlot)| {
        let label: String = slot.label().unwrap_or_default().chars().filter(|c| ![FIELD, RECORD].contains(c)).collect();
        let code = code(&slot.shortcut()).filter(|c| !c.contains([FIELD, RECORD]))?;
        Some(format!("{}{FIELD}{label}{FIELD}{code}", way.index()))
    };
    // SAFETY: the calling thread's env
    unsafe {
        guarded(env, std::ptr::null_mut(), || {
            let all: Vec<String> = key_swipe_touch::actions(&&caller, &key).into_iter().filter_map(said).collect();
            let text: Vec<u16> = all.join(&RECORD.to_string()).encode_utf16().collect();
            string(env, Some(&text))
        })
    }
}

/// The system took the touch away: the key's swipe lets go of it, nothing run.
///
/// # Safety
/// As [bubble].
unsafe extern "system" fn let_go(
    env: *mut JNIEnv,
    this: jobject,
    handle: jlong,
    target: jobject,
    key: jint,
    held: jint,
) -> jint {
    let Some(ids) = IDS.get() else { return 0 };
    // SAFETY: as above
    let swipes = unsafe { swipes(handle) };
    let (def, shown_again) = (RefCell::default(), Cell::default());
    let caller = Caller {
        env,
        this,
        ids,
        swipes,
        target,
        key: key as u32,
        held: held as u32,
        flags: 0,
        told: false,
        def,
        shown_again,
    };
    // SAFETY: the calling thread's env
    unsafe { guarded(env, 0, || swipes.touch.with(|t| t.let_go(&mut &caller, &mut &caller)).map_or(REFUSED, |()| 0)) }
}

/// What [key]'s swipe [way] ([Way::index]) runs, as its touch has it: `c` and a command's name, `t` and a text, or `v`
/// and one with variables; null for neither.
///
/// # Safety
/// As [swipes].
unsafe extern "system" fn slot(env: *mut JNIEnv, _: jobject, handle: jlong, key: jint, way: jint) -> jstring {
    let shortcut = |t: &mut KeySwipeTouch| code(&t.slot(KeyRef(key as u32), Way::of_index(way)?)?.shortcut());
    // SAFETY: as above
    unsafe {
        guarded(env, std::ptr::null_mut(), || {
            let text: Option<Vec<u16>> =
                swipes(handle).touch.with(shortcut).flatten().map(|s| s.encode_utf16().collect());
            string(env, text.as_deref())
        })
    }
}

/// The ways a stroke drawn on the key of [name] gives way to, up, down, left, right from the lowest bit; [on] the ways
/// that are. With [WAYS_DOWN_COMMAND] in [on], 1 where its swipe down, left or right is a command or text
/// ([key_swipe::has_stroke_command]).
///
/// # Safety
/// As [swipes]; [name] a live String.
unsafe extern "system" fn ways_of(env: *mut JNIEnv, this: jobject, handle: jlong, name: jstring, on: jint) -> jint {
    let Some(ids) = IDS.get() else { return 0 };
    // SAFETY: as above
    let (swipes, name) = unsafe { (swipes(handle), String::from_utf16_lossy(&units(env, name))) };
    let (target, flags, def, shown_again) =
        (std::ptr::null_mut(), (on & 15) << WAYS_SHIFT, RefCell::default(), Cell::default());
    let caller = Caller { env, this, ids, swipes, target, key: 0, held: 0, flags, told: true, def, shown_again };
    let key = SwipeKey { shortcut: Some(name), own_swipe: false, both_ways: false };
    // SAFETY: the calling thread's env
    unsafe {
        guarded(env, 0, || {
            if on & WAYS_DOWN_COMMAND != 0 {
                let id = KeyId::of(key.shortcut.as_deref().unwrap_or_default());
                return key_swipe::has_stroke_command(&Port::slots(&&caller), id.name(), ways(on)) as jint;
            }
            bits(own_ways(&&caller, Some(&key), on & WAYS_GUARDED != 0))
        })
    }
}

/// `settings`: the tap's reach, the thresholds across and down and the axis lock of a key's gesture, set up for its
/// swipes with [ways] on, then 1 where the key has a left and a right swipe ([KeySwipeTouch::sideways]); whether it has
/// any. Called again where the ways change: a character key's threshold across follows 左滑 and 右滑.
///
/// # Safety
/// As [swipes]; [name] a live String or null, [settings] a float[] of 5.
unsafe extern "system" fn attach(
    env: *mut JNIEnv,
    _: jobject,
    handle: jlong,
    name: jstring,
    own_swipe: jboolean,
    both_ways: jboolean,
    on: jint,
    settings: jfloatArray,
) -> jboolean {
    // SAFETY: as above
    unsafe {
        let shortcut = (!name.is_null()).then(|| String::from_utf16_lossy(&units(env, name)));
        let key = SwipeKey { shortcut, own_swipe, both_ways };
        let mut f = [0f32; 5];
        ((**env).v1_6.GetFloatArrayRegion)(env, settings, 0, 5, f.as_mut_ptr());
        let taken = guarded(env, false, || {
            let mut gesture = KeyGesture::new(0.0);
            let s = gesture.settings();
            (s.swipe_threshold_x, s.swipe_threshold_y, s.axis_lock) = (f[1], f[2], f[3] != 0.0);
            let thresholds = &swipes(handle).thresholds;
            let taken = thresholds.attach(s, &key);
            if let Some(across) = thresholds.across(&key, ways(on)) {
                s.swipe_threshold_x = across;
            }
            let sideways = KeySwipeTouch::sideways(&key);
            f = [
                s.cancel_distance_keys,
                s.swipe_threshold_x,
                s.swipe_threshold_y,
                s.axis_lock as u8 as f32,
                sideways as u8 as f32,
            ];
            taken
        });
        if thrown(env) {
            return JNI_FALSE;
        }
        ((**env).v1_6.SetFloatArrayRegion)(env, settings, 0, 5, f.as_ptr());
        taken
    }
}

/// # Safety
/// As [crate::touch_door::register].
pub(crate) unsafe fn register(env: *mut JNIEnv) -> bool {
    let methods = [
        method(b"make\0", b"(FFFF)J\0", make as *mut c_void),
        method(b"release\0", b"(J)V\0", release::<Swipes> as *mut c_void),
        method(b"began\0", b"(JI)I\0", began as *mut c_void),
        method(b"bubble\0", b"(JLjava/lang/Object;IIII)I\0", bubble as *mut c_void),
        method(b"touched\0", b"(JLjava/lang/Object;IIIFFIIII)I\0", touched as *mut c_void),
        method(b"letGo\0", b"(JLjava/lang/Object;II)I\0", let_go as *mut c_void),
        method(b"slot\0", b"(JII)Ljava/lang/String;\0", slot as *mut c_void),
        method(b"holds\0", b"(J)Z\0", holds as *mut c_void),
        method(b"ownWays\0", b"(JLjava/lang/String;I)I\0", ways_of as *mut c_void),
        method(b"attach\0", b"(JLjava/lang/String;ZZI[F)Z\0", attach as *mut c_void),
        method(b"actions\0", b"(JLjava/lang/String;ZZI)Ljava/lang/String;\0", actions as *mut c_void),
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
