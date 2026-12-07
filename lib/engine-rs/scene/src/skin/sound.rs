//! `SkinSound.kt`: a skin's key sound made one a theme takes ([sound_file]): Baidu's iOS skins click in AIFF, which
//! becomes WAV; a WAV of 8- or 16-bit PCM is cut to [sound_file::MAX_MS], then made mono and halved in rate till it is
//! within [sound_file::MAX_BYTES]; an Ogg or MP3 is taken as it is where [sound_file] takes it. Anything else, or a file
//! that lies about its lengths, is none: every length is held to the bytes there before it is read.

use crate::theme::sound_file;

// `Char.isLetterOrDigit()`: a letter or a decimal digit within a UTF-16 unit; Ⅳ (a number, though alphabetic) is
// neither, as Kotlin has it; a combining mark Unicode counts alphabetic is still kept
fn letter_or_digit(c: char) -> bool {
    (c as u32) < 0x10000 && ((c.is_alphabetic() && !c.is_numeric()) || crate::kt::decimal(c).is_some())
}

/// (file name, bytes) of [name]'s sound [bytes] as a theme carries it, or none.
pub fn convert(name: &str, bytes: &[u8]) -> Option<(String, Vec<u8>)> {
    let leaf = name.rsplit('/').next().unwrap_or(name);
    let stem = leaf.rfind('.').map_or(leaf, |i| &leaf[..i]);
    let base: String = stem.to_lowercase().chars().filter(|c| letter_or_digit(*c) || *c == '-' || *c == '_').collect();
    let base = if base.is_empty() { "sound".to_string() } else { crate::kt::take16(&base, MAX_NAME).to_string() };
    let ext = name.rfind('.').map_or(String::new(), |i| name[i + 1..].to_lowercase());
    let out = match ext.as_str() {
        "aif" | "aiff" | "aifc" => (format!("{base}.wav"), fit_wav(&aiff_to_wav(bytes)?)?),
        "wav" => (format!("{base}.wav"), fit_wav(bytes)?),
        "ogg" | "mp3" => (format!("{base}.{ext}"), bytes.to_vec()),
        _ => return None,
    };
    sound_file::check(&out.0, &out.1).is_empty().then_some(out)
}

/// AIFF or AIFF-C (`NONE`, `sowt`) of 8- or 16-bit PCM as WAV; anything else none.
pub fn aiff_to_wav(b: &[u8]) -> Option<Vec<u8>> {
    if b.len() < AIFF_HEADER || tag(b, 0) != "FORM" {
        return None;
    }
    let form = tag(b, FORM_TYPE);
    if form != "AIFF" && form != "AIFC" {
        return None;
    }
    let len = b.len() as i64;
    let mut pos = AIFF_HEADER;
    let (mut comm, mut comm_size, mut data, mut data_size) = (None, 0i32, None, 0i32);
    while pos + CHUNK_HEAD <= b.len() {
        let size = be32(b, pos + TAG);
        if size < 0 || size as i64 > len - pos as i64 - CHUNK_HEAD as i64 {
            return None;
        }
        match tag(b, pos).as_str() {
            "COMM" => {
                comm = Some(pos + CHUNK_HEAD);
                comm_size = size;
            }
            "SSND" => {
                if size < SSND_HEAD as i32 {
                    return None;
                }
                let offset = be32(b, pos + CHUNK_HEAD);
                if offset < 0 || offset > size - SSND_HEAD as i32 {
                    return None;
                }
                data = Some(pos + CHUNK_HEAD + SSND_HEAD + offset as usize);
                data_size = size - SSND_HEAD as i32 - offset;
            }
            _ => {}
        }
        pos += CHUNK_HEAD + size as usize + (size & 1) as usize;
    }
    let (comm, data) = (comm?, data?);
    if comm_size < COMM_SIZE as i32 {
        return None;
    }
    let channels = be16(b, comm);
    let frames = be32(b, comm + 2);
    let bits = be16(b, comm + COMM_BITS);
    let rate = extended(b, comm + COMM_RATE);
    let compression = if form == "AIFC" && comm_size >= (COMM_SIZE + TAG) as i32 {
        tag(b, comm + COMM_SIZE)
    } else {
        "NONE".to_string()
    };
    if bits != 8 && bits != 16 || compression != "NONE" && compression != "sowt" {
        return None;
    }
    if !(1..=2).contains(&channels) || frames < 0 || !(sound_file::MIN_RATE..=MAX_SOURCE_RATE).contains(&rate) {
        return None;
    }
    let n = (data_size as i64).min(frames as i64 * channels as i64 * bits as i64 / 8) as usize;
    let mut pcm = b[data..data + n].to_vec();
    if bits == 16 && compression == "NONE" {
        let mut i = 0;
        while i + 1 < n {
            pcm.swap(i, i + 1);
            i += 2;
        }
    } else if bits == 8 {
        // AIFF's 8-bit is signed, WAV's unsigned
        for p in pcm.iter_mut() {
            *p = (*p as i8 as i32 + SIGN) as u8;
        }
    }
    Some(wav(&pcm, channels, rate as i32, bits))
}

/// A PCM WAV cut to a second, then mono, then at half the rate, till it fits; 16-bit; none where it is no PCM WAV.
pub fn fit_wav(b: &[u8]) -> Option<Vec<u8>> {
    if b.len() < WAV_HEADER || tag(b, 0) != "RIFF" || tag(b, FORM_TYPE) != "WAVE" {
        return None;
    }
    let mut pos = WAV_HEADER;
    let (mut fmt, mut data, mut data_size) = (None, None, 0i32);
    while pos + CHUNK_HEAD <= b.len() {
        let size = le32(b, pos + TAG);
        if size < 0 {
            return None;
        }
        let body = pos + CHUNK_HEAD;
        let have = (size as i64).min((b.len() - body) as i64) as i32;
        match tag(b, pos).as_str() {
            "fmt " => {
                if have >= FMT_SIZE {
                    fmt = Some(body);
                }
            }
            "data" => {
                data = Some(body);
                data_size = have;
            }
            _ => {}
        }
        if size as i64 > (b.len() - body) as i64 {
            break;
        }
        pos = body + size as usize + (size & 1) as usize;
    }
    let (fmt, data) = (fmt?, data?);
    if le16(b, fmt) != PCM {
        return None;
    }
    let mut channels = le16(b, fmt + 2);
    let mut rate = le32(b, fmt + FMT_RATE);
    let bits = le16(b, fmt + FMT_BITS);
    if !(1..=2).contains(&channels)
        || bits != 8 && bits != 16
        || !(sound_file::MIN_RATE..=MAX_SOURCE_RATE).contains(&(rate as i64))
    {
        return None;
    }
    let frame_bytes = channels * bits / 8;
    let n = data_size.min((rate as i64 * frame_bytes as i64 * sound_file::MAX_MS / 1000) as i32) / frame_bytes
        * frame_bytes;
    let mut s: Vec<i32> = (0..(n / (bits / 8)) as usize)
        .map(|i| if bits == 8 { (b[data + i] as i32 - SIGN) << 8 } else { le16(b, data + 2 * i) as i16 as i32 })
        .collect();
    while s.len() * 2 + WAV_HEADER_OUT > sound_file::MAX_BYTES || rate as i64 > sound_file::MAX_RATE {
        s = (0..s.len() / 2).map(|i| (s[2 * i] + s[2 * i + 1]) / 2).collect();
        if channels == 2 {
            channels = 1;
        } else {
            rate /= 2;
        }
        if (rate as i64) < sound_file::MIN_RATE {
            return None;
        }
    }
    let mut pcm = vec![0u8; s.len() * 2];
    for (i, v) in s.iter().enumerate() {
        pcm[2 * i] = *v as u8;
        pcm[2 * i + 1] = (*v >> 8) as u8;
    }
    Some(wav(&pcm, channels, rate, 16))
}

fn wav(pcm: &[u8], channels: i32, rate: i32, bits: i32) -> Vec<u8> {
    let mut out = vec![0u8; WAV_HEADER_OUT + pcm.len()];
    let put = |out: &mut Vec<u8>, at: usize, s: &str| out[at..at + 4].copy_from_slice(s.as_bytes());
    let le = |out: &mut Vec<u8>, at: usize, v: i32, n: usize| {
        for i in 0..n {
            out[at + i] = (v >> (8 * i)) as u8;
        }
    };
    put(&mut out, 0, "RIFF");
    le(&mut out, TAG, (WAV_HEADER_OUT - CHUNK_HEAD + pcm.len()) as i32, 4);
    put(&mut out, FORM_TYPE, "WAVE");
    put(&mut out, WAV_HEADER, "fmt ");
    le(&mut out, WAV_HEADER + TAG, FMT_SIZE, 4);
    le(&mut out, FMT_AT, PCM, 2);
    le(&mut out, FMT_AT + 2, channels, 2);
    le(&mut out, FMT_AT + FMT_RATE, rate, 4);
    le(&mut out, FMT_AT + FMT_BYTE_RATE, rate.wrapping_mul(channels).wrapping_mul(bits) / 8, 4);
    le(&mut out, FMT_AT + FMT_ALIGN, channels * bits / 8, 2);
    le(&mut out, FMT_AT + FMT_BITS, bits, 2);
    put(&mut out, DATA_AT, "data");
    le(&mut out, DATA_AT + TAG, pcm.len() as i32, 4);
    out[WAV_HEADER_OUT..].copy_from_slice(pcm);
    out
}

// an 80-bit IEEE extended float (AIFF's sample rate), as a whole number; -1 where it is none in range
fn extended(b: &[u8], at: usize) -> i64 {
    let exp = be16(b, at) & 0x7FFF;
    let mut mant = 0i64;
    for i in 0..8 {
        mant = (mant << 8) | b[at + 2 + i] as i64;
    }
    let shift = exp - 16383 - 63;
    let value = ((mant as u64) >> 1) as i64 as f64 * 2.0 * 2f64.powf(shift as f64);
    if value.is_finite() && value < (MAX_SOURCE_RATE * 2) as f64 { crate::kt::round_long(value) } else { -1 }
}

// the four bytes as Latin-1, "" past the end
fn tag(b: &[u8], at: usize) -> String {
    if at + TAG > b.len() { String::new() } else { b[at..at + TAG].iter().map(|&c| c as char).collect() }
}

fn be16(b: &[u8], at: usize) -> i32 {
    ((b[at] as i32) << 8) | b[at + 1] as i32
}

fn be32(b: &[u8], at: usize) -> i32 {
    (be16(b, at) << 16) | be16(b, at + 2)
}

fn le16(b: &[u8], at: usize) -> i32 {
    b[at] as i32 | ((b[at + 1] as i32) << 8)
}

fn le32(b: &[u8], at: usize) -> i32 {
    le16(b, at) | (le16(b, at + 2) << 16)
}

const MAX_NAME: usize = 32;
const MAX_SOURCE_RATE: i64 = 192_000;
const TAG: usize = 4;
const CHUNK_HEAD: usize = 8;
const FORM_TYPE: usize = 8;
const AIFF_HEADER: usize = 12;
const WAV_HEADER: usize = 12;
const SSND_HEAD: usize = 8;
const COMM_SIZE: usize = 18;
const COMM_BITS: usize = 6;
const COMM_RATE: usize = 8;
const SIGN: i32 = 128;
const PCM: i32 = 1;
const FMT_SIZE: i32 = 16;
const FMT_AT: usize = 20;
const FMT_RATE: usize = 4;
const FMT_BYTE_RATE: usize = 8;
const FMT_ALIGN: usize = 12;
const FMT_BITS: usize = 14;
const DATA_AT: usize = 36;
const WAV_HEADER_OUT: usize = 44;
