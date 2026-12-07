// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::*;
use crate::tests::{Files, start};
use std::path::PathBuf;

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

fn pkg() -> PathBuf {
    repo().join("app/src/main/host-assets/pkgdata")
}

fn time(uptime: i64) -> Time {
    Time { now: 1_765_000_000_000 + uptime, uptime, offset: 0 }
}

// a directory's files by their path in it, as the platform gives them
fn given(dir: &std::path::Path) -> HashMap<String, Vec<u8>> {
    fn walk(root: &std::path::Path, dir: &std::path::Path, out: &mut HashMap<String, Vec<u8>>) {
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(root, &p, out);
            } else {
                let name = p.strip_prefix(root).unwrap().to_string_lossy().into_owned();
                out.insert(name, std::fs::read(&p).unwrap());
            }
        }
    }
    let mut out = HashMap::new();
    walk(dir, dir, &mut out);
    out
}

fn modules(background: bool) -> RsModuleInputs {
    RsModuleInputs {
        files: module_files(Vec::new()),
        converter: None,
        char_select_data: std::fs::read(pkg().join("unicode/charselectdata")).ok(),
        clipboard: Utf16(Vec::new()),
        background,
    }
}

fn module_files(mine: Vec<RsQuickPhraseEntry>) -> RsModuleFiles {
    RsModuleFiles {
        punctuation: std::fs::read_to_string(pkg().join("punctuation/punc.mb.zh_CN")).unwrap(),
        punctuation_enabled: true,
        half_width_after_latin_or_number: false,
        type_paired_together: false,
        chttrans_enabled: Vec::new(),
        quick_phrase_dirs: vec![
            given(&repo().join("lib/ime-core/src/test/resources/host/quickphrase-fixture/user")),
            given(&pkg()),
        ],
        mine,
        used: Vec::new(),
    }
}

fn setup() -> RsHostSetup {
    RsHostSetup { profile: None, first_run: true, show_input_method_information: false, auto_level: "HIGH".into() }
}

fn open(engine: &Arc<RustEngine>, background: bool) -> Arc<RustHost> {
    open_with(engine, modules(background))
}

fn open_with(engine: &Arc<RustEngine>, m: RsModuleInputs) -> Arc<RustHost> {
    let host = open_host(engine.clone(), time(0), setup(), Some(m)).unwrap().host;
    host.activate(time(1), 1).unwrap();
    host.set_capabilities(time(1), 34).unwrap();
    host.focus(time(1), true).unwrap();
    host
}

fn typed(host: &RustHost, at: i64, keys: &str) {
    for c in keys.chars() {
        host.send_key(time(at), c as i32, 0, false, false, -1, None).unwrap();
    }
}

#[test]
fn a_host_opened_off_the_engines_thread_is_refused() {
    let engine = RustEngine::open(Arc::new(Files::default()), start(None));
    let made = std::thread::spawn(move || open_host(engine, time(0), setup(), None).err()).join().unwrap();
    assert_eq!(Some(EngineError::OffThread), made);
}

#[test]
fn closing_the_host_lets_the_engine_go_and_every_entry_after_answers_closed() {
    let engine = RustEngine::open(Arc::new(Files::default()), start(None));
    let host = open(&engine, false);
    typed(&host, 2, "ni");
    assert!(Arc::strong_count(&engine) > 1);
    let off = host.clone();
    assert_eq!(Some(EngineError::OffThread), std::thread::spawn(move || off.close_host().err()).join().unwrap());
    host.close_host().unwrap();
    assert_eq!(1, Arc::strong_count(&engine), "the host's door and modules hold the engine no more");
    assert_eq!(Err(EngineError::Closed), host.is_empty());
    assert_eq!(Some(EngineError::Closed), host.tick(time(3)).err());
    host.close_host().unwrap();
}

#[test]
fn a_door_refused_inside_a_key_is_counted_not_thrown() {
    let engine = RustEngine::open(Arc::new(Files::default()), start(None));
    let host = open(&engine, false);
    engine.close_engine().unwrap();
    typed(&host, 2, "n");
    assert!(host.failures().unwrap().values().sum::<u64>() > 0, "{:?}", host.failures());
}

#[test]
fn quick_inputs_book_built_on_its_own_thread_is_the_one_typed_through() {
    for background in [false, true] {
        let engine = RustEngine::open(Arc::new(Files::default()), start(None));
        let host = open(&engine, background);
        host.trigger_quick_phrase(time(2)).unwrap();
        typed(&host, 3, "sm");
        assert!(!host.candidates(time(3), 0, 4).unwrap().is_empty(), "background {background}");
    }
}

fn shown(host: &RustHost, at: i64) -> Vec<String> {
    host.candidates(time(at), 0, 4).unwrap().iter().map(|c| String::from_utf16_lossy(&c.text.0)).collect()
}

#[test]
fn unicode_input_lists_the_clipboard_given_at_the_making_then_the_one_told_last_from_any_thread() {
    let engine = RustEngine::open(Arc::new(Files::default()), start(None));
    let mut m = modules(false);
    m.clipboard = Utf16("亚".encode_utf16().collect());
    let host = open_with(&engine, m);
    host.trigger_unicode(time(2)).unwrap();
    assert_eq!(vec!["亚"], shown(&host, 2));
    host.reset(time(3), false).unwrap();
    let other = host.clone();
    std::thread::spawn(move || other.set_clipboard(Utf16("亚产".encode_utf16().collect()))).join().unwrap();
    host.trigger_unicode(time(4)).unwrap();
    assert_eq!(vec!["亚", "产"], shown(&host, 4));
    host.close_host().unwrap();
}

#[test]
fn reloaded_module_files_are_the_ones_typed_through_and_an_open_list_is_redrawn() {
    for background in [false, true] {
        let engine = RustEngine::open(Arc::new(Files::default()), start(None));
        let mut m = modules(background);
        let mine =
            RsQuickPhraseEntry {
                key: "wz".into(), content: "幽默".into(), note: String::new(), folder: String::new()
            };
        m.files = module_files(vec![mine]);
        let host = open_with(&engine, m);
        host.trigger_quick_phrase(time(2)).unwrap();
        typed(&host, 3, "wz");
        assert!(shown(&host, 3).contains(&"幽默".to_string()), "background {background}");
        let out = host.reload_modules(time(4), module_files(Vec::new())).unwrap();
        assert!(!out.events.is_empty(), "the open list redrawn: background {background}");
        assert!(!shown(&host, 4).contains(&"幽默".to_string()), "background {background}");
        host.close_host().unwrap();
    }
}

#[test]
fn a_making_that_panicked_is_none_at_every_asking_not_a_panic() {
    for background in [false, true] {
        let later: Arc<Later<u8>> = Later::new(background, || panic!("unreadable"));
        assert_eq!((None, None), (later.get(), later.get()));
    }
    assert_eq!(Some(7), Later::new(true, || 7u8).get());
}
