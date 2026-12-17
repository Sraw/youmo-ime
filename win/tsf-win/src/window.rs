//! The candidate window: one row under the composition, drawn with Direct2D. It never takes the focus.

use crate::{guard, module};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::{Mutex, PoisonError};
use std::time::Instant;
use windows::Win32::Foundation::{D2DERR_RECREATE_TARGET, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Direct2D::Common::{D2D_RECT_F, D2D1_ALPHA_MODE_IGNORE, D2D1_COLOR_F, D2D1_PIXEL_FORMAT};
use windows::Win32::Graphics::Direct2D::{
    D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT, D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_RENDER_TARGET_PROPERTIES,
    D2D1_RENDER_TARGET_TYPE_SOFTWARE, D2D1CreateFactory, ID2D1DCRenderTarget, ID2D1Factory, ID2D1SolidColorBrush,
};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT_NORMAL,
    DWRITE_TEXT_METRICS, DWRITE_WORD_WRAPPING_NO_WRAP, DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat,
    IDWriteTextLayout,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::{
    BeginPaint, EndPaint, GetMonitorInfoW, HDC, InvalidateRect, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromRect,
    MonitorFromWindow, PAINTSTRUCT,
};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    CREATESTRUCTW, CS_IME, CreateWindowExW, DefWindowProcW, DestroyWindow, GWLP_USERDATA, GetWindowLongPtrW,
    HWND_TOPMOST, IDC_ARROW, IsWindowVisible, LoadCursorW, MA_NOACTIVATE, RegisterClassExW, SW_HIDE, SWP_NOACTIVATE,
    SWP_NOSIZE, SWP_NOZORDER, SWP_SHOWWINDOW, SetWindowLongPtrW, SetWindowPos, ShowWindow, UnregisterClassW,
    WINDOW_EX_STYLE, WM_LBUTTONUP, WM_MOUSEACTIVATE, WM_NCCREATE, WM_PAINT, WNDCLASSEXW, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};
use windows::core::{PCWSTR, Result, w};
use windows_numerics::Vector2;
use youmo_wire::message::Shown;

const CLASS: PCWSTR = w!("YoumoCandidates");
// how many of them there are, on all of the program's threads
static WINDOWS: Mutex<usize> = Mutex::new(0);
const FONT: PCWSTR = w!("Microsoft YaHei UI");

// all in pixels at 96 dpi
const TEXT: f32 = 16.0;
const LABEL: f32 = 12.0;
const PAD: f32 = 8.0;
const GAP: f32 = 4.0;
// between the composition and the window
const APART: i32 = 4;

const PAPER: D2D1_COLOR_F = gray(1.0);
const EDGE: D2D1_COLOR_F = gray(0.78);
const INK: D2D1_COLOR_F = gray(0.1);
const FAINT: D2D1_COLOR_F = gray(0.45);
const CHOSEN: D2D1_COLOR_F = D2D1_COLOR_F { r: 0.86, g: 0.92, b: 0.99, a: 1.0 };

const fn gray(v: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r: v, g: v, b: v, a: 1.0 }
}

/// What drawing for the first time in this program took, in microseconds.
#[derive(Clone, Copy)]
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
    pick: Box<dyn Fn(u32)>,
    row: RefCell<Row>,
    tools: Tools,
    target: RefCell<Option<Target>>,
    first: Cell<Option<FirstUse>>,
    painted: Cell<bool>,
}

struct Tools {
    d2d: ID2D1Factory,
    write: IDWriteFactory,
    text: IDWriteTextFormat,
    label: IDWriteTextFormat,
}

struct Target {
    target: ID2D1DCRenderTarget,
    dpi: f32,
    ink: ID2D1SolidColorBrush,
    faint: ID2D1SolidColorBrush,
    edge: ID2D1SolidColorBrush,
    chosen: ID2D1SolidColorBrush,
}

// laid out, left to right
#[derive(Default)]
struct Row {
    pieces: Vec<Piece>,
    // one for each candidate, left and right
    cells: Vec<(f32, f32)>,
    highlighted: Option<usize>,
    width: f32,
    height: f32,
}

struct Piece {
    layout: IDWriteTextLayout,
    x: f32,
    y: f32,
    faint: bool,
}

impl Window {
    /// `pick` gets the place of the candidate clicked.
    pub fn new(owner: Option<HWND>, pick: impl Fn(u32) + 'static) -> Result<Window> {
        let start = Instant::now();
        let tools = Tools::new()?;
        let factories = start.elapsed().as_micros();
        let state = Rc::new(State {
            pick: Box::new(pick),
            row: RefCell::default(),
            tools,
            target: RefCell::default(),
            first: Cell::new(Some(FirstUse { factories, measured: 0, painted: 0 })),
            painted: Cell::new(false),
        });
        let instance = HINSTANCE::from(module::handle()?);
        let class = Class::new(instance)?;
        // SAFETY: the state outlives the window, which is destroyed first (Drop).
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WINDOW_EX_STYLE(0),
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
        Ok(Window { hwnd, owner, state, _class: class })
    }

    pub fn owner(&self) -> Option<HWND> {
        self.owner
    }

    /// Under `at`, the composition on the screen, or over it where there is no room below.
    pub fn show(&self, shown: &Shown, at: &RECT) -> Result<()> {
        // SAFETY: our own window; the monitor's structure carries its size.
        unsafe {
            let on = MonitorFromRect(at, MONITOR_DEFAULTTONEAREST);
            if on != MonitorFromWindow(self.hwnd, MONITOR_DEFAULTTONEAREST) {
                // its dpi is the one of the monitor it is on
                let how = SWP_NOACTIVATE | SWP_NOSIZE | SWP_NOZORDER;
                SetWindowPos(self.hwnd, None, at.left, at.top, 0, 0, how)?;
            }
            let dpi = GetDpiForWindow(self.hwnd).max(96) as f32;
            let start = Instant::now();
            let row = self.state.tools.lay_out(shown)?;
            if let Some(first) = self.state.first.get().filter(|f| f.measured == 0) {
                self.state.first.set(Some(FirstUse { measured: start.elapsed().as_micros(), ..first }));
            }
            let pixels = |v: f32| (v * dpi / 96.0).ceil() as i32;
            let (width, height) = (pixels(row.width), pixels(row.height));
            self.state.row.replace(row);
            let mut monitor = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            let _ = GetMonitorInfoW(on, &mut monitor);
            let work = monitor.rcWork;
            let x = at.left.min(work.right - width).max(work.left);
            let below = at.bottom + APART;
            let y = if below + height <= work.bottom { below } else { (at.top - APART - height).max(work.top) };
            SetWindowPos(self.hwnd, Some(HWND_TOPMOST), x, y, width, height, SWP_NOACTIVATE | SWP_SHOWWINDOW)?;
            let _ = InvalidateRect(Some(self.hwnd), None, false);
        }
        Ok(())
    }

    pub fn hide(&self) {
        // SAFETY: our own window.
        let _ = unsafe { ShowWindow(self.hwnd, SW_HIDE) };
    }

    #[cfg(test)]
    pub fn hwnd(&self) -> HWND {
        self.hwnd
    }

    pub fn visible(&self) -> bool {
        // SAFETY: our own window.
        unsafe { IsWindowVisible(self.hwnd) }.as_bool()
    }

    /// The first drawing's cost once it is known, told once.
    pub fn first_use(&self) -> Option<FirstUse> {
        if self.state.painted.get() { self.state.first.take() } else { None }
    }
}

impl Drop for Window {
    fn drop(&mut self) {
        // SAFETY: our own window, on its thread.
        unsafe {
            SetWindowLongPtrW(self.hwnd, GWLP_USERDATA, 0);
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

impl Tools {
    fn new() -> Result<Tools> {
        // SAFETY: plain factory calls.
        unsafe {
            let d2d = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let write: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let format = |size: f32| -> Result<IDWriteTextFormat> {
                let (weight, style) = (DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_STYLE_NORMAL);
                let f =
                    write.CreateTextFormat(FONT, None, weight, style, DWRITE_FONT_STRETCH_NORMAL, size, w!("zh-CN"))?;
                f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
                Ok(f)
            };
            let (text, label) = (format(TEXT)?, format(LABEL)?);
            Ok(Tools { d2d, write, text, label })
        }
    }

    fn lay_out(&self, shown: &Shown) -> Result<Row> {
        let mut row = Row { highlighted: shown.highlighted.map(|h| h as usize), ..Row::default() };
        let mut x = PAD;
        let mut tallest = 0.0_f32;
        let mut put = |row: &mut Row, x: &mut f32, text: &str, format: &IDWriteTextFormat, faint: bool| -> Result<()> {
            let text: Vec<u16> = text.encode_utf16().collect();
            // SAFETY: the text's length goes with it.
            let (layout, metrics) = unsafe {
                let layout = self.write.CreateTextLayout(&text, format, f32::MAX, f32::MAX)?;
                let mut metrics = DWRITE_TEXT_METRICS::default();
                layout.GetMetrics(&mut metrics)?;
                (layout, metrics)
            };
            // its height for now, to be put in the middle of the row
            row.pieces.push(Piece { layout, x: *x, y: metrics.height, faint });
            *x += metrics.widthIncludingTrailingWhitespace;
            tallest = tallest.max(metrics.height);
            Ok(())
        };
        if !shown.aux.is_empty() {
            put(&mut row, &mut x, &shown.aux, &self.label, true)?;
            x += PAD;
        }
        if !shown.tip.is_empty() {
            put(&mut row, &mut x, &shown.tip, &self.label, true)?;
            x += PAD;
        }
        for c in &shown.candidates {
            let left = x - PAD / 2.0;
            put(&mut row, &mut x, &c.label, &self.label, true)?;
            x += GAP;
            put(&mut row, &mut x, &c.text, &self.text, false)?;
            if !c.comment.is_empty() {
                x += GAP;
                put(&mut row, &mut x, &c.comment, &self.label, true)?;
            }
            row.cells.push((left, x + PAD / 2.0));
            x += PAD + GAP;
        }
        for (there, arrow) in [(shown.has_previous, "‹"), (shown.has_next, "›")] {
            if there {
                put(&mut row, &mut x, arrow, &self.text, true)?;
                x += GAP;
            }
        }
        (row.width, row.height) = (x + PAD - GAP, tallest + PAD);
        for p in &mut row.pieces {
            p.y = (row.height - p.y) / 2.0;
        }
        Ok(row)
    }
}

impl State {
    fn paint(&self, hwnd: HWND, into: HDC) -> Result<()> {
        let start = Instant::now();
        let row = self.row.borrow();
        let mut held = self.target.borrow_mut();
        // SAFETY: our own window and target, on its thread.
        unsafe {
            let dpi = GetDpiForWindow(hwnd).max(96) as f32;
            let pixels = |v: f32| (v * dpi / 96.0).ceil() as i32;
            let (right, bottom) = (pixels(row.width), pixels(row.height));
            let target = match held.take() {
                Some(t) if t.dpi == dpi => t,
                _ => Target::new(&self.tools.d2d, dpi)?,
            };
            let target = held.insert(target);
            let t = &target.target;
            t.BindDC(into, &RECT { left: 0, top: 0, right, bottom })?;
            t.BeginDraw();
            t.Clear(Some(&PAPER));
            let highlighted = row.highlighted.and_then(|h| row.cells.get(h));
            if let Some((left, right)) = highlighted {
                let cell = D2D_RECT_F { left: *left, top: PAD / 4.0, right: *right, bottom: row.height - PAD / 4.0 };
                t.FillRectangle(&cell, &target.chosen);
            }
            for p in &row.pieces {
                let ink = if p.faint { &target.faint } else { &target.ink };
                let at = Vector2 { x: p.x, y: p.y };
                t.DrawTextLayout(at, &p.layout, ink, D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT);
            }
            let (right, bottom) = (right as f32 * 96.0 / dpi - 0.5, bottom as f32 * 96.0 / dpi - 0.5);
            t.DrawRectangle(&D2D_RECT_F { left: 0.5, top: 0.5, right, bottom }, &target.edge, 1.0, None);
            if let Err(e) = t.EndDraw(None, None) {
                // the display adapter went: the next paint makes it anew
                *held = None;
                if e.code() == D2DERR_RECREATE_TARGET {
                    let _ = InvalidateRect(Some(hwnd), None, false);
                    return Ok(());
                }
                return Err(e);
            }
        }
        if !self.painted.replace(true)
            && let Some(first) = self.first.get()
        {
            self.first.set(Some(FirstUse { painted: start.elapsed().as_micros(), ..first }));
        }
        Ok(())
    }

    fn click(&self, hwnd: HWND, x: i32) {
        // SAFETY: our own window.
        let x = x as f32 * 96.0 / unsafe { GetDpiForWindow(hwnd) }.max(96) as f32;
        let hit = self.row.borrow().cells.iter().position(|(left, right)| (*left..*right).contains(&x));
        if let Some(i) = hit {
            (self.pick)(i as u32);
        }
    }
}

impl Target {
    unsafe fn new(d2d: &ID2D1Factory, dpi: f32) -> Result<Target> {
        // Into the window's own bitmap and without the display adapter: in a sandboxed program a plain window may have no
        // swap chain, and the others are spared loading Direct3D for one small row.
        let properties = D2D1_RENDER_TARGET_PROPERTIES {
            r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
            pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_IGNORE },
            dpiX: dpi,
            dpiY: dpi,
            ..Default::default()
        };
        // SAFETY: plain factory calls.
        unsafe {
            let target = d2d.CreateDCRenderTarget(&properties)?;
            let brush = |c: D2D1_COLOR_F| target.CreateSolidColorBrush(&c, None);
            let (ink, faint, edge, chosen) = (brush(INK)?, brush(FAINT)?, brush(EDGE)?, brush(CHOSEN)?);
            Ok(Target { target, dpi, ink, faint, edge, chosen })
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
        match (message, state) {
            (WM_PAINT, Some(state)) => {
                let mut paint = PAINTSTRUCT::default();
                let into = BeginPaint(hwnd, &mut paint);
                let _ = guard(|| state.paint(hwnd, into));
                let _ = EndPaint(hwnd, &paint);
                LRESULT(0)
            }
            (WM_MOUSEACTIVATE, _) => LRESULT(MA_NOACTIVATE as isize),
            (WM_LBUTTONUP, Some(state)) => {
                let at = POINT { x: i32::from(l.0 as i16), y: 0 };
                let _ = guard(|| {
                    state.click(hwnd, at.x);
                    Ok(())
                });
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, message, w, l),
        }
    }
}
