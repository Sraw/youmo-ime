//! Every condition of the schema over every mix of the values it reads, or one key at a time where the mixes are too many
//! (export/settings/conditions.tsv): the platforms'
//! own evaluators (Android's `SettingCond`) are held to these answers. `SETTINGS_RECORD=1 cargo test` writes it anew.
// contract: export/settings/conditions.tsv, which every platform's own condition evaluator is held to

use youmo_settings::schema::{Cond, Kind, Value, schema};

fn walk<'a>(c: &'a Cond, keys: &mut Vec<(&'a str, &'a Value)>, facts: &mut Vec<&'a str>) {
    match c {
        Cond::Is(k, v) => keys.push((k, v)),
        Cond::Fact(f) => facts.push(f),
        Cond::Not(c) => walk(c, keys, facts),
        Cond::All(cs) | Cond::Any(cs) => cs.iter().for_each(|c| walk(c, keys, facts)),
    }
}

fn written(v: &Option<Value>) -> String {
    match v {
        None => "-".into(),
        Some(Value::Bool(b)) => format!("b:{b}"),
        Some(Value::Int(i)) => format!("i:{i}"),
        Some(Value::Float(f)) => format!("f:{f:?}"),
        Some(Value::Text(t)) => format!("t:{t}"),
    }
}

/// What a condition is tested with for [key]: each value it names, others its kind allows besides, and no value at all.
fn candidates(kind: Option<Kind>, named: &[&Value]) -> Vec<Option<Value>> {
    let mut out: Vec<Value> = named.iter().map(|v| (*v).clone()).collect();
    out.extend(match kind {
        Some(Kind::Bool) => vec![Value::Bool(false), Value::Bool(true)],
        Some(Kind::Int { min, .. }) => vec![Value::Int(min), Value::Int(min + 1)],
        Some(Kind::Choice(names)) => names.iter().map(|n| Value::Text(n.to_string())).collect(),
        Some(Kind::Float { .. }) => vec![Value::Float(0.0), Value::Float(0.5)],
        _ => vec![Value::Text(String::new()), Value::Text("~".into())],
    });
    let mut seen = Vec::new();
    for v in out {
        if !seen.contains(&v) {
            seen.push(v);
        }
    }
    seen.into_iter().map(Some).chain([None]).collect()
}

const MIXES: usize = 1000;

/// The mixes with one key's value said and no other's.
fn one_at_a_time(choices: &[Vec<Option<Value>>]) -> Vec<usize> {
    let none = choices.iter().rev().fold(0, |n, options| n * options.len() + options.len() - 1);
    let mut step = 1;
    let mut out = vec![none];
    for options in choices {
        out.extend((1..options.len()).map(|back| none - back * step));
        step *= options.len();
    }
    out
}

fn flat_any(cond: &Cond) -> bool {
    matches!(cond, Cond::Any(parts) if parts.iter().all(|c| matches!(c, Cond::Is(..))))
}

fn corpus() -> String {
    let defs = schema();
    let kind = |key: &str| defs.iter().find(|d| d.key == key).map(|d| d.kind.clone());
    let mut out = String::new();
    for def in &defs {
        for (name, cond) in [("enabled", &def.enabled_when), ("shown", &def.shown_when)] {
            let Some(cond) = cond else { continue };
            let (mut keys, mut facts) = (Vec::new(), Vec::new());
            walk(cond, &mut keys, &mut facts);
            let mut names: Vec<&str> = keys.iter().map(|(k, _)| *k).collect();
            names.sort_unstable();
            names.dedup();
            facts.sort_unstable();
            facts.dedup();
            let choices: Vec<Vec<Option<Value>>> = names
                .iter()
                .map(|k| {
                    let named: Vec<&Value> = keys.iter().filter(|(n, _)| n == k).map(|(_, v)| *v).collect();
                    candidates(kind(k), &named)
                })
                .collect();
            let mixes = choices.iter().map(Vec::len).product::<usize>() << facts.len();
            // one key alone makes a flat "any" true, not an "all" or a nested one
            assert!(mixes <= MIXES || flat_any(cond), "{} {name}: too many mixes to try", def.key);
            let picks: Vec<usize> = if mixes <= MIXES { (0..mixes).collect() } else { one_at_a_time(&choices) };
            for mix in picks {
                let mut rest = mix;
                let mut said = Vec::new();
                let mut values = Vec::new();
                for (k, options) in names.iter().zip(&choices) {
                    let v = &options[rest % options.len()];
                    rest /= options.len();
                    said.push(format!("{k}={}", written(v)));
                    if let Some(v) = v {
                        values.push((*k, v.clone()));
                    }
                }
                let on: Vec<&str> =
                    facts.iter().enumerate().filter(|(i, _)| rest >> i & 1 == 1).map(|(_, f)| *f).collect();
                let read = |key: &str| values.iter().find(|(k, _)| *k == key).map(|(_, v)| v.clone());
                let holds = cond.holds(&read, &|f| on.contains(&f));
                out.push_str(&format!("{}\t{name}\t{}\t{}\t{holds}\n", def.key, said.join(";"), on.join(";")));
            }
        }
    }
    out
}

#[test]
fn the_corpus_is_what_the_conditions_answer() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/export/settings/conditions.tsv");
    let made = corpus();
    if std::env::var("SETTINGS_RECORD").as_deref() == Ok("1") {
        std::fs::write(path, &made).unwrap();
    }
    let stored = std::fs::read_to_string(path).unwrap_or_default();
    assert!(stored == made, "{path} is not what the conditions answer: SETTINGS_RECORD=1 cargo test -p youmo-settings");
    assert!(made.lines().count() > 50);
}
