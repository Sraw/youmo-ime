//! The functions of `../../src/door.h`. fcitx5 types for every program, so a panic stops here: another door is opened in
//! the place of the one that broke, and after a few of them every key is the program's.

mod door;
mod keys;
mod programs;
mod starts;

use door::{Door, Told};
use starts::Starts;
use std::ffi::{CStr, CString, c_char};
use std::hash::{BuildHasher, RandomState};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::ptr::null;
use youmo_desk_socket::dial::{Dialler, to_engine};
use youmo_desk_socket::folder;
use youmo_desk_socket::stream::Socket;
use youmo_desk_socket::system::now_ms;
use youmo_linux_common::ended;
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

// doors opened in all
const DOORS: u32 = 3;
const BROKEN: &str = "打不了中文：幽默输入法的插件出错了，请注销再登录";

pub struct YoumoDoor {
    start: Start,
    starts: Starts,
    // None: too many panicked
    door: Option<Door<Dialler<Socket>>>,
    opened: u32,
    // the one typed in now, for the next door
    field: Option<(u32, Field)>,
    // of there being no door
    told: Told,
    // what the last answer points into
    texts: Vec<CString>,
    candidates: Vec<CCandidate>,
    shown: Option<CShown>,
    lines: Vec<CLine>,
    // of the last answer
    tip: String,
}

impl YoumoDoor {
    fn with<T>(&mut self, none: T, act: impl FnOnce(&mut Door<Dialler<Socket>>) -> T) -> T {
        let Some(mut door) = self.door.take() else { return none };
        match catch_unwind(AssertUnwindSafe(|| (act(&mut door), door))) {
            Ok((done, door)) => {
                self.door = Some(door);
                done
            }
            Err(_) => {
                if self.opened < DOORS {
                    self.opened += 1;
                    let (start, starts, field) = (self.start, self.starts.clone(), self.field);
                    self.door = catch_unwind(|| Door::after(ports(start, &starts), starts, field)).ok();
                }
                none
            }
        }
    }

    fn trouble(&mut self) -> Option<&'static str> {
        if self.door.is_none() {
            return self.told.says(self.field, true, now_ms()).then_some(BROKEN);
        }
        self.with(None, |d| d.trouble())
    }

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
        let tells = !s.tip.is_empty() && s.aux.is_empty() && s.preedit.is_empty() && s.candidates.is_empty();
        let joined = |parts: [&str; 2], by| parts.into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(by);
        for c in &s.candidates {
            // there is no room over the characters
            let beside = joined([&c.readings.join(" "), &c.comment], " ");
            let candidate =
                CCandidate { label: self.text(&c.label), text: self.text(&c.text), comment: self.text(&beside) };
            self.candidates.push(candidate);
        }
        let shown = CShown {
            taken: s.taken,
            commit: self.text(&s.commit),
            cursor_back: s.cursor_back,
            preedit: self.text(&s.preedit),
            preedit_cursor: s.preedit_cursor,
            aux: self.text(&joined([&s.aux, &s.tip], "  ")),
            page: s.page,
            candidates: self.candidates.as_ptr(),
            candidate_count: self.candidates.len(),
            highlighted: s.highlighted.and_then(|h| i32::try_from(h).ok()).unwrap_or(-1),
            has_previous: s.has_previous,
            has_next: s.has_next,
            vertical: s.vertical,
            turned,
            tells,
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

fn ports(start: Start, starts: &Starts) -> Dialler<Socket> {
    let connect: Box<dyn Fn() -> Option<Socket> + Send + Sync> = match (folder::runtime(), youmo_linux_common::data()) {
        (Ok(run), Some(data)) => {
            let (starts, there) = (starts.clone(), run.clone());
            let start = move || {
                ended::forget(&there);
                start()
            };
            let there = run.clone();
            Box::new(to_engine(run, data, move || starts.try_one(&start, || ended::told(&there))))
        }
        _ => {
            starts.nowhere();
            Box::new(|| None)
        }
    };
    // no other shell has the same
    let client = RandomState::new().hash_one(std::process::id());
    Dialler::new(client, env!("CARGO_PKG_VERSION"), connect)
}

/// `start` is called on another thread, for as long as the process lives.
#[unsafe(no_mangle)]
pub extern "C" fn youmo_open(start: Start) -> *mut YoumoDoor {
    // this library has a std of its own: no other Rust in fcitx5 is touched. A test is to say why it failed.
    if !cfg!(test) {
        youmo_linux_common::panics_say_where();
    }
    let starts = Starts::default();
    // the user has just turned to it
    starts.want(false);
    let door = catch_unwind(AssertUnwindSafe(|| Door::new(ports(start, &starts), starts.clone()))).ok();
    Box::into_raw(Box::new(YoumoDoor {
        start,
        starts,
        door,
        opened: 1,
        field: None,
        told: Told::default(),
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
    let shown = door.with(None, |d| d.key(context, key));
    door.show(shown)
}

/// # Safety
/// [youmo_close]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn youmo_pick(door: *mut YoumoDoor, context: u32, page: u32, index: u32) -> *const CShown {
    // SAFETY: as said.
    let door = unsafe { &mut *door };
    let shown = door.with(None, |d| d.pick(context, page, index));
    door.show(shown)
}

/// # Safety
/// [youmo_close]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn youmo_turn(door: *mut YoumoDoor, context: u32, page: u32, next: bool) -> *const CShown {
    // SAFETY: as said.
    let door = unsafe { &mut *door };
    let shown = door.with(None, |d| d.turn(context, page, next));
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
    let held = door.with(None, |d| d.held(context, *page, index));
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
    let shown = door.with(None, |d| d.act(context, page, index, row));
    door.show(shown)
}

/// # Safety
/// [youmo_close]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn youmo_menu(door: *mut YoumoDoor, again: bool, count: *mut usize) -> *const CLine {
    // SAFETY: as said.
    let (door, count) = unsafe { (&mut *door, &mut *count) };
    let Some(mut lines) = door.with(None, |d| d.menu(again)) else { return null() };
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
    let here = door.field.filter(|f| f.0 == context).map(|f| f.0);
    let shown = door.with(None, |d| d.menu_pick(here, &id));
    door.show(shown)
}

/// # Safety
/// [youmo_close]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn youmo_chinese(door: *mut YoumoDoor) -> bool {
    // SAFETY: as said.
    unsafe { &mut *door }.with(true, |d| d.chinese())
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
    if let Some((left, _)) = door.field.replace((context, field)).filter(|f| f.0 != context) {
        door.told.left(left);
    }
    door.with(false, |d| d.focus(context, field))
}

/// # Safety
/// [youmo_close]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn youmo_left(door: *mut YoumoDoor, context: u32) {
    // SAFETY: as said.
    let door = unsafe { &mut *door };
    door.field.take_if(|f| f.0 == context);
    door.told.left(context);
    door.with((), |d| d.left(context));
}

/// # Safety
/// [youmo_close]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn youmo_before(door: *mut YoumoDoor, context: u32, text: *const c_char, cursor: u32) {
    // SAFETY: as said, `text` ending in a 0.
    let (door, text) = unsafe { (&mut *door, CStr::from_ptr(text)) };
    if let Ok(text) = text.to_str() {
        door.with((), |d| d.before(context, door::last(text, cursor as usize)));
    }
}

/// # Safety
/// [youmo_close]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn youmo_reset(door: *mut YoumoDoor, context: u32) {
    // SAFETY: as said.
    unsafe { &mut *door }.with((), |d| d.reset(context));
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
    let why = door.trouble();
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
    fn a_door_that_panicked_is_followed_by_another_and_then_the_user_is_told() {
        // SAFETY: just opened.
        let door = unsafe { &mut *youmo_open(start) };
        let [name, other] = ["gedit", "kate"].map(|name| CString::new(name).unwrap());
        let field = |door: &mut YoumoDoor, context, name: &CString| {
            let field =
                CField { secret: false, private: false, address: false, terminal: false, program: name.as_ptr() };
            unsafe { youmo_focus(door, context, &field) };
        };
        field(door, 1, &name);
        for _ in 1..DOORS {
            assert_eq!(door.with(7, |_| panic!("on purpose")), 7);
            assert_eq!(door.with(7, |_| 8), 8, "another");
            assert_ne!(door.trouble(), Some(BROKEN));
        }
        assert_eq!(door.with(7, |_| panic!("on purpose")), 7);
        assert_eq!(door.with(7, |_| 8), 7);
        assert_eq!(door.trouble(), Some(BROKEN));
        field(door, 2, &other);
        assert_eq!(door.trouble(), Some(BROKEN), "in each program");
        unsafe { youmo_close(door) };
    }
}
