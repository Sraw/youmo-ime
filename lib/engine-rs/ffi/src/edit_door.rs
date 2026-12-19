//! What swipes and shortcuts do to the field (the board crate's `SwipeSelection`, `BackspaceSwipe`, `ClearedText` and
//! `shortcut_commands`) for Android, through plain JNI on Kotlin's `RustSwipeSelection`, `RustBackspaceSwipe`,
//! `RustClearedText` and `RustShortcutCommands`. Main thread only. A field read crosses as one String ([packed]). The
//! clears are borrowed only between the commands' callbacks, whose edits tell them ([cleared]).

use jni_sys::{JNIEnv, jclass, jint, jlong, jmethodID, jobject, jstring, jvalue};
use std::cell::RefCell;
use std::ffi::c_void;
use std::sync::OnceLock;
use youmo_board::backspace_swipe::{BackspaceSwipe, Release};
use youmo_board::cleared_text::{self, ClearedText, FieldId};
use youmo_board::context::Context;
use youmo_board::cursor::CursorRange;
use youmo_board::edit_plan::{Cleared, Menu};
use youmo_board::editor::Editor;
use youmo_board::shortcut::{KeyCommand, KeyShortcut};
use youmo_board::shortcut_commands::{self as commands, Dropped, Port, Said};
use youmo_board::swipe_selection::SwipeSelection;
use youmo_engine::phrase::Now;

use crate::board_door::{string, units};
use crate::board_touch_door::{boxed, release};
use crate::jni_door::method;
use crate::swipe_door::{int, now_of};
use crate::touch_door::{bind, guarded, ids, thrown};

const NONE: jlong = jlong::MIN;

fn range(r: Option<CursorRange>) -> jlong {
    r.map_or(NONE, |r| (r.start as jlong) << 32 | r.end as u32 as jlong)
}

fn ranged(r: jlong) -> Option<CursorRange> {
    (r != NONE).then(|| CursorRange::new((r >> 32) as i32, r as i32))
}

/// Kotlin's `packed`: the lengths before and selected and the cursor's place (-1 unknown), two units each, then the text
/// before, selected and after.
fn packed(text: &[u16]) -> Option<(Context, Option<i32>)> {
    let (head, text) = text.split_at_checked(6)?;
    let n = |i: usize| (head[i] as i32) << 16 | head[i + 1] as i32;
    let (before, text) = text.split_at_checked(n(0) as usize)?;
    let (selected, after) = text.split_at_checked(n(2) as usize)?;
    let field = Context { before: before.into(), selected: selected.into(), after: after.into() };
    Some((field, Some(n(4)).filter(|at| *at >= 0)))
}

/// # Safety
/// [env] is the calling thread's, [read] a live String or null.
unsafe fn read_in(env: *mut JNIEnv, read: jstring) -> (Option<Context>, Option<i32>) {
    // SAFETY: as above
    let (field, at) = packed(&unsafe { units(env, read) }).unzip();
    (field, at.flatten())
}

unsafe extern "system" fn selection_make(_: *mut JNIEnv, _: jclass) -> jlong {
    crate::error::hook_panics();
    boxed(SwipeSelection::default())
}

/// [op]: RustSwipeSelection's codes. A range answered or given is its start and end, 32 bits each, [NONE] for none.
///
/// # Safety
/// [handle] [selection_make]'s, which Kotlin releases once its object is no more; main thread only; [read] a live String
/// or null.
unsafe extern "system" fn selection(
    env: *mut JNIEnv,
    _: jobject,
    handle: jlong,
    op: jint,
    a: jlong,
    b: jlong,
    read: jstring,
) -> jlong {
    // SAFETY: as above; nothing calls back, so this is the one reference
    let s = unsafe { &mut *(handle as usize as *mut SwipeSelection) };
    let run = || {
        match op {
            0 if a != 0 => s.reached_back() as jlong,
            0 => s.reached() as jlong,
            1 => range(s.end(ranged(a), b != 0)),
            2 => range(s.cancel(ranged(a), b != 0)),
            3 => {
                // SAFETY: as above
                let (field, at) = unsafe { read_in(env, read) };
                range(ranged(a).and_then(|now| s.begin(b as i32, now, field.as_ref(), at)))
            }
            4 => range(s.move_by((b >> 1) as i32, ranged(a), b & 1 != 0)),
            5 => range(s.untaken()),
            6 => range(Some(CursorRange::new(s.anchor_at(), s.head_at()))),
            7 => s.lineable(a != 0) as jlong,
            8 => s.lining() as jlong,
            9 => s.awaiting_lines() as jlong,
            11 => ranged(a).is_some_and(|r| s.line_reads(r)) as jlong,
            12 => range(ranged(a).and_then(|r| {
                // SAFETY: as above
                s.line_landed(r, || Some(unsafe { read_in(env, read) }).filter(|r| r.0.is_some()))
            })),
            13 => range(s.lines_unreported()),
            15 => s.lines_wake_at(),
            18 => s.lines_timed_out(a).map_or(NONE, |ended| ended as jlong),
            _ => {
                match op {
                    10 => s.line_sent(),
                    14 => s.lines_forgotten(),
                    16 => s.lines_wait(a, b != 0),
                    17 => s.lines_wait_done(),
                    _ => unreachable!("RustSwipeSelection's op {op}"),
                }
                NONE
            }
        }
    };
    // SAFETY: the calling thread's env
    unsafe { guarded(env, NONE, run) }
}

/// [state]: the swipe's as this answered it last, 0 at its touch's start. [op] 0, a move with [arg] whether anything is
/// composed: whether it extends the selection (bit 2) over the next state; 1, its lift, [arg] its total count: the
/// [Release].
unsafe extern "system" fn backspace(_: *mut JNIEnv, _: jclass, state: jint, op: jint, arg: jint) -> jint {
    let mut swipe = match state {
        0 => BackspaceSwipe::Stopped,
        1 => BackspaceSwipe::Selection,
        _ => BackspaceSwipe::Reset,
    };
    if op == 0 {
        let extends = swipe.on_move(arg != 0);
        return swipe as jint | (extends as jint) << 2;
    }
    match swipe.on_release(arg) {
        Release::DeleteSelection => 0,
        Release::ResetComposition => 1,
        Release::None => 2,
    }
}

/// What was being typed as it was cleared stays with Kotlin: one is kept at most, as remembering it forgets those before.
type Clears = RefCell<ClearedText<()>>;

/// # Safety
/// [handle] [cleared_make]'s, which Kotlin releases once its object is no more; main thread only.
unsafe fn clears<'a>(handle: jlong) -> &'a Clears {
    // SAFETY: as above
    unsafe { &*(handle as usize as *const Clears) }
}

unsafe extern "system" fn cleared_make(_: *mut JNIEnv, _: jclass) -> jlong {
    crate::error::hook_panics();
    boxed(Clears::default())
}

/// [op]: RustClearedText's codes; answers only whether a deletion is to read the field.
///
/// # Safety
/// As [clears]; [read] a live String or null.
unsafe extern "system" fn cleared(
    env: *mut JNIEnv,
    _: jobject,
    handle: jlong,
    op: jint,
    field: jlong,
    selection: jint,
    read: jstring,
) -> jint {
    // SAFETY: as above
    let clears = unsafe { clears(handle) };
    let (field, selection) = (field as FieldId, selection != 0);
    let run = || {
        let mut c = clears.borrow_mut();
        match op {
            0 => c.forget(),
            1 => c.edited(),
            2 => c.moved(),
            3 => return c.deleting_reads(field, selection) as jint,
            _ => {
                // SAFETY: as above
                let (now, at) = unsafe { read_in(env, read) };
                c.deleting(field, selection, |_, _| now.map(|field| cleared_text::Read { field, at }));
            }
        }
        0
    };
    // SAFETY: the calling thread's env
    unsafe { guarded(env, 0, run) }
}

ids! {
    ask: c"ask", c"(I)J";
    text: c"text", c"(II)Ljava/lang/String;";
    act: c"act", c"(IIILjava/lang/String;)V";
}

static IDS: OnceLock<Ids> = OnceLock::new();

const ASK_FIELD: i32 = 0;
const ASK_SELECTION: i32 = 1;
const ASK_CONNECTED: i32 = 2;
const ASK_RAW_KEYS: i32 = 3;
const ASK_SENSITIVE: i32 = 4;
const ASK_COPY_SAID: i32 = 5;
const ASK_TYPING: i32 = 6;
const ASK_NOW: i32 = 7;

const TEXT_BEFORE: i32 = 0;
const TEXT_AFTER: i32 = 1;
const TEXT_SELECTED: i32 = 2;

const ACT_SAY: i32 = 0;
const ACT_COMMIT: i32 = 1;
const ACT_QUIET: i32 = 2;
const ACT_PAST_SESSION: i32 = 3;
const ACT_MENU: i32 = 4;
const ACT_FIELD_EDGE: i32 = 5;
const ACT_RETYPE: i32 = 6;
const ACT_PASS: i32 = 7;
const ACT_BATCH: i32 = 8;
const ACT_SELECT: i32 = 9;
const ACT_COMMIT_TEXT: i32 = 10;
const ACT_DELETE: i32 = 11;

/// The Kotlin commands a call came from, for that call alone.
struct Caller<'a> {
    env: *mut JNIEnv,
    this: jobject,
    ids: &'static Ids,
    cleared: &'a Clears,
}

impl Caller<'_> {
    fn ask(&self, what: i32) -> jlong {
        // SAFETY: the env is the calling thread's; the method is the class's, its signature the arguments'
        unsafe {
            if thrown(self.env) {
                return 0;
            }
            ((**self.env).CallLongMethodA.unwrap())(self.env, self.this, self.ids.ask, [int(what)].as_ptr())
        }
    }

    fn text(&self, what: i32, limit: i32) -> Option<Vec<u16>> {
        // SAFETY: as [ask]; the answer a String or null, its reference let go
        unsafe {
            if thrown(self.env) {
                return None;
            }
            let args = [int(what), int(limit)];
            let s = ((**self.env).CallObjectMethodA.unwrap())(self.env, self.this, self.ids.text, args.as_ptr());
            if s.is_null() || thrown(self.env) {
                return None;
            }
            let text = units(self.env, s);
            ((**self.env).DeleteLocalRef.unwrap())(self.env, s);
            Some(text)
        }
    }

    fn act(&self, what: i32, a: i32, b: i32, text: Option<&[u16]>) {
        // SAFETY: as [ask]
        unsafe {
            let l = string(self.env, text);
            if thrown(self.env) {
                return;
            }
            let args = [int(what), int(a), int(b), jvalue { l }];
            ((**self.env).CallVoidMethodA.unwrap())(self.env, self.this, self.ids.act, args.as_ptr());
            if !l.is_null() {
                ((**self.env).DeleteLocalRef.unwrap())(self.env, l);
            }
        }
    }
}

// the calls a shortcut's steps make of it; the rest are the session's
impl Editor for Caller<'_> {
    fn is_available(&self) -> bool {
        self.ask(ASK_CONNECTED) != 0
    }

    fn commit_text(&mut self, text: &[u16], _: i32) -> bool {
        self.act(ACT_COMMIT_TEXT, 0, 0, Some(text));
        true
    }

    fn set_composing_text(&mut self, _: &[u16], _: i32) {}

    fn set_selection(&mut self, start: i32, end: i32) {
        self.act(ACT_SELECT, start, end, None);
    }

    fn finish_composing_text(&mut self) {}

    fn set_composing_region(&mut self, _: i32, _: i32) {}

    fn text_before_cursor(&mut self, length: i32) -> Option<Vec<u16>> {
        self.text(TEXT_BEFORE, length)
    }

    fn text_after_cursor(&mut self, length: i32) -> Option<Vec<u16>> {
        self.text(TEXT_AFTER, length)
    }

    fn delete_surrounding_text(&mut self, before: i32, after: i32, _: bool) {
        self.act(ACT_DELETE, before, after, None);
    }

    fn begin_batch(&mut self) {
        self.act(ACT_BATCH, 1, 0, None);
    }

    fn end_batch(&mut self) {
        self.act(ACT_BATCH, 0, 0, None);
    }
}

impl Port<()> for Caller<'_> {
    fn now(&self) -> Now {
        now_of(self.ask(ASK_NOW))
    }

    fn field(&self) -> Option<FieldId> {
        Some(self.ask(ASK_FIELD) as FieldId).filter(|f| *f != 0)
    }

    fn selection(&self) -> CursorRange {
        ranged(self.ask(ASK_SELECTION)).unwrap_or_default()
    }

    fn remember(&mut self, field: FieldId, cleared: Option<Cleared<()>>) {
        self.cleared.borrow_mut().remember(field, cleared);
    }

    fn take(&mut self, field: FieldId, now: &Context, typing: bool) -> Option<Cleared<()>> {
        self.cleared.borrow_mut().take(field, now, typing)
    }

    fn editor(&mut self) -> &mut dyn Editor {
        self
    }

    fn connected(&self) -> bool {
        self.is_available()
    }

    fn text_before(&mut self, limit: i32) -> Option<Vec<u16>> {
        self.text(TEXT_BEFORE, limit)
    }

    fn text_after(&mut self, limit: i32) -> Option<Vec<u16>> {
        self.text(TEXT_AFTER, limit)
    }

    fn selected_text(&mut self) -> Option<Vec<u16>> {
        self.text(TEXT_SELECTED, 0)
    }

    fn raw_keys(&self) -> bool {
        self.ask(ASK_RAW_KEYS) != 0
    }

    fn sensitive(&self) -> bool {
        self.ask(ASK_SENSITIVE) != 0
    }

    fn copy_said(&self) -> bool {
        self.ask(ASK_COPY_SAID) != 0
    }

    fn typing(&self) -> bool {
        self.ask(ASK_TYPING) != 0
    }

    fn say(&mut self, said: Said, undo: bool) {
        self.act(ACT_SAY, said as i32, undo as i32, None);
    }

    fn commit(&mut self, text: &str) {
        self.act(ACT_COMMIT, 0, 0, Some(&text.encode_utf16().collect::<Vec<_>>()));
    }

    fn quietly(&mut self, quiet: bool) {
        self.act(ACT_QUIET, quiet as i32, 0, None);
    }

    fn changed_past_session(&mut self) {
        self.act(ACT_PAST_SESSION, 0, 0, None);
    }

    fn menu(&mut self, action: Menu) {
        self.act(ACT_MENU, action as i32, 0, None);
    }

    fn field_edge(&mut self, start: bool, shift: bool) {
        self.act(ACT_FIELD_EDGE, start as i32, shift as i32, None);
    }

    fn retype(&mut self, (): ()) {
        self.act(ACT_RETYPE, 0, 0, None);
    }

    fn pass(&mut self, command: KeyCommand) {
        self.act(ACT_PASS, 0, 0, Some(&command.key().encode_utf16().collect::<Vec<_>>()));
    }
}

/// [op] 0 runs [arg], a shortcut as [crate::swipe_door] gives one (none run for a command there is not); 1 clears with
/// nothing being typed, 2 with it kept to type again, 3 with it lost; 4 restores.
///
/// # Safety
/// As [clears]; [arg] a live String or null.
unsafe extern "system" fn run(env: *mut JNIEnv, this: jobject, handle: jlong, op: jint, arg: jstring) {
    let Some(ids) = IDS.get() else { return };
    // SAFETY: as above
    let (cleared, arg) = unsafe { (clears(handle), String::from_utf16_lossy(&units(env, arg))) };
    let mut port = Caller { env, this, ids, cleared };
    let run = || {
        let dropped = match op {
            0 => return commands::run(&mut port, &shortcut(&arg)),
            1 => Dropped::Nothing,
            2 => Dropped::Typed(()),
            3 => Dropped::Lost,
            _ => return commands::restore(&mut port),
        };
        let field = port.field();
        commands::clear(&mut port, dropped, field);
    };
    // SAFETY: the calling thread's env
    unsafe { guarded(env, (), run) }
}

fn shortcut(text: &str) -> KeyShortcut {
    let text_of = |text: &str, variables| KeyShortcut::Text { text: text.into(), variables };
    match text.split_at_checked(1) {
        Some(("c", key)) => KeyCommand::of_key(key).map_or(KeyShortcut::None, KeyShortcut::Command),
        Some(("t", text)) => text_of(text, false),
        Some(("v", text)) => text_of(text, true),
        _ => KeyShortcut::None,
    }
}

/// # Safety
/// As [crate::touch_door::register].
pub(crate) unsafe fn register(env: *mut JNIEnv) -> bool {
    let selection = [
        method(b"make\0", b"()J\0", selection_make as *mut c_void),
        method(b"release\0", b"(J)V\0", release::<SwipeSelection> as *mut c_void),
        method(b"call\0", b"(JIJJLjava/lang/String;)J\0", selection as *mut c_void),
    ];
    let backspace = [method(b"call\0", b"(III)I\0", backspace as *mut c_void)];
    let cleared = [
        method(b"make\0", b"()J\0", cleared_make as *mut c_void),
        method(b"release\0", b"(J)V\0", release::<Clears> as *mut c_void),
        method(b"call\0", b"(JIJILjava/lang/String;)I\0", cleared as *mut c_void),
    ];
    let commands = [method(b"run\0", b"(JILjava/lang/String;)V\0", run as *mut c_void)];
    // SAFETY: as above
    unsafe {
        if bind(env, c"org/fcitx/fcitx5/android/engine/rs/RustSwipeSelection", &selection).is_none()
            || bind(env, c"org/fcitx/fcitx5/android/engine/rs/RustBackspaceSwipe", &backspace).is_none()
            || bind(env, c"org/fcitx/fcitx5/android/engine/rs/RustClearedText", &cleared).is_none()
        {
            return false;
        }
        let commands = bind(env, c"org/fcitx/fcitx5/android/engine/rs/RustShortcutCommands", &commands);
        let Some(ids) = commands.and_then(|class| Ids::of(env, class)) else { return false };
        let _ = IDS.set(ids);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_range_and_a_read_come_back_as_they_went() {
        for r in [None, Some(CursorRange::new(0, 0)), Some(CursorRange::new(-1, -1)), Some(CursorRange::new(7, 70_000))]
        {
            assert_eq!(ranged(range(r)), r);
        }
        let head = |n: i32| [(n >> 16) as u16, n as u16];
        let text: Vec<u16> = "ab中c".encode_utf16().collect();
        let read = |at| packed(&[&head(2)[..], &head(1), &head(at), &text].concat()).unwrap();
        let (field, at) = read(70_000);
        assert_eq!(
            (field.before.len(), field.selected, field.after, at),
            (2, vec!['中' as u16], vec![99], Some(70_000))
        );
        assert_eq!(read(-1).1, None);
        assert_eq!(packed(&[]), None);
    }
}
