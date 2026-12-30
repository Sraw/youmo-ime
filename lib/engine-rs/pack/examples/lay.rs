//! A text pack as it lies beside a program that comes with one: checked by the release's keys, every file in it stored to
//! be mapped in place, under the name a desktop knows it by (`text-<digest>.youmopack`). Prints where.
//!   cargo run --release -p youmo-pack --example lay -- <pack> <folder>

use std::path::Path;
use youmo_pack::manifest::PackKind;

fn main() -> Result<(), String> {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let [pack, folder] = &words[..] else { return Err("lay <pack> <folder>".into()) };
    let checking = youmo_pack::built::checker().begin(Path::new(pack)).map_err(|e| format!("{pack}: {e:?}"))?;
    if checking.manifest().kind != PackKind::Text {
        return Err(format!("{pack}: not a text pack"));
    }
    let part = Path::new(folder).join("text.part");
    let written = checking.write_to(&part).map_err(|e| format!("{pack}: {e:?}"))?;
    let to = Path::new(folder).join(format!("text-{}.youmopack", &written.content_sha256()[..12]));
    std::fs::rename(&part, &to).map_err(|e| e.to_string())?;
    println!("{}", to.display());
    Ok(())
}
