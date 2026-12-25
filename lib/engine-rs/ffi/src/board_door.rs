//! The keyboard's half of a field for Android (the board crate's `EditingSession`, with its `KeptCommits`,
//! `ArrowKeys`, `LastPosted`, `SettleWaiters`, `CodeInField` and `FieldPolicy`), through plain JNI on Kotlin's
//! `RustEditing`: the field reached back through the Kotlin port it was made with, inside each call, on the main thread. What the session tells its owner (a provisional composition
//! taken, the code let go, the kept line changed) is queued and taken by the port after the call, as a call back
//! into Kotlin from inside one could come back into the session while it is borrowed.

use jni_sys::{
    JNI_FALSE, JNIEnv, jboolean, jclass, jint, jintArray, jlong, jmethodID, jobject, jobjectArray, jsize, jstring,
    jvalue,
};
use std::cell::RefCell;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;
use youmo_board::arrows::ArrowKeys;
use youmo_board::code_route::CodeInField;
use youmo_board::cursor::CursorRange;
use youmo_board::editor::Editor;
use youmo_board::field::{
    ArrowAction, Direction, EditorTraits, NumberKind, ReturnAction, ReturnSend, newline_commits, on_return,
    return_sends,
};
use youmo_board::formatted::FormattedText;
use youmo_board::policy::FieldPolicy;
use youmo_board::posted::{KeptCommits, LastPosted, PostedCommit, SettleWaiters};
use youmo_board::session::{CursorUpdate, EditingSession, Kind, Taken};

pub(crate) const CLASS: &[u8] = b"org/fcitx/fcitx5/android/engine/rs/RustEditing\0";

// what the port is told after a call (RustEditing.Event's codes)
const TAKEN_AWAY: i32 = 0;
const TAKEN_GONE: i32 = 1;
const TAKEN_LEFT: i32 = 2;
const CODE_FELL_BACK: i32 = 3;
const KEPT_SHOWN: i32 = 4;
const KEPT_WAKE: i32 = 5;

struct Ids {
    is_available: jmethodID,
    commit_text: jmethodID,
    set_composing_text: jmethodID,
    set_selection: jmethodID,
    finish_composing_text: jmethodID,
    set_composing_region: jmethodID,
    text_before_cursor: jmethodID,
    text_after_cursor: jmethodID,
    delete_surrounding_text: jmethodID,
    begin_batch: jmethodID,
    end_batch: jmethodID,
    composing_region: jmethodID,
    clock: jmethodID,
    log: jmethodID,
    panicked: jmethodID,
}

/// The Kotlin port (`RustEditing.Port`) and the env of the call now in, set at each door: no reference is held between
/// calls, which would keep the service the port reaches.
struct Port {
    env: *mut JNIEnv,
    port: jobject,
    ids: Ids,
}

impl Port {
    fn pending(&self) -> bool {
        // SAFETY: the env is the calling thread's, set by the door this runs inside
        unsafe { thrown(self.env) }
    }

    /// The port's answer, or none once Kotlin threw: the exception is thrown on as the door returns, nothing more
    /// asked of the field before it.
    fn call<T>(&self, f: impl FnOnce(*mut JNIEnv, &jni_sys::JNINativeInterface_) -> T) -> Option<T> {
        if self.pending() {
            return None;
        }
        // SAFETY: as [pending]
        let r = f(self.env, unsafe { &**self.env });
        (!self.pending()).then_some(r)
    }

    fn void(&self, id: jmethodID, args: &[jvalue]) {
        // SAFETY: the method is the port's, its signature the one [args] are made for
        self.call(|env, f| unsafe { (f.v1_6.CallVoidMethodA)(env, self.port, id, args.as_ptr()) });
    }

    fn boolean(&self, id: jmethodID, args: &[jvalue]) -> Option<bool> {
        // SAFETY: as [void]
        self.call(|env, f| unsafe { (f.v1_6.CallBooleanMethodA)(env, self.port, id, args.as_ptr()) })
    }

    fn object(&self, id: jmethodID, args: &[jvalue]) -> Option<jobject> {
        // SAFETY: as [void]
        self.call(|env, f| unsafe { (f.v1_6.CallObjectMethodA)(env, self.port, id, args.as_ptr()) })
    }

    /// A String's units, its local reference let go.
    fn text(&self, id: jmethodID, args: &[jvalue]) -> Option<Vec<u16>> {
        let s = self.object(id, args)?;
        if s.is_null() {
            return None;
        }
        // SAFETY: a String the port answered, on this thread
        unsafe {
            let units = units(self.env, s);
            ((**self.env).v1_6.DeleteLocalRef)(self.env, s);
            Some(units)
        }
    }

    /// [f] given a String of [text], let go after.
    fn with_string<T>(&self, text: &[u16], f: impl FnOnce(jstring) -> T) -> Option<T> {
        if self.pending() {
            return None;
        }
        // SAFETY: as [pending]; NewString copies the units
        unsafe {
            let s = ((**self.env).v1_6.NewString)(self.env, text.as_ptr(), text.len() as jsize);
            if s.is_null() {
                return None;
            }
            let r = f(s);
            ((**self.env).v1_6.DeleteLocalRef)(self.env, s);
            Some(r)
        }
    }
}

fn int(i: i32) -> jvalue {
    jvalue { i }
}

fn flag(z: bool) -> jvalue {
    jvalue { z }
}

fn obj(l: jobject) -> jvalue {
    jvalue { l }
}

/// The field as the session sees it: the port's `InputEditor`.
struct PortEditor(Rc<RefCell<Port>>);

impl Editor for PortEditor {
    fn is_available(&self) -> bool {
        let p = self.0.borrow();
        p.boolean(p.ids.is_available, &[]).unwrap_or(false)
    }

    fn commit_text(&mut self, text: &[u16], new_cursor_position: i32) -> bool {
        let p = self.0.borrow();
        p.with_string(text, |s| p.boolean(p.ids.commit_text, &[obj(s), int(new_cursor_position)]))
            .flatten()
            .unwrap_or(false)
    }

    fn set_composing_text(&mut self, text: &[u16], new_cursor_position: i32) {
        let p = self.0.borrow();
        p.with_string(text, |s| p.void(p.ids.set_composing_text, &[obj(s), int(new_cursor_position)]));
    }

    fn set_selection(&mut self, start: i32, end: i32) {
        let p = self.0.borrow();
        p.void(p.ids.set_selection, &[int(start), int(end)]);
    }

    fn finish_composing_text(&mut self) {
        let p = self.0.borrow();
        p.void(p.ids.finish_composing_text, &[]);
    }

    fn set_composing_region(&mut self, start: i32, end: i32) {
        let p = self.0.borrow();
        p.void(p.ids.set_composing_region, &[int(start), int(end)]);
    }

    fn text_before_cursor(&mut self, length: i32) -> Option<Vec<u16>> {
        let p = self.0.borrow();
        p.text(p.ids.text_before_cursor, &[int(length)])
    }

    fn text_after_cursor(&mut self, length: i32) -> Option<Vec<u16>> {
        let p = self.0.borrow();
        p.text(p.ids.text_after_cursor, &[int(length)])
    }

    fn delete_surrounding_text(&mut self, before: i32, after: i32, in_code_points: bool) {
        let p = self.0.borrow();
        p.void(p.ids.delete_surrounding_text, &[int(before), int(after), flag(in_code_points)]);
    }

    fn begin_batch(&mut self) {
        let p = self.0.borrow();
        p.void(p.ids.begin_batch, &[]);
    }

    fn end_batch(&mut self) {
        let p = self.0.borrow();
        p.void(p.ids.end_batch, &[]);
    }

    fn composing_region(&mut self) -> Option<CursorRange> {
        let p = self.0.borrow();
        let a = p.object(p.ids.composing_region, &[])?;
        if a.is_null() {
            return None;
        }
        let mut r = [0; 2];
        // SAFETY: an int[2] the port answered, on this thread; a local ref may be let go with an exception pending
        unsafe {
            ((**p.env).v1_6.GetIntArrayRegion)(p.env, a, 0, 2, r.as_mut_ptr());
            ((**p.env).v1_6.DeleteLocalRef)(p.env, a);
        }
        // a short array threw: thrown on as the door returns, not read as zeros
        (!p.pending()).then(|| CursorRange::new(r[0], r[1]))
    }
}

pub(crate) struct Board {
    port: Rc<RefCell<Port>>,
    session: EditingSession<PortEditor>,
    kept: KeptCommits,
    arrows: ArrowKeys,
    posted: LastPosted,
    // Kotlin's keys of its blocks
    settle: SettleWaiters<i32>,
    route: CodeInField,
    policy: FieldPolicy,
    events: Rc<RefCell<Vec<i32>>>,
}

impl Board {
    fn new(port: Port) -> Self {
        let port = Rc::new(RefCell::new(port));
        let events = Rc::new(RefCell::new(Vec::new()));
        let mut session = EditingSession::new(PortEditor(port.clone()));
        let kept = KeptCommits::default();
        session.commits.changed = Some(kept.listener());
        let clock = port.clone();
        session.clock = Box::new(move || {
            let p = clock.borrow();
            // SAFETY: as Port::void
            p.call(|env, f| unsafe { (f.v1_6.CallLongMethodA)(env, p.port, p.ids.clock, std::ptr::null()) })
                .unwrap_or(0)
        });
        let log = port.clone();
        session.log = Some(Box::new(move |error, line| {
            let p = log.borrow();
            let line: Vec<u16> = line.encode_utf16().collect();
            p.with_string(&line, |s| p.void(p.ids.log, &[flag(error), obj(s)]));
        }));
        let told = events.clone();
        session.provisional_taken = Some(Box::new(move |how| {
            told.borrow_mut().push(match how {
                Taken::Away => TAKEN_AWAY,
                Taken::Gone => TAKEN_GONE,
                Taken::Left => TAKEN_LEFT,
            })
        }));
        let told = events.clone();
        session.code.fell_back = Some(Box::new(move || told.borrow_mut().push(CODE_FELL_BACK)));
        let mut board = Self {
            port,
            session,
            kept,
            arrows: ArrowKeys::default(),
            posted: LastPosted::default(),
            settle: SettleWaiters::default(),
            route: CodeInField::new(),
            policy: FieldPolicy::default(),
            events,
        };
        let told = board.events.clone();
        board.kept.shown_changed = Some(Box::new(move || told.borrow_mut().push(KEPT_SHOWN)));
        board
    }
}

/// # Safety
/// [env] is the calling thread's, [s] a live String or null.
pub(crate) unsafe fn units(env: *mut JNIEnv, s: jstring) -> Vec<u16> {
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

/// Whether Kotlin threw inside the call: no object may then be made (CheckJNI, a debug build's, aborts).
///
/// # Safety
/// [env] is the calling thread's.
unsafe fn thrown(env: *mut JNIEnv) -> bool {
    // SAFETY: the env's table, on this thread
    unsafe { ((**env).v1_6.ExceptionCheck)(env) }
}

/// Null once Kotlin threw: the answer is not read.
///
/// # Safety
/// [env] is the calling thread's.
pub(crate) unsafe fn string(env: *mut JNIEnv, text: Option<&[u16]>) -> jstring {
    match text {
        // SAFETY: NewString copies the units
        Some(t) if unsafe { !thrown(env) } => unsafe { ((**env).v1_6.NewString)(env, t.as_ptr(), t.len() as jsize) },
        _ => std::ptr::null_mut(),
    }
}

/// As [string].
///
/// # Safety
/// [env] is the calling thread's.
unsafe fn ints(env: *mut JNIEnv, values: &[i32]) -> jintArray {
    // SAFETY: the env's table, on this thread
    unsafe {
        if thrown(env) {
            return std::ptr::null_mut();
        }
        let a = ((**env).v1_6.NewIntArray)(env, values.len() as jsize);
        if !a.is_null() {
            ((**env).v1_6.SetIntArrayRegion)(env, a, 0, values.len() as jsize, values.as_ptr());
        }
        a
    }
}

/// [f] on the board [handle] names, with [env] the port's for the call; the kept commits told of what the
/// session's commits said. A panic is told the port with its trace, which throws, and answered [failed].
///
/// # Safety
/// [env] is the calling thread's; [handle] [make]'s, not yet released, used by no other call now (the Kotlin side
/// refuses one made from inside another).
unsafe fn door<T>(env: *mut JNIEnv, handle: jlong, port: jobject, failed: T, f: impl FnOnce(&mut Board) -> T) -> T {
    // SAFETY: Box::into_raw's, alive till release, not aliased (above)
    let board = unsafe { &mut *(handle as usize as *mut Board) };
    {
        // a call from inside another (the port's own) is refused here too, not a panic outside catch_unwind
        let Ok(mut p) = board.port.try_borrow_mut() else { return failed };
        (p.env, p.port) = (env, port);
    }
    let (wake, told) = (board.kept.wake_at(), board.events.borrow().len());
    let r = catch_unwind(AssertUnwindSafe(|| {
        let r = f(board);
        board.kept.heard(&mut board.session);
        r
    }));
    if board.events.borrow()[told..].contains(&CODE_FELL_BACK) {
        board.route.fall_back();
    }
    if board.kept.wake_at() != wake {
        board.events.borrow_mut().push(KEPT_WAKE);
    }
    r.unwrap_or_else(|payload| {
        let (_, trace) = crate::error::caught(&*payload);
        let p = board.port.borrow();
        let trace: Vec<u16> = trace.encode_utf16().collect();
        p.with_string(&trace, |s| p.void(p.ids.panicked, &[obj(s)]));
        failed
    })
}

/// # Safety
/// [env] the calling thread's, [port] a live `RustEditing.Port`.
unsafe extern "system" fn make(env: *mut JNIEnv, _: jclass, port: jobject) -> jlong {
    crate::error::hook_panics();
    // SAFETY: the env's table; the methods are the port's (RustEditing.Port), looked up on its class
    unsafe {
        let f = &**env;
        let class = (f.v1_6.GetObjectClass)(env, port);
        // none looked up after one missing, its error pending
        let id = |name: &std::ffi::CStr, sig: &std::ffi::CStr| {
            if thrown(env) {
                return std::ptr::null_mut();
            }
            (f.v1_6.GetMethodID)(env, class, name.as_ptr(), sig.as_ptr())
        };
        let ids = Ids {
            is_available: id(c"isAvailable", c"()Z"),
            commit_text: id(c"commitText", c"(Ljava/lang/String;I)Z"),
            set_composing_text: id(c"setComposingText", c"(Ljava/lang/String;I)V"),
            set_selection: id(c"setSelection", c"(II)V"),
            finish_composing_text: id(c"finishComposingText", c"()V"),
            set_composing_region: id(c"setComposingRegion", c"(II)V"),
            text_before_cursor: id(c"textBeforeCursor", c"(I)Ljava/lang/String;"),
            text_after_cursor: id(c"textAfterCursor", c"(I)Ljava/lang/String;"),
            delete_surrounding_text: id(c"deleteSurroundingText", c"(IIZ)V"),
            begin_batch: id(c"beginBatch", c"()V"),
            end_batch: id(c"endBatch", c"()V"),
            composing_region: id(c"composingRegion", c"()[I"),
            clock: id(c"clock", c"()J"),
            log: id(c"log", c"(ZLjava/lang/String;)V"),
            panicked: id(c"panicked", c"(Ljava/lang/String;)V"),
        };
        if thrown(env) {
            // a method missing: NoSuchMethodError thrown on
            return 0;
        }
        Box::into_raw(Box::new(Board::new(Port { env, port, ids }))) as usize as jlong
    }
}

/// # Safety
/// [handle] [make]'s, released once.
unsafe extern "system" fn release(_: *mut JNIEnv, _: jclass, handle: jlong) {
    // SAFETY: Box::into_raw's, not used after
    drop(unsafe { Box::from_raw(handle as usize as *mut Board) });
}

/// The events since last asked (RustEditing.Event's codes), or null for none.
///
/// # Safety
/// As [door].
unsafe extern "system" fn events(env: *mut JNIEnv, _: jclass, handle: jlong) -> jintArray {
    // SAFETY: as door's
    let board = unsafe { &mut *(handle as usize as *mut Board) };
    let events = std::mem::take(&mut *board.events.borrow_mut());
    // SAFETY: the calling thread's env
    if events.is_empty() { std::ptr::null_mut() } else { unsafe { ints(env, &events) } }
}

fn range(r: CursorRange) -> jlong {
    ((r.start as i64) << 32) | (r.end as u32 as i64)
}

fn bit(b: bool) -> jlong {
    b as jlong
}

// op's codes: RustEditing.Op's
#[allow(clippy::too_many_lines)]
fn op(b: &mut Board, op: jint, a: jlong, x: jlong, y: jlong) -> jlong {
    let s = &mut b.session;
    let (ai, xi, yi) = (a as i32, x as i32, y as i32);
    match op {
        0 => bit(s.provisional()),
        1 => bit(s.code_in_field()),
        2 => match s.kind() {
            Kind::Text => 0,
            Kind::Provisional => 1,
            Kind::Code => 2,
        },
        4 => bit(s.quote_left_open()),
        5 => bit(!s.composing_text().is_empty()),
        6 => range(s.composing),
        7 => s.commit_start().map_or(jlong::MIN, jlong::from),
        8 => {
            s.judge_commit();
            0
        }
        9 => {
            s.leave_composition(a != 0);
            0
        }
        10 => {
            s.code_restarted(a != 0);
            0
        }
        11 => {
            s.provisional_restarted(a != 0, xi, yi);
            0
        }
        12 => {
            s.reset_composing_state();
            0
        }
        13 => {
            s.finish_composition();
            0
        }
        14 => {
            s.delete_selection();
            0
        }
        15 => {
            s.apply_selection_offset(ai, xi);
            0
        }
        16 => {
            s.select(ai, xi);
            0
        }
        17 => {
            s.select_from(ai, xi);
            0
        }
        18 => {
            s.cancel_selection();
            0
        }
        19 => {
            s.delete_surrounding(ai, xi, y != 0);
            0
        }
        20 => bit(s.code.inline_completion),
        21 => {
            s.code.inline_completion = a != 0;
            0
        }
        // the selection
        30 => range(s.selection.latest()),
        31 => range(s.selection.current),
        32 => bit(s.selection.settled()),
        33 => s.selection.changes() as jlong,
        34 => {
            s.selection.reset_to(ai, xi);
            0
        }
        35 => {
            s.selection.start_input(a != 0, xi, yi);
            0
        }
        // the commits
        40 => {
            s.commits.moved();
            // a terminal tells of no cursor: what was put in last may not be before it any more
            b.posted.forget();
            0
        }
        41 => {
            s.commits.forget();
            0
        }
        42 => bit(s.commits.on()),
        43 => {
            s.commits.set_on(a != 0);
            0
        }
        // the pairs
        50 => bit(s.pairs.quote_open()),
        51 => {
            s.backspace_pair();
            0
        }
        52 => {
            s.pairs.forget();
            0
        }
        // the kept commits: a's the time, x started
        60 => b.kept.wake_at(),
        61 => {
            b.kept.tick(a, s, x != 0);
            0
        }
        62 => {
            b.kept.write(s, x != 0);
            0
        }
        63 => {
            b.kept.write_before_commit(s, x != 0);
            0
        }
        64 => {
            b.kept.cancel();
            0
        }
        65 => {
            b.kept.changed(s);
            0
        }
        // the arrows
        70 => {
            b.arrows.forget();
            0
        }
        71 => {
            b.arrows.cursor_reported(&s.selection, ai, xi);
            0
        }
        72 => {
            b.posted.forget();
            0
        }
        // those waiting for the selection: a key, or -1
        80 => b.settle.wake_at(),
        81 => b.settle.add(a, x, s.selection.settled(), yi).map_or(-1, jlong::from),
        82 => {
            b.settle.drop_all();
            0
        }
        83 => b.settle.take(a as u64).map_or(-1, jlong::from),
        84 => b.settle.due(a).map_or(-1, jlong::from),
        // the code's place: none typed, the input finished
        90 => {
            b.route.place(s, false, None);
            0
        }
        91 => {
            b.route.finish_input();
            0
        }
        // what may be done with the field's text
        100 => {
            b.policy.finish();
            0
        }
        101 => b.policy.reads().map_or(0, |reads| 1 + bit(reads)),
        102 => bit(b.policy.pairs(a != 0, x != 0, y != 0)),
        // what was written in it: a code points deleted, Backspace on the selection a to x, a cut
        103 => {
            b.policy.written.deleted(a.max(0) as usize);
            0
        }
        104 => {
            b.policy.written.backspace(ai, xi);
            0
        }
        105 => {
            b.policy.written.cut();
            0
        }
        _ => panic!("no op {op}"),
    }
}

/// # Safety
/// As [door].
unsafe extern "system" fn call(
    env: *mut JNIEnv,
    _: jclass,
    handle: jlong,
    port: jobject,
    code: jint,
    a: jlong,
    x: jlong,
    y: jlong,
) -> jlong {
    // SAFETY: as door's
    unsafe { door(env, handle, port, 0, |b| op(b, code, a, x, y)) }
}

/// [code]: 0 commitText(text, a) answering what went in, 1 replaceAround(a, x, text, y), 2 pairs' committed(text, a, x),
/// 3 beforeCode(text), 4 afterCode(text), 5 the kept line (no text), 6 type paired (non-null for true),
/// 7 the text a posted commit put in.
///
/// # Safety
/// As [door]; [text] a live String or null.
unsafe extern "system" fn text(
    env: *mut JNIEnv,
    _: jclass,
    handle: jlong,
    port: jobject,
    code: jint,
    text: jstring,
    a: jint,
    x: jint,
    y: jint,
) -> jstring {
    // SAFETY: the calling thread's env, a live String or null
    let (given, null) = (unsafe { units(env, text) }, text.is_null());
    let given = (!null).then_some(given);
    // SAFETY: as door's
    let answer = unsafe {
        door(env, handle, port, None, |b| {
            let s = &mut b.session;
            let t = given.as_deref().unwrap_or_default();
            match code {
                0 => Some(s.commit_text(t, a)),
                1 => {
                    s.replace_around(a, x, t, y);
                    None
                }
                2 => {
                    s.pairs.committed(t, a, x);
                    None
                }
                3 => s.before_code(given.clone()),
                4 => s.after_code(given.clone()),
                5 => b.kept.shown(),
                6 => s.type_paired(t).then(Vec::new),
                7 => {
                    b.posted.landed(PostedCommit::new(None, &[], t), &s.selection);
                    None
                }
                _ => panic!("no text op {code}"),
            }
        })
    };
    // SAFETY: the calling thread's env
    unsafe { string(env, answer.as_deref()) }
}

/// [flags]: FormattedText's; [code] 0 writeCode, 1 updateComposingText, 2 the same provisional, 3 the code placed over
/// the keyboard, 4 in the field where it takes it.
///
/// # Safety
/// As [door]; [strings] a live String[], [flags] an int[] as long.
unsafe extern "system" fn composed(
    env: *mut JNIEnv,
    _: jclass,
    handle: jlong,
    port: jobject,
    code: jint,
    strings: jobjectArray,
    flags: jintArray,
    cursor: jint,
) -> jboolean {
    // SAFETY: the calling thread's env; the arrays Kotlin's FormattedText holds
    let text = unsafe {
        let f = &**env;
        let n = (f.v1_6.GetArrayLength)(env, strings);
        let mut texts = Vec::with_capacity(n as usize);
        for i in 0..n {
            let s = (f.v1_6.GetObjectArrayElement)(env, strings, i);
            texts.push(units(env, s));
            (f.v1_6.DeleteLocalRef)(env, s);
        }
        let mut fl = vec![0; (f.v1_6.GetArrayLength)(env, flags) as usize];
        (f.v1_6.GetIntArrayRegion)(env, flags, 0, fl.len() as jsize, fl.as_mut_ptr());
        FormattedText { strings: texts, flags: fl, cursor }
    };
    // SAFETY: as door's
    unsafe {
        door(env, handle, port, false, |b| match code {
            0 => b.session.write_code(text),
            1 | 2 => {
                b.session.update_composing_text(text, code == 2);
                true
            }
            3 | 4 => {
                b.route.place(&mut b.session, code == 4, Some(text));
                true
            }
            _ => panic!("no composed op {code}"),
        })
    }
}

/// [CursorUpdate] as [tag, position]: 0 None, 1 ResetIfNotEmpty, 2 MovePreeditCursor, 3 FocusOutIn. Kotlin counts the
/// reports itself, for other threads to read during the call.
///
/// # Safety
/// As [door].
unsafe extern "system" fn cursor_update(
    env: *mut JNIEnv,
    _: jclass,
    handle: jlong,
    port: jobject,
    start: jint,
    end: jint,
    composing_start: jint,
    composing_end: jint,
) -> jintArray {
    // SAFETY: as door's
    let update = unsafe {
        door(env, handle, port, [0; 2], |b| {
            match b.session.on_cursor_update(start, end, composing_start, composing_end) {
                CursorUpdate::None => [0, 0],
                CursorUpdate::ResetIfNotEmpty => [1, 0],
                CursorUpdate::MovePreeditCursor { code_point_position, .. } => [2, code_point_position],
                CursorUpdate::FocusOutIn => [3, 0],
            }
        })
    };
    // SAFETY: the calling thread's env
    unsafe { ints(env, &update) }
}

/// Kotlin's EditorTraits as RustEditing.traits lays them out: the flags from the lowest bit, then the number's kind
/// (-1 none), the custom action and the IME action (Int.MIN_VALUE none).
///
/// None where [a] is too short, the exception thrown on.
///
/// # Safety
/// [env] the calling thread's, [a] an int[4].
unsafe fn traits(env: *mut JNIEnv, a: jintArray) -> Option<EditorTraits> {
    let mut t = [0; 4];
    // SAFETY: as above
    let short = unsafe {
        ((**env).v1_6.GetIntArrayRegion)(env, a, 0, 4, t.as_mut_ptr());
        thrown(env)
    };
    if short {
        return None;
    }
    let on = |i: u32| t[0] & (1 << i) != 0;
    let some = |v: i32| (v != i32::MIN).then_some(v);
    Some(EditorTraits {
        is_raw_key_input: on(0),
        is_uri: on(1),
        is_email: on(2),
        is_password: on(3),
        is_number: on(4),
        is_search: on(5),
        is_sensitive: on(6),
        accepts_delete_surrounding: on(7),
        no_enter_action: on(8),
        sends: on(9),
        is_multi_line: on(10),
        shows_lines: on(11),
        is_short_message: on(12),
        is_plain_text: on(13),
        no_suggestions: on(14),
        takes_content: on(15),
        number: match t[1] {
            0 => Some(NumberKind::Number),
            1 => Some(NumberKind::Phone),
            2 => Some(NumberKind::DateTime),
            _ => None,
        },
        custom_action_id: some(t[2]),
        ime_action: some(t[3]),
    })
}

/// # Safety
/// As [door]; [t] as [traits].
unsafe extern "system" fn backspace(
    env: *mut JNIEnv,
    _: jclass,
    handle: jlong,
    port: jobject,
    t: jintArray,
) -> jboolean {
    // SAFETY: as above
    let Some(t) = (unsafe { traits(env, t) }) else { return JNI_FALSE };
    // SAFETY: as door's
    unsafe { door(env, handle, port, false, |b| b.session.backspace(&t)) }
}

/// The code's place told of a field started: [code] 0 the input, 1 the input restarting, 2 its view.
///
/// # Safety
/// As [door]; [t] as [traits].
unsafe extern "system" fn code_starts(
    env: *mut JNIEnv,
    _: jclass,
    handle: jlong,
    port: jobject,
    t: jintArray,
    code: jint,
) {
    // SAFETY: as above
    let Some(t) = (unsafe { traits(env, t) }) else { return };
    // SAFETY: as door's
    unsafe {
        door(env, handle, port, (), |b| match code {
            0 | 1 => b.route.start_input(&t, code == 1),
            2 => b.route.start_input_view(&t),
            _ => panic!("no code start {code}"),
        })
    }
}

/// [ReturnAction]: the action's id, or Long.MIN_VALUE to send Enter; of no board.
///
/// # Safety
/// [env] the calling thread's; [t] as [traits].
unsafe extern "system" fn return_action(env: *mut JNIEnv, _: jclass, t: jintArray) -> jlong {
    // SAFETY: as above
    let Some(t) = (unsafe { traits(env, t) }) else { return jlong::MIN };
    match on_return(&t) {
        ReturnAction::SendEnter => jlong::MIN,
        ReturnAction::PerformEditorAction(id) => id as jlong,
    }
}

/// [return_sends] in [package]'s field: the action's id, 1 << 32 (no id) Return as a keyboard's, Long.MIN_VALUE none; of
/// no board.
///
/// # Safety
/// [env] the calling thread's; [t] as [traits], [package] a live String.
unsafe extern "system" fn return_sends_door(env: *mut JNIEnv, _: jclass, t: jintArray, package: jstring) -> jlong {
    // SAFETY: as above
    let Some(t) = (unsafe { traits(env, t) }) else { return jlong::MIN };
    // SAFETY: as above
    let package = String::from_utf16_lossy(&unsafe { units(env, package) });
    match return_sends(&t, &package) {
        None => jlong::MIN,
        Some(ReturnSend::Key) => 1 << 32,
        Some(ReturnSend::Action(id)) => id as jlong,
    }
}

/// [newline_commits]; false of no board.
///
/// # Safety
/// [env] the calling thread's; [t] as [traits].
unsafe extern "system" fn newline_commits_door(env: *mut JNIEnv, _: jclass, t: jintArray) -> jboolean {
    // SAFETY: as above
    let Some(t) = (unsafe { traits(env, t) }) else { return JNI_FALSE };
    newline_commits(&t)
}

/// [code]: 0 the field [text] names focused ([a] 1 a password, 2 sensitive), answering 1 for another one, 2 a password,
/// 4 sensitive; 1 the input method changed to [text], 1 for the field to be told anew; 2 [text] committed
/// with the cursor after its first [x] units.
///
/// # Safety
/// As [door]; [text] a live String.
unsafe extern "system" fn policy(
    env: *mut JNIEnv,
    _: jclass,
    handle: jlong,
    port: jobject,
    code: jint,
    text: jstring,
    a: jlong,
    x: jint,
) -> jint {
    // SAFETY: the calling thread's env, a live String
    let text = unsafe { units(env, text) };
    // SAFETY: as door's
    unsafe {
        door(env, handle, port, 0, |b| {
            let p = &mut b.policy;
            match code {
                0 => {
                    let another = p.focus_another(&String::from_utf16_lossy(&text), a & 1 != 0, a & 2 != 0);
                    another as jint | (p.password() as jint) << 1 | (p.sensitive() as jint) << 2
                }
                1 => p.input_method_changed(&String::from_utf16_lossy(&text)) as jint,
                2 => {
                    p.written.committed(&text, x);
                    0
                }
                _ => panic!("no policy op {code}"),
            }
        })
    }
}

/// The engine's context from what was read around the cursor, null with no field focused; [out] given 1 where the
/// field was cleared of what was written in it, 2 where the field was read.
///
/// # Safety
/// As [door]; [before] and [after] live Strings or null, [out] an int[1].
unsafe extern "system" fn told(
    env: *mut JNIEnv,
    _: jclass,
    handle: jlong,
    port: jobject,
    before: jstring,
    after: jstring,
    out: jintArray,
) -> jstring {
    // SAFETY: the calling thread's env, live Strings or null
    let read = |s: jstring| (!s.is_null()).then(|| unsafe { units(env, s) });
    let (before, after) = (read(before), read(after));
    // SAFETY: as door's
    let told = unsafe { door(env, handle, port, None, |b| b.policy.told(|| before, || after, false, false)) };
    let Some(told) = told else { return std::ptr::null_mut() };
    let flags = told.cleared as jint | (told.said as jint) << 1;
    // SAFETY: the calling thread's env, an int[1]
    unsafe {
        if thrown(env) {
            return std::ptr::null_mut();
        }
        ((**env).v1_6.SetIntArrayRegion)(env, out, 0, 1, &flags);
        string(env, Some(&told.before))
    }
}

/// [ArrowAction]: the position to move to, or Long.MIN_VALUE to send the key; the text read through the port.
///
/// # Safety
/// As [door]; [t] as [traits].
unsafe extern "system" fn arrow(
    env: *mut JNIEnv,
    _: jclass,
    handle: jlong,
    port: jobject,
    t: jintArray,
    right: jboolean,
) -> jlong {
    // SAFETY: as above
    let Some(t) = (unsafe { traits(env, t) }) else { return jlong::MIN };
    let direction = if right { Direction::Right } else { Direction::Left };
    // SAFETY: as door's
    unsafe {
        door(env, handle, port, jlong::MIN, |b| {
            let s = &mut b.session;
            let editor = RefCell::new(&mut s.editor);
            let action = b.arrows.on_arrow(
                &s.selection,
                &t,
                direction,
                |n| editor.borrow_mut().text_before_cursor(n),
                |n| editor.borrow_mut().text_after_cursor(n),
            );
            match action {
                ArrowAction::SendKey => jlong::MIN,
                ArrowAction::MoveCursor(p) => p as jlong,
            }
        })
    }
}

/// What a posted commit deletes first of [replacing] before the cursor: 0 none, else the count doubled, odd in code
/// points.
///
/// # Safety
/// As [door]; [replacing] a live String.
unsafe extern "system" fn take_back(
    env: *mut JNIEnv,
    _: jclass,
    handle: jlong,
    port: jobject,
    replacing: jstring,
    sensitive: jboolean,
    terminal: jboolean,
) -> jint {
    // SAFETY: the calling thread's env, a live String
    let replacing = String::from_utf16_lossy(&unsafe { units(env, replacing) });
    // SAFETY: as door's
    unsafe {
        door(env, handle, port, 0, |b| {
            let s = &mut b.session;
            let asked: Vec<u16> = s.before_cursor(&replacing).encode_utf16().collect();
            let asked = PostedCommit::new(None, &asked, &[]);
            let (composing, editor) = (!s.composing.is_empty(), &mut s.editor);
            let back = b
                .posted
                .take_back(&asked, sensitive, terminal, composing, &s.selection, |n| editor.text_before_cursor(n));
            if back.as_ref().is_some_and(|d| d.count == 1) {
                // an opening mark of a run on one nine key goes with its closer
                s.backspace_pair();
            }
            back.map_or(0, |d| d.count * 2 + d.in_code_points as jint)
        })
    }
}

/// The ids (op 83's) of those waiting as the selection settles, or null for none.
///
/// # Safety
/// As [door].
unsafe extern "system" fn woken(env: *mut JNIEnv, _: jclass, handle: jlong, port: jobject) -> jintArray {
    // SAFETY: as door's
    let ids = unsafe { door(env, handle, port, Vec::new(), |b| b.settle.woken(b.session.selection.settled())) };
    let ids: Vec<i32> = ids.into_iter().map(|id| id as i32).collect();
    // SAFETY: the calling thread's env
    if ids.is_empty() { std::ptr::null_mut() } else { unsafe { ints(env, &ids) } }
}

pub(crate) fn methods() -> Vec<jni_sys::JNINativeMethod> {
    use crate::jni_door::method;
    use std::ffi::c_void;
    vec![
        method(b"make\0", b"(Lorg/fcitx/fcitx5/android/engine/rs/RustEditing$Port;)J\0", make as *mut c_void),
        method(b"release\0", b"(J)V\0", release as *mut c_void),
        method(b"events\0", b"(J)[I\0", events as *mut c_void),
        method(b"call\0", b"(JLorg/fcitx/fcitx5/android/engine/rs/RustEditing$Port;IJJJ)J\0", call as *mut c_void),
        method(
            b"text\0",
            b"(JLorg/fcitx/fcitx5/android/engine/rs/RustEditing$Port;ILjava/lang/String;III)Ljava/lang/String;\0",
            text as *mut c_void,
        ),
        method(
            b"composed\0",
            b"(JLorg/fcitx/fcitx5/android/engine/rs/RustEditing$Port;I[Ljava/lang/String;[II)Z\0",
            composed as *mut c_void,
        ),
        method(
            b"cursorUpdate\0",
            b"(JLorg/fcitx/fcitx5/android/engine/rs/RustEditing$Port;IIII)[I\0",
            cursor_update as *mut c_void,
        ),
        method(
            b"takeBack\0",
            b"(JLorg/fcitx/fcitx5/android/engine/rs/RustEditing$Port;Ljava/lang/String;ZZ)I\0",
            take_back as *mut c_void,
        ),
        method(b"woken\0", b"(JLorg/fcitx/fcitx5/android/engine/rs/RustEditing$Port;)[I\0", woken as *mut c_void),
        method(
            b"backspace\0",
            b"(JLorg/fcitx/fcitx5/android/engine/rs/RustEditing$Port;[I)Z\0",
            backspace as *mut c_void,
        ),
        method(b"arrow\0", b"(JLorg/fcitx/fcitx5/android/engine/rs/RustEditing$Port;[IZ)J\0", arrow as *mut c_void),
        method(
            b"codeStarts\0",
            b"(JLorg/fcitx/fcitx5/android/engine/rs/RustEditing$Port;[II)V\0",
            code_starts as *mut c_void,
        ),
        method(b"returnAction\0", b"([I)J\0", return_action as *mut c_void),
        method(b"newlineCommits\0", b"([I)Z\0", newline_commits_door as *mut c_void),
        method(b"returnSends\0", b"([ILjava/lang/String;)J\0", return_sends_door as *mut c_void),
        method(
            b"policy\0",
            b"(JLorg/fcitx/fcitx5/android/engine/rs/RustEditing$Port;ILjava/lang/String;JI)I\0",
            policy as *mut c_void,
        ),
        method(
            b"told\0",
            b"(JLorg/fcitx/fcitx5/android/engine/rs/RustEditing$Port;Ljava/lang/String;Ljava/lang/String;[I)Ljava/lang/String;\0",
            told as *mut c_void,
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    thread_local! {
        static THROWN: Cell<bool> = const { Cell::new(false) };
        static LOOKED_UP: Cell<u32> = const { Cell::new(0) };
    }

    unsafe extern "system" fn check(_: *mut JNIEnv) -> jboolean {
        THROWN.get()
    }

    unsafe extern "system" fn class_of(_: *mut JNIEnv, o: jobject) -> jclass {
        o
    }

    unsafe extern "system" fn no_method(
        _: *mut JNIEnv,
        _: jclass,
        _: *const std::ffi::c_char,
        _: *const std::ffi::c_char,
    ) -> jmethodID {
        LOOKED_UP.set(LOOKED_UP.get() + 1);
        THROWN.set(true);
        std::ptr::null_mut()
    }

    extern "system" fn no_other() {
        panic!("a JNI call with an exception pending");
    }

    // an env of these functions alone: any other called aborts here, as CheckJNI does with an exception pending
    fn with_env(f: impl FnOnce(*mut JNIEnv)) {
        const SLOTS: usize = size_of::<jni_sys::JNINativeInterface_>() / size_of::<usize>();
        // SAFETY: the table is pointers throughout
        let mut table: jni_sys::JNINativeInterface_ =
            unsafe { std::mem::transmute([no_other as extern "system" fn(); SLOTS]) };
        table.v1_6.ExceptionCheck = check;
        table.v1_6.GetObjectClass = class_of;
        table.v1_6.GetMethodID = no_method;
        let mut env: JNIEnv = &table;
        f(&mut env);
    }

    #[test]
    fn nothing_is_made_to_answer_once_kotlin_threw() {
        THROWN.set(true);
        with_env(|env| unsafe {
            assert!(string(env, Some(&[0x4f60])).is_null());
            assert!(ints(env, &[1, 2]).is_null());
        });
    }

    #[test]
    fn a_port_method_missing_ends_the_look_up() {
        THROWN.set(false);
        LOOKED_UP.set(0);
        with_env(|env| assert_eq!(unsafe { make(env, std::ptr::null_mut(), std::ptr::null_mut()) }, 0));
        assert_eq!(LOOKED_UP.get(), 1);
    }
}
