//! `skin/`: another input method's skin (Sogou, Baidu, iFlytek, FlorisBoard, Trime) made a theme 4.0 pack. A skin is
//! hostile input: every length and coordinate in it is held to the files there, an image decoded only within
//! [limits::MAX_IMAGE_PIXELS], and no name in it becomes a file's name.

// a hostile skin's panic is caught (converter, layout_writer); under abort it would end the input method's process. The
// web's wasm has no unwinding: there a panic traps and the page goes on with a new instance
#[cfg(all(panic = "abort", not(target_arch = "wasm32")))]
compile_error!("skin/ catches a hostile skin's panics with catch_unwind: build with panic = \"unwind\"");

pub mod baidu;
pub mod baidu_bda;
pub mod baidu_names;
pub mod converter;
pub mod files;
pub mod floris;
pub mod icons;
pub mod json;
pub mod layout_writer;
pub mod look;
pub mod patch;
pub mod pixels;
pub mod proto_wire;
pub mod rime_compose;
pub mod sogou;
pub mod sogou_container;
pub mod sogou_diy;
pub mod sound;
pub mod text;
pub mod theme;
pub mod trime;
pub mod xunfei;
pub mod xunfei_own;
pub mod yaml;

pub use look::{Reason, SkinError, format, limits};
