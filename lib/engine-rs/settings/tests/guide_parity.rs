//! What opening the app shows, as Kotlin's `GuidePolicy` decides (parity/settings/guide-*, written by ime-eval's
//! GuidePolicyParityTest); each decision written as Kotlin's data classes print themselves.
// contract: parity/settings/guide-*, Kotlin GuidePolicy's answers as ime-eval wrote them

use youmo_settings::guide::{self, Decision, Entry, GuidePage, GuideState, Intro};

fn page(id: &str) -> GuidePage {
    GuidePage { id: id.into(), feature: "EVERYONE".into(), or_else: None }
}

fn opt(s: &Option<String>) -> String {
    s.clone().unwrap_or_else(|| "null".into())
}

fn printed(d: &Decision) -> String {
    match d {
        Decision::Full { start_at } => format!("Full(startAt={start_at})"),
        Decision::Intro { pages, system, newest } => {
            let pages: Vec<String> =
                pages.iter().map(|p| format!("Shown(id={}, version={})", p.id, opt(&p.version))).collect();
            format!("Intro(pages=[{}], system={system}, newest={newest})", pages.join(", "))
        }
        Decision::SystemOnly { seen } => format!("SystemOnly(seen={})", opt(seen)),
        Decision::None { seen, by_skip } => format!("None(seen={}, bySkip={by_skip})", opt(seen)),
    }
}

#[test]
fn rust_decides_as_kotlin_does() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../parity/settings");
    let input = std::fs::read_to_string(format!("{dir}/guide-in.txt")).unwrap();
    let expected = std::fs::read_to_string(format!("{dir}/guide.tsv")).unwrap();
    let intros = vec![
        Intro { version: "0.5".into(), pages: vec![page("a")] },
        Intro { version: "0.6".into(), pages: vec![page("b"), page("c")] },
        Intro { version: "0.7".into(), pages: "defgh".chars().map(|c| page(&c.to_string())).collect() },
    ];
    let guide = vec![
        page("p1"),
        GuidePage { id: "p2".into(), feature: "STROKE_FILTER".into(), or_else: Some(Box::new(page("p3"))) },
        page("p4"),
    ];
    let lines: Vec<&str> = expected.lines().collect();
    for (i, line) in input.lines().enumerate() {
        let f: Vec<&str> = line.split(' ').collect();
        let b = |s: &str| s == "true";
        let state = GuideState {
            intro_seen: (f[0] != "-").then(|| f[0].to_string()),
            intro_never: b(f[1]),
            guide_pending: b(f[2]),
            guide_step: if f[3] == "-" { String::new() } else { f[3].to_string() },
        };
        let entry = match f[7] {
            "LAUNCHER" => Entry::Launcher,
            "PACK_GATE" => Entry::PackGate,
            _ => Entry::KeyboardRoute,
        };
        let decision = guide::decide(&state, b(f[4]), b(f[5]), b(f[6]), &intros, entry, &guide);
        let shown: Vec<String> = if f[9] == "-" { Vec::new() } else { f[9].split(',').map(String::from).collect() };
        let made = format!(
            "{}\t{}\t{}",
            printed(&decision),
            guide::land_on(f[8], &shown, &guide),
            guide::may_show_intro(&state, entry, &intros)
        );
        assert_eq!(made, lines[i], "line {}: {line}", i + 1);
    }
    assert_eq!(input.lines().count(), lines.len());
}
