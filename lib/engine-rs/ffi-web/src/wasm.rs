//! The module's exports and imports: a request's bytes in, an answer's bytes out, the page's text sizes asked for.
#![allow(unsafe_code)]
use crate::skins::SkinPage;
use crate::web::Web;
use std::cell::RefCell;
use youmo_scene::engine::measure::{TextMeasurer, TextMetrics};
use youmo_scene::shape::Rect;

#[link(wasm_import_module = "page")]
unsafe extern "C" {
    /// The text's advance, ink (left, top, right, bottom), top and bottom written to `out`.
    fn measure(
        text: *const u8,
        text_len: usize,
        font: *const u8,
        font_len: usize,
        weight: i32,
        size: f64,
        out: *mut [f64; 7],
    );
    /// The GB18030 text's UTF-8 kept by the page: how long it is, written by [take_text].
    fn legacy_text(text: *const u8, len: usize) -> usize;
    fn take_text(out: *mut u8);
    /// Whether the question asked is past its time.
    fn late() -> i32;
    /// What a panic says, before it traps.
    fn fault(text: *const u8, len: usize);
}

struct Page;

impl TextMeasurer for Page {
    fn measure(&self, text: &str, font: &str, weight: i32, size: f64) -> TextMetrics {
        let mut m = [0.0; 7];
        // SAFETY: the page reads the two strings and writes the seven numbers before it returns
        unsafe { measure(text.as_ptr(), text.len(), font.as_ptr(), font.len(), weight, size, &mut m) };
        TextMetrics { advance: m[0], ink: Rect::new(m[1], m[2], m[3], m[4]), top: m[5], bottom: m[6] }
    }
}

impl SkinPage for Page {
    fn legacy_text(&self, bytes: &[u8]) -> String {
        // SAFETY: the page reads the bytes before it returns
        let mut text = vec![0; unsafe { legacy_text(bytes.as_ptr(), bytes.len()) }];
        // SAFETY: it writes as many as it said
        unsafe { take_text(text.as_mut_ptr()) };
        String::from_utf8(text).expect("TextEncoder's UTF-8")
    }

    fn late(&self) -> bool {
        // SAFETY: nothing is passed
        unsafe { late() != 0 }
    }
}

struct State {
    web: Web,
    request: Vec<u8>,
    answer: Vec<u8>,
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

/// Where the page writes the next request, of `len` bytes.
#[unsafe(no_mangle)]
pub extern "C" fn request(len: usize) -> *mut u8 {
    STATE.with_borrow_mut(|s| {
        let s = s.get_or_insert_with(|| {
            std::panic::set_hook(Box::new(|p| {
                let text = p.to_string();
                // SAFETY: the page reads the text before it returns
                unsafe { fault(text.as_ptr(), text.len()) }
            }));
            State { web: Web::default(), request: Vec::new(), answer: Vec::new() }
        });
        // let go first: a skin's is tens of megabytes
        (s.request, s.answer) = (Vec::new(), Vec::new());
        s.request = vec![0; len];
        s.request.as_mut_ptr()
    })
}

/// The request answered: where its bytes are, good until the next call; how many, [answer_len].
#[unsafe(no_mangle)]
pub extern "C" fn answer() -> *const u8 {
    STATE.with_borrow_mut(|s| {
        let s = s.as_mut().expect("a request");
        s.answer = s.web.answer(&s.request, &Page, &Page);
        s.answer.as_ptr()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn answer_len() -> usize {
    STATE.with_borrow(|s| s.as_ref().map_or(0, |s| s.answer.len()))
}
