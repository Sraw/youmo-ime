//! Kotlin `SoundFile`: a theme's key sound, held to Ogg Vorbis, 8/16-bit PCM WAV or MP3 of up to a second, every length
//! and offset checked against the bytes left before it is read.
use super::vorbis;
use crate::parsed::{Parsed, Problem};

pub const MAX_BYTES: usize = 100 * 1024;
pub const MAX_MS: i64 = 1000;
pub const MIN_CHANNELS: i32 = 1;
pub const MAX_CHANNELS: i32 = 2;
pub const MIN_RATE: i64 = 8000;
pub const MAX_RATE: i64 = 48000;
pub const MAX_SOUNDS: usize = 16;
/// Over all of a theme's files: a player keeps them decoded for as long as the theme is used.
pub const MAX_FILES: usize = 64;
pub const MAX_DECODED: i64 = 8 << 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Ogg,
    Wav,
    Mp3,
}

impl Format {
    fn name(self) -> &'static str {
        match self {
            Format::Ogg => "ogg",
            Format::Wav => "wav",
            Format::Mp3 => "mp3",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Info {
    pub format: Format,
    pub channels: i32,
    pub rate: i32,
    pub ms: i32,
}

impl Info {
    /// Its bytes as a player keeps it, in 16-bit samples.
    pub fn decoded(&self) -> i64 {
        self.rate as i64 * self.ms as i64 / 1000 * self.channels as i64 * 2
    }
}

/// What a theme's sound files are too much of together.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Over {
    Files,
    Decoded,
}

pub fn over(files: &[Info]) -> Option<Over> {
    if files.len() > MAX_FILES {
        return Some(Over::Files);
    }
    (files.iter().map(Info::decoded).sum::<i64>() > MAX_DECODED).then_some(Over::Decoded)
}

pub fn check(name: &str, bytes: &[u8]) -> Vec<Problem> {
    match read(name, bytes) {
        Parsed::Failed(p) => p,
        Parsed::Ok { .. } => Vec::new(),
    }
}

/// A bug of ours a file finds is that file's problem, never a panic (`parsed::safely`).
pub fn read(name: &str, bytes: &[u8]) -> Parsed<Info> {
    crate::parsed::safely(&format!("{name}: could not be read"), 0, || match info(name, bytes) {
        Ok(i) => Parsed::ok(i),
        Err(m) => Parsed::failed(0, format!("{name}: {m}")),
    })
}

type R<T> = Result<T, String>;

fn bad<T>(m: impl Into<String>) -> R<T> {
    Err(m.into())
}

// every read below is after a length check; 0 past the end is never reached, it only keeps a slip from panicking
fn u8_(b: &[u8], at: usize) -> i64 {
    b.get(at).copied().unwrap_or(0) as i64
}
fn u16_(b: &[u8], at: usize) -> i64 {
    u8_(b, at) | (u8_(b, at + 1) << 8)
}
fn u32_(b: &[u8], at: usize) -> i64 {
    u16_(b, at) | (u16_(b, at + 2) << 16)
}
fn i64_(b: &[u8], at: usize) -> i64 {
    ((u32_(b, at) as u64) | ((u32_(b, at + 4) as u64) << 32)) as i64
}
fn starts(b: &[u8], at: usize, s: &str) -> bool {
    b.len() >= at && b.len() - at >= s.len() && &b[at..at + s.len()] == s.as_bytes()
}

fn info(name: &str, b: &[u8]) -> R<Info> {
    if b.len() > MAX_BYTES {
        return bad(format!("over {} KB", MAX_BYTES / 1024));
    }
    let ext = name.rfind('.').map_or("", |i| &name[i + 1..]).to_lowercase();
    let by_name = match ext.as_str() {
        "ogg" => Format::Ogg,
        "wav" => Format::Wav,
        "mp3" => Format::Mp3,
        _ => return bad("not .ogg, .wav or .mp3"),
    };
    let Some(by_content) = sniff(b) else { return bad("not an Ogg, WAV or MP3 file") };
    if by_name != by_content {
        return bad(format!("its extension and its content differ (it is {})", by_content.name()));
    }
    let (channels, rate, samples) = match by_content {
        Format::Ogg => ogg(b)?,
        Format::Wav => wav(b)?,
        Format::Mp3 => mp3(b)?,
    };
    if samples == 0 {
        return bad("no audio");
    }
    let ms = (samples * 1000 + rate as i64 - 1) / rate as i64;
    if ms > MAX_MS {
        return bad(format!("over {MAX_MS} ms long ({ms} ms)"));
    }
    Ok(Info { format: by_content, channels, rate, ms: ms as i32 })
}

fn sniff(b: &[u8]) -> Option<Format> {
    if starts(b, 0, "OggS") {
        Some(Format::Ogg)
    } else if starts(b, 0, "RIFF") && starts(b, 8, "WAVE") {
        Some(Format::Wav)
    } else if starts(b, 0, "ID3") || (b.len() >= 2 && u8_(b, 0) == 0xff && u8_(b, 1) & 0xe0 == 0xe0) {
        Some(Format::Mp3)
    } else {
        None
    }
}

fn ranged(channels: i64, rate: i64) -> R<()> {
    if !(MIN_CHANNELS as i64..=MAX_CHANNELS as i64).contains(&channels) {
        return bad(format!("{channels} channels: {MIN_CHANNELS} or {MAX_CHANNELS} taken"));
    }
    if !(MIN_RATE..=MAX_RATE).contains(&rate) {
        return bad(format!("{rate} Hz: {MIN_RATE}–{MAX_RATE} Hz taken"));
    }
    Ok(())
}

type Audio = (i32, i32, i64);

const OGG_HEADER: usize = 27;

fn ogg(b: &[u8]) -> R<Audio> {
    let mut at = 0usize;
    let (mut serial, mut channels, mut rate, mut granule, mut pages) = (0i64, 0i32, 0i32, -1i64, 0i64);
    // the pages' bodies end to end, and where each packet ends in them
    let (mut bodies, mut ends) = (Vec::new(), Vec::new());
    let mut open = false;
    while at < b.len() {
        if b.len() - at < OGG_HEADER || !starts(b, at, "OggS") {
            return bad(format!("truncated or not an Ogg page at byte {at}"));
        }
        if u8_(b, at + 4) != 0 {
            return bad(format!("Ogg version {}", u8_(b, at + 4)));
        }
        let kind = u8_(b, at + 5);
        let segments = u8_(b, at + 26) as usize;
        if b.len() - at - OGG_HEADER < segments {
            return bad(format!("truncated Ogg page at byte {at}"));
        }
        let body: usize = (0..segments).map(|i| u8_(b, at + OGG_HEADER + i) as usize).sum();
        let length = OGG_HEADER + segments + body;
        if b.len() - at < length {
            return bad(format!("truncated Ogg page at byte {at}"));
        }
        if crc(b, at, length) != u32_(b, at + 22) {
            return bad(format!("Ogg page at byte {at}: CRC does not match"));
        }
        let bos = kind & 2 != 0;
        if bos != (pages == 0) {
            return bad("more than one Ogg stream");
        }
        let page_serial = u32_(b, at + 14);
        if pages == 0 {
            serial = page_serial;
            let (c, r, _) = vorbis_id(b, at + OGG_HEADER + segments, body)?;
            channels = c;
            rate = r;
        } else if page_serial != serial {
            return bad("more than one Ogg stream");
        }
        // a decoder drops the packets round a missing page, so it would read other ones than these
        if u32_(b, at + 18) != pages || (kind & 1 != 0) != open {
            return bad(format!("Ogg page at byte {at}: a page is missing before it"));
        }
        let mut end = bodies.len();
        for i in 0..segments {
            let lacing = u8_(b, at + OGG_HEADER + i) as usize;
            end += lacing;
            open = lacing == 255;
            if !open {
                ends.push(end);
            }
        }
        bodies.extend_from_slice(&b[at + length - body..at + length]);
        let g = i64_(b, at + 6);
        if g != -1 {
            if g < 0 {
                return bad(format!("bad granule {g}"));
            }
            if g > i32::MAX as i64 {
                return bad(format!("over {MAX_MS} ms long (granule {g})"));
            }
            granule = g;
        }
        pages += 1;
        at += length;
    }
    if granule <= 0 {
        return bad("no audio in the Ogg stream");
    }
    let packets: Vec<&[u8]> =
        ends.iter().enumerate().map(|(i, e)| &bodies[if i == 0 { 0 } else { ends[i - 1] }..*e]).collect();
    let Some(samples) = vorbis::samples(&packets, channels) else { return bad("damaged Vorbis headers") };
    // the position its last page gives is only what the file says
    Ok((channels, rate, granule.max(samples)))
}

fn vorbis_id(b: &[u8], first: usize, body: usize) -> R<Audio> {
    if body >= 8 && starts(b, first, "OpusHead") {
        return bad("Ogg Opus is not taken: Ogg Vorbis, WAV or MP3");
    }
    if body < 30 || u8_(b, first) != 1 || !starts(b, first + 1, "vorbis") {
        return bad("not Ogg Vorbis");
    }
    if u32_(b, first + 7) != 0 {
        return bad(format!("Vorbis version {}", u32_(b, first + 7)));
    }
    let channels = u8_(b, first + 11);
    let rate = u32_(b, first + 12);
    ranged(channels, rate)?;
    Ok((channels as i32, rate as i32, 0))
}

const CRC_TABLE: [u32; 256] = crc_table();

const fn crc_table() -> [u32; 256] {
    let mut t = [0u32; 256];
    let mut n = 0;
    while n < 256 {
        let mut r = (n as u32) << 24;
        let mut k = 0;
        while k < 8 {
            r = if r & 0x8000_0000 != 0 { (r << 1) ^ 0x04C1_1DB7 } else { r << 1 };
            k += 1;
        }
        t[n] = r;
        n += 1;
    }
    t
}

fn crc(b: &[u8], at: usize, length: usize) -> i64 {
    let table = &CRC_TABLE;
    let mut c = 0u32;
    for i in 0..length {
        let byte = if (22..26).contains(&i) { 0 } else { b[at + i] as u32 };
        c = (c << 8) ^ table[(((c >> 24) ^ byte) & 0xff) as usize];
    }
    c as i64
}

fn wav(b: &[u8]) -> R<Audio> {
    let mut at = 12usize;
    let mut fmt: Option<Audio> = None;
    let mut block_align = 0i64;
    let mut chunks = 0;
    loop {
        if b.len() < at || b.len() - at < 8 {
            return bad(if fmt.is_none() { "no fmt chunk" } else { "no data chunk" });
        }
        chunks += 1;
        if chunks > 64 {
            return bad("over 64 chunks");
        }
        let id: String = b[at..at + 4].iter().map(|&c| c as char).collect();
        let size = u32_(b, at + 4);
        let left = (b.len() - at - 8) as i64;
        if size > left {
            return bad(if id == "data" {
                "truncated: its data runs past the file's end".to_string()
            } else {
                format!("truncated: chunk {id} runs past the file's end")
            });
        }
        let body = at + 8;
        match id.as_str() {
            "fmt " => {
                if size < 16 {
                    return bad("fmt chunk too short");
                }
                let tag = u16_(b, body);
                let channels = u16_(b, body + 2);
                let rate = u32_(b, body + 4);
                let byte_rate = u32_(b, body + 8);
                let align = u16_(b, body + 12);
                let bits = u16_(b, body + 14);
                if tag != 1 || (bits != 8 && bits != 16) {
                    return bad("only 8- or 16-bit PCM is taken");
                }
                ranged(channels, rate)?;
                if align != channels * bits / 8 {
                    return bad(format!("block align {align} is not channels × bytes"));
                }
                if byte_rate != rate * align {
                    return bad(format!("byte rate {byte_rate} is not rate × block align"));
                }
                fmt = Some((channels as i32, rate as i32, 0));
                block_align = align;
            }
            "data" => {
                let Some(f) = fmt else { return bad("data before fmt") };
                return Ok((f.0, f.1, size / block_align));
            }
            _ => {}
        }
        at = body + size as usize + (size & 1) as usize;
    }
}

struct Frame {
    version: i64,
    rate: i64,
    channels: i32,
    length: usize,
    samples: i64,
}

const MPEG1_RATES: [i64; 3] = [44100, 48000, 32000];
const MPEG1_KBPS: [i64; 14] = [32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320];
const MPEG2_KBPS: [i64; 14] = [8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160];

fn mp3(b: &[u8]) -> R<Audio> {
    let mut at = 0usize;
    if starts(b, 0, "ID3") {
        if b.len() < 10 {
            return bad("truncated ID3v2");
        }
        let mut size = 0i64;
        for i in 0..4 {
            let v = u8_(b, 6 + i);
            if v & 0x80 != 0 {
                return bad("ID3v2's size is not sync-safe");
            }
            size = (size << 7) | v;
        }
        let footer = if u8_(b, 5) & 0x10 != 0 { 10 } else { 0 };
        let end = 10 + size + footer;
        if end > b.len() as i64 {
            return bad("truncated ID3v2");
        }
        at = end as usize;
    }
    let Some(first) = frame(b, at)? else { return bad(format!("no MPEG frame at byte {at}")) };
    let mut frames = 0i64;
    while let Some(f) = frame(b, at)? {
        if f.version != first.version || f.rate != first.rate {
            return bad(format!("its frames change version or sample rate at byte {at}"));
        }
        if b.len() - at < f.length {
            return bad("truncated: its last frame runs past the file's end");
        }
        frames += 1;
        if frames > 4096 {
            return bad("over 4096 frames");
        }
        at += f.length;
    }
    tail(b, at)?;
    Ok((first.channels, first.rate as i32, frames * first.samples))
}

fn frame(b: &[u8], at: usize) -> R<Option<Frame>> {
    if b.len() < at || b.len() - at < 4 || u8_(b, at) != 0xff || u8_(b, at + 1) & 0xe0 != 0xe0 {
        return Ok(None);
    }
    let (h1, h2, h3) = (u8_(b, at + 1), u8_(b, at + 2), u8_(b, at + 3));
    let version = (h1 >> 3) & 3;
    if version == 1 {
        return bad(format!("MPEG version reserved at byte {at}"));
    }
    if (h1 >> 1) & 3 != 1 {
        return bad(format!("not Layer III (MP3) at byte {at}"));
    }
    let bitrate = h2 >> 4;
    if bitrate == 0 {
        return bad(format!("free-format bit rate at byte {at}"));
    }
    if bitrate == 15 {
        return bad(format!("bad bit rate at byte {at}"));
    }
    let rate_index = (h2 >> 2) & 3;
    if rate_index == 3 {
        return bad(format!("bad sample rate at byte {at}"));
    }
    let mpeg1 = version == 3;
    let rate = MPEG1_RATES[rate_index as usize]
        >> (if mpeg1 {
            0
        } else if version == 2 {
            1
        } else {
            2
        });
    let kbps = (if mpeg1 { MPEG1_KBPS } else { MPEG2_KBPS })[bitrate as usize - 1];
    let padding = (h2 >> 1) & 1;
    let length = (if mpeg1 { 144_000 } else { 72_000 }) * kbps / rate + padding;
    let channels = if (h3 >> 6) == 3 { 1 } else { 2 };
    Ok(Some(Frame { version, rate, channels, length: length as usize, samples: if mpeg1 { 1152 } else { 576 } }))
}

fn tail(b: &[u8], at: usize) -> R<()> {
    let mut end = b.len();
    if end - at >= 128 && starts(b, end - 128, "TAG") {
        end -= 128;
    }
    if end - at >= 32 && starts(b, end - 32, "APETAGEX") {
        let footer = end - 32;
        let size = u32_(b, footer + 12);
        let header = if u32_(b, footer + 20) & 0x8000_0000 != 0 { 32 } else { 0 };
        if size + header == (end - at) as i64 {
            end = at;
        }
    }
    if end != at {
        return bad(format!("unknown data after its frames at byte {at}"));
    }
    Ok(())
}
