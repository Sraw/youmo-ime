//! Packs made for tests, here and in the crates over this one.

use crate::source::{CENTRAL, END, LOCAL};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

/// A zip of [files] as the pack's build writes one: every entry STORED, an extra field in the local headers.
pub fn stored_zip(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut dir = Vec::new();
    for (name, data) in files {
        let local_at = out.len() as u32;
        let extra = [0u8; 5];
        let crc = youmo_zip::crc32_update(0, data);
        let header = |sig: u32, out: &mut Vec<u8>, central: bool| {
            out.extend_from_slice(&sig.to_le_bytes());
            if central {
                out.extend_from_slice(&20u16.to_le_bytes());
            }
            out.extend_from_slice(&[20, 0, 0, 0, 0, 0, 0, 0, 0x21, 0]);
            out.extend_from_slice(&crc.to_le_bytes());
            out.extend_from_slice(&(data.len() as u32).to_le_bytes());
            out.extend_from_slice(&(data.len() as u32).to_le_bytes());
            out.extend_from_slice(&(name.len() as u16).to_le_bytes());
            out.extend_from_slice(&(if central { 0u16 } else { extra.len() as u16 }).to_le_bytes());
        };
        header(LOCAL, &mut out, false);
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(&extra);
        out.extend_from_slice(data);
        header(CENTRAL, &mut dir, true);
        dir.extend_from_slice(&[0; 10]);
        dir.extend_from_slice(&local_at.to_le_bytes());
        dir.extend_from_slice(name.as_bytes());
    }
    let dir_at = out.len() as u32;
    out.extend_from_slice(&dir);
    out.extend_from_slice(&END.to_le_bytes());
    out.extend_from_slice(&[0, 0, 0, 0]);
    out.extend_from_slice(&(files.len() as u16).to_le_bytes());
    out.extend_from_slice(&(files.len() as u16).to_le_bytes());
    out.extend_from_slice(&(dir.len() as u32).to_le_bytes());
    out.extend_from_slice(&dir_at.to_le_bytes());
    out.extend_from_slice(&[0, 0]);
    out
}

/// An empty folder, another each time: two tests may well ask by one name.
pub fn scratch(name: &str) -> PathBuf {
    static MADE: AtomicU32 = AtomicU32::new(0);
    let n = MADE.fetch_add(1, Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!("youmo-pack-{name}-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// The committed test key's private half (app/pack-keys/test-ed25519.pem, PKCS#8: the seed is its last 32 bytes).
pub fn test_seed() -> [u8; 32] {
    let pem = include_str!("../../../../app/pack-keys/test-ed25519.pem");
    let body: String = pem.lines().filter(|l| !l.starts_with("-----")).collect();
    let der = b64(&body);
    der[der.len() - 32..].try_into().unwrap()
}

pub fn b64(s: &str) -> Vec<u8> {
    let val = |c: u8| match c {
        b'A'..=b'Z' => c - b'A',
        b'a'..=b'z' => c - b'a' + 26,
        b'0'..=b'9' => c - b'0' + 52,
        b'+' => 62,
        _ => 63,
    };
    let bits: Vec<u8> = s.bytes().filter(|c| !c.is_ascii_whitespace() && *c != b'=').map(val).collect();
    bits.chunks(4)
        .flat_map(|c| {
            let n = c.iter().enumerate().fold(0u32, |n, (i, &v)| n | (u32::from(v) << (18 - 6 * i)));
            n.to_be_bytes()[1..c.len()].to_vec()
        })
        .collect()
}

/// A zip as other tools write one: each entry DEFLATED where [deflate] says, its sizes and CRC after its bytes (a data
/// descriptor, as Java's ZipOutputStream writes) where [descriptor] says.
pub fn any_zip(files: &[(&str, &[u8])], deflate: bool, descriptor: bool) -> Vec<u8> {
    let mut out = Vec::new();
    for (name, data) in files {
        let crc = youmo_zip::crc32_update(0, data);
        let body = if deflate { miniz_oxide::deflate::compress_to_vec(data, 6) } else { data.to_vec() };
        let (flags, method): (u16, u16) = (if descriptor { 8 } else { 0 }, if deflate { 8 } else { 0 });
        out.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes());
        out.extend_from_slice(&flags.to_le_bytes());
        out.extend_from_slice(&method.to_le_bytes());
        out.extend_from_slice(&[0, 0, 0x21, 0]);
        let (c, cs, us) = if descriptor { (0, 0, 0) } else { (crc, body.len() as u32, data.len() as u32) };
        out.extend_from_slice(&c.to_le_bytes());
        out.extend_from_slice(&cs.to_le_bytes());
        out.extend_from_slice(&us.to_le_bytes());
        out.extend_from_slice(&(name.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(&body);
        if descriptor {
            out.extend_from_slice(&0x0807_4b50u32.to_le_bytes());
            out.extend_from_slice(&crc.to_le_bytes());
            out.extend_from_slice(&(body.len() as u32).to_le_bytes());
            out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        }
    }
    // no central directory: a stream's reader stops at the first header that is not a local one
    out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    out.extend_from_slice(&[0; 18]);
    out
}
