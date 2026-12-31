//! Each line of the input is a request, each of the output its answer: one to the engine, started as the program does,
//! `{"do": "system" | "enable" | "languages" | "shift", "ours": …}`, or one with a `file`, which goes as if the user had picked it.

use serde_json::{Value as Json, json};
use youmo_settings::kinds;
use youmo_settings_linux::{checks, engine::Engine, facts, fcitx5};

fn main() {
    let engine = Engine::new();
    for line in std::io::stdin().lines() {
        let ask: Json = serde_json::from_str(&line.expect("a line")).expect("a request");
        let answer = match ask["do"].as_str() {
            Some("system") => checks::told(&facts::now()),
            Some("languages") => fcitx5::languages(),
            Some("enable") => fcitx5::asked(|f| f.add_us().map(Json::Bool)),
            Some("shift") => fcitx5::shift(ask["ours"].as_bool()),
            what => match (what.and_then(kinds::of), ask["file"].as_str()) {
                (Some(kind), Some(at)) => engine.ask(&json!({"do": kind.ask, "path": at})),
                _ => engine.ask(&ask),
            },
        };
        println!("{answer}");
    }
}
