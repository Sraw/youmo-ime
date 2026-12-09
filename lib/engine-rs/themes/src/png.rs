//! A converted skin's pictures written as PNG: RGBA, each row under the filter that leaves the least.

use miniz_oxide::deflate::compress_to_vec_zlib;
use youmo_scene::skin::pixels::Pixels;
use youmo_zip::crc32_update;

const LEVEL: u8 = 6;
const BPP: usize = 4;

pub fn png(p: &Pixels) -> Vec<u8> {
    let row = p.width as usize * BPP;
    let mut raw = Vec::with_capacity((row + 1) * p.height as usize);
    let mut before = vec![0u8; row];
    for line in p.argb.chunks_exact(p.width as usize) {
        let now: Vec<u8> = line.iter().flat_map(|c| (*c as u32).rotate_left(8).to_be_bytes()).collect();
        let filtered = (0..5u8).map(|f| filter(f, &now, &before));
        let least = filtered.min_by_key(|f| f[1..].iter().map(|&b| u64::from((b as i8).unsigned_abs())).sum::<u64>());
        raw.extend(least.unwrap_or_default());
        before = now;
    }
    let mut out = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    let mut head = [p.width.to_be_bytes(), p.height.to_be_bytes()].concat();
    head.extend([8, 6, 0, 0, 0]);
    chunk(&mut out, b"IHDR", &head);
    chunk(&mut out, b"IDAT", &compress_to_vec_zlib(&raw, LEVEL));
    chunk(&mut out, b"IEND", &[]);
    out
}

fn filter(kind: u8, now: &[u8], before: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(now.len() + 1);
    out.push(kind);
    out.extend(now.iter().enumerate().map(|(i, &x)| {
        let (a, c) = if i < BPP { (0, 0) } else { (now[i - BPP], before[i - BPP]) };
        let b = before[i];
        x.wrapping_sub(match kind {
            0 => 0,
            1 => a,
            2 => b,
            3 => ((u16::from(a) + u16::from(b)) / 2) as u8,
            _ => paeth(a, b, c),
        })
    }));
    out
}

fn paeth(a: u8, b: u8, c: u8) -> u8 {
    let p = i32::from(a) + i32::from(b) - i32::from(c);
    let d = |x: u8| (p - i32::from(x)).abs();
    if d(a) <= d(b) && d(a) <= d(c) {
        a
    } else if d(b) <= d(c) {
        b
    } else {
        c
    }
}

fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend((data.len() as u32).to_be_bytes());
    out.extend(kind);
    out.extend(data);
    out.extend(crc32_update(crc32_update(0, kind), data).to_be_bytes());
}
