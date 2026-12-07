// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The Kotlin `HostCore`'s dumps (`parity/host/case-N.tsv`, recorded by lib/engine-binding's HostDumpTest on the
//! Rust engine) held to the Rust `HostCore`'s line for line: the same engine, data and modules on both sides, so
//! a difference is the host's.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};

use youmo_engine::PinyinData;
use youmo_engine::learn::clock::{LearnClock, wall_time};
use youmo_engine::learn::control::{LearningOp, LearningResult};
use youmo_engine::runtime::dump::{DumpBlobs, with_engines_timed};
use youmo_engine::runtime::engines::{EngineHost, Engines};
use youmo_engine::runtime::settings::EngineSettings;
use youmo_engine::session::{Action, Choice, Clock, Context, Offers, Snapshot};
use youmo_host::chinese_converter::{ChineseConverter, OpenCcData};
use youmo_host::chinese_modules::{ChineseModules, ModuleFiles, ModuleInputs};
use youmo_host::host_core::{HostCore, HostSetup};
use youmo_host::host_dump::{self, DumpPlatform, DumpReload, DumpSetup};
use youmo_host::key_router::HostStrings;
use youmo_host::profile::Profile;
use youmo_host::punctuation::{PunctuationConfig, PunctuationProfile};
use youmo_host::quickphrase::QuickPhraseHooks;
use youmo_host::quickphrase_book::{QuickPhraseBook, QuickPhraseEntry};
use youmo_host::quickphrase_table::{FilePkgDataDir, PkgDataDir, QuickPhraseTable};

/// The engines' wall clock at the host's uptime 0, as the Kotlin side's `VirtualHostClock(EPOCH)`.
const EPOCH: i64 = 1_765_000_000_000;

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

fn parity(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../parity").join(name)
}

struct At(AtomicI64);

impl LearnClock for At {
    fn now(&self) -> i64 {
        self.0.load(Ordering::SeqCst)
    }

    fn offset(&self, _at: i64) -> i32 {
        0
    }
}

/// The engines lent to the core, and to the platform's `context` between its calls.
struct Lent<'a, 'd>(Rc<RefCell<&'a mut Engines<'d>>>);

impl EngineHost for Lent<'_, '_> {
    fn event(&mut self, im: &str, event: i32, arg: i32, learning: bool, payload: Option<&Action>) -> Snapshot {
        self.0.borrow_mut().event(im, event, arg, learning, payload)
    }
    fn candidates(&mut self, im: &str, from: i32, count: i32) -> Vec<Choice> {
        EngineHost::candidates(*self.0.borrow_mut(), im, from, count)
    }
    fn offers(&mut self, im: &str, index: i32) -> Offers {
        EngineHost::offers(*self.0.borrow_mut(), im, index)
    }
    fn settings(&mut self, settings: EngineSettings) {
        EngineHost::settings(*self.0.borrow_mut(), settings)
    }
    fn learning(&mut self, im: Option<&str>, op: &LearningOp) -> LearningResult {
        EngineHost::learning(*self.0.borrow_mut(), im, op)
    }
}

fn read(p: &Path) -> Vec<u8> {
    std::fs::read(p).unwrap_or_else(|e| panic!("{}: {e}", p.display()))
}

/// The app's module files: its punctuation, its quick input files with the user's own entries ([r]'s `mine`).
fn files(r: DumpReload) -> ModuleFiles {
    let pkg = repo().join("app/src/main/host-assets/pkgdata");
    let punc = String::from_utf8(read(&pkg.join("punctuation/punc.mb.zh_CN"))).unwrap();
    let user = FilePkgDataDir(repo().join("lib/ime-core/src/test/resources/host/quickphrase-fixture/user"));
    let app = FilePkgDataDir(pkg);
    let table = QuickPhraseTable::load(&[&user as &dyn PkgDataDir, &app]);
    let mine = |content: &str, note: &str| QuickPhraseEntry {
        key: "wz".into(),
        content: content.into(),
        note: note.into(),
        folder: String::new(),
    };
    let mine = if r.mine {
        vec![mine("https://www.baidu.com", "百度"), mine("https://www.sina.com.cn", "新浪")]
    } else {
        Vec::new()
    };
    let book = Arc::new(QuickPhraseBook::new(table, mine, HashMap::new()));
    ModuleFiles {
        punctuation_profile: PunctuationProfile::parse(&punc),
        punctuation_config: PunctuationConfig { half_width_after_latin_or_number: r.half_width, ..Default::default() },
        chttrans_enabled: r.chttrans,
        quick_phrases: Box::new(move || book.clone()),
    }
}

/// The app's modules over its own data: its module files, OpenCC's s2tw, its Unicode names.
fn inputs(setup: &DumpSetup, learn: Arc<At>) -> ModuleInputs {
    let pkg = repo().join("app/src/main/host-assets/pkgdata");
    let f = files(DumpReload { half_width: setup.half_width, chttrans: setup.chttrans.clone(), mine: true });
    let mut inputs = ModuleInputs::new(f.punctuation_profile);
    inputs.punctuation_config = f.punctuation_config;
    inputs.chttrans_enabled = f.chttrans_enabled;
    inputs.quick_phrases = f.quick_phrases;
    let opencc = repo().join("lib/ime-dict-tool/opencc");
    let dicts: Vec<_> = ChineseConverter::S2TW
        .iter()
        .map(|n| OpenCcData::parse(&String::from_utf8(read(&opencc.join(format!("{n}.txt")))).unwrap()))
        .collect();
    let mut converter =
        Some(ChineseConverter::s2tw(&OpenCcData::read(OpenCcData::write(&dicts).unwrap()).unwrap()).unwrap());
    inputs.converter = Box::new(move || converter.take());
    inputs.quick_phrase_hooks = QuickPhraseHooks { now: Box::new(move || learn.now()), ..Default::default() };
    let unicode = pkg.join("unicode/charselectdata");
    inputs.char_select_data = Box::new(move || std::fs::read(&unicode).ok());
    inputs.background = Box::new(|job| job());
    inputs
}

/// [script] through a core on the dumps' engines, its lines.
fn run(data: &PinyinData<'_>, script: &str) -> String {
    let blobs = DumpBlobs(Some(parity("engine/files")));
    let learn = Arc::new(At(AtomicI64::new(EPOCH)));
    let clock = Clock::shared();
    let mut out = String::new();
    with_engines_timed(data, &blobs, None, learn.clone(), clock.clone(), |engines| {
        let mut at = |uptime: i64| {
            learn.0.store(EPOCH + uptime, Ordering::SeqCst);
            clock.uptime.set(uptime);
            clock.now.set(wall_time(EPOCH + uptime));
        };
        at(0);
        let mut lines = script.lines().peekable();
        let mut setup = DumpSetup::default();
        while let Some(l) = lines.next_if(|l| l.starts_with('@')) {
            setup.line(l);
            out.push_str(l);
            out.push('\n');
        }
        let available = HostSetup::new(Profile::default("Default")).available;
        let mut host = HostSetup::new(Profile::load(None, &available, "Default"));
        host.first_run = setup.first_run;
        host.show_input_method_information = setup.show_info;
        let strings = HostStrings::english();
        let modules = ChineseModules::new(inputs(&setup, learn.clone()), &strings);
        let engines = Rc::new(RefCell::new(engines));
        let mut context = |im: &str, c: &Context, learning: bool| engines.borrow_mut().context(im, c, learning);
        let mut core = HostCore::new(Box::new(Lent(engines.clone())), host, Some(modules));
        // the Kotlin core tells its making to no one: its listeners come after
        core.take_events();
        core.configure(&setup.options);
        for e in core.take_events() {
            host_dump::event(&e, &mut out);
        }
        let mut platform = DumpPlatform { at: &mut at, context: &mut context, files: &mut files };
        for l in lines {
            host_dump::line(&mut core, l, &mut platform, &mut out);
        }
    });
    out
}

/// A case's script back from its dump: the lines it echoed.
fn script_of(dump: &str) -> String {
    let lines: Vec<&str> =
        dump.lines().filter(|l| l.starts_with(['@', '>', '?', '#']) || l.starts_with("tick ")).collect();
    lines.join("\n")
}

/// Lines known to differ, by case: listed so any other difference fails, and a fixed one too.
const KNOWN: &[(usize, &[usize])] = &[];

#[test]
fn host_core_tells_as_kotlin() {
    let buf = std::fs::read(parity("fixture.data")).expect("fixture.data");
    let data = PinyinData::open(&buf, true).expect("the fixture opens");
    let mut cases = 0;
    for n in 0.. {
        let Ok(expected) = std::fs::read_to_string(parity(&format!("host/case-{n}.tsv"))) else { break };
        let actual = run(&data, &script_of(&expected));
        let known: &[usize] = KNOWN.iter().find(|k| k.0 == n).map_or(&[], |k| k.1);
        let mut differing = Vec::new();
        for (i, (e, a)) in expected.lines().zip(actual.lines()).enumerate() {
            if e != a {
                assert!(known.contains(&(i + 1)), "case-{n} line {}:\n  kotlin: {e}\n  rust:   {a}", i + 1);
                differing.push(i + 1);
            }
        }
        assert_eq!(expected.lines().count(), actual.lines().count(), "case-{n}: lines");
        assert_eq!(differing, known, "case-{n}: the known differences");
        cases += 1;
    }
    assert_eq!(cases, 32, "the host cases: a case-n.tsv missing ends the run early");
}
