//! The candidate window: laid out by the board crate beside the text typed, drawn by [paint](crate::paint). It never
//! takes the focus.

use crate::narrator::Narrator;
use crate::paint::{Canvas, Pen};
use crate::{guard, module, page};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::{Mutex, PoisonError};
use std::time::Instant;
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromRect, MonitorFromWindow,
};
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT, GetDpiForWindow, GetWindowDpiAwarenessContext, SetThreadDpiAwarenessContext,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CREATESTRUCTW, CS_IME, CreateWindowExW, DefWindowProcW, DestroyWindow, GWLP_USERDATA, GetWindowLongPtrW,
    HWND_TOPMOST, IDC_ARROW, LoadCursorW, MA_NOACTIVATE, PostMessageW, RegisterClassExW, SW_HIDE, SWP_NOACTIVATE,
    SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SWP_SHOWWINDOW, SetWindowLongPtrW, SetWindowPos, ShowWindow,
    UnregisterClassW, WM_APP, WM_DPICHANGED, WM_GETOBJECT, WM_LBUTTONUP, WM_MOUSEACTIVATE, WM_MOUSEWHEEL, WM_NCCREATE,
    WM_RBUTTONUP, WNDCLASSEXW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};
use windows::core::{PCWSTR, Result, w};
use youmo_board::candidate_window::{self, Look, Page, Target};
use youmo_scene::shape::Rect;
use youmo_wire::message::Shown;

const CLASS: PCWSTR = w!("YoumoCandidates");
// how many of them there are, on all of the program's threads
static WINDOWS: Mutex<usize> = Mutex::new(0);

/// Draws what was laid out last.
pub const DRAW: u32 = WM_APP;
/// A screen reader's click on the item at `wParam`.
pub const PRESS: u32 = WM_APP + 1;
/// The keyboard on the screen did.
pub const MOVED: u32 = WM_APP + 2;
const NOTCH: i32 = 120;

/// What the user did with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Did {
    /// Clicked the candidate, or the card's row, at this place.
    Picked(u32),
    /// Clicked it with the other button, for its card.
    Held(u32),
    /// The other button on a card.
    Shut,
    Turned {
        next: bool,
    },
    /// Its place is to be looked for anew: another scale, or a keyboard on the screen.
    Moved,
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
                    style: CS_IME,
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
    laid: RefCell<Laid>,
    narrator: Narrator,
    // on show, or to be once it is drawn
    up: Cell<bool>,
    // a drawing is on its way
    due: Cell<bool>,
    wheel: Cell<i32>,
    // times, until told
    first: Cell<Option<FirstUse>>,
    measured: Cell<u128>,
    painted: Cell<u128>,
}

// All that the window's drawing follows from, which a key let go leaves as it was.
#[derive(PartialEq)]
struct Shows {
    page: Page,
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
    card: bool,
    // its own corner on the screen, without the shadow
    left: i32,
    top: i32,
    over: bool,
}

// The program's own idea of pixels while ours are told: a window is in that of its owner, and this thread may be in
// another.
struct Pixels(DPI_AWARENESS_CONTEXT);

impl Pixels {
    fn of(window: HWND) -> Pixels {
        // SAFETY: a window's, put back as this goes.
        Pixels(unsafe { SetThreadDpiAwarenessContext(GetWindowDpiAwarenessContext(window)) })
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

    pub fn owner(&self) -> Option<HWND> {
        self.owner
    }

    /// Beside `at`, the composition on the screen; `cover` is a keyboard on the screen.
    pub fn show(&self, shown: &Shown, at: &RECT, cover: Option<RECT>) -> Result<()> {
        let _pixels = Pixels::of(self.hwnd);
        // SAFETY: our own window; the monitor's structure carries its size.
        let (scale, work) = unsafe {
            let on = MonitorFromRect(at, MONITOR_DEFAULTTONEAREST);
            if on != MonitorFromWindow(self.hwnd, MONITOR_DEFAULTTONEAREST) {
                // its dpi is the one of the monitor it is on
                let how = SWP_NOACTIVATE | SWP_NOSIZE | SWP_NOZORDER;
                SetWindowPos(self.hwnd, None, at.left, at.top, 0, 0, how)?;
            }
            let mut monitor = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            let _ = GetMonitorInfoW(on, &mut monitor);
            (f64::from(GetDpiForWindow(self.hwnd).max(96)) / 96.0, monitor.rcWork)
        };
        let start = Instant::now();
        let of = Shows { page: page::page(shown), look: page::look(shown), line: *at, cover, work, scale };
        let up = self.state.up.get();
        let over = {
            let laid = self.state.laid.borrow();
            if up && laid.of.as_ref() == Some(&of) {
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
        self.state.laid.replace(Laid { of: Some(of), window, card: shown.card.is_some(), left, top, over });
        let took = start.elapsed().as_micros();
        self.state.measured.set(took);
        if let Some(first) = self.state.first.get().filter(|f| f.measured == 0) {
            self.state.first.set(Some(FirstUse { measured: took, ..first }));
        }
        self.state.up.set(true);
        if !self.state.due.replace(true) {
            // SAFETY: our own window. Not drawn here: the program waits in the edit session this is called in.
            unsafe { PostMessageW(Some(self.hwnd), DRAW, WPARAM(0), LPARAM(0)) }
                .inspect_err(|_| self.state.due.set(false))?;
        }
        Ok(())
    }

    pub fn hide(&self) {
        if self.state.up.replace(false) {
            // SAFETY: our own window.
            let _ = unsafe { ShowWindow(self.hwnd, SW_HIDE) };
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
            let laid = self.laid.borrow();
            let w = &laid.window;
            let margin = w.margin as i32;
            let length = |v: f64| v.ceil() as i32 + 2 * margin;
            let size = (length(w.width), length(w.height));
            let mut held = self.canvas.borrow_mut();
            let canvas = match held.take().filter(|c| c.fits(size)) {
                Some(canvas) => canvas,
                // a little more than asked for, as the next page may be
                None => Canvas::new(&self.pen, (size.0 + size.0 / 4, size.1 + size.1 / 4))?,
            };
            let at = POINT { x: laid.left - margin, y: laid.top - margin };
            // one that failed is let go, and the next drawing makes another
            canvas.draw(&self.pen, w, hwnd, at, size)?;
            *held = Some(canvas);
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

    fn click(&self, target: Option<Target>) {
        match target {
            Some(Target::Item(i)) => (self.did)(Did::Picked(i as u32)),
            Some(Target::Previous) => (self.did)(Did::Turned { next: false }),
            Some(Target::Next) => (self.did)(Did::Turned { next: true }),
            None => {}
        }
    }

    fn click_other(&self, target: Option<Target>) {
        let card = self.laid.borrow().card;
        match target {
            _ if card => (self.did)(Did::Shut),
            Some(Target::Item(i)) => (self.did)(Did::Held(i as u32)),
            _ => {}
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
            DRAW => &|| state.draw(hwnd).unwrap_or_else(|_| state.laid.borrow_mut().of = None),
            PRESS => &|| state.click(Some(Target::Item(w.0))),
            WM_LBUTTONUP => &|| state.click(state.at(l)),
            WM_RBUTTONUP => &|| state.click_other(state.at(l)),
            WM_MOUSEWHEEL => &|| state.wheel((w.0 >> 16) as i16 as i32),
            WM_DPICHANGED | MOVED => &|| (state.did)(Did::Moved),
            _ => return DefWindowProcW(hwnd, message, w, l),
        };
        let _ = guard(|| {
            does();
            Ok(())
        });
        LRESULT(0)
    }
}
