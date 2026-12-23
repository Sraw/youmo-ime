//! The window's drawing steps into its own bitmap, by Direct2D and DirectWrite: a window of one's own alpha has its
//! corners and its shadow the same on every Windows.

use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::c_void;
use windows::Win32::Foundation::{COLORREF, HWND, POINT, RECT, SIZE};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D_RECT_F, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_OPEN,
    D2D1_PIXEL_FORMAT,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT, D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_RENDER_TARGET_PROPERTIES,
    D2D1_RENDER_TARGET_TYPE_SOFTWARE, D2D1_ROUNDED_RECT, D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE, D2D1CreateFactory,
    ID2D1DCRenderTarget, ID2D1Factory, ID2D1SolidColorBrush,
};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT,
    DWRITE_LINE_METRICS, DWRITE_TEXT_METRICS, DWRITE_WORD_WRAPPING_NO_WRAP, DWriteCreateFactory, IDWriteFactory,
    IDWriteTextLayout,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION, CreateCompatibleDC,
    CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, HBITMAP, HDC, SelectObject,
};
use windows::Win32::UI::WindowsAndMessaging::{ULW_ALPHA, UpdateLayeredWindow};
use windows::core::{PCWSTR, Result, w};
use windows_numerics::Vector2;
use youmo_board::candidate_window::Window;
use youmo_scene::engine::measure::{TextMeasurer, TextMetrics};
use youmo_scene::scene::{Op, TextOp};
use youmo_scene::shape::{PathOp, Rect, Shape};
use youmo_scene::theme::Argb;

const FONT: PCWSTR = w!("Microsoft YaHei UI");
// texts kept as laid out: a page's, its labels and those of the pages just before
const KEPT: usize = 256;

type Laid = HashMap<(String, i32, u64), Line>;

/// Measures text and keeps it as laid out, for the drawing.
pub struct Pen {
    d2d: ID2D1Factory,
    write: IDWriteFactory,
    laid: RefCell<Laid>,
}

#[derive(Clone)]
struct Line {
    layout: IDWriteTextLayout,
    width: f32,
    height: f32,
    baseline: f32,
}

impl Pen {
    pub fn new() -> Result<Pen> {
        // SAFETY: plain factory calls.
        unsafe {
            Ok(Pen {
                d2d: D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?,
                write: DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?,
                laid: RefCell::default(),
            })
        }
    }

    fn line(&self, text: &str, weight: i32, size: f64) -> Result<Line> {
        let key = (text.to_owned(), weight, size.to_bits());
        if let Some(line) = self.laid.borrow().get(&key) {
            return Ok(line.clone());
        }
        let units: Vec<u16> = text.encode_utf16().collect();
        // SAFETY: the text's length goes with it; out parameters.
        let line = unsafe {
            let (style, stretch) = (DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL);
            let weight = DWRITE_FONT_WEIGHT(weight.clamp(1, 999));
            let format = self.write.CreateTextFormat(FONT, None, weight, style, stretch, size as f32, w!("zh-CN"))?;
            format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            let layout = self.write.CreateTextLayout(&units, &format, f32::MAX, f32::MAX)?;
            let mut all = DWRITE_TEXT_METRICS::default();
            layout.GetMetrics(&mut all)?;
            let (mut first, mut lines) = ([DWRITE_LINE_METRICS::default()], 0);
            layout.GetLineMetrics(Some(&mut first), &mut lines)?;
            let width = all.widthIncludingTrailingWhitespace;
            Line { layout, width, height: all.height, baseline: first[0].baseline }
        };
        let mut laid = self.laid.borrow_mut();
        if laid.len() >= KEPT {
            laid.clear();
        }
        laid.insert(key, line.clone());
        Ok(line)
    }
}

impl TextMeasurer for Pen {
    // a text that cannot be laid out takes no room, and is not drawn
    fn measure(&self, text: &str, _: &str, weight: i32, size: f64) -> TextMetrics {
        self.line(text, weight, size).map_or(
            TextMetrics { advance: 0.0, ink: Rect::default(), top: 0.0, bottom: 0.0 },
            |l| TextMetrics {
                advance: l.width.into(),
                ink: Rect::default(),
                top: f64::from(-l.baseline),
                bottom: f64::from(l.height - l.baseline),
            },
        )
    }
}

/// The bitmap a window is drawn in, with what draws in it.
pub struct Canvas {
    target: ID2D1DCRenderTarget,
    brush: ID2D1SolidColorBrush,
    memory: HDC,
    bitmap: HBITMAP,
    size: (i32, i32),
}

impl Canvas {
    pub fn new(pen: &Pen, size: (i32, i32)) -> Result<Canvas> {
        // Without the display adapter: in a sandboxed program there may be none to have, and the others are spared
        // loading Direct3D for one small row.
        let properties = D2D1_RENDER_TARGET_PROPERTIES {
            r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: 96.0,
            dpiY: 96.0,
            ..Default::default()
        };
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: size.0,
                biHeight: -size.1,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        // SAFETY: plain factory calls; the bitmap and its context go with the canvas (Drop).
        unsafe {
            let target = pen.d2d.CreateDCRenderTarget(&properties)?;
            // what ClearType has beside the letters is of a colour behind them, which a window of its own alpha has not
            target.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            let brush = target.CreateSolidColorBrush(&D2D1_COLOR_F::default(), None)?;
            let mut pixels: *mut c_void = std::ptr::null_mut();
            let bitmap = CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut pixels, None, 0)?;
            let memory = CreateCompatibleDC(None);
            SelectObject(memory, bitmap.into());
            Ok(Canvas { target, brush, memory, bitmap, size })
        }
    }

    /// Whether a window of `size` can be drawn in it, without being far too large for it.
    pub fn fits(&self, size: (i32, i32)) -> bool {
        let fits = |has: i32, wants: i32| wants <= has && has <= 4 * wants.max(256);
        fits(self.size.0, size.0) && fits(self.size.1, size.1)
    }

    /// Draws `window`, and puts it on the screen with its own corner, the shadow's, at `at`.
    pub fn draw(&self, pen: &Pen, window: &Window, hwnd: HWND, at: POINT, (width, height): (i32, i32)) -> Result<()> {
        // SAFETY: the window's own bitmap and target, on its thread.
        unsafe {
            let t = &self.target;
            t.BindDC(self.memory, &RECT { left: 0, top: 0, right: width, bottom: height })?;
            t.BeginDraw();
            t.Clear(None);
            let m = window.margin as f32;
            t.SetTransform(&windows_numerics::Matrix3x2::translation(m, m));
            let drawn: Result<()> = window.ops.iter().try_for_each(|op| self.op(pen, op));
            t.EndDraw(None, None)?;
            drawn?;
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                SourceConstantAlpha: 255,
                AlphaFormat: AC_SRC_ALPHA as u8,
                ..Default::default()
            };
            let (size, from) = (SIZE { cx: width, cy: height }, POINT::default());
            let (memory, none) = (Some(self.memory), COLORREF(0));
            UpdateLayeredWindow(hwnd, None, Some(&at), Some(&size), memory, Some(&from), none, Some(&blend), ULW_ALPHA)
        }
    }

    fn color(&self, c: Argb) -> &ID2D1SolidColorBrush {
        let part = |v: i32| v as f32 / 255.0;
        let color = D2D1_COLOR_F { r: part(c.red()), g: part(c.green()), b: part(c.blue()), a: part(c.alpha()) };
        // SAFETY: a colour by its value.
        unsafe { self.brush.SetColor(&color) };
        &self.brush
    }

    // SAFETY: between BeginDraw and EndDraw.
    unsafe fn op(&self, pen: &Pen, op: &Op) -> Result<()> {
        // SAFETY: as above.
        unsafe {
            let t = &self.target;
            match op {
                Op::Fill { shape: Shape::Rect(r, corners), color, .. } => {
                    t.FillRoundedRectangle(&rounded(r, corners[0]), self.color(*color));
                }
                Op::Stroke { shape: Shape::Rect(r, corners), width, color } => {
                    t.DrawRoundedRectangle(&rounded(r, corners[0]), self.color(*color), *width as f32, None);
                }
                Op::Stroke { shape: Shape::Path(path), width, color } => {
                    let geometry = pen.d2d.CreatePathGeometry()?;
                    let sink = geometry.Open()?;
                    let mut open = false;
                    for step in path {
                        match *step {
                            PathOp::MoveTo(x, y) => {
                                if std::mem::replace(&mut open, true) {
                                    sink.EndFigure(D2D1_FIGURE_END_OPEN);
                                }
                                sink.BeginFigure(Vector2 { x: x as f32, y: y as f32 }, D2D1_FIGURE_BEGIN_HOLLOW);
                            }
                            PathOp::LineTo(x, y) => sink.AddLine(Vector2 { x: x as f32, y: y as f32 }),
                            PathOp::Close => {}
                        }
                    }
                    if open {
                        sink.EndFigure(D2D1_FIGURE_END_OPEN);
                    }
                    sink.Close()?;
                    t.DrawGeometry(&geometry, self.color(*color), *width as f32, None);
                }
                Op::Shadow { shape: Shape::Rect(r, corners), blur, color } => {
                    // a ring for each px, each fainter than the one inside it
                    let rings = blur.ceil() as i32;
                    for i in 0..rings {
                        let out = f64::from(i) + 0.5;
                        let left = 1.0 - out / blur;
                        let alpha = (f64::from(color.alpha()) * left * left).round() as i32;
                        let faint = Argb::of(alpha, color.red(), color.green(), color.blue());
                        let ring = rounded(&r.inset(-out, -out, -out, -out), corners[0] + out);
                        t.DrawRoundedRectangle(&ring, self.color(faint), 1.0, None);
                    }
                }
                Op::Text(text) => self.text(pen, text),
                // none of the layout's
                _ => {}
            }
        }
        Ok(())
    }

    // SAFETY: between BeginDraw and EndDraw.
    unsafe fn text(&self, pen: &Pen, t: &TextOp) {
        // one text that cannot be laid out is left out, not the whole window with it
        let Ok(line) = pen.line(&t.text, t.weight, t.size) else { return };
        let at = Vector2 { x: t.x as f32, y: (t.baseline as f32 - line.baseline).round() };
        let options = D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT;
        // SAFETY: as above.
        unsafe { self.target.DrawTextLayout(at, &line.layout, self.color(t.color), options) };
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        // SAFETY: made here; the context goes first, as it has the bitmap selected.
        unsafe {
            let _ = DeleteDC(self.memory);
            let _ = DeleteObject(self.bitmap.into());
        }
    }
}

fn rounded(r: &Rect, radius: f64) -> D2D1_ROUNDED_RECT {
    let [left, top, right, bottom] = [r.left, r.top, r.right, r.bottom].map(|v| v as f32);
    D2D1_ROUNDED_RECT { rect: D2D_RECT_F { left, top, right, bottom }, radiusX: radius as f32, radiusY: radius as f32 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_text_of_one_line_is_laid_out() {
        let pen = Pen::new().unwrap();
        assert!(pen.line("一 二", 400, 14.0).is_ok());
        for broken in ["一\u{2028}二", "一\u{2029}二", "一\n二"] {
            assert!(pen.line(broken, 400, 14.0).is_err(), "{broken:?}");
            assert_eq!(pen.measure(broken, "", 400, 14.0).advance, 0.0);
        }
    }
}
