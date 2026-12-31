//! mic.rs' own tests: the program's are not run, as it has some of ffi-ohos in it.
#![allow(dead_code)]

#[path = "../src/mic.rs"]
mod mic;

use youmo_desk_voice::guard::Close;
use youmo_desk_voice::line::Said;

pub enum Heard {
    Sound(u32, Vec<i16>),
    Closed(u32, Option<Close>),
    Failed(u32, String),
    Lost(u32, &'static str),
    Shut,
}

fn now_ms() -> u64 {
    0
}

fn tell(_: u32, _: &Said) {}
