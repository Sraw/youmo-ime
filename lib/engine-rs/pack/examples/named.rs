//! A text pack checked whole by the release's keys, then the name a desktop knows it by (`text-<digest>.youmopack`) and the
//! bytes it takes there, every file stored to be mapped in place.
//!   cargo run --release -p youmo-pack --example named -- <pack>

use std::path::Path;
use youmo_pack::manifest::PackKind;

fn main() -> Result<(), String> {
    let pack = std::env::args().nth(1).ok_or("named <pack>")?;
    let m = youmo_pack::built::checker().check_file(Path::new(&pack)).map_err(|e| format!("{pack}: {e:?}"))?;
    if m.kind != PackKind::Text {
        return Err(format!("{pack}: not a text pack"));
    }
    println!("text-{}.youmopack {}", &m.content_sha256()[..12], m.size());
    Ok(())
}
