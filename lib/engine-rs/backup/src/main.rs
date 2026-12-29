//! `youmo-backup dump <backup>`: what is in a backup, one sorted line each, to compare two platforms' by. Reads the
//! entries itself: nothing of a restore's code stands between.
//! `youmo-backup again <android|ios|ohos|windows|macos|linux> <backup> <dir> <out>`: the backup restored on that platform's phone or
//! computer, empty, in the new directory `dir`, and written again to `out`: the Rust turn among the bindings' own.

use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::error::Error;
use std::fs::{self, File};
use std::io::{BufReader, Write};
use std::path::{Path, PathBuf};
use youmo_backup::{
    ALL, BuiltIn, Caps, Favorite, ItemKind, LocalState, Manifest, Own, Platform, RESTORE_DIR, Refusal, Room, Root,
    RootId, Roots, Rules, STAGING, Sink, Token, commit, export, inspect, platform_step_done, prepare, read, replaced,
    sent_home, sha256,
};
use youmo_engine::learn::backup::{learn_backup, restore_stash};
use youmo_engine::learn::record::LearnRecord;
use youmo_engine::learn::state::ANY_PREV;

type Res<T> = Result<T, Box<dyn Error>>;

const SETTINGS: &str = "settings.json";
const INPUT_METHODS: &str = "input-methods.json";
const LEARNING: &str = "words/learning.fxlb";
const FAVORITES: &str = "clipboard/favorites.json";
// the desk's, which a computer has not
const TOUCH: [&str; 2] = ["engine-t9", "engine-stroke"];

#[derive(Default)]
struct Files {
    all: BTreeMap<String, Vec<u8>>,
    open: String,
}

impl Sink for Files {
    fn open(&mut self, name: &str, _: usize, _: bool) -> Result<(), Refusal> {
        self.open = name.to_owned();
        self.all.insert(name.to_owned(), Vec::new());
        Ok(())
    }

    fn write(&mut self, bytes: &[u8]) -> Result<(), Refusal> {
        self.all.entry(self.open.clone()).or_default().extend_from_slice(bytes);
        Ok(())
    }

    fn close(&mut self) -> Result<(), Refusal> {
        Ok(())
    }
}

fn opened(backup: &Path) -> Res<(Manifest, BTreeMap<String, Vec<u8>>)> {
    let mut files = Files::default();
    let m = read(BufReader::new(File::open(backup)?), &mut files).map_err(|r| format!("{r:?}"))?;
    Ok((m, files.all))
}

fn text(t: &[u16]) -> String {
    String::from_utf16_lossy(t)
}

/// Each learned word by its text, its code and how often it was used: the days are another install's after a merge.
fn learned(bytes: &[u8]) -> Res<Vec<String>> {
    let b = learn_backup::read(bytes)?;
    let mut out = Vec::new();
    let mut row = |kind: &str, text: String, code: String, n: i32| out.push(format!("{kind}\t{text}\t{code}\t{n}"));
    for r in b.state.snapshot(b.state.cut) {
        match r {
            LearnRecord::StatRow { code, words, uses: u, corrections, older, .. } => {
                let code = format!("{}:{}", text(&code.kind), text(&code.keys));
                row("picked", text(&words.text), code.clone(), u.sum_from(i32::MIN) + older);
                row("corrected", text(&words.text), code, corrections.sum_from(i32::MIN));
            }
            LearnRecord::WordUseRow { text: t, reading, uses: u, .. } => {
                row("word", text(&t), text(&reading), u.sum_from(i32::MIN))
            }
            LearnRecord::PairRow { prev, next, next_reading, count, .. } => {
                row("pair", format!("{} {}", text(&prev), text(&next)), text(&next_reading), count)
            }
            LearnRecord::PhraseRow { text: t, count, .. } => row("phrase", text(&t), String::new(), count),
            LearnRecord::PinRow { code, text: t, .. } => row("pin", text(&t), text(&code.keys), 1),
            LearnRecord::DemoteRow { code, text: t, .. } => row("demoted", text(&t), text(&code.keys), 1),
            LearnRecord::EnWordRow { word, uses: u, .. } => {
                row("english", text(&word), String::new(), u.sum_from(i32::MIN))
            }
            LearnRecord::EnPairRow { prev, word, count, .. } => {
                row("english-pair", format!("{} {}", text(&prev), text(&word)), String::new(), count)
            }
            LearnRecord::TableWordRow { im, code, text: t, .. } => {
                row("table", text(&t), format!("{}:{}", text(&im), text(&code)), 1)
            }
            LearnRecord::ImportedRow { text: t, reading, .. } => row("imported", text(&t), text(&reading), 1),
            LearnRecord::TableBlockRow { im, code, text: t } => {
                row("table-blocked", text(&t), format!("{}:{}", text(&im), text(&code)), 1)
            }
            LearnRecord::NoPredictRow { prev, text: t } => {
                row("no-predict", format!("{} {}", text(&prev), text(&t)), String::new(), 1)
            }
            LearnRecord::BuriedRow { text: t } => row("deleted", text(&t), String::new(), 1),
            LearnRecord::MineRow { text: t, value } => row("mine", text(&t), text(&value.reading), value.how),
            LearnRecord::FirstRow { code, prev, value } => {
                let prev = if prev == ANY_PREV { "*".to_string() } else { text(&prev) };
                let code = format!("{}:{} {}", text(&code.kind), text(&code.keys), prev);
                row("first", value.first.map_or(String::new(), |w| text(&w.text)), code, value.set.len() as i32)
            }
            // an install's own days and batches, and what is not yet learned
            LearnRecord::Head(_)
            | LearnRecord::Cut
            | LearnRecord::DateRow { .. }
            | LearnRecord::BatchRow { .. }
            | LearnRecord::PendingRow { .. }
            | LearnRecord::BarRow { .. }
            | LearnRecord::FirstsMovedRow
            | LearnRecord::Unknown { .. } => {}
            // the log's, in no snapshot
            LearnRecord::Commit(_)
            | LearnRecord::Undo { .. }
            | LearnRecord::Pin { .. }
            | LearnRecord::Demote { .. }
            | LearnRecord::Forget { .. }
            | LearnRecord::ForgetUnsaid { .. }
            | LearnRecord::PhraseForget { .. }
            | LearnRecord::NoPredict { .. }
            | LearnRecord::TableOrderReset { .. }
            | LearnRecord::TableForget { .. }
            | LearnRecord::TableBlock { .. }
            | LearnRecord::EnCommit(_)
            | LearnRecord::EnForget { .. }
            | LearnRecord::EnAdd { .. }
            | LearnRecord::EnCorrect { .. }
            | LearnRecord::Restored { .. }
            | LearnRecord::ImportBatch { .. }
            | LearnRecord::Imported { .. }
            | LearnRecord::ImportUndo { .. }
            | LearnRecord::Absorbed { .. }
            | LearnRecord::FirstsMoved { .. } => {}
        }
    }
    for w in &b.added {
        row("added", text(&w.text), text(&w.code), 1);
    }
    for w in &b.blocked {
        row("blocked", text(&w.text), text(&w.code), 1);
    }
    for w in &b.voice_always {
        row("voice", text(w), String::new(), 1);
    }
    Ok(out)
}

fn dump(backup: &Path) -> Res<Vec<String>> {
    let (m, files) = opened(backup)?;
    let mut out: Vec<String> = Vec::new();
    for i in m.items.iter().filter(|i| i.kind == ItemKind::Theme.name()) {
        out.push(format!("theme\t{}\t{}", i.id.as_deref().unwrap_or(""), i.name.as_deref().unwrap_or("")));
    }
    for (name, bytes) in &files {
        match name.as_str() {
            SETTINGS => {
                let v: Value = serde_json::from_slice(bytes)?;
                let values = v["values"].as_object().ok_or("no settings")?;
                out.extend(values.iter().map(|(k, v)| format!("setting\t{k}={v}")));
            }
            // what each platform offers is its own
            INPUT_METHODS => {
                let v: Value = serde_json::from_slice(bytes)?;
                out.push(format!("input-methods\t{}", v["enabled"]));
            }
            LEARNING => out.extend(learned(bytes)?),
            _ => {
                let sum: String = sha256(bytes).iter().map(|b| format!("{b:02x}")).collect();
                out.push(format!("file\t{name}\t{sum}"));
            }
        }
    }
    out.sort();
    Ok(out)
}

fn again(platform: Platform, backup: &Path, dir: &Path, out: &Path) -> Res<()> {
    let (m, files) = opened(backup)?;
    fs::create_dir(dir)?;
    let root = |name: &str| -> Res<Root> {
        let path = dir.join(name);
        fs::create_dir(&path)?;
        Ok(Root { path, volume: 0 })
    };
    let (engine, data, config) = (root("engine")?, root("host-data")?, root("host-config")?);
    let volumes = vec![Some(dir.to_path_buf())];
    let roots = Roots::new(engine, data, config, root("themes")?, root("layouts")?, vec![], volumes)
        .map_err(|e| format!("{e:?}"))?;
    let ims: Value = files.get(INPUT_METHODS).map_or(Ok(json!({"offered": []})), |b| serde_json::from_slice(b))?;
    let offered = ims["offered"].as_array().ok_or("no input methods")?;
    // a phone that has all there are
    let mut here: Vec<String> = offered.iter().filter_map(|i| Some(i.as_str()?.to_owned())).collect();
    for i in ims["enabled"].as_array().into_iter().flatten().filter_map(Value::as_str) {
        if !here.iter().any(|h| h == i) {
            here.push(i.to_owned());
        }
    }
    if platform.computer() {
        here.retain(|i| !TOUCH.contains(&i.as_str()));
    }
    let mut restores = ALL.to_vec();
    restores.retain(|k| match k {
        ItemKind::Android | ItemKind::Favorites => platform == Platform::Android,
        _ => true,
    });
    let built_in = |id: &str, light: bool| BuiltIn { id: id.into(), here: id.into(), light, dark: true };
    let mut themes = vec![built_in("pixel", true), built_in("material", true), built_in("amoled-black", false)];
    if platform == Platform::Android {
        themes.push(built_in("monet", true));
    }
    // as each app's own says; the iPhone only carries 语音写法
    let mut owns: Vec<ItemKind> = replaced().into_iter().map(|(k, _)| k).collect();
    owns.retain(|k| platform != Platform::Ios || *k != ItemKind::VoiceWriting);
    let caps = Caps {
        platform,
        app_version: m.app.version.clone(),
        restores,
        owns,
        themes,
        input_methods: here.clone(),
        free: vec![Room { volume: dir.to_path_buf(), free: u64::MAX / 2, disk: 0 }],
    };

    let token = Token::new("again").ok_or("a token")?;
    let refused = |r: Refusal| format!("{r:?}");
    let preview = inspect(backup, &caps, &roots, &token, &token).map_err(refused)?;
    if preview.rules == Rules::AndroidSame {
        return Err("Android's own files are restored by the app alone".into());
    }
    for s in &preview.skip {
        eprintln!("skipped: {s:?}");
    }
    let staged = dir.join(RESTORE_DIR).join(token.as_str()).join(STAGING).join(FAVORITES);
    let favorites: Value = if staged.exists() { serde_json::from_slice(&fs::read(staged)?)? } else { Value::Null };
    let local = LocalState {
        settings_json: json!({"v": 1, "values": {}}).to_string(),
        input_methods_json: json!({"v": 1, "enabled": [], "offered": here}).to_string(),
    };
    prepare(&roots, &token, &local, vec![]).map_err(refused)?;
    let mut pending = commit(&roots, &token).map_err(refused)?;
    let mut own = Own {
        created: m.created,
        build: m.app.build,
        settings_json: local.settings_json,
        input_methods_json: local.input_methods_json,
        ..Own::default()
    };
    while let Some(step) = pending.steps.first().cloned() {
        own.settings_json = pending.settings_json.clone().unwrap_or(own.settings_json);
        own.input_methods_json = pending.input_methods_json.clone().unwrap_or(own.input_methods_json);
        pending = platform_step_done(&roots, &pending.turn, &step).map_err(refused)?;
    }
    let mut ims: Value = serde_json::from_str(&own.input_methods_json)?;
    if let Some(all) = ims["all"].as_array() {
        // as the desk sends it
        let names = |v: &[Value]| -> Vec<String> { v.iter().filter_map(|i| Some(i.as_str()?.to_owned())).collect() };
        let on = names(ims["enabled"].as_array().ok_or("no input methods")?);
        ims["enabled"] = json!(sent_home(&on, &on, &names(all)));
        own.input_methods_json = ims.to_string();
    }
    for f in favorites["items"].as_array().into_iter().flatten() {
        let text = f["text"].as_str().unwrap_or_default().to_owned();
        let folder = f["folder"].as_str().unwrap_or_default().to_owned();
        own.favorites.push(Favorite { text, time: f["time"].as_i64().unwrap_or(0), sensitive: false, folder });
    }
    let folders = favorites["folders"].as_array().into_iter().flatten();
    own.clip_folders = folders.filter_map(|f| f.as_str()).map(Into::into).collect();
    // what the engine would merge into none of its own
    let engine = &roots.root(RootId::Engine).path;
    let stashes = engine.join(restore_stash::DIR);
    if stashes.exists() {
        for stash in fs::read_dir(&stashes)? {
            for f in fs::read_dir(stash?.path())? {
                let f = f?;
                if Some(f.file_name().as_os_str()) == Path::new(LEARNING).file_name() {
                    own.learning = Some(fs::read(f.path())?);
                } else {
                    youmo_os_file::rename(f.path(), engine.join(f.file_name()))?;
                }
            }
        }
        fs::remove_dir_all(&stashes)?;
    }
    let summary = export(&roots, &caps, own, out).map_err(|e| format!("{e:?}"))?;
    for l in &summary.lacks {
        eprintln!("lacks: {l:?}");
    }
    Ok(())
}

fn run(args: &[String]) -> Res<()> {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args[..] {
        ["dump", backup] => {
            let mut lines = dump(Path::new(backup))?.join("\n");
            lines.push('\n');
            Ok(std::io::stdout().write_all(lines.as_bytes())?)
        }
        ["again", platform, backup, dir, out] => {
            let platforms =
                [Platform::Android, Platform::Ios, Platform::Ohos, Platform::Windows, Platform::Mac, Platform::Linux];
            let platform = platforms
                .into_iter()
                .find(|p| p.name() == platform)
                .ok_or("android, ios, ohos, windows, macos or linux")?;
            again(platform, Path::new(backup), &PathBuf::from(dir), Path::new(out))
        }
        _ => {
            Err("youmo-backup dump <backup> | again <android|ios|ohos|windows|macos|linux> <backup> <dir> <out>".into())
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Err(e) = run(&args) {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
