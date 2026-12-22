//! Puts icon.ico into the DLL as its first icon, which the input method is registered with: a resource file is made
//! here, as a Mac has no resource compiler.

use std::path::Path;

const ICON: u16 = 3;
const ICON_GROUP: u16 = 14;

fn main() {
    println!("cargo:rerun-if-changed=icon.ico");
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc") {
        return;
    }
    let file = Path::new(&std::env::var_os("OUT_DIR").expect("cargo's")).join("icon.res");
    std::fs::write(&file, resources(&std::fs::read("icon.ico").expect("icon.ico"))).expect("written");
    println!("cargo:rustc-cdylib-link-arg={}", file.display());
}

// An .ico's list of images and the images: the list is the group, its images' places in the file their numbers.
fn resources(ico: &[u8]) -> Vec<u8> {
    let number = |at: usize, n: usize| ico[at..at + n].iter().rev().fold(0, |v, b| v << 8 | usize::from(*b));
    let mut out = Vec::new();
    // an empty first one says the file is of 32-bit resources
    entry(&mut out, 0, 0, &[]);
    let mut group = ico[..6].to_vec();
    for i in 0..number(4, 2) {
        let at = 6 + 16 * i;
        let (length, place) = (number(at + 8, 4), number(at + 12, 4));
        let id = i as u16 + 1;
        entry(&mut out, ICON, id, &ico[place..place + length]);
        group.extend_from_slice(&ico[at..at + 12]);
        group.extend(id.to_le_bytes());
    }
    entry(&mut out, ICON_GROUP, 1, &group);
    out
}

fn entry(out: &mut Vec<u8>, kind: u16, id: u16, data: &[u8]) {
    out.extend((data.len() as u32).to_le_bytes());
    out.extend(32_u32.to_le_bytes());
    for ordinal in [kind, id] {
        out.extend(0xffff_u16.to_le_bytes());
        out.extend(ordinal.to_le_bytes());
    }
    // the data's version, flags, language and two versions more
    out.extend([0; 16]);
    out.extend(data);
    out.resize(out.len().next_multiple_of(4), 0);
}
