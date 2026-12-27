//! As scene's `examples/sameness.rs`, for what this crate does to a skin's file: its ZIP unpacked, an old Chinese text
//! read, a picture written.
use std::fmt::Write;
use std::fs;
use std::path::Path;
use youmo_engine::text::charset::Charset;
use youmo_scene::skin::pixels::Pixels;
use youmo_themes::{png, skins};

fn main() {
    youmo_golden::answer_cases(answer);
}

fn answer(kind: &str, fields: &[String], dir: &Path) -> Vec<String> {
    let blob = |name: &str| fs::read(dir.join("blobs").join(name)).unwrap();
    match kind {
        // the file's name and its bytes: each file in it
        "zip" => match skins::entries(&blob(&fields[1]), &fields[0]) {
            Err(e) => vec!["error".into(), e.reason.name().into(), e.detail],
            Ok(files) => {
                let said = files.iter().map(|(name, b)| format!("{name} {}", hash(b)));
                vec!["ok".into(), said.collect::<Vec<_>>().join("\n")]
            }
        },
        // texts of bytes, in hex: each one's
        "gb18030" => fields.iter().map(|h| Charset::gb18030_of_a_file(&unhexed(h))).collect(),
        // its width and its pixels, little endian
        "png" => {
            let argb: Vec<i32> = blob(&fields[1]).as_chunks().0.iter().map(|b| i32::from_le_bytes(*b)).collect();
            let width: i32 = fields[0].parse().unwrap();
            let height = argb.len() as i32 / width;
            vec![hexed(&png::png(&Pixels { width, height, argb }))]
        }
        _ => panic!("no case of kind {kind}"),
    }
}

fn unhexed(s: &str) -> Vec<u8> {
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
}

fn hexed(b: &[u8]) -> String {
    b.iter().fold(String::new(), |mut s, b| {
        write!(s, "{b:02x}").unwrap();
        s
    })
}

// SamenessFolder.hash
fn hash(b: &[u8]) -> String {
    let h = b.iter().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x100_0000_01b3));
    format!("{h:016x}")
}
