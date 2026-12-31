//! The functions of `../../src/door.h`, for fcitx5; IBus's program (`../../../ibus`) has what is behind them.

pub mod door;
pub mod doors;
mod keys;
pub mod programs;
pub mod starts;

use doors::{Doors, ports};
use std::ffi::{CStr, CString, c_char};
use std::ptr::null;
use youmo_desk_socket::dial::Dialler;
use youmo_desk_socket::stream::Socket;
use youmo_desk_socket::system::now_ms;
use youmo_wire::message::{Field, MenuLine, Shown, TELLS_MS};

#[repr(C)]
pub struct CKey {
    sym: i32,
    states: i32,
    code: u32,
    time_ms: u32,
    up: bool,
    repeat: bool,
}

#[repr(C)]
pub struct CField {
    secret: bool,
    private: bool,
    address: bool,
    terminal: bool,
    program: *const c_char,
}

#[repr(C)]
pub struct CCandidate {
    label: *const c_char,
    text: *const c_char,
    comment: *const c_char,
}

#[repr(C)]
pub struct CShown {
    taken: bool,
    commit: *const c_char,
    cursor_back: u32,
    preedit: *const c_char,
    preedit_cursor: u32,
    aux: *const c_char,
    page: u32,
    candidates: *const CCandidate,
    candidate_count: usize,
    highlighted: i32,
    has_previous: bool,
    has_next: bool,
    vertical: bool,
    turned: bool,
    // a notice and nothing else
    tells: bool,
}

/// A line of the tray's menu, picked by `id`, or of a candidate's, by `row`.
#[repr(C)]
pub struct CLine {
    id: *const c_char,
    row: u32,
    label: *const c_char,
    // as one of several, on or not; else only where it is on
    checkable: bool,
    checked: bool,
}

type Start = extern "C" fn() -> bool;

pub struct YoumoDoor {
    doors: Doors<Dialler<Socket>>,
    // what the last answer points into
    texts: Vec<CString>,
    candidates: Vec<CCandidate>,
    shown: Option<CShown>,
    lines: Vec<CLine>,
    // of the last answer
    tip: String,
}

impl YoumoDoor {
    fn text(&mut self, text: &str) -> *const c_char {
        let bytes: Vec<u8> = text.bytes().filter(|b| *b != 0).collect();
        self.texts.push(CString::new(bytes).unwrap_or_default());
        self.texts.last().map_or(null(), |t| t.as_ptr())
    }

    fn show(&mut self, shown: Option<Shown>) -> *const CShown {
        let Some(s) = shown else { return null() };
        self.texts.clear();
        self.candidates.clear();
        // a notice stays over several keys
        let turned = !s.tip.is_empty() && s.tip != self.tip;
        self.tip.clone_from(&s.tip);
        for c in &s.candidates {
            let candidate = CCandidate {
                label: self.text(&c.label),
                text: self.text(&c.text),
                comment: self.text(&door::beside(c)),
            };
            self.candidates.push(candidate);
        }
        let shown = CShown {
            taken: s.taken,
            commit: self.text(&s.commit),
            cursor_back: s.cursor_back,
            preedit: self.text(&s.preedit),
            preedit_cursor: s.preedit_cursor,
            aux: self.text(&door::above(&s)),
            page: s.page,
            candidates: self.candidates.as_ptr(),
            candidate_count: self.candidates.len(),
            highlighted: s.highlighted.and_then(|h| i32::try_from(h).ok()).unwrap_or(-1),
            has_previous: s.has_previous,
            has_next: s.has_next,
            vertical: s.vertical,
            turned,
            tells: door::tells(&s),
        };
        self.shown.insert(shown)
    }

    fn lines<T>(&mut self, lines: &[T], line: impl Fn(&mut YoumoDoor, &T) -> CLine, count: &mut usize) -> *const CLine {
        self.texts.clear();
        self.lines = lines.iter().map(|l| line(self, l)).collect();
        *count = self.lines.len();
        self.lines.as_ptr()
    }
}

/// `start` is called on another thread, for as long as the process lives.
#[unsafe(no_mangle)]
pub extern "C" fn youmo_open(start: Start) -> *mut YoumoDoor {
    // this library has a std of its own: no other Rust in fcitx5 is touched. A test is to say why it failed.
    if !cfg!(test) {
        youmo_linux_common::panics_say_where();
    }
    Box::into_raw(Box::new(YoumoDoor {
        doors: Doors::new(move |starts| ports(move || start(), starts)),
        texts: Vec::new(),
        candidates: Vec::new(),
        shown: None,
        lines: Vec::new(),
        tip: String::new(),
    }))
}

/// # Safety
/// `door` is [youmo_open]'s, here and below, and not closed before; the other pointers are good for the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn youmo_close(door: *mut YoumoDoor) {
    // SAFETY: as said.
    drop(unsafe { Box::from_raw(door) });
}

/// # Safety
/// [youmo_close]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn youmo_key(door: *mut YoumoDoor, context: u32, key: *const CKey) -> *const CShown {
    // SAFETY: as said.
    let (door, k) = unsafe { (&mut *door, &*key) };
    let key = door::key(k.sym, k.states, k.code, k.time_ms, now_ms(), k.up, k.repeat);
    let shown = door.doors.with(None, |d| d.key(context, key));
    door.show(shown)
}

/// # Safety
/// [youmo_close]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn youmo_pick(door: *mut YoumoDoor, context: u32, page: u32, index: u32) -> *const CShown {
    // SAFETY: as said.
    let door = unsafe { &mut *door };
    let shown = door.doors.with(None, |d| d.pick(context, page, index));
    door.show(shown)
}

/// # Safety
/// [youmo_close]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn youmo_turn(door: *mut YoumoDoor, context: u32, page: u32, next: bool) -> *const CShown {
    // SAFETY: as said.
    let door = unsafe { &mut *door };
    let shown = door.doors.with(None, |d| d.turn(context, page, next));
    door.show(shown)
}

/// # Safety
/// [youmo_close]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn youmo_held(
    door: *mut YoumoDoor,
    context: u32,
    page: *mut u32,
    index: u32,
    count: *mut usize,
) -> *const CLine {
    // SAFETY: as said.
    let (door, page, count) = unsafe { (&mut *door, &mut *page, &mut *count) };
    let held = door.doors.with(None, |d| d.held(context, *page, index));
    let lines = held.map_or(Vec::new(), |held| {
        *page = held.page;
        held.lines
    });
    let line = |door: &mut YoumoDoor, (row, label): &(u32, String)| CLine {
        id: null(),
        row: *row,
        label: door.text(label),
        checkable: false,
        checked: false,
    };
    door.lines(&lines, line, count)
}

/// # Safety
/// [youmo_close]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn youmo_act(
    door: *mut YoumoDoor,
    context: u32,
    page: u32,
    index: u32,
    row: u32,
) -> *const CShown {
    // SAFETY: as said.
    let door = unsafe { &mut *door };
    let shown = door.doors.with(None, |d| d.act(context, page, index, row));
    door.show(shown)
}

/// # Safety
/// [youmo_close]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn youmo_menu(door: *mut YoumoDoor, again: bool, count: *mut usize) -> *const CLine {
    // SAFETY: as said.
    let (door, count) = unsafe { (&mut *door, &mut *count) };
    let Some(mut lines) = door.doors.with(None, |d| d.menu(again)) else { return null() };
    // 5.0.21 draws a line that parts the groups as an empty one
    lines.retain(|l| !l.id.is_empty());
    let line = |door: &mut YoumoDoor, l: &MenuLine| CLine {
        id: door.text(&l.id),
        row: 0,
        label: door.text(&l.label),
        checkable: l.one_of || l.checked,
        checked: l.checked,
    };
    door.lines(&lines, line, count)
}

/// # Safety
/// [youmo_close], `id` ending in a 0
#[unsafe(no_mangle)]
pub unsafe extern "C" fn youmo_menu_pick(door: *mut YoumoDoor, context: u32, id: *const c_char) -> *const CShown {
    // SAFETY: as said.
    let (door, id) = unsafe { (&mut *door, CStr::from_ptr(id).to_string_lossy()) };
    let here = door.doors.field().filter(|f| f.0 == context).map(|f| f.0);
    let shown = door.doors.with(None, |d| d.menu_pick(here, &id));
    door.show(shown)
}

/// # Safety
/// [youmo_close]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn youmo_chinese(door: *mut YoumoDoor) -> bool {
    // SAFETY: as said.
    unsafe { &mut *door }.doors.with(true, |d| d.chinese())
}

/// # Safety
/// [youmo_close]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn youmo_focus(door: *mut YoumoDoor, context: u32, field: *const CField) -> bool {
    // SAFETY: as said, `program` ending in a 0.
    let (door, f, name) = unsafe { (&mut *door, &*field, CStr::from_ptr((*field).program)) };
    let name = name.to_string_lossy();
    let program = programs::kind(&name, f.terminal);
    // its page says that nothing typed there is learned
    let private = f.private || programs::is_ours(&name);
    let field = Field { secret: f.secret, private, address: f.address, program, of: programs::number(&name) };
    door.doors.focus(context, field)
}

/// # Safety
/// [youmo_close]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn youmo_left(door: *mut YoumoDoor, context: u32) {
    // SAFETY: as said.
    unsafe { &mut *door }.doors.left(context);
}

/// # Safety
/// [youmo_close]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn youmo_before(door: *mut YoumoDoor, context: u32, text: *const c_char, cursor: u32) {
    // SAFETY: as said, `text` ending in a 0.
    let (door, text) = unsafe { (&mut *door, CStr::from_ptr(text)) };
    if let Ok(text) = text.to_str() {
        door.doors.with((), |d| d.before(context, door::last(text, cursor as usize)));
    }
}

/// # Safety
/// [youmo_close]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn youmo_reset(door: *mut YoumoDoor, context: u32) {
    // SAFETY: as said.
    unsafe { &mut *door }.doors.with((), |d| d.reset(context));
}

/// How long a notice is said.
#[unsafe(no_mangle)]
pub extern "C" fn youmo_tells_ms() -> u64 {
    TELLS_MS as u64
}

/// # Safety
/// [youmo_close]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn youmo_trouble(door: *mut YoumoDoor) -> *const c_char {
    // SAFETY: as said.
    let door = unsafe { &mut *door };
    door.texts.clear();
    let why = door.doors.trouble(now_ms());
    why.map_or(null(), |why| door.text(why))
}

#[cfg(test)]
mod tests {
    use super::*;
    use youmo_wire::message::Candidate;

    extern "C" fn start() -> bool {
        false
    }

    #[test]
    fn an_answer_is_told_whole_with_the_readings_beside_the_candidate() {
        // SAFETY: just opened.
        let mut door = unsafe { Box::from_raw(youmo_open(start)) };
        assert!(door.show(None).is_null());
        let candidate = |text: &str, comment: &str, readings: &[&str]| Candidate {
            label: "1".into(),
            text: text.into(),
            comment: comment.into(),
            readings: readings.iter().map(|r| (*r).to_owned()).collect(),
        };
        let shown = Shown {
            candidates: vec![candidate("你好", "x", &["nǐ", "hǎo"]), candidate("a\0b", "", &[])],
            aux: "拆字".into(),
            tip: "繁體".into(),
            highlighted: Some(1),
            ..Shown::default()
        };
        // SAFETY: the door's, which lives on.
        let text = |at: *const c_char| unsafe { CStr::from_ptr(at) }.to_str().unwrap().to_owned();
        let c = unsafe { &*door.show(Some(shown.clone())) };
        assert!(c.turned && !unsafe { &*door.show(Some(shown.clone())) }.turned, "once");
        let c = unsafe { &*door.show(Some(shown)) };
        let all = unsafe { std::slice::from_raw_parts(c.candidates, c.candidate_count) };
        assert_eq!((text(all[0].text), text(all[0].comment)), ("你好".into(), "nǐ hǎo x".into()));
        assert_eq!((text(all[1].text), text(all[1].comment)), ("ab".into(), String::new()));
        assert_eq!((text(c.aux), text(c.preedit), c.highlighted), ("拆字  繁體".into(), String::new(), 1));
    }

    #[test]
    fn the_shell_is_told_once_every_door_has_panicked_and_in_each_field() {
        // SAFETY: just opened.
        let door = unsafe { &mut *youmo_open(start) };
        for (context, name) in [(1, "gedit"), (2, "kate")] {
            let name = CString::new(name).unwrap();
            let field =
                CField { secret: false, private: false, address: false, terminal: false, program: name.as_ptr() };
            // SAFETY: open, and the name lives on.
            unsafe { youmo_focus(door, context, &field) };
            for _ in 0..doors::DOORS {
                assert_eq!(door.doors.with(7, |_| panic!("on purpose")), 7);
            }
            // SAFETY: open, and what it gives is read before the next call.
            let why = unsafe { CStr::from_ptr(youmo_trouble(door)) };
            assert_eq!(why.to_str().unwrap(), doors::BROKEN);
        }
        // SAFETY: not used after.
        unsafe { youmo_close(door) };
    }
}
