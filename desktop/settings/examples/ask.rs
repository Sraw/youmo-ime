//! `ask <data folder>`: each line of the input is a request, each of the output its answer; with a `file` it goes as one
//! the user picked. No engine is started.

#[cfg(not(target_os = "macos"))]
fn main() {}

#[cfg(target_os = "macos")]
fn main() {
    use serde_json::{Value as Json, json};
    use std::path::{Path, PathBuf};
    use youmo_settings::{door::Door, kinds, passed};

    let data = PathBuf::from(std::env::args_os().nth(1).expect("the data folder"));
    let run = data.join("run");
    let own = youmo_desk_socket::watch::Own::new().expect("this program's file");
    let none = Box::new(|| Err(json!({"error": "no_process"})));
    let door = Door::new(data, run.clone(), youmo_scene::APP_VERSION, own, none);
    for line in std::io::stdin().lines() {
        let ask: Json = serde_json::from_str(&line.expect("a line")).expect("a request");
        let kind = ask["do"].as_str().and_then(kinds::of);
        let answer = match (kind, ask["file"].as_str()) {
            (Some(kind), Some(at)) => passed::ask(&door, &run, kind, Path::new(at)),
            _ => door.ask(&ask),
        };
        println!("{answer}");
    }
}
