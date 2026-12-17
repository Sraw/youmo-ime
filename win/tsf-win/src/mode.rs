//! The 中 or 英 by the clock: the language bar's input mode item, which the taskbar shows for the text service in use.

use crate::guard;
use crate::module::{Alive, Here};
use crate::register::SERVICE;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use windows::Win32::Foundation::{COLORREF, E_INVALIDARG, POINT, RECT, SIZE};
use windows::Win32::Graphics::Gdi::{
    ANTIALIASED_QUALITY, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CLIP_DEFAULT_PRECIS, CreateBitmap, CreateCompatibleDC,
    CreateDIBSection, CreateFontW, DEFAULT_CHARSET, DEFAULT_PITCH, DIB_RGB_COLORS, DeleteDC, DeleteObject, FW_NORMAL,
    GdiFlush, GetTextExtentPoint32W, HDC, OUT_DEFAULT_PRECIS, SelectObject, SetBkMode, SetTextColor, TRANSPARENT,
    TextOutW,
};
use windows::Win32::System::Ole::CONNECT_E_ADVISELIMIT;
use windows::Win32::System::Ole::CONNECT_E_NOCONNECTION;
use windows::Win32::UI::TextServices::{
    GUID_LBI_INPUTMODE, ITfLangBarItem, ITfLangBarItem_Impl, ITfLangBarItemButton, ITfLangBarItemButton_Impl,
    ITfLangBarItemSink, ITfMenu, ITfSource, ITfSource_Impl, TF_LANGBARITEMINFO, TF_LBI_CLK_LEFT, TF_LBI_ICON,
    TF_LBI_STYLE_BTN_BUTTON, TF_LBI_STYLE_SHOWNINTRAY, TF_LBI_STYLE_TEXTCOLORICON, TF_LBI_TOOLTIP, TfLBIClick,
};
use windows::Win32::UI::WindowsAndMessaging::{CreateIconIndirect, GetSystemMetrics, HICON, ICONINFO, SM_CXSMICON};
use windows::core::{BOOL, BSTR, GUID, IUnknown, Interface, Ref, Result, implement, w};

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
    _alive: Alive,
}

impl Mode {
    pub fn new() -> Mode {
        Mode {
            chinese: Here::new(Cell::new(true)),
            sink: Here::new(RefCell::default()),
            clicked: Here::new(RefCell::default()),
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
        if self.chinese.replace(chinese) != chinese {
            let sink = self.sink.borrow().clone();
            if let Some(sink) = sink {
                // SAFETY: the taskbar's own sink; it asks for the icon anew.
                let _ = unsafe { sink.OnUpdate(TF_LBI_ICON | TF_LBI_TOOLTIP) };
            }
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
        guard(|| draw(self.name(), unsafe { GetSystemMetrics(SM_CXSMICON) }.max(16)))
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

// The character in black on nothing, which the taskbar turns to its own text's colour (TEXTCOLORICON): drawn white on
// black, so each pixel's brightness is how much of it the character covers.
fn draw(text: &str, size: i32) -> Result<HICON> {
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
            *pixel = (*pixel & 0xff) << 24;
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
