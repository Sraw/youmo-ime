//! The candidate window: laid out by the board crate beside the text typed, drawn by [paint](crate::paint). It never
//! takes the focus.

use crate::narrator::Narrator;
use crate::paint::{Canvas, Pen};
use crate::{guard, module};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::Instant;
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromRect, MonitorFromWindow,
};
use windows::Win32::System::SystemServices::{MK_LBUTTON, MK_RBUTTON};
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForWindow, GetWindowDpiAwarenessContext,
    SetThreadDpiAwarenessContext,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CREATESTRUCTW, CS_DBLCLKS, CS_IME, CreateWindowExW, DefWindowProcW, DestroyWindow, GWLP_USERDATA,
    GetWindowLongPtrW, HTTRANSPARENT, HWND_TOPMOST, IDC_ARROW, KillTimer, LoadCursorW, MA_NOACTIVATE, PostMessageW,
    RegisterClassExW, RegisterWindowMessageW, SW_HIDE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER,
    SWP_SHOWWINDOW, SetTimer, SetWindowLongPtrW, SetWindowPos, ShowWindow, UnregisterClassW, WM_DESTROY, WM_DPICHANGED,
    WM_GETOBJECT, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEACTIVATE, WM_MOUSEMOVE, WM_MOUSEWHEEL,
    WM_NCCREATE, WM_NCHITTEST, WM_RBUTTONDOWN, WM_RBUTTONUP, WM_TIMER, WNDCLASSEXW, WS_EX_LAYERED, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};
use windows::core::{PCWSTR, Result, w};
use youmo_board::candidate_window::{self, Look, Page, Target};
use youmo_desk_ui::page;
use youmo_scene::shape::Rect;
use youmo_wire::message::Shown;

const CLASS: PCWSTR = w!("YoumoCandidates");
// how many of them there are, on all of the program's threads
static WINDOWS: Mutex<usize> = Mutex::new(0);

/// What the window posts itself, on the program's thread: registered, as a program's own loop sees them first and may
/// have its meaning for a WM_APP of any window (Windows Terminal's window closes on one).
pub struct Posted {
    /// Draws what was laid out last.
    pub draw: u32,
    /// A screen reader's click on the item at `wParam` of the page `lParam`.
    pub press: u32,
    /// The keyboard on the screen did.
    pub moved: u32,
}

pub fn posted() -> &'static Posted {
    static POSTED: OnceLock<Posted> = OnceLock::new();
    // SAFETY: constant strings.
    POSTED.get_or_init(|| unsafe {
        Posted {
            draw: RegisterWindowMessageW(w!("YoumoCandidates.Draw")),
            press: RegisterWindowMessageW(w!("YoumoCandidates.Press")),
            moved: RegisterWindowMessageW(w!("YoumoCandidates.Moved")),
        }
    })
}
const NOTCH: i32 = 120;

/// What the user did with it. `page`: the one that was on the screen, [Shown::page].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Did {
    /// Pressed the left button on it, which may do nothing.
    Pressed,
    Picked {
        page: u32,
        index: u32,
    },
    /// Clicked it with the other button, for its card.
    Held {
        page: u32,
        index: u32,
    },
    /// A row of the card, by its id.
    Chose {
        page: u32,
        row: u32,
    },
    /// The other button on a card.
    Shut {
        page: u32,
    },
    Turned {
        next: bool,
    },
    /// Its place is to be looked for anew: another scale, or a keyboard on the screen.
    Moved,
    /// What it said beside the cursor, with nothing else in it, has been there long enough.
    Told,
}

// as long as the engine has a notice over the words
const TELLS_MS: u32 = 8_000;
const TELLS: usize = 1;

pub fn tells_alone(shown: &Shown) -> bool {
    shown.preedit.is_empty()
        && shown.aux.is_empty()
        && shown.candidates.is_empty()
        && shown.card.is_none()
        && !shown.tip.is_empty()
}

/// What drawing for the first time in this program took, in microseconds.
#[derive(Clone, Copy, Default)]
pub struct FirstUse {
    pub factories: u128,
    pub measured: u128,
    pub painted: u128,
}

/// On the thread that made it.
pub struct Window {
    hwnd: HWND,
    owner: Option<HWND>,
    state: Rc<State>,
    _class: Class,
}

// The window class, while any window of this DLL is there or being made: its procedure would stay behind when the DLL goes.
// The lock is let go before a window is made or ended, as either runs the program's hooks, which may come back here.
struct Class;

impl Class {
    fn new(instance: HINSTANCE) -> Result<Class> {
        let mut windows = WINDOWS.lock().unwrap_or_else(PoisonError::into_inner);
        if *windows == 0 {
            // SAFETY: the class is taken back before its procedure can go (Drop).
            unsafe {
                RegisterClassExW(&WNDCLASSEXW {
                    cbSize: size_of::<WNDCLASSEXW>() as u32,
                    style: CS_IME | CS_DBLCLKS,
                    lpfnWndProc: Some(procedure),
                    hInstance: instance,
                    hCursor: LoadCursorW(None, IDC_ARROW)?,
                    lpszClassName: CLASS,
                    ..Default::default()
                });
            }
        }
        *windows += 1;
        Ok(Class)
    }
}

impl Drop for Class {
    fn drop(&mut self) {
        let mut windows = WINDOWS.lock().unwrap_or_else(PoisonError::into_inner);
        *windows = windows.saturating_sub(1);
        if *windows == 0
            && let Ok(module) = module::handle()
        {
            // SAFETY: no window of it is left.
            let _ = unsafe { UnregisterClassW(CLASS, Some(module.into())) };
        }
    }
}

struct State {
    did: Box<dyn Fn(Did)>,
    pen: Pen,
    canvas: RefCell<Option<Canvas>>,
    laid: RefCell<Rc<Laid>>,
    narrator: Narrator,
    // on show, or to be once it is drawn
    up: Cell<bool>,
    // a drawing is on its way
    due: Cell<bool>,
    wheel: Cell<i32>,
    // a button is down on this: which, and the page and place it was pressed on
    pressed: Cell<Option<(Button, u32, Option<Target>)>>,
    // the last click turned a page, so the second of a double click is one more
    turned: Cell<bool>,
    // it went with its owner
    gone: Cell<bool>,
    // times, until told
    first: Cell<Option<FirstUse>>,
    measured: Cell<u128>,
    painted: Cell<u128>,
}

// which mouse button
#[derive(Clone, Copy, PartialEq)]
enum Button {
    Left,
    Right,
}

// All that the window's drawing follows from, which a key let go leaves as it was.
#[derive(PartialEq)]
struct Shows {
    page: Page,
    // not drawn, but its time runs from here: the letters typed beside a notice are not on the page
    alone: bool,
    look: Look,
    line: RECT,
    cover: Option<RECT>,
    work: RECT,
    scale: f64,
}

// what is on show, and where
#[derive(Default)]
struct Laid {
    of: Option<Shows>,
    window: candidate_window::Window,
    page: u32,
    // a card's, see [page::rows]
    rows: Option<Vec<Option<u32>>>,
    // its own corner on the screen, without the shadow
    left: i32,
    top: i32,
    over: bool,
}

// The program's own idea of pixels while ours are told: a window is in that of its owner, and this thread may be in
// another.
pub struct Pixels(DPI_AWARENESS_CONTEXT);

impl Pixels {
    fn of(window: HWND) -> Pixels {
        // SAFETY: a window's, put back as this goes.
        Pixels(unsafe { SetThreadDpiAwarenessContext(GetWindowDpiAwarenessContext(window)) })
    }

    /// The screen's own, as the taskbar tells its places.
    pub fn screen() -> Pixels {
        // SAFETY: as above.
        Pixels(unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) })
    }
}

impl Drop for Pixels {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            // SAFETY: what it was before.
            unsafe { SetThreadDpiAwarenessContext(self.0) };
        }
    }
}

impl Window {
    /// `did` gets what the user does with it.
    pub fn new(owner: Option<HWND>, did: impl Fn(Did) + 'static) -> Result<Window> {
        let start = Instant::now();
        let pen = Pen::new()?;
        let first = FirstUse { factories: start.elapsed().as_micros(), ..FirstUse::default() };
        let state = Rc::new(State {
            did: Box::new(did),
            pen,
            canvas: RefCell::default(),
            laid: RefCell::default(),
            narrator: Narrator::new(),
            up: Cell::new(false),
            due: Cell::new(false),
            wheel: Cell::new(0),
            pressed: Cell::new(None),
            turned: Cell::new(false),
            gone: Cell::new(false),
            first: Cell::new(Some(first)),
            measured: Cell::new(0),
            painted: Cell::new(0),
        });
        let instance = HINSTANCE::from(module::handle()?);
        let class = Class::new(instance)?;
        let _pixels = owner.map(Pixels::of);
        // SAFETY: the state outlives the window, which is destroyed first (Drop).
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_LAYERED,
                CLASS,
                w!(""),
                WS_POPUP,
                0,
                0,
                1,
                1,
                owner,
                None,
                Some(instance),
                Some(Rc::as_ptr(&state).cast()),
            )?
        };
        state.narrator.of(hwnd);
        Ok(Window { hwnd, owner, state, _class: class })
    }

    /// Whether it is there for a field in `owner` still.
    pub fn of(&self, owner: Option<HWND>) -> bool {
        self.owner == owner && !self.state.gone.get()
    }

    /// Beside `at`, the composition on the screen; `cover` is a keyboard on the screen.
    pub fn show(&self, shown: &Shown, at: &RECT, cover: Option<RECT>) -> Result<()> {
        let _pixels = Pixels::of(self.hwnd);
        // SAFETY: our own window; the monitor's structure carries its size.
        let (scale, work) = unsafe {
            let on = MonitorFromRect(at, MONITOR_DEFAULTTONEAREST);
            let mut monitor = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            GetMonitorInfoW(on, &mut monitor).ok()?;
            if on != MonitorFromWindow(self.hwnd, MONITOR_DEFAULTTONEAREST) {
                // its dpi is the one of the monitor most of it is on, so none of it may be on another
                let how = SWP_NOACTIVATE | SWP_NOZORDER;
                let (x, y) = corner(at, &monitor.rcMonitor);
                SetWindowPos(self.hwnd, None, x, y, 1, 1, how)?;
            }
            (f64::from(GetDpiForWindow(self.hwnd).max(96)) / 96.0, monitor.rcWork)
        };
        let start = Instant::now();
        let alone = tells_alone(shown);
        let of = Shows { page: page::page(shown), alone, look: page::look(shown), line: *at, cover, work, scale };
        let up = self.state.up.get();
        let over = {
            let laid = self.state.laid.borrow();
            // a page turned and turned back has another number
            if up && laid.of.as_ref() == Some(&of) && laid.page == shown.page {
                return Ok(());
            }
            up && laid.over
        };
        let (line, screen, cover) = (rect(at), rect(&work), cover.map(|c| rect(&c)));
        let pen = &self.state.pen;
        let (window, (left, top, over)) =
            candidate_window::window(&of.page, &of.look, pen, scale, &line, &screen, cover.as_ref(), over);
        let (left, top) = (left.round() as i32, top.round() as i32);
        self.state.narrator.shows(shown, &of.page, &window, (left, top));
        let (page, rows) = (shown.page, page::rows(shown));
        self.state.laid.replace(Rc::new(Laid { of: Some(of), window, page, rows, left, top, over }));
        // SAFETY: our own window, whose timer ends with it.
        unsafe {
            if alone {
                SetTimer(Some(self.hwnd), TELLS, TELLS_MS, None);
            } else {
                let _ = KillTimer(Some(self.hwnd), TELLS);
            }
        }
        let took = start.elapsed().as_micros();
        self.state.measured.set(took);
        if let Some(first) = self.state.first.get().filter(|f| f.measured == 0) {
            self.state.first.set(Some(FirstUse { measured: took, ..first }));
        }
        self.state.up.set(true);
        if !self.state.due.replace(true) {
            // SAFETY: our own window. Not drawn here: the program waits in the edit session this is called in.
            unsafe { PostMessageW(Some(self.hwnd), posted().draw, WPARAM(0), LPARAM(0)) }
                .inspect_err(|_| self.state.due.set(false))?;
        }
        Ok(())
    }

    pub fn hide(&self) {
        if self.state.up.replace(false) {
            // SAFETY: our own window.
            unsafe {
                let _ = KillTimer(Some(self.hwnd), TELLS);
                let _ = ShowWindow(self.hwnd, SW_HIDE);
            }
            self.state.narrator.hides();
        }
    }

    pub fn hwnd(&self) -> HWND {
        self.hwnd
    }

    // where it would be clicked on `target`
    #[cfg(test)]
    pub fn middle(&self, target: Target) -> Option<LPARAM> {
        let laid = self.state.laid.borrow();
        let r = laid.window.targets.iter().find(|t| t.1 == target)?.0;
        let at = |from: f64, to: f64| ((from + to) / 2.0 + laid.window.margin) as isize;
        Some(LPARAM(at(r.left, r.right) | at(r.top, r.bottom) << 16))
    }

    #[cfg(test)]
    pub fn margin(&self) -> i32 {
        self.state.laid.borrow().window.margin as i32
    }

    pub fn visible(&self) -> bool {
        self.state.up.get()
    }

    /// The first drawing's cost once it is known, told once.
    pub fn first_use(&self) -> Option<FirstUse> {
        self.state.first.get().filter(|f| f.painted > 0)?;
        self.state.first.take()
    }

    /// What the last drawing took, in microseconds, its layout first; told once.
    pub fn painted(&self) -> Option<(u128, u128)> {
        Some((self.state.measured.get(), self.state.painted.take())).filter(|t| t.1 > 0)
    }
}

impl Drop for Window {
    fn drop(&mut self) {
        self.state.narrator.ends();
        // SAFETY: our own window, on its thread.
        unsafe {
            SetWindowLongPtrW(self.hwnd, GWLP_USERDATA, 0);
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

// on `monitor`, as near the line at `at` as it may be
fn corner(at: &RECT, monitor: &RECT) -> (i32, i32) {
    let within = |v: i32, start: i32, end: i32| v.min(end - 1).max(start);
    (within(at.left, monitor.left, monitor.right), within(at.top, monitor.top, monitor.bottom))
}

fn rect(r: &RECT) -> Rect {
    Rect::new(r.left.into(), r.top.into(), r.right.into(), r.bottom.into())
}

impl State {
    fn draw(&self, hwnd: HWND) -> Result<()> {
        self.due.set(false);
        if !self.up.get() {
            return Ok(());
        }
        let start = Instant::now();
        {
            // neither is held on to while the window moves, which may lay it out anew for another scale
            let laid = self.laid.borrow().clone();
            let w = &laid.window;
            let margin = w.margin as i32;
            let length = |v: f64| v.ceil() as i32 + 2 * margin;
            let size = (length(w.width), length(w.height));
            let canvas = match self.canvas.take().filter(|c| c.fits(size)) {
                Some(canvas) => canvas,
                // a little more than asked for, as the next page may be
                None => Canvas::new(&self.pen, (size.0 + size.0 / 4, size.1 + size.1 / 4))?,
            };
            let at = POINT { x: laid.left - margin, y: laid.top - margin };
            // one that failed is let go, and the next drawing makes another
            canvas.draw(&self.pen, w, hwnd, at, size)?;
            self.canvas.replace(Some(canvas));
        }
        // SAFETY: our own window; over a program's own that came up since.
        unsafe {
            let how = SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW;
            SetWindowPos(hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, how)?;
        }
        self.narrator.drawn();
        let took = start.elapsed().as_micros().max(1);
        self.painted.set(took);
        if let Some(first) = self.first.get().filter(|f| f.painted == 0) {
            self.first.set(Some(FirstUse { painted: took, ..first }));
        }
        Ok(())
    }

    // `l`: a place in the window
    fn at(&self, l: LPARAM) -> Option<Target> {
        let laid = self.laid.borrow();
        let place = |v: isize| f64::from(v as i16) - laid.window.margin;
        laid.window.at(place(l.0), place(l.0 >> 16))
    }

    // in the shadow, which is not the window's to be clicked: `l`, a place on the screen
    fn beside(&self, l: LPARAM) -> bool {
        let laid = self.laid.borrow();
        let (x, y) = (i32::from(l.0 as i16) - laid.left, i32::from((l.0 >> 16) as i16) - laid.top);
        !Rect::new(0.0, 0.0, laid.window.width, laid.window.height).contains(x.into(), y.into())
    }

    fn press(&self, button: Button, l: LPARAM) {
        self.pressed.set(Some((button, self.laid.borrow().page, self.at(l))));
    }

    // what came up under the mouse as the first click acted is not meant, but for one more page
    fn press_again(&self, button: Button, l: LPARAM) {
        let turns = matches!(self.at(l), Some(Target::Previous | Target::Next));
        if self.turned.get() && turns {
            self.press(button, l);
        }
    }

    fn release(&self, button: Button, l: LPARAM) {
        let (page, target) = (self.laid.borrow().page, self.at(l));
        if self.pressed.take() != Some((button, page, target)) {
            return;
        }
        self.turned.set(false);
        match (button, target) {
            (Button::Left, Some(Target::Item(i))) => self.click(page, i),
            (Button::Left, Some(turn)) => {
                self.turned.set(true);
                (self.did)(Did::Turned { next: turn == Target::Next });
            }
            (Button::Right, _) if self.laid.borrow().rows.is_some() => (self.did)(Did::Shut { page }),
            (Button::Right, Some(Target::Item(i))) => (self.did)(Did::Held { page, index: i as u32 }),
            _ => {}
        }
    }

    // `item` of the page `of`, which may be gone
    fn click(&self, of: u32, item: usize) {
        let laid = self.laid.borrow().clone();
        if laid.page != of || !self.up.get() {
            return;
        }
        match &laid.rows {
            None => (self.did)(Did::Picked { page: of, index: item as u32 }),
            Some(rows) => {
                if let Some(row) = rows.get(item).copied().flatten() {
                    (self.did)(Did::Chose { page: of, row });
                }
            }
        }
    }

    fn wheel(&self, by: i32) {
        let turned = self.wheel.get() + by;
        self.wheel.set(turned % NOTCH);
        if turned.abs() >= NOTCH {
            (self.did)(Did::Turned { next: turned < 0 });
        }
    }
}

unsafe extern "system" fn procedure(hwnd: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // SAFETY: the pointer is the window's state from its making to just before its end, and counted here, as a click can
    // end the window while it is handled; the rest are the window's own messages with their arguments.
    unsafe {
        if message == WM_NCCREATE {
            let create = l.0 as *const CREATESTRUCTW;
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, (*create).lpCreateParams as _);
            return DefWindowProcW(hwnd, message, w, l);
        }
        let state = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const State;
        let state = (!state.is_null()).then(|| {
            Rc::increment_strong_count(state);
            Rc::from_raw(state)
        });
        let Some(state) = state else { return DefWindowProcW(hwnd, message, w, l) };
        let does: &dyn Fn() = match message {
            WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
            WM_GETOBJECT => {
                let provider = guard(|| Ok(state.narrator.object(w, l))).ok().flatten();
                return provider.unwrap_or_else(|| DefWindowProcW(hwnd, message, w, l));
            }
            WM_NCHITTEST if state.beside(l) => return LRESULT(HTTRANSPARENT as isize),
            WM_DESTROY => &|| {
                state.gone.set(true);
                state.up.set(false);
                state.narrator.ends();
            },
            m if m != 0 && m == posted().draw => &|| {
                // one that could not be drawn is laid out again by the next key
                if state.draw(hwnd).is_err()
                    && let Some(laid) = Rc::get_mut(&mut state.laid.borrow_mut())
                {
                    laid.of = None;
                }
            },
            m if m != 0 && m == posted().press => &|| state.click(l.0 as u32, w.0),
            WM_LBUTTONDOWN => &|| {
                (state.did)(Did::Pressed);
                state.press(Button::Left, l);
            },
            WM_RBUTTONDOWN => &|| state.press(Button::Right, l),
            WM_LBUTTONDBLCLK => &|| {
                (state.did)(Did::Pressed);
                state.press_again(Button::Left, l);
            },
            WM_LBUTTONUP => &|| state.release(Button::Left, l),
            WM_RBUTTONUP => &|| state.release(Button::Right, l),
            // let go elsewhere
            WM_MOUSEMOVE if w.0 & (MK_LBUTTON | MK_RBUTTON).0 as usize == 0 => &|| state.pressed.set(None),
            WM_MOUSEWHEEL => &|| state.wheel((w.0 >> 16) as i16 as i32),
            // it may come in the midst of moving or drawing the window
            WM_DPICHANGED => {
                let _ = PostMessageW(Some(hwnd), posted().moved, WPARAM(0), LPARAM(0));
                return LRESULT(0);
            }
            WM_TIMER if w.0 == TELLS && state.up.get() => &|| (state.did)(Did::Told),
            m if m != 0 && m == posted().moved => &|| (state.did)(Did::Moved),
            _ => return DefWindowProcW(hwnd, message, w, l),
        };
        let _ = guard(|| {
            does();
            Ok(())
        });
        LRESULT(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_asks_for_the_scale_of_the_lines_own_screen() {
        let at = |left, top| RECT { left, top, right: left + 60, bottom: top + 20 };
        let left = RECT { left: -1920, top: 0, right: 0, bottom: 1080 };
        assert_eq!(corner(&at(-40, 300), &left), (-40, 300));
        // a line half on the next screen, and one past the end of this
        assert_eq!(corner(&at(-1940, -5), &left), (-1920, 0));
        assert_eq!(corner(&at(5, 2_000), &left), (-1, 1079));
    }

    #[test]
    fn a_notice_goes_after_its_time_though_letters_were_there_first() {
        let window = Window::new(None, |_| {}).unwrap();
        // SAFETY: the test's own window; no timer there is an error.
        let timed = || unsafe { KillTimer(Some(window.hwnd()), TELLS) }.is_ok();
        let at = RECT { left: 100, top: 100, right: 101, bottom: 120 };
        let notice = Shown { tip: "x".to_owned(), ..Shown::default() };
        let letters = Shown { preedit: "u".to_owned(), ..notice.clone() };
        window.show(&letters, &at, None).unwrap();
        assert!(!timed(), "it stays while letters are typed");
        window.show(&notice, &at, None).unwrap();
        assert!(timed(), "the letters went, and nothing else changed");
        window.show(&notice, &at, None).unwrap();
        assert!(!timed(), "its time does not begin anew");
    }
}
