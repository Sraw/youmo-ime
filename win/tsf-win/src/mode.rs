//! The 中 or 英 by the clock: the language bar's input mode item, which the taskbar shows for the text service in use.

use crate::guard;
use crate::module::{self, Alive, Here};
use crate::register::SERVICE;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use windows::Win32::Foundation::{COLORREF, E_INVALIDARG, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::{
    ANTIALIASED_QUALITY, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CLIP_DEFAULT_PRECIS, CreateBitmap, CreateCompatibleDC,
    CreateDIBSection, CreateFontW, DEFAULT_CHARSET, DEFAULT_PITCH, DIB_RGB_COLORS, DeleteDC, DeleteObject, FW_NORMAL,
    GdiFlush, GetTextExtentPoint32W, HDC, OUT_DEFAULT_PRECIS, SelectObject, SetBkMode, SetTextColor, TRANSPARENT,
    TextOutW,
};
use windows::Win32::Graphics::Gdi::{COLOR_WINDOWTEXT, GetSysColor};
use windows::Win32::System::Ole::CONNECT_E_ADVISELIMIT;
use windows::Win32::System::Ole::CONNECT_E_NOCONNECTION;
use windows::Win32::System::Registry::HKEY_CURRENT_USER;
use windows::Win32::UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW};
use windows::Win32::UI::TextServices::{
    GUID_LBI_INPUTMODE, ITfLangBarItem, ITfLangBarItem_Impl, ITfLangBarItemButton, ITfLangBarItemButton_Impl,
    ITfLangBarItemSink, ITfMenu, ITfSource, ITfSource_Impl, TF_LANGBARITEMINFO, TF_LBI_CLK_LEFT, TF_LBI_ICON,
    TF_LBI_STYLE_BTN_BUTTON, TF_LBI_STYLE_SHOWNINTRAY, TF_LBI_STYLE_TEXTCOLORICON, TF_LBI_TOOLTIP, TfLBIClick,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateIconIndirect, CreateWindowExW, DefWindowProcW, DestroyWindow, GWLP_USERDATA, GWLP_WNDPROC, GetSystemMetrics,
    GetWindowLongPtrW, HICON, ICONINFO, SM_CXSMICON, SPI_GETHIGHCONTRAST, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
    SetWindowLongPtrW, SystemParametersInfoW, WM_SETTINGCHANGE, WM_SYSCOLORCHANGE, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    WS_POPUP,
};
use windows::core::{BOOL, BSTR, ComObject, GUID, IUnknown, Interface, PCWSTR, Ref, Result, implement, w};
use youmo_win_common::registry::{Key, View};

// the one connection there can be
const COOKIE: u32 = 1;

/// What the user did with it.
#[derive(Clone, Copy)]
pub enum Pressed {
    Turned,
    /// The menu is asked for, here on the screen, and what it is to leave free.
    Menu(POINT, Option<RECT>),
}

type Click = Rc<dyn Fn(Pressed)>;

#[implement(ITfLangBarItemButton, ITfLangBarItem, ITfSource, Agile = false)]
pub struct Mode {
    chinese: Here<Cell<bool>>,
    sink: Here<RefCell<Option<ITfLangBarItemSink>>>,
    clicked: Here<RefCell<Option<Click>>>,
    // the glyph's colour last told, 0x00bbggrr
    colour: Here<Cell<u32>>,
    _alive: Alive,
}

impl Mode {
    pub fn new() -> Mode {
        Mode {
            chinese: Here::new(Cell::new(true)),
            sink: Here::new(RefCell::default()),
            clicked: Here::new(RefCell::default()),
            colour: Here::new(Cell::new(taskbar_text())),
            _alive: Alive::new(),
        }
    }

    /// What a click does; None: nothing any more.
    pub fn on_click(&self, does: Option<Click>) {
        let before = self.clicked.replace(does);
        drop(before);
    }

    pub fn chinese(&self) -> bool {
        self.chinese.get()
    }

    pub fn set(&self, chinese: bool) {
        let turned = self.chinese.replace(chinese) != chinese;
        // a taskbar turned light or dark while no window of ours heard it; read on a turn alone, not on every key
        if turned && !self.recoloured() {
            self.update();
        }
    }

    /// The taskbar may have turned light or dark: the icon is drawn anew where its colour changed.
    pub fn recoloured(&self) -> bool {
        let now = taskbar_text();
        let changed = self.colour.replace(now) != now;
        if changed {
            self.update();
        }
        changed
    }

    #[cfg(test)]
    pub fn drawn_in_another_colour(&self) {
        self.colour.set(!taskbar_text() & 0xff_ffff);
    }

    fn update(&self) {
        let sink = self.sink.borrow().clone();
        if let Some(sink) = sink {
            // SAFETY: the taskbar's own sink; it asks for the icon anew.
            let _ = unsafe { sink.OnUpdate(TF_LBI_ICON | TF_LBI_TOOLTIP) };
        }
    }

    fn name(&self) -> &'static str {
        if self.chinese.get() { "中" } else { "英" }
    }
}

impl ITfLangBarItem_Impl for Mode_Impl {
    fn GetInfo(&self, info: *mut TF_LANGBARITEMINFO) -> Result<()> {
        guard(|| {
            let mut description = [0; 32];
            for (to, from) in description.iter_mut().zip("幽默输入法".encode_utf16()) {
                *to = from;
            }
            // SAFETY: null is refused; else TSF's own structure.
            let info = unsafe { info.as_mut() }.ok_or(E_INVALIDARG)?;
            *info = TF_LANGBARITEMINFO {
                clsidService: SERVICE,
                guidItem: GUID_LBI_INPUTMODE,
                dwStyle: TF_LBI_STYLE_BTN_BUTTON | TF_LBI_STYLE_SHOWNINTRAY | TF_LBI_STYLE_TEXTCOLORICON,
                ulSort: 0,
                szDescription: description,
            };
            Ok(())
        })
    }

    fn GetStatus(&self) -> Result<u32> {
        Ok(0)
    }

    fn Show(&self, _: BOOL) -> Result<()> {
        Ok(())
    }

    fn GetTooltipString(&self) -> Result<BSTR> {
        guard(|| Ok(BSTR::from(if self.chinese.get() { "中文" } else { "英文" })))
    }
}

impl ITfLangBarItemButton_Impl for Mode_Impl {
    fn OnClick(&self, button: TfLBIClick, at: &POINT, area: *const RECT) -> Result<()> {
        guard(|| {
            let does = self.clicked.borrow().clone();
            // SAFETY: null where Windows does not say.
            let area = unsafe { area.as_ref() }.copied();
            if let Some(does) = does {
                does(if button == TF_LBI_CLK_LEFT { Pressed::Turned } else { Pressed::Menu(*at, area) });
            }
            Ok(())
        })
    }

    fn InitMenu(&self, _: Ref<ITfMenu>) -> Result<()> {
        Ok(())
    }

    fn OnMenuSelect(&self, _: u32) -> Result<()> {
        Ok(())
    }

    fn GetIcon(&self) -> Result<HICON> {
        // SAFETY: a metric by its index.
        guard(|| draw(self.name(), unsafe { GetSystemMetrics(SM_CXSMICON) }.max(16), self.colour.get()))
    }

    fn GetText(&self) -> Result<BSTR> {
        guard(|| Ok(BSTR::from(self.name())))
    }
}

impl ITfSource_Impl for Mode_Impl {
    fn AdviseSink(&self, id: *const GUID, sink: Ref<IUnknown>) -> Result<u32> {
        guard(|| {
            // SAFETY: null is refused.
            if unsafe { id.as_ref() } != Some(&ITfLangBarItemSink::IID) || self.sink.borrow().is_some() {
                return Err(CONNECT_E_ADVISELIMIT.into());
            }
            *self.sink.borrow_mut() = Some(sink.ok()?.cast()?);
            Ok(COOKIE)
        })
    }

    fn UnadviseSink(&self, cookie: u32) -> Result<()> {
        guard(|| {
            // taken out of the borrow before it is let go
            let sink = if cookie == COOKIE { self.sink.take() } else { None };
            sink.map(|_| ()).ok_or(CONNECT_E_NOCONNECTION.into())
        })
    }
}

/// Hears the taskbar turn light or dark, or high contrast, while the focus stays where it is: the taskbar keeps the icon
/// it was given, and Windows tells top-level windows alone. One of its own, never shown: the candidates' is not there
/// before the first letter.
pub struct Ear {
    hwnd: HWND,
    // the class's own, which frees what it made
    procedure: isize,
    _mode: Rc<ComObject<Mode>>,
}

impl Ear {
    pub fn new(mode: ComObject<Mode>) -> Result<Ear> {
        let mode = Rc::new(mode);
        let style = WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
        // SAFETY: the mode outlives the window, which is destroyed first (Drop), before this DLL goes with its procedure.
        // The class is the system's, so none of ours has to be taken back.
        let (hwnd, procedure) = unsafe {
            let module = module::handle()?.into();
            let hwnd =
                CreateWindowExW(style, w!("STATIC"), w!(""), WS_POPUP, 0, 0, 0, 0, None, None, Some(module), None)?;
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, Rc::as_ptr(&mode) as _);
            (hwnd, SetWindowLongPtrW(hwnd, GWLP_WNDPROC, hears as *const () as _) as isize)
        };
        Ok(Ear { hwnd, procedure, _mode: mode })
    }
}

impl Drop for Ear {
    fn drop(&mut self) {
        // SAFETY: our own window, on its thread.
        unsafe {
            SetWindowLongPtrW(self.hwnd, GWLP_WNDPROC, self.procedure as _);
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

unsafe extern "system" fn hears(hwnd: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // SAFETY: the pointer is the mode while the window is there, and counted here, as drawing it anew can end the window;
    // a setting's name is null or a string.
    unsafe {
        let themed = match message {
            WM_SETTINGCHANGE => {
                l.0 != 0 && PCWSTR(l.0 as *const u16).to_string().is_ok_and(|n| n == "ImmersiveColorSet")
            }
            // high contrast turned on or off
            WM_SYSCOLORCHANGE => true,
            _ => false,
        };
        let mode = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const ComObject<Mode>;
        if themed && !mode.is_null() {
            Rc::increment_strong_count(mode);
            let mode = Rc::from_raw(mode);
            let _ = guard(|| Ok(mode.recoloured()));
        }
        DefWindowProcW(hwnd, message, w, l)
    }
}

/// The glyph's colour, 0x00bbggrr: the taskbar's text's. Windows 11's taskbar draws the icon as it is, whatever
/// TEXTCOLORICON says, and the taskbar is light or dark by the system's mode, not the apps'.
pub fn glyph_colour(light_taskbar: Option<bool>, high_contrast_text: Option<u32>) -> u32 {
    match (high_contrast_text, light_taskbar) {
        (Some(text), _) => text & 0xff_ffff,
        // the taskbar is dark unless told otherwise, as Windows 11 starts
        (None, Some(true)) => 0,
        (None, _) => 0xff_ffff,
    }
}

fn taskbar_text() -> u32 {
    let mut contrast = HIGHCONTRASTW { cbSize: size_of::<HIGHCONTRASTW>() as u32, ..Default::default() };
    // SAFETY: the structure with its size set, as SPI_GETHIGHCONTRAST takes it.
    let asked = unsafe {
        SystemParametersInfoW(
            SPI_GETHIGHCONTRAST,
            contrast.cbSize,
            Some((&raw mut contrast).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };
    // SAFETY: a colour by its index.
    let high = (asked.is_ok() && contrast.dwFlags.contains(HCF_HIGHCONTRASTON))
        .then(|| unsafe { GetSysColor(COLOR_WINDOWTEXT) });
    let light =
        Key::open(HKEY_CURRENT_USER, r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", View::Own)
            .ok()
            .and_then(|k| k.number("SystemUsesLightTheme"))
            .map(|n| n != 0);
    glyph_colour(light, high)
}

// The character in `colour` on nothing: drawn white on black first, so each pixel's brightness is how much of it the
// character covers, its alpha.
fn draw(text: &str, size: i32, colour: u32) -> Result<HICON> {
    let text: Vec<u16> = text.encode_utf16().collect();
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: size,
            biHeight: -size,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    // SAFETY: every object made here is deleted before it returns; the pixels are read while their bitmap lives, and
    // CreateIconIndirect copies both bitmaps.
    unsafe {
        let mut pixels = std::ptr::null_mut();
        let color = CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut pixels, None, 0)?;
        let screen: HDC = CreateCompatibleDC(None);
        let font = CreateFontW(
            -size * 15 / 16,
            0,
            0,
            0,
            FW_NORMAL.0 as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            ANTIALIASED_QUALITY,
            DEFAULT_PITCH.0.into(),
            w!("Microsoft YaHei UI"),
        );
        let (bitmap_before, font_before) = (SelectObject(screen, color.into()), SelectObject(screen, font.into()));
        SetBkMode(screen, TRANSPARENT);
        SetTextColor(screen, COLORREF(0xff_ffff));
        let mut taken = SIZE::default();
        let _ = GetTextExtentPoint32W(screen, &text, &mut taken);
        let _ = TextOutW(screen, (size - taken.cx) / 2, (size - taken.cy) / 2, &text);
        // the text may still wait to be drawn
        let _ = GdiFlush();
        for pixel in std::slice::from_raw_parts_mut(pixels.cast::<u32>(), (size * size) as usize) {
            // BGRA, not premultiplied, as an icon's pixels are
            let rgb = (colour & 0xff) << 16 | (colour & 0xff00) | (colour >> 16 & 0xff);
            *pixel = (*pixel & 0xff) << 24 | rgb;
        }
        SelectObject(screen, font_before);
        SelectObject(screen, bitmap_before);
        let mask = CreateBitmap(size, size, 1, 1, None);
        let icon =
            CreateIconIndirect(&ICONINFO { fIcon: true.into(), hbmMask: mask, hbmColor: color, ..Default::default() });
        for object in [font.into(), color.into(), mask.into()] {
            let _ = DeleteObject(object);
        }
        let _ = DeleteDC(screen);
        icon
    }
}

#[cfg(test)]
mod tests {
    use super::glyph_colour;

    #[test]
    fn the_glyph_is_white_on_a_dark_taskbar_black_on_a_light_one_and_high_contrasts_own_text() {
        assert_eq!(glyph_colour(Some(false), None), 0xff_ffff);
        assert_eq!(glyph_colour(Some(true), None), 0);
        assert_eq!(glyph_colour(None, None), 0xff_ffff, "Windows 11's taskbar starts dark");
        assert_eq!(glyph_colour(Some(false), Some(0x00_ffff)), 0x00_ffff);
        assert_eq!(glyph_colour(Some(true), Some(0xff00_0000 | 0xff_ffff)), 0xff_ffff);
    }
}
