//! Keys written on as Kotlin's HandwritingMode draws them (parity/touch/).

use youmo_scene::engine::written_keys::ink_color;
use youmo_scene::theme::colors::Argb;

fn color(s: &str) -> Argb {
    Argb(u32::from_str_radix(s, 16).unwrap() as i32)
}

#[test]
fn written_keys_as_kotlin() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../parity/touch");
    youmo_golden::hold_lines(format!("{dir}/written-keys-in.txt"), format!("{dir}/written-keys.tsv"), |l| {
        let f: Vec<&str> = l.split(' ').collect();
        format!("{:x}", ink_color((f[1] != "-").then(|| color(f[1])), color(f[2]), color(f[3])).0)
    });
}
