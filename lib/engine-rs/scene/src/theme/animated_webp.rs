//! Kotlin `AnimatedWebp` and `ThemeAssetLimits.animated`: whether a theme's animated picture plays, by its header read
//! chunk head by chunk head, no frame decoded.
use std::io::{Read, Seek, SeekFrom};

/// Past these it is drawn still.
pub const MAX_BYTES: u64 = 4 * 1024 * 1024;
pub const MAX_SIDE: u32 = 720;
pub const MAX_FRAMES: usize = 300;
pub const MIN_FRAME_MS: u32 = 50;

/// VP8X, ICCP, ANIM, EXIF, XMP and a few unknown ones.
const OTHER_CHUNKS: usize = 64;
const RIFF_HEAD: u64 = 12;
const CHUNK_HEAD: usize = 8;
const VP8X_SIZE: usize = 10;
const ANIM_SIZE: usize = 6;
const ANMF_HEAD: usize = 16;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Header {
    pub width: u32,
    pub height: u32,
    /// each frame's time on the screen, ms
    pub delays: Vec<u32>,
    /// how many times over; 0 for ever
    pub plays: u32,
}

/// None where it is no animated WebP, is cut short, or is past a limit.
pub fn plays(file: &mut (impl Read + Seek)) -> Option<Header> {
    if file.seek(SeekFrom::End(0)).ok()? > MAX_BYTES {
        return None;
    }
    header(file).filter(|h| {
        h.width.max(h.height) <= MAX_SIDE && h.delays.len() <= MAX_FRAMES && h.delays.iter().all(|d| *d >= MIN_FRAME_MS)
    })
}

/// Counting stops past [MAX_FRAMES]; VP8X only first (libwebp's rule); padding with empty chunks is refused.
fn header(file: &mut (impl Read + Seek)) -> Option<Header> {
    let length = file.seek(SeekFrom::End(0)).ok()?;
    let head = read(file, 0)?;
    if head.len() < RIFF_HEAD as usize || !head.starts_with(b"RIFF") || &head[8..12] != b"WEBP" {
        return None;
    }
    // the RIFF's own size, the file's where it says more
    let end = length.min(CHUNK_HEAD as u64 + le(&head[4..8]) as u64);
    let mut out = Header { width: 0, height: 0, delays: Vec::new(), plays: 0 };
    let mut animated = false;
    let mut at = RIFF_HEAD;
    let mut chunks = 0;
    while at + CHUNK_HEAD as u64 <= end {
        chunks += 1;
        if chunks > MAX_FRAMES + OTHER_CHUNKS {
            return None;
        }
        let chunk = read(file, at)?;
        let size = le(chunk.get(4..CHUNK_HEAD)?);
        let data = &chunk[CHUNK_HEAD..];
        match &chunk[..4] {
            b"VP8X" => {
                if at != RIFF_HEAD || data.len() < VP8X_SIZE {
                    return None;
                }
                animated = data[0] & 0x02 != 0;
                (out.width, out.height) = (le(&data[4..7]) + 1, le(&data[7..10]) + 1);
            }
            b"ANIM" if data.len() >= ANIM_SIZE => out.plays = le(&data[4..6]),
            b"ANMF" => {
                if (size as usize) < ANMF_HEAD || data.len() < ANMF_HEAD {
                    return None;
                }
                out.delays.push(le(&data[12..15]));
                if out.delays.len() > MAX_FRAMES {
                    break;
                }
            }
            _ => {}
        }
        // a chunk's data is padded to an even size
        at += CHUNK_HEAD as u64 + size as u64 + (size & 1) as u64;
    }
    (animated && !out.delays.is_empty()).then_some(out)
}

fn read(file: &mut (impl Read + Seek), at: u64) -> Option<Vec<u8>> {
    file.seek(SeekFrom::Start(at)).ok()?;
    let mut out = Vec::with_capacity(CHUNK_HEAD + ANMF_HEAD);
    file.take((CHUNK_HEAD + ANMF_HEAD) as u64).read_to_end(&mut out).ok()?;
    Some(out)
}

fn le(b: &[u8]) -> u32 {
    b.iter().rev().fold(0, |n, b| n << 8 | *b as u32)
}

/// Kotlin `PictureWindow.seeThroughDarken`: over a playing picture shown at `board` % a key is see-through, darkened so
/// much (%) to show it at `brightness`; darkened only.
pub fn darken(board: f64, brightness: f64) -> f64 {
    if board <= 0.0 || brightness >= board { 0.0 } else { 100.0 - brightness * 100.0 / board }
}

/// An animated WebP's head as a file has it, its frames a few bytes each.
#[doc(hidden)]
pub fn sample(width: u32, height: u32, delays: &[u32], plays: u32) -> Vec<u8> {
    let n = |v: u32, bytes: usize| v.to_le_bytes()[..bytes].to_vec();
    let chunk = |name: &[u8], data: Vec<u8>| {
        let pad = vec![0; data.len() & 1];
        [name.to_vec(), n(data.len() as u32, 4), data, pad].concat()
    };
    let mut body = b"WEBP".to_vec();
    body.extend(chunk(b"VP8X", [vec![2, 0, 0, 0], n(width - 1, 3), n(height - 1, 3)].concat()));
    body.extend(chunk(b"ANIM", [vec![0; 4], n(plays, 2)].concat()));
    for d in delays {
        body.extend(chunk(b"ANMF", [vec![0; 12], n(*d, 3), vec![0; 4]].concat()));
    }
    [b"RIFF".to_vec(), n(body.len() as u32, 4), body].concat()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn of(b: Vec<u8>) -> Option<Header> {
        plays(&mut Cursor::new(b))
    }

    #[test]
    fn a_picture_within_the_limits_plays_by_its_own_times() {
        let h = of(sample(720, 480, &[50, 200, 70], 3)).expect("plays");
        assert_eq!(h, Header { width: 720, height: 480, delays: vec![50, 200, 70], plays: 3 });
        assert_eq!(of(sample(10, 720, &[50; 300], 0)).map(|h| (h.delays.len(), h.plays)), Some((300, 0)));
    }

    // Kotlin ThemeAssetLimitsTest's
    #[test]
    fn past_a_limit_or_no_animated_webp_is_drawn_still() {
        assert_eq!(of(sample(721, 10, &[50], 0)), None, "side");
        assert_eq!(of(sample(10, 10, &[50; 301], 0)), None, "frames");
        assert_eq!(of(sample(10, 10, &[50, 49], 0)), None, "rate");
        let mut big = sample(10, 10, &[50], 0);
        big.resize(MAX_BYTES as usize + 1, 0);
        assert_eq!(of(big), None, "bytes");
        assert_eq!(of(sample(10, 10, &[], 0)), None, "no frame");
        assert_eq!(of(b"GIF89a......".to_vec()), None);
        assert_eq!(of(sample(10, 10, &[50], 0)[..20].to_vec()), None, "cut short");
        let mut still = sample(10, 10, &[50], 0);
        still[20] = 0;
        assert_eq!(of(still), None, "a still one");
        let mut padded = sample(10, 10, &[50], 0);
        padded.extend([b"JUNK".as_slice(), &[0; 4]].concat().repeat(400));
        let size = (padded.len() - 8) as u32;
        padded[4..8].copy_from_slice(&size.to_le_bytes());
        assert_eq!(of(padded), None, "padded with empty chunks");
    }

    #[test]
    fn a_key_over_it_is_darkened_never_lit() {
        assert_eq!(
            [darken(100.0, 100.0), darken(80.0, 100.0), darken(100.0, 70.0), darken(80.0, 40.0)],
            [0.0, 0.0, 30.0, 50.0]
        );
        assert_eq!(darken(0.0, 0.0), 0.0);
    }
}
