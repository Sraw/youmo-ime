//! Touches across keys for Android, through plain JNI: a keyboard's (the board crate's `BoardTouch`, Kotlin's
//! `RustBoardTouch`), 展开候选's strokes (`PageStrokeTouch`, `RustPageStroke`) and a scroll column's
//! (`ScrollColumnTouch`, `RustScrollTouch`). A call back into Kotlin only reads; what a touch does is written down and
//! done by Kotlin once the call returned, so one that sends another touch finds the state settled. A move's numbers
//! cross in arrays kept between calls.

use jni_sys::{
    JNI_FALSE, JNI_TRUE, JNIEnv, jboolean, jclass, jfloat, jfloatArray, jint, jintArray, jlong, jmethodID, jobject,
    jsize, jvalue,
};
use std::ffi::c_void;
use std::sync::OnceLock;
use youmo_board::board_touch::{Action, BoardTouch, Cell, Event, Ink, Out, Pointer, Port, Trace};
use youmo_board::glide::Ways;
use youmo_board::page_stroke::{PageLimits, PageStrokeTouch, Route};
use youmo_board::posted::NEVER;
use youmo_board::scroll_column::{ScrollColumnTouch, item_at, rest_item};
use youmo_board::stroke_shape::classify;

use crate::jni_door::method;
use crate::touch_door::{Lent, bind, guarded, ids, thrown};

const REFUSED: jint = -1;

const ASK_ENABLED: i32 = 0;
const ASK_STROKES: i32 = 1;
const ASK_WRITES: i32 = 2;
const ASK_INK_LOADABLE: i32 = 3;
const ASK_LONG_PRESS_MS: i32 = 4;
const ASK_STROKE_LIFT: i32 = 5;
const ASK_KEY_HOLDS: i32 = 6;

const AT_OWN_WAYS: i32 = 0;
const AT_WRITING_AREA: i32 = 1;

// what Kotlin does after the call: each its code, then its numbers
const TAP_KEY: f32 = 0.0;
const STROKED: f32 = 1.0;
const GLIDED: f32 = 2.0;
const INK_DOWN: f32 = 3.0;
const INK_MOVE: f32 = 4.0;
const INK_UP: f32 = 5.0;
const INK_CANCEL: f32 = 6.0;
const TRACE_DOWN: f32 = 7.0;
const TRACE_MOVE: f32 = 8.0;
const TRACE_STARTED: f32 = 9.0;
const TRACE_OTHER_FINGER: f32 = 10.0;
const TRACE_READ: f32 = 11.0;
const TRACE_TAPPED: f32 = 12.0;
const TRACE_UP: f32 = 13.0;

ids! {
    ask: c"ask", c"(I)D";
    cells: c"cells", c"(Z)[I";
    at: c"at", c"(IFF)I";
}

static IDS: OnceLock<Ids> = OnceLock::new();

/// The Kotlin touch a call came from, for that call alone.
struct Caller<'a> {
    env: *mut JNIEnv,
    this: jobject,
    ids: &'static Ids,
    acts: &'a mut Vec<f32>,
}

impl Caller<'_> {
    fn number(&self, what: i32) -> f64 {
        // SAFETY: the env is the calling thread's; the method is the class's, its signature the arguments'
        unsafe {
            if thrown(self.env) {
                return 0.0;
            }
            ((**self.env).CallDoubleMethodA.unwrap())(self.env, self.this, self.ids.ask, &jvalue { i: what })
        }
    }

    fn ask(&self, what: i32) -> bool {
        self.number(what) != 0.0
    }

    fn at(&self, what: i32, x: f32, y: f32) -> i32 {
        let args = [jvalue { i: what }, jvalue { f: x }, jvalue { f: y }];
        // SAFETY: as [number]
        unsafe {
            if thrown(self.env) {
                return 0;
            }
            ((**self.env).CallIntMethodA.unwrap())(self.env, self.this, self.ids.at, args.as_ptr())
        }
    }

    /// Each its letter, left, top, right and bottom.
    fn cells(&self, letters: bool) -> Vec<(u16, Cell)> {
        let letters = jvalue { z: if letters { JNI_TRUE } else { JNI_FALSE } };
        // SAFETY: as [number]; the array is the method's, its region its own length
        let ints = unsafe {
            let f = &**self.env;
            if thrown(self.env) {
                return Vec::new();
            }
            let a = (f.CallObjectMethodA.unwrap())(self.env, self.this, self.ids.cells, &letters);
            if thrown(self.env) || a.is_null() {
                return Vec::new();
            }
            let n = (f.GetArrayLength.unwrap())(self.env, a);
            let mut ints = vec![0; n as usize];
            (f.GetIntArrayRegion.unwrap())(self.env, a as jintArray, 0, n, ints.as_mut_ptr());
            (f.DeleteLocalRef.unwrap())(self.env, a);
            ints
        };
        let cell = |c: &[i32; 5]| (c[0] as u16, Cell { left: c[1], top: c[2], right: c[3], bottom: c[4] });
        ints.as_chunks::<5>().0.iter().map(cell).collect()
    }

    fn path(&mut self, act: f32, path: &[f32]) {
        self.acts.extend([act, path.len() as f32]);
        self.acts.extend(path);
    }
}

impl Port for Caller<'_> {
    fn enabled(&self) -> bool {
        self.ask(ASK_ENABLED)
    }

    fn letters(&self) -> Vec<(u16, Cell)> {
        self.cells(true)
    }

    fn long_press_ms(&self) -> i64 {
        self.number(ASK_LONG_PRESS_MS) as i64
    }

    fn strokes(&self) -> bool {
        self.ask(ASK_STROKES)
    }

    fn stroked(&mut self, path: &[f32]) {
        self.path(STROKED, path);
    }

    fn stroke_lift(&self) -> f32 {
        self.number(ASK_STROKE_LIFT) as f32
    }

    fn tap_key(&mut self, x: f32, y: f32) {
        self.acts.extend([TAP_KEY, x, y]);
    }

    fn stroke_keys(&self) -> Vec<Cell> {
        self.cells(false).into_iter().map(|c| c.1).collect()
    }

    fn own_ways(&mut self, x: f32, y: f32) -> Ways {
        let ways = self.at(AT_OWN_WAYS, x, y);
        Ways { up: ways & 1 != 0, down: ways & 2 != 0 }
    }

    fn key_holds(&self) -> bool {
        self.ask(ASK_KEY_HOLDS)
    }

    fn writes(&self) -> bool {
        self.ask(ASK_WRITES)
    }

    fn ink_loadable(&mut self) -> bool {
        self.ask(ASK_INK_LOADABLE)
    }

    fn ink(&mut self, ink: Ink) {
        match ink {
            Ink::Down(x, y) => self.acts.extend([INK_DOWN, x, y]),
            Ink::Move(x, y) => self.acts.extend([INK_MOVE, x, y]),
            // at the event's time, as each trace
            Ink::Up(_) => self.acts.push(INK_UP),
            Ink::Cancel => self.acts.push(INK_CANCEL),
        }
    }

    fn writing_area(&self, x: f32, y: f32) -> bool {
        self.at(AT_WRITING_AREA, x, y) != 0
    }

    fn glided(&mut self, path: &[f32], centres: &[(u16, (f32, f32))]) {
        self.path(GLIDED, path);
        self.acts.push(centres.len() as f32);
        self.acts.extend(centres.iter().flat_map(|&(c, (x, y))| [c.into(), x, y]));
    }

    fn trace(&mut self, trace: Trace) {
        match trace {
            Trace::Down { x, y, time: _, cell, stroking, long_press_ms } => {
                let Cell { left, top, right, bottom } = cell;
                self.acts.extend([TRACE_DOWN, x, y, left as f32, top as f32, right as f32, bottom as f32]);
                self.acts.extend([stroking.into(), long_press_ms as f32]);
            }
            Trace::Move(x, y) => self.acts.extend([TRACE_MOVE, x, y]),
            Trace::Started(_) => self.acts.push(TRACE_STARTED),
            Trace::OtherFinger => self.acts.push(TRACE_OTHER_FINGER),
            Trace::Read(kind) => self.acts.extend([TRACE_READ, kind.map_or(0, u32::from) as f32]),
            Trace::Tapped => self.acts.push(TRACE_TAPPED),
            Trace::Up { time: _, cancelled } => self.acts.extend([TRACE_UP, cancelled.into()]),
        }
    }
}

struct Board {
    touch: BoardTouch,
    acts: Vec<f32>,
    // an event's, kept for the next: a move allocates nothing
    floats: Vec<f32>,
    pointers: Vec<Pointer>,
    history: Vec<(f32, f32)>,
}

/// None where [from] is cut short: Kotlin threw.
///
/// # Safety
/// [env] is the calling thread's, [from] a live float[] of [n] at least.
unsafe fn read(env: *mut JNIEnv, from: jfloatArray, n: usize, into: &mut Vec<f32>) -> bool {
    into.resize(n, 0.0);
    // SAFETY: as above
    unsafe {
        ((**env).GetFloatArrayRegion.unwrap())(env, from, 0, n as jsize, into.as_mut_ptr());
        !thrown(env)
    }
}

/// How many there are; none written where [into] is too short for them.
///
/// # Safety
/// [env] is the calling thread's, [into] a live float[].
unsafe fn write(env: *mut JNIEnv, values: &[f32], into: jfloatArray) -> jint {
    let n = values.len() as jsize;
    // SAFETY: as above, the region within the array
    unsafe {
        if n <= ((**env).GetArrayLength.unwrap())(env, into) {
            ((**env).SetFloatArrayRegion.unwrap())(env, into, 0, n, values.as_ptr());
        }
    }
    n
}

unsafe extern "system" fn make(
    _: *mut JNIEnv,
    _: jclass,
    down_keys: jfloat,
    stroke_start: jfloat,
    traced: jboolean,
) -> jlong {
    crate::error::hook_panics();
    let touch = BoardTouch::new(down_keys, stroke_start, traced != JNI_FALSE);
    let board = Board { touch, acts: Vec::new(), floats: Vec::new(), pointers: Vec::new(), history: Vec::new() };
    boxed(Lent::new(board))
}

pub(crate) fn boxed<T>(value: T) -> jlong {
    Box::into_raw(Box::new(value)) as usize as jlong
}

/// # Safety
/// [handle] a [boxed] T's, released once.
pub(crate) unsafe extern "system" fn release<T>(_: *mut JNIEnv, _: jclass, handle: jlong) {
    // SAFETY: Box::into_raw's, not used after
    drop(unsafe { Box::from_raw(handle as usize as *mut T) });
}

/// [handle]'s board, [failed] where a call from inside another asks.
///
/// # Safety
/// [env] the call's; [handle] [make]'s, which Kotlin releases once its object is no more; main thread only.
unsafe fn board<R: Copy>(env: *mut JNIEnv, handle: jlong, failed: R, f: impl FnOnce(&mut Board) -> R) -> R {
    // SAFETY: Box::into_raw's, alive as above
    unsafe { guarded(env, failed, || (*(handle as usize as *const Lent<Board>)).with(f).unwrap_or(failed)) }
}

/// [floats]: each pointer's id, x and y, then the history's x and y, the older first, each of every pointer. Answers the
/// [Out], whether the glide shows (bit 3), its trail drawn (4), and from bit 5 how long what there is to do is.
///
/// # Safety
/// As [board]; [floats] a live float[] as long as told.
#[allow(clippy::too_many_arguments)]
unsafe extern "system" fn dispatch(
    env: *mut JNIEnv,
    this: jobject,
    handle: jlong,
    action: jint,
    index: jint,
    time: jlong,
    pointers: jint,
    history: jint,
    floats: jfloatArray,
) -> jint {
    let action = match action {
        0 => Action::Down,
        1 => Action::PointerDown,
        2 => Action::Move,
        3 => Action::PointerUp,
        4 => Action::Up,
        5 => Action::Cancel,
        _ => Action::Other,
    };
    // a count past what MotionEvent gives would be a resize the allocator aborts on, past catch_unwind
    let counts = usize::try_from(pointers).ok().zip(usize::try_from(history).ok());
    let dispatched = |b: &mut Board| {
        let Some((pointers, history)) = counts.filter(|&(p, h)| p <= 1 << 10 && h <= 1 << 12) else { return REFUSED };
        let Some(ids) = IDS.get() else { return REFUSED };
        // SAFETY: as above
        if !unsafe { read(env, floats, pointers * (3 + history * 2), &mut b.floats) } {
            return REFUSED;
        }
        let (now, past) = b.floats.split_at(pointers * 3);
        b.pointers.clear();
        b.pointers.extend(now.as_chunks::<3>().0.iter().map(|p| Pointer { id: p[0] as i32, x: p[1], y: p[2] }));
        b.history.clear();
        b.history.extend(past.as_chunks::<2>().0.iter().map(|p| (p[0], p[1])));
        b.acts.clear();
        let event = Event { action, index: index as usize, time, pointers: &b.pointers, history: &b.history };
        let out = b.touch.dispatch(&event, &mut Caller { env, this, ids, acts: &mut b.acts });
        let out = match out {
            Out::Taken => 0,
            Out::Redraw => 1,
            Out::Keys => 2,
            Out::KeysKept => 3,
            Out::CancelKeys => 4,
        };
        let shows = (b.touch.shown() as jint) << 3 | (b.touch.trail_drawn() as jint) << 4;
        out | shows | (b.acts.len() as jint) << 5
    };
    // SAFETY: as above
    unsafe { board(env, handle, REFUSED, dispatched) }
}

/// Uptime ms to call [wake] at; [NEVER] for none.
///
/// # Safety
/// As [board].
unsafe extern "system" fn wake_at(env: *mut JNIEnv, _: jobject, handle: jlong) -> jlong {
    // SAFETY: as above
    unsafe { board(env, handle, NEVER, |b| b.touch.wake_at()) }
}

/// A stroke held past its wait sent: how long what there is to do is, for [acts].
///
/// # Safety
/// As [board].
unsafe extern "system" fn wake(env: *mut JNIEnv, this: jobject, handle: jlong, now: jlong) -> jint {
    let woken = |b: &mut Board| {
        let Some(ids) = IDS.get() else { return REFUSED };
        b.acts.clear();
        b.touch.wake(now, &mut Caller { env, this, ids, acts: &mut b.acts });
        b.acts.len() as jint
    };
    // SAFETY: as above
    unsafe { board(env, handle, REFUSED, woken) }
}

/// A held stroke dropped: its field ended.
///
/// # Safety
/// As [board].
unsafe extern "system" fn forget(env: *mut JNIEnv, _: jobject, handle: jlong) {
    // SAFETY: as above
    unsafe { board(env, handle, (), |b| b.touch.forget()) }
}

/// What the last dispatch has to do.
///
/// # Safety
/// As [board].
unsafe extern "system" fn acts(env: *mut JNIEnv, _: jobject, handle: jlong, into: jfloatArray) -> jint {
    // SAFETY: as above
    unsafe { board(env, handle, 0, |b| write(env, &b.acts, into)) }
}

/// The trail's places.
///
/// # Safety
/// As [board].
unsafe extern "system" fn points(env: *mut JNIEnv, _: jobject, handle: jlong, into: jfloatArray) -> jint {
    // SAFETY: as above
    unsafe { board(env, handle, 0, |b| write(env, b.touch.points(), into)) }
}

/// # Safety
/// As [board].
unsafe extern "system" fn in_gap(env: *mut JNIEnv, this: jobject, handle: jlong, x: jfloat, y: jfloat) -> jboolean {
    let gap = |b: &mut Board| {
        let Some(ids) = IDS.get() else { return JNI_FALSE };
        b.touch.in_gap(x, y, &Caller { env, this, ids, acts: &mut b.acts }) as jboolean
    };
    // SAFETY: as above
    unsafe { board(env, handle, JNI_FALSE, gap) }
}

/// 0 for none.
///
/// # Safety
/// [path] a live float[].
unsafe extern "system" fn shape(env: *mut JNIEnv, _: jclass, path: jfloatArray) -> jint {
    let mut floats = Vec::new();
    // SAFETY: as above
    unsafe {
        guarded(env, 0, || {
            let n = ((**env).GetArrayLength.unwrap())(env, path) as usize;
            if !read(env, path, n, &mut floats) {
                return 0;
            }
            classify(&floats).map_or(0, |c| c as jint)
        })
    }
}

#[derive(Default)]
struct Page {
    touch: PageStrokeTouch,
    floats: Vec<f32>,
}

/// [handle]'s page, its route answered with whether the stroke shows (bit 3), the touch goes on (4), and from bit 5 the
/// stroke's letter.
///
/// # Safety
/// [env] the call's; [handle] a page's, which Kotlin releases once its object is no more; main thread only. Nothing in
/// [f] calls back.
unsafe fn page(env: *mut JNIEnv, handle: jlong, f: impl FnOnce(&mut Page) -> Route) -> jint {
    // SAFETY: Box::into_raw's, alive as above, no other reference in use
    let page = unsafe { &mut *(handle as usize as *mut Page) };
    let told = || {
        let route = match f(page) {
            Route::List => 0,
            Route::Hold => 1,
            Route::CancelList => 2,
            Route::Tap => 3,
            Route::Stroke(kind) => 4 | (kind as jint) << 5,
            Route::None => 5,
        };
        route | (page.touch.shown() as jint) << 3 | (page.touch.active() as jint) << 4
    };
    // SAFETY: the call's env
    unsafe { guarded(env, 0, told) }
}

unsafe extern "system" fn page_make(_: *mut JNIEnv, _: jclass) -> jlong {
    crate::error::hook_panics();
    boxed(Page::default())
}

/// # Safety
/// As [page].
#[allow(clippy::too_many_arguments)]
unsafe extern "system" fn page_down(
    env: *mut JNIEnv,
    _: jobject,
    handle: jlong,
    pointer: jint,
    x: jfloat,
    y: jfloat,
    time: jlong,
    start: jfloat,
    lift: jfloat,
    slop: jfloat,
    long_press_ms: jlong,
) -> jint {
    let limits = PageLimits { start, lift, slop, long_press_ms };
    // SAFETY: as above
    unsafe { page(env, handle, |p| p.touch.down(pointer, x, y, time, limits)) }
}

/// [history]: the places before it, [n] numbers.
///
/// # Safety
/// As [page]; [history] a live float[] of [n] at least.
#[allow(clippy::too_many_arguments)]
unsafe extern "system" fn page_move(
    env: *mut JNIEnv,
    _: jobject,
    handle: jlong,
    x: jfloat,
    y: jfloat,
    time: jlong,
    history: jfloatArray,
    n: jint,
) -> jint {
    let moved = |p: &mut Page| {
        // SAFETY: as above
        if n > 0 && unsafe { read(env, history, n as usize, &mut p.floats) } {
            p.floats.as_chunks::<2>().0.iter().for_each(|at| p.touch.add(at[0], at[1]));
        }
        p.touch.moved(x, y, time)
    };
    // SAFETY: as above
    unsafe { page(env, handle, moved) }
}

/// # Safety
/// As [page].
unsafe extern "system" fn page_pointer_up(
    env: *mut JNIEnv,
    _: jobject,
    handle: jlong,
    pointer: jint,
    x: jfloat,
    y: jfloat,
    time: jlong,
) -> jint {
    // SAFETY: as above
    unsafe { page(env, handle, |p| p.touch.pointer_up(pointer, x, y, time)) }
}

/// # Safety
/// As [page].
unsafe extern "system" fn page_up(
    env: *mut JNIEnv,
    _: jobject,
    handle: jlong,
    x: jfloat,
    y: jfloat,
    time: jlong,
) -> jint {
    // SAFETY: as above
    unsafe { page(env, handle, |p| p.touch.up(x, y, time)) }
}

/// # Safety
/// As [page].
unsafe extern "system" fn page_cancel(env: *mut JNIEnv, _: jobject, handle: jlong) -> jint {
    // SAFETY: as above
    unsafe {
        page(env, handle, |p| {
            p.touch.cancel();
            Route::None
        })
    }
}

/// # Safety
/// As [page].
unsafe extern "system" fn page_points(env: *mut JNIEnv, _: jobject, handle: jlong, into: jfloatArray) -> jint {
    // SAFETY: as [page]
    unsafe { guarded(env, 0, || write(env, (*(handle as usize as *const Page)).touch.points(), into)) }
}

// what is held is Kotlin's, which says whether it is there still
type Column = ScrollColumnTouch<()>;

/// [f]'s answer of [handle]'s column, [failed] where it panicked.
///
/// # Safety
/// [env] the call's; [handle] a column's, which Kotlin releases once its object is no more; main thread only, nothing
/// calling back.
unsafe fn column<R>(env: *mut JNIEnv, handle: jlong, failed: R, f: impl FnOnce(&mut Column) -> R) -> R {
    // SAFETY: Box::into_raw's, alive as above, no other reference in use
    unsafe { guarded(env, failed, || f(&mut *(handle as usize as *mut Column))) }
}

unsafe extern "system" fn column_make(_: *mut JNIEnv, _: jclass, slop: jint) -> jlong {
    boxed(Column::new(slop))
}

/// [item] -1 for none. Answers when to wake it, as [column_moved] and [column_up].
///
/// # Safety
/// As [column].
#[allow(clippy::too_many_arguments)]
unsafe extern "system" fn column_down(
    env: *mut JNIEnv,
    _: jobject,
    handle: jlong,
    now_ms: jlong,
    x: jfloat,
    y: jfloat,
    scrolled: jint,
    item: jint,
    delay_ms: jlong,
) -> jlong {
    // SAFETY: as above
    unsafe {
        column(env, handle, jlong::MAX, |c| {
            c.down(now_ms, x, y, scrolled, usize::try_from(item).ok().map(|i| (i, ())), delay_ms);
            c.wake_at()
        })
    }
}

/// # Safety
/// As [column].
unsafe extern "system" fn column_moved(
    env: *mut JNIEnv,
    _: jobject,
    handle: jlong,
    x: jfloat,
    y: jfloat,
    scrolled: jint,
) -> jlong {
    // SAFETY: as above
    unsafe {
        column(env, handle, jlong::MAX, |c| {
            c.moved(x, y, scrolled);
            c.wake_at()
        })
    }
}

/// # Safety
/// As [column].
unsafe extern "system" fn column_up(env: *mut JNIEnv, _: jobject, handle: jlong) -> jlong {
    // SAFETY: as above
    unsafe {
        column(env, handle, jlong::MAX, |c| {
            c.up();
            c.wake_at()
        })
    }
}

/// [there]: the item held is there still. The place whose menu is due, -1 for none.
///
/// # Safety
/// As [column].
unsafe extern "system" fn column_wake(
    env: *mut JNIEnv,
    _: jobject,
    handle: jlong,
    now_ms: jlong,
    there: jboolean,
) -> jint {
    // SAFETY: as above
    unsafe {
        column(env, handle, -1, |c| c.wake(now_ms, |_| (there != JNI_FALSE).then_some(())).map_or(-1, |i| i as jint))
    }
}

/// # Safety
/// As [column].
unsafe extern "system" fn column_menu_opened(env: *mut JNIEnv, _: jobject, handle: jlong) {
    // SAFETY: as above
    unsafe { column(env, handle, (), |c| c.menu_opened()) }
}

/// # Safety
/// As [column].
unsafe extern "system" fn column_live(env: *mut JNIEnv, _: jobject, handle: jlong) -> jboolean {
    // SAFETY: as above
    unsafe { column(env, handle, JNI_FALSE, |c| c.live() as jboolean) }
}

/// # Safety
/// As [column].
unsafe extern "system" fn column_crowded(env: *mut JNIEnv, _: jobject, handle: jlong, scrolled: jint) -> jboolean {
    // SAFETY: as above
    unsafe { column(env, handle, JNI_FALSE, |c| c.crowded(scrolled) as jboolean) }
}

/// # Safety
/// As [column].
unsafe extern "system" fn column_cancel(env: *mut JNIEnv, _: jobject, handle: jlong) -> jboolean {
    // SAFETY: as above
    unsafe { column(env, handle, JNI_FALSE, |c| c.cancel() as jboolean) }
}

unsafe extern "system" fn column_item_at(_: *mut JNIEnv, _: jclass, at: jfloat, size: jint, count: jint) -> jint {
    item_at(at, size, usize::try_from(count).unwrap_or(0)).map_or(-1, |i| i as jint)
}

unsafe extern "system" fn column_rest_at(
    _: *mut JNIEnv,
    _: jclass,
    scrolled: jfloat,
    size: jfloat,
    count: jint,
    show: jint,
) -> jint {
    let n = |v: jint| usize::try_from(v).unwrap_or(0);
    rest_item(scrolled, size, n(count), n(show)) as jint
}

/// As the library loads.
///
/// # Safety
/// As [crate::touch_door::register].
pub(crate) unsafe fn register(env: *mut JNIEnv) -> bool {
    let board = [
        method(b"make\0", b"(FFZ)J\0", make as *mut c_void),
        method(b"release\0", b"(J)V\0", release::<Lent<Board>> as *mut c_void),
        method(b"dispatch\0", b"(JIIJII[F)I\0", dispatch as *mut c_void),
        method(b"acts\0", b"(J[F)I\0", acts as *mut c_void),
        method(b"wakeAt\0", b"(J)J\0", wake_at as *mut c_void),
        method(b"wake\0", b"(JJ)I\0", wake as *mut c_void),
        method(b"forget\0", b"(J)V\0", forget as *mut c_void),
        method(b"points\0", b"(J[F)I\0", points as *mut c_void),
        method(b"inGap\0", b"(JFF)Z\0", in_gap as *mut c_void),
        method(b"shape\0", b"([F)I\0", shape as *mut c_void),
    ];
    let page = [
        method(b"make\0", b"()J\0", page_make as *mut c_void),
        method(b"release\0", b"(J)V\0", release::<Page> as *mut c_void),
        method(b"down\0", b"(JIFFJFFFJ)I\0", page_down as *mut c_void),
        method(b"move\0", b"(JFFJ[FI)I\0", page_move as *mut c_void),
        method(b"pointerUp\0", b"(JIFFJ)I\0", page_pointer_up as *mut c_void),
        method(b"up\0", b"(JFFJ)I\0", page_up as *mut c_void),
        method(b"cancel\0", b"(J)I\0", page_cancel as *mut c_void),
        method(b"points\0", b"(J[F)I\0", page_points as *mut c_void),
    ];
    let column = [
        method(b"make\0", b"(I)J\0", column_make as *mut c_void),
        method(b"release\0", b"(J)V\0", release::<Column> as *mut c_void),
        method(b"down\0", b"(JJFFIIJ)J\0", column_down as *mut c_void),
        method(b"moved\0", b"(JFFI)J\0", column_moved as *mut c_void),
        method(b"up\0", b"(J)J\0", column_up as *mut c_void),
        method(b"wake\0", b"(JJZ)I\0", column_wake as *mut c_void),
        method(b"menuOpened\0", b"(J)V\0", column_menu_opened as *mut c_void),
        method(b"live\0", b"(J)Z\0", column_live as *mut c_void),
        method(b"crowded\0", b"(JI)Z\0", column_crowded as *mut c_void),
        method(b"cancel\0", b"(J)Z\0", column_cancel as *mut c_void),
        method(b"placeAt\0", b"(FII)I\0", column_item_at as *mut c_void),
        method(b"restAt\0", b"(FFII)I\0", column_rest_at as *mut c_void),
    ];
    // SAFETY: as above
    unsafe {
        let Some(class) = bind(env, c"org/fcitx/fcitx5/android/engine/rs/RustBoardTouch", &board) else { return false };
        let Some(ids) = Ids::of(env, class) else { return false };
        let _ = IDS.set(ids);
        bind(env, c"org/fcitx/fcitx5/android/engine/rs/RustPageStroke", &page).is_some()
            && bind(env, c"org/fcitx/fcitx5/android/engine/rs/RustScrollTouch", &column).is_some()
    }
}
