//! Kotlin `RasterIcon`: a theme's PNG or WebP, its size read from its header without decoding a pixel.
pub const MAX_SIDE: i32 = 256;
pub const MAX_BYTES: usize = 128 * 1024;
pub const MAX_STICKER_SIDE: i32 = 512;
pub const MAX_STICKER_BYTES: usize = 256 * 1024;
pub const MAX_STICKERS: usize = 120;

/// A file name of a raster image, by its suffix; anything else an icon names is SVG.
pub fn named(file: &str) -> bool {
    [".png", ".webp"].iter().any(|t| {
        file.len() >= t.len()
            && file.is_char_boundary(file.len() - t.len())
            && file[file.len() - t.len()..].eq_ignore_ascii_case(t)
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Header {
    pub width: i32,
    pub height: i32,
    pub animated: bool,
}

/// None: neither a PNG nor a WebP, cut short, or a side not positive.
pub fn header(b: &[u8]) -> Option<Header> {
    png(b).or_else(|| webp(b)).filter(|h| h.width > 0 && h.height > 0)
}

pub fn icon_problem(b: &[u8]) -> Option<String> {
    problem(b, MAX_SIDE, MAX_BYTES)
}

pub fn sticker_problem(b: &[u8]) -> Option<String> {
    problem(b, MAX_STICKER_SIDE, MAX_STICKER_BYTES)
}

fn problem(b: &[u8], side: i32, bytes: usize) -> Option<String> {
    let Some(h) = header(b) else { return Some("not a PNG or WebP image".into()) };
    if h.animated {
        Some("an animated WebP: only a still image is drawn".into())
    } else if h.width.max(h.height) > side {
        Some(format!("{}×{} px, over {side} px a side", h.width, h.height))
    } else if b.len() > bytes {
        Some(format!("{} KB, over {} KB", b.len() / 1024, bytes / 1024))
    } else {
        None
    }
}

const PNG: [u8; 8] = [0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A];

fn u(b: &[u8], at: usize) -> i32 {
    b[at] as i32
}

fn ascii(b: &[u8], at: usize) -> [u8; 4] {
    [b[at], b[at + 1], b[at + 2], b[at + 3]]
}

fn be(b: &[u8], at: usize) -> i32 {
    (u(b, at) << 24) | (u(b, at + 1) << 16) | (u(b, at + 2) << 8) | u(b, at + 3)
}

fn le16(b: &[u8], at: usize) -> i32 {
    u(b, at) | (u(b, at + 1) << 8)
}

fn le24(b: &[u8], at: usize) -> i32 {
    le16(b, at) | (u(b, at + 2) << 16)
}

fn png(b: &[u8]) -> Option<Header> {
    if b.len() < 24 || b[..8] != PNG || &ascii(b, 12) != b"IHDR" {
        return None;
    }
    Some(Header { width: be(b, 16), height: be(b, 20), animated: false })
}

fn webp(b: &[u8]) -> Option<Header> {
    if b.len() < 20 || &ascii(b, 0) != b"RIFF" || &ascii(b, 8) != b"WEBP" {
        return None;
    }
    let data = 20;
    match &ascii(b, 12) {
        b"VP8 " => (b.len() >= data + 10).then(|| Header {
            width: le16(b, data + 6) & 0x3FFF,
            height: le16(b, data + 8) & 0x3FFF,
            animated: false,
        }),
        b"VP8L" => {
            if b.len() < data + 5 || u(b, data) != 0x2F {
                return None;
            }
            let bits =
                (u(b, data + 1) | (u(b, data + 2) << 8) | (u(b, data + 3) << 16) | (u(b, data + 4) << 24)) as u32;
            Some(Header {
                width: (bits & 0x3FFF) as i32 + 1,
                height: ((bits >> 14) & 0x3FFF) as i32 + 1,
                animated: false,
            })
        }
        b"VP8X" => (b.len() >= data + 10).then(|| Header {
            width: le24(b, data + 4) + 1,
            height: le24(b, data + 7) + 1,
            animated: (u(b, data) & 0x02) != 0,
        }),
        _ => None,
    }
}
