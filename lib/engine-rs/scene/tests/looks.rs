//! Themes 3.0 and older, held to Kotlin's answers (the app's LookParityTest, which records them): every theme there is,
//! made-up ones and spoiled ones. `LOOKS_RUN=<dir>` holds the larger run it wrote there too.
use youmo_scene::kt::encoded;
use youmo_scene::look::older::{self, Refused};
use youmo_scene::look::{COLORS, Keys, ThemeLookFile, reader, theme, writer};
use youmo_scene::parsed::Parsed;

/// Kotlin LookParityTest's `answer`.
fn answer(text: &str) -> Vec<String> {
    let read = reader::read(text, Keys::MAX_OVERRIDES);
    let app = older::read(text);
    let said = match &read {
        Parsed::Ok { .. } => "ok".into(),
        Parsed::Failed(p) => p.iter().map(|p| p.to_string()).collect::<Vec<_>>().join("; "),
    };
    let app_said = match &app {
        Ok((_, true)) => "ok older".into(),
        Ok((_, false)) => "ok".into(),
        Err(Refused::Json) => "json".into(),
        Err(Refused::Version(v)) => format!("version {v}"),
        Err(Refused::Older(_)) => "older".into(),
        Err(Refused::Look(said)) => format!("look {}", said.join("; ")),
    };
    let mut out = vec![said, app_said];
    let read = read.or_null();
    if let (Some(a), Ok((b, _))) = (&read, &app) {
        assert_eq!(a, b, "the two readers read two looks");
    }
    if let Some(file) = read.or(app.ok().map(|a| a.0)) {
        out.push(theme::xml(&file).unwrap());
        let names = theme::file_names(&file.look);
        out.push(names.iter().map(|(p, n)| format!("{} {}", encoded(p), encoded(n))).collect::<Vec<_>>().join("\n"));
        out.push(writer::write(&file));
        out.push(writer::saved(&file));
    }
    out
}

#[test]
fn the_answers_are_kotlins() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../parity/looks");
    let run = std::env::var("LOOKS_RUN").ok();
    for dir in std::iter::once(dir).chain(run.as_deref()) {
        youmo_golden::hold_fields(dir, "looks", |line| answer(line[0]));
    }
}

fn plain() -> String {
    let file = concat!(env!("CARGO_MANIFEST_DIR"), "/../../keyboard-scene/src/commonTest/data/look-3.0.json");
    std::fs::read_to_string(file).unwrap()
}

fn read(text: &str) -> ThemeLookFile {
    reader::read(text, usize::MAX).or_null().unwrap()
}

#[test]
fn a_theme_written_reads_back_as_itself() {
    let file = read(&plain());
    let text = writer::write(&file);
    assert_eq!(read(&text), file);
    assert_eq!(writer::write(&read(&text)), text);
    assert_eq!(older::read(&writer::saved(&file)), Ok((file, false)));
}

#[test]
fn a_text_past_what_is_taken_is_refused_before_it_is_read() {
    let old = "[".to_string() + &"0,".repeat(older::MAX_UNITS / 2) + "0]";
    assert_eq!(older::read(&old), Err(Refused::Json));
    assert_eq!(older::read(&old[..older::MAX_UNITS]), Err(Refused::Json));
    assert!(reader::read(&plain().replace('{', &format!("{{{}", " ".repeat(1_000_000))), 400).or_null().is_none());
}

// Kotlin's answer, of LookCases.long: refused for the name, not for the length its lines would come to as `\u000a`
#[test]
fn an_older_theme_goes_into_30_with_short_escapes() {
    let colours: String = COLORS.iter().map(|(name, _)| format!(r#""{name}":0,"#)).collect();
    let text = format!(r#"{{{colours}"isDark":true,"version":"2.1","name":"{}"}}"#, r"\n".repeat(170_000));
    assert_eq!(older::read(&text), Err(Refused::Look(vec!["a string over 4096 characters".into()])));
}

// quadratic in Kotlin: a file of a megabyte is to end in no more than a moment
#[test]
fn as_many_keys_as_a_file_holds_are_made_a_theme() {
    let keys: Vec<String> = (0..7_000)
        .map(|i| {
            let image = |dir| format!(r#"{{"type":"image","file":"{dir}{i}/a","insets":[0,0,0,0],"pxPerDp":1}}"#);
            format!(r#""a/{i}":{{"fill":{},"pressed":null,"label":"hide"}}"#, image("x"))
        })
        .collect();
    let text = writer::write(&read(&plain()));
    let from = text.find("\"overrides\":{").unwrap();
    let to = text.find(",\"text\":").unwrap();
    let text = format!("{}\"overrides\":{{{}}}}}{}", &text[..from], keys.join(","), &text[to..]);
    assert!(text.len() < 1_000_000);
    assert_eq!(reader::read(&text, 400).problems()[0].message, "over 400 single keys");
    let at = std::time::Instant::now();
    let file = read(&text);
    assert!(theme::xml(&file).unwrap().contains("a~7000"));
    assert!(at.elapsed().as_secs() < 30, "{:?}", at.elapsed());
}
