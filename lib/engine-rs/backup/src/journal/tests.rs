use crate::disk::hook::{HOOK, NOW, ONE_PARENT, Op};
use crate::disk::{self, lock};
use crate::inspect::tests::{
    Phone, data, fxlb, it, launch, layout_xml, on_one_volume, phone, roots_of, saved, theme_named, theme_xml, tree,
    written,
};
use crate::slot::{JOURNAL_COPY, token_dir};
use crate::*;
use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use youmo_engine::learn::backup::backups;

type Tree = BTreeMap<PathBuf, Option<Vec<u8>>>;

const T0: u64 = 1_796_000_000_000;
const HOUR: u64 = 60 * 60 * 1000;

struct Killed;

fn hooked<R>(f: impl FnMut(Op, &Path, &Path) -> io::Result<()> + 'static, run: impl FnOnce() -> R) -> R {
    HOOK.set(Some(Box::new(f)));
    let r = catch_unwind(AssertUnwindSafe(run));
    HOOK.set(None);
    r.unwrap_or_else(|e| resume_unwind(e))
}

/// `run` with its process killed at its `n`th change to the disk; None where it was.
fn killed_at<R>(mut n: usize, run: impl FnOnce() -> R) -> Option<R> {
    let count = move |op: Op, _: &Path, _: &Path| {
        if op == Op::Sync {
            return Ok(());
        }
        if n == 0 {
            resume_unwind(Box::new(Killed));
        }
        n -= 1;
        Ok(())
    };
    match catch_unwind(AssertUnwindSafe(|| hooked(count, run))) {
        Ok(r) => Some(r),
        Err(e) if e.is::<Killed>() => None,
        Err(e) => resume_unwind(e),
    }
}

/// `run` with its process killed at its first change `at` tells.
fn killed_when<R>(at: impl Fn(Op, &Path, &Path) -> bool + 'static, run: impl FnOnce() -> R) {
    let stop = move |op: Op, a: &Path, b: &Path| if at(op, a, b) { resume_unwind(Box::new(Killed)) } else { Ok(()) };
    let r = catch_unwind(AssertUnwindSafe(|| hooked(stop, run)));
    assert!(r.is_err_and(|e| e.is::<Killed>()), "killed");
}

fn tok(s: &str) -> Token {
    Token::new(s).unwrap()
}

/// A backup of another platform's, `mark` in each of its files: files replaced and new, on both volumes, in
/// directories the phone has and has not, and one the writer emptied.
fn backup(mark: &str) -> Vec<u8> {
    let m = mark.as_bytes();
    let layout = layout_xml("tide-18") + &format!("<!--{mark}-->");
    let theme = format!("themes/new-{mark}/");
    let theme_file = format!("{theme}theme.xml");
    written(
        "ohos",
        &["customphrase", "commonwords", "quickphrase"],
        vec![
            it("settings", "settings.json"),
            it("input-methods", "input-methods.json"),
            it("learning", "words/learning.fxlb"),
            it("english-blocked", "words/words.en.blocked"),
            it("customphrase", "data/pinyin/customphrase"),
            it("quickphrase", "data/quickphrase.d/"),
            it("dictionary", "data/pinyin/dictionaries/词库.txt"),
            it("theme", "themes/mine/"),
            it("theme", &theme),
            it("layout", "layouts/tide-18.xml"),
        ],
        &[
            ("settings.json", settings(mark).as_bytes()),
            ("input-methods.json", IMS.as_bytes()),
            ("words/learning.fxlb", &fxlb()),
            ("words/words.en.blocked", m),
            ("data/pinyin/customphrase", m),
            ("data/quickphrase.d/x.mb", m),
            ("data/pinyin/dictionaries/词库.txt", m),
            ("themes/mine/theme.xml", theme_xml()),
            (&theme_file, theme_named(&format!("new-{mark}")).as_bytes()),
            ("layouts/tide-18.xml", layout.as_bytes()),
        ],
    )
}

const IMS: &str = r#"{"v":1,"enabled":["en"],"offered":["en"]}"#;

fn settings(mark: &str) -> String {
    format!("{{\"v\":1,\"values\":{{\"app_language\":\"{mark}\"}}}}\n")
}

fn local(s: &str) -> LocalState {
    LocalState { settings_json: s.into(), input_methods_json: IMS.into() }
}

fn start() -> Phone {
    NOW.set(Some(T0));
    let mut ph = phone();
    if ONE_PARENT.get() {
        on_one_volume(&mut ph);
    }
    fs::write(ph.dir.path().join("ext/data/pinyin/commonwords.txt"), "old common").unwrap();
    ph
}

/// Inspected and prepared, with a step of the platform's own.
fn ready(ph: &Phone, mark: &str) -> Result<(), Refusal> {
    let t = tok(mark);
    inspect(saved(&backup(mark)).path(), &ph.caps, &ph.roots, &t, &launch())?;
    let files = ph.roots.primary().join(RESTORE_DIR).join(mark);
    fs::write(files.join("p.xml"), mark).unwrap();
    let prefs = Place { root: "shared_prefs".into(), rel: "p.xml".into() };
    prepare(&ph.roots, &t, &local("before"), vec![Step { src: Some("p.xml".into()), dst: prefs }])
}

/// The platform's steps done and told, until none is left; what it was last given to write.
fn platform(roots: &Roots, mut p: Pending) -> (Pending, Option<String>) {
    let mut wrote = None;
    // a step told done that comes back would turn this into a loop no kill ends
    for _ in 0..1000 {
        let Some(s) = p.steps.first().cloned() else { return (p, wrote) };
        wrote = p.settings_json.clone().or(wrote);
        p = platform_step_done(roots, &p.turn, &s).unwrap();
    }
    panic!("steps never done: {p:?}")
}

/// Whether [p] is [dir] (`/` between names) or under it, somewhere along it, whatever the system's separator.
fn is_under(p: &Path, dir: &str) -> bool {
    let want: Vec<&str> = dir.split('/').collect();
    let names: Vec<_> = p.components().map(|c| c.as_os_str().to_string_lossy()).collect();
    names.windows(want.len()).any(|w| w.iter().zip(&want).all(|(a, b)| a == b))
}

fn restore(ph: &Phone, mark: &str) -> Option<String> {
    ready(ph, mark).unwrap();
    let (p, wrote) = platform(&ph.roots, commit(&ph.roots, &tok(mark)).unwrap());
    assert!(!p.still_pending, "{p:?}");
    wrote
}

fn next_start(ph: &Phone) -> Pending {
    let p = platform(&ph.roots, recover(&ph.roots, &Role::App { launch: tok("launch-2") })).0;
    if ONE_PARENT.get() {
        // what was let go of inside `.youmo-restore/` is deleted by now, and that can go
        recover(&ph.roots, &Role::Keyboard);
    }
    p
}

/// As HarmonyOS's data group: one volume, a directory renamed and given no other parent.
fn one_parent(run: impl FnOnce()) {
    ONE_PARENT.set(true);
    let r = catch_unwind(AssertUnwindSafe(run));
    ONE_PARENT.set(false);
    r.unwrap_or_else(|e| resume_unwind(e))
}

/// The phone's own files, by their paths on it.
fn own(ph: &Phone) -> Tree {
    let files = data(ph).into_iter().filter(|(p, _)| !p.to_string_lossy().contains(".youmo-"));
    files.map(|(p, b)| (p.strip_prefix(ph.dir.path()).unwrap().to_path_buf(), b)).collect()
}

/// The phone once "a" is restored.
fn restored() -> Tree {
    let ph = start();
    restore(&ph, "a");
    own(&ph)
}

/// The engine's merge: a copy made, the stashes it is from before listed, each deleted.
fn merge(ph: &Phone, names: &str) -> PathBuf {
    let engine = ph.dir.path().join("files/engine");
    let copies = engine.join(backups::DIR);
    fs::create_dir_all(&copies).unwrap();
    fs::remove_dir_all(engine.join("learn.restore")).unwrap();
    fs::write(copies.join(backups::BEFORE_RESTORE), "copy").unwrap();
    fs::write(copies.join(backups::BEFORE_RESTORE_STASHES), names).unwrap();
    copies.join(backups::BEFORE_RESTORE)
}

/// The move of `from` to `to`, by the ends of their paths, fails.
fn failing(from: &'static str, to: &'static str) -> impl FnMut(Op, &Path, &Path) -> io::Result<()> {
    move |op, a, b| match op == Op::Move && a.ends_with(from) && b.ends_with(to) {
        true => Err(io::ErrorKind::NotFound.into()),
        false => Ok(()),
    }
}

fn left(ph: &Phone) -> Vec<PathBuf> {
    tree(ph.dir.path()).into_keys().filter(|p| p.to_string_lossy().contains(".youmo-")).collect()
}

fn stashes(ph: &Phone) -> Vec<String> {
    disk::names(&ph.dir.path().join("files/engine/learn.restore")).unwrap()
}

#[test]
fn a_restore_and_its_undo() {
    let ph = start();
    let p = ph.dir.path();
    let before = tree(p);
    // a rename across the volumes fails as it would on a phone
    let ext = p.join("ext");
    let mounts = move |op: Op, a: &Path, b: &Path| match op == Op::Move && a.starts_with(&ext) != b.starts_with(&ext) {
        true => Err(io::ErrorKind::CrossesDevices.into()),
        false => Ok(()),
    };
    hooked(mounts, || {
        assert_eq!(restore(&ph, "a"), Some(settings("a")), "the backup's settings");
        let read = |f: &str| fs::read_to_string(p.join(f)).unwrap();
        for f in [
            "ext/data/pinyin/customphrase",
            "ext/data/data/quickphrase.d/x.mb",
            "ext/data/pinyin/dictionaries/词库.txt",
            "shared_prefs/p.xml",
            &format!("files/engine/learn.restore/{T0}/words.en.blocked"),
        ] {
            assert_eq!(read(f), "a", "{f}");
        }
        assert!(read("files/layouts/tide-18.xml").ends_with("<!--a-->"));
        assert!(!p.join("ext/data/data/quickphrase.d/old.mb").exists(), "replaced whole");
        assert!(!p.join("ext/data/pinyin/commonwords.txt").exists(), "emptied by its writer");
        assert!(!p.join("files/engine/words.en.blocked").exists(), "the engine's to merge");
        assert_eq!(read("files/engine/learn.log"), "old learning");
        assert!(left(&ph).iter().all(|p| p.to_string_lossy().contains(UNDO_DIR)), "{:?}", left(&ph));

        let info = undo_info(&ph.roots).unwrap();
        let expires = T0 + UNDO_MILLIS;
        assert_eq!(info, UndoInfo { time: T0, expires, learning: LearningUndo::Pending, unavailable: false });
        let (done, wrote) = platform(&ph.roots, undo(&ph.roots, &tok("u"), &launch(), &local("now")).unwrap());
        assert_eq!((done.still_pending, wrote.as_deref()), (false, Some("before")));
        assert_eq!(tree(p), before, "byte for byte, no directory more");
        assert_eq!(undo_info(&ph.roots), None);
        assert_eq!(undo(&ph.roots, &tok("u2"), &launch(), &local("")), Err(Refusal::NothingToUndo));
        assert_eq!(tree(p), before);
    });
}

/// Another platform's backup with the imported 辅助码 table or without, its writer owning every kind it may.
fn aux_backup(table: Option<&[u8]>) -> Vec<u8> {
    let set = settings("a");
    let mut items = vec![it("settings", "settings.json"), it("input-methods", "input-methods.json")];
    let mut entries: Vec<(&str, &[u8])> =
        vec![("settings.json", set.as_bytes()), ("input-methods.json", IMS.as_bytes())];
    if let Some(t) = table {
        items.push(it("auxcode", AUX_CODE));
        entries.push((AUX_CODE, t));
    }
    let owns = ["customphrase", "commonwords", "rarechars", "voice-writing", "quickphrase", "fcitx-config", "auxcode"];
    written("ios", &owns, items, &entries)
}

fn restore_aux(ph: &Phone, table: Option<&[u8]>) {
    let t = tok("aux");
    inspect(saved(&aux_backup(table)).path(), &ph.caps, &ph.roots, &t, &launch()).unwrap();
    prepare(&ph.roots, &t, &local("before"), vec![]).unwrap();
    assert!(!platform(&ph.roots, commit(&ph.roots, &t).unwrap()).0.still_pending);
}

fn undo_aux(ph: &Phone) {
    assert!(!platform(&ph.roots, undo(&ph.roots, &tok("u"), &launch(), &local("now")).unwrap()).0.still_pending);
}

fn aux_table(ph: &Phone) -> Option<String> {
    fs::read_to_string(ph.dir.path().join("files/engine/auxcode.txt")).ok()
}

// @Uat("ST-371")
#[test]
fn the_aux_code_table_replaces_the_phones_and_the_undo_brings_it_back() {
    let ph = start();
    fs::write(ph.dir.path().join("files/engine/auxcode.txt"), "啊=aa\n").unwrap();
    let before = tree(ph.dir.path());
    restore_aux(&ph, Some("啊=kk\n".as_bytes()));
    assert_eq!(aux_table(&ph).as_deref(), Some("啊=kk\n"));
    undo_aux(&ph);
    assert_eq!(tree(ph.dir.path()), before);
}

// @Uat("ST-371")
#[test]
fn a_backup_without_the_aux_code_table_leaves_the_phones() {
    let ph = start();
    fs::write(ph.dir.path().join("files/engine/auxcode.txt"), "啊=aa\n").unwrap();
    restore_aux(&ph, None);
    assert_eq!(aux_table(&ph).as_deref(), Some("啊=aa\n"), "even from a writer owning it");
}

// @Uat("ST-371")
#[test]
fn an_aux_code_table_put_on_a_phone_without_one_goes_with_the_undo() {
    let ph = start();
    let before = tree(ph.dir.path());
    restore_aux(&ph, Some("啊=kk\n".as_bytes()));
    assert_eq!(aux_table(&ph).as_deref(), Some("啊=kk\n"));
    undo_aux(&ph);
    assert_eq!(aux_table(&ph), None);
    assert_eq!(tree(ph.dir.path()), before);
}

// after a kill at any change, the next start leaves the phone all old with the last undo, or all new with its own
#[test]
fn a_restore_killed_anywhere() {
    let (mut n, mut old, mut new) = (0, 0, 0);
    let third = {
        let ph = start();
        restore(&ph, "a");
        NOW.set(Some(T0 + 1));
        restore(&ph, "b");
        own(&ph)
    };
    loop {
        let ph = start();
        let first = own(&ph);
        restore(&ph, "a");
        let second = own(&ph);
        NOW.set(Some(T0 + 1));
        let done = killed_at(n, || restore(&ph, "b")).is_some();
        let p = next_start(&ph);
        assert!(!p.still_pending, "{n}: {p:?}");
        let now = own(&ph);
        let time = undo_info(&ph.roots).unwrap_or_else(|| panic!("{n}: an undo")).time;
        assert!(left(&ph).iter().all(|p| p.to_string_lossy().contains(UNDO_DIR)), "{n}: {:?}", left(&ph));
        let ids = disk::names(&ph.roots.primary().join(UNDO_DIR)).unwrap();
        assert_eq!(ids.len(), 2, "{n}: CURRENT and its own {ids:?}");
        if now == second {
            assert_eq!(time, T0, "{n}");
            old += 1;
        } else {
            assert!(now == third, "{n}: all of it");
            assert_eq!(time, T0 + 1, "{n}");
            new += 1;
        }
        let back = if now == second { &first } else { &second };
        platform(&ph.roots, undo(&ph.roots, &tok("u"), &launch(), &local("")).unwrap());
        assert!(own(&ph) == *back, "{n}: undone");
        if done {
            break;
        }
        n += 1;
    }
    assert!(old > 20 && new > 20, "{old} {new}");
}

// and at any change of the start that does the rest
#[test]
fn a_recovery_killed_anywhere() {
    let committed = |_: Op, _: &Path, b: &Path| b.to_string_lossy().contains(UNDO_DIR);
    let at_steps =
        |op: Op, a: &Path, b: &Path| op == Op::Move && (a.ends_with("COMMITTED.json") || b.ends_with("undo/3"));
    let after = restored();
    for late in [false, true] {
        let mut n = 0;
        loop {
            let ph = start();
            let before = own(&ph);
            if late {
                killed_when(committed, || restore(&ph, "a"));
            } else {
                killed_when(at_steps, || restore(&ph, "a"));
            }
            let done = killed_at(n, || next_start(&ph)).is_some();
            assert!(!next_start(&ph).still_pending);
            assert!(own(&ph) == after, "{n}: all of it");
            assert_eq!(undo_info(&ph.roots).map(|u| u.time), Some(T0), "{n}");
            platform(&ph.roots, undo(&ph.roots, &tok("u"), &launch(), &local("")).unwrap());
            assert!(own(&ph) == before, "{n}: undone");
            if done {
                break;
            }
            n += 1;
        }
        assert!(n > 5);
    }
}

#[test]
fn an_undo_killed_anywhere() {
    let (mut n, mut not) = (0, 0);
    loop {
        let ph = start();
        let before = own(&ph);
        restore(&ph, "a");
        let after = own(&ph);
        let done = killed_at(n, || {
            platform(&ph.roots, undo(&ph.roots, &tok("u"), &launch(), &local("now")).unwrap());
        });
        let p = next_start(&ph);
        assert!(!p.still_pending, "{n}: {p:?}");
        if undo_info(&ph.roots).is_some() {
            assert!(own(&ph) == after, "{n}: not undone");
            platform(&ph.roots, undo(&ph.roots, &tok("u2"), &launch(), &local("now")).unwrap());
            not += 1;
        }
        assert!(own(&ph) == before, "{n}: undone");
        next_start(&ph);
        assert!(left(&ph).is_empty(), "{n}: {:?}", left(&ph));
        if done.is_some() {
            break;
        }
        n += 1;
    }
    assert!(not > 5 && n - not > 10, "{not} of {n}");
}

#[test]
fn an_undo_half_done_outlives_its_snapshots_time() {
    let ph = start();
    let before = tree(ph.dir.path());
    restore(&ph, "a");
    killed_when(
        |op, a, b| op == Op::Move && a.ends_with(".youmo-undo/a/3") && !b.ends_with("probe"),
        || undo(&ph.roots, &tok("u"), &launch(), &local("now")),
    );
    NOW.set(Some(T0 + 2 * UNDO_MILLIS));
    assert_eq!(undo_info(&ph.roots), None, "committed and not done");
    assert!(!next_start(&ph).still_pending);
    assert_eq!(tree(ph.dir.path()), before);
}

#[test]
fn a_volume_told_wrong_is_found_before_the_commit() {
    let ph = start();
    let p = ph.dir.path().to_path_buf();
    let before = own(&ph);
    let ext = p.join("ext");
    let mounts = move |op: Op, a: &Path, b: &Path| match op == Op::Move && a.starts_with(&ext) != b.starts_with(&ext) {
        true => Err(io::ErrorKind::CrossesDevices.into()),
        false => Ok(()),
    };
    let wrong = |v| Root { path: p.join("ext/data"), volume: v };
    let r = |d: &str, volume| Root { path: p.join(d), volume };
    let wrong = Roots::new(
        r("files/engine", 0),
        wrong(0),
        r("ext/config", 1),
        r("ext/theme/v4", 1),
        r("files/layouts", 0),
        vec![("shared_prefs".into(), r("shared_prefs", 0))],
        ph.roots.volumes().to_vec(),
    )
    .unwrap();
    hooked(mounts, || {
        let zip = saved(&backup("a"));
        let refused = inspect(zip.path(), &ph.caps, &wrong, &tok("a"), &launch()).unwrap_err();
        assert_eq!(refused, Refusal::CrossVolume { item: "data/".into() });
        assert!(left(&ph).is_empty());
        // the commit's own: the roots right until then
        ready(&ph, "a").unwrap();
        let staged = ph.roots.primary().join(RESTORE_DIR).join("a/staging/data");
        fs::create_dir_all(staged.parent().unwrap()).unwrap();
        fs::rename(p.join("ext/.youmo-restore/a/staging/data"), staged).unwrap();
        let refused = commit(&wrong, &tok("a")).unwrap_err();
        assert!(matches!(refused, Refusal::CrossVolume { .. }), "{refused:?}");
    });
    assert!(!left(&ph).iter().any(|p| p.ends_with("COMMITTED.json")));
    assert_eq!(own(&ph), before);
}

#[test]
fn a_probe_killed_between_its_renames_is_taken_away() {
    let ph = start();
    let before = tree(ph.dir.path());
    killed_when(|_, a, _| a.ends_with(".youmo-probe-a"), || ready(&ph, "a"));
    assert!(left(&ph).iter().any(|p| p.ends_with(".youmo-probe-a")));
    next_start(&ph);
    assert_eq!(tree(ph.dir.path()), before);
}

#[test]
fn one_at_a_time() {
    let ph = start();
    restore(&ph, "a");
    ready(&ph, "b").unwrap();
    let other = ph.roots.primary().join(RESTORE_DIR).join("c");
    fs::create_dir_all(&other).unwrap();
    let p = commit(&ph.roots, &tok("b")).unwrap();
    assert!(p.still_pending && p.reason.is_none() && p.did_steps);
    assert_eq!(p.steps, [SETTINGS, INPUT_METHODS]);
    let before = tree(ph.dir.path());
    assert_eq!(ready(&ph, "d"), Err(Refusal::Busy));
    assert_eq!(undo(&ph.roots, &tok("u"), &launch(), &local("")), Err(Refusal::Busy));
    assert_eq!(undo_info(&ph.roots), None);
    assert!(commit(&ph.roots, &tok("c")).is_err());
    discard(&ph.roots, &tok("b"));
    discard(&ph.roots, &tok("c"));
    heartbeat(&ph.roots, &tok("d"));
    assert_eq!(tree(ph.dir.path()), before, "nothing let go of, nothing changed");
    // the snapshot asked to go meanwhile: the one this restore leaves goes too
    drop_undo(&ph.roots).unwrap();
    assert!(ph.roots.primary().join(UNDO_DIR).join("a").is_dir());
    assert!(!next_start(&ph).still_pending);
    assert!(left(&ph).is_empty(), "{:?}", left(&ph));
}

#[test]
fn a_staging_is_its_apps() {
    let ph = start();
    let before = tree(ph.dir.path());
    let there = || left(&ph).iter().any(|p| p.ends_with("a/staging"));
    ready(&ph, "a").unwrap();
    recover(&ph.roots, &Role::Keyboard);
    recover(&ph.roots, &Role::App { launch: launch() });
    assert!(there(), "the keyboard's recovery and its own App's leave it");
    NOW.set(Some(T0 + HOUR));
    heartbeat(&ph.roots, &tok("a"));
    NOW.set(Some(T0 + 2 * HOUR));
    recover(&ph.roots, &Role::Keyboard);
    assert!(there(), "heard from within the hour");
    NOW.set(Some(T0 + 2 * HOUR + 1));
    recover(&ph.roots, &Role::Keyboard);
    assert_eq!(tree(ph.dir.path()), before, "silent for an hour");
    assert_eq!(prepare(&ph.roots, &tok("a"), &local(""), vec![]), Err(Refusal::ReadAgain));
    assert_eq!(commit(&ph.roots, &tok("a")), Err(Refusal::ReadAgain));
    assert_eq!(tree(ph.dir.path()), before, "none made again in its place");

    ready(&ph, "b").unwrap();
    recover(&ph.roots, &Role::App { launch: tok("launch-2") });
    assert_eq!(tree(ph.dir.path()), before, "another launch's");
    ready(&ph, "c").unwrap();
    ready(&ph, "d").unwrap();
    assert!(!left(&ph).iter().any(|p| p.ends_with(".youmo-restore/c")), "another file picked");
    discard(&ph.roots, &tok("d"));
    assert_eq!(tree(ph.dir.path()), before, "cancelled");
}

// cancelled, the rest of it would be written to a staging no one deletes
#[test]
fn a_staging_let_go_of_as_it_is_read_is_not_made_again() {
    let mut n = 0_usize;
    loop {
        let ph = start();
        let before = tree(ph.dir.path());
        let roots = ph.roots.clone();
        let left = std::rc::Rc::new(std::cell::Cell::new(Some(n)));
        let count = left.clone();
        let cancel = move |_: Op, a: &Path, b: &Path| {
            let read = |p: &Path| is_under(p, "a/staging") || p.ends_with("a/inspected.json");
            if let Some(i) = count.get().filter(|_| read(a) || read(b)) {
                count.set(i.checked_sub(1));
                if i == 0 {
                    std::thread::scope(|s| s.spawn(|| discard(&roots, &tok("a"))).join().unwrap());
                }
            }
            Ok(())
        };
        let r = hooked(cancel, || inspect(saved(&backup("a")).path(), &ph.caps, &ph.roots, &tok("a"), &launch()));
        if left.get().is_some() {
            r.unwrap();
            assert!(n > 5, "{n}");
            return;
        }
        assert!(r.is_err(), "cancelled at {n}");
        assert_eq!(tree(ph.dir.path()), before, "cancelled at {n}");
        n += 1;
    }
}

#[test]
fn a_staged_file_gone_is_not_an_emptied_one() {
    let ph = start();
    let before = own(&ph);
    ready(&ph, "a").unwrap();
    fs::remove_file(ph.dir.path().join("ext/.youmo-restore/a/staging/data/pinyin/customphrase")).unwrap();
    assert_eq!(prepare(&ph.roots, &tok("a"), &local(""), vec![]), Err(Refusal::ReadAgain));
    assert_eq!(commit(&ph.roots, &tok("a")), Err(Refusal::ReadAgain));
    assert_eq!(own(&ph), before);
}

#[test]
fn a_staged_file_cut_short_is_not_put_in_place() {
    let ph = start();
    let before = own(&ph);
    ready(&ph, "a").unwrap();
    let staged = ph.dir.path().join("ext/.youmo-restore/a/staging/data/pinyin/customphrase");
    let whole = fs::read(&staged).unwrap();
    fs::write(&staged, &whole[..whole.len() - 1]).unwrap();
    assert_eq!(prepare(&ph.roots, &tok("a"), &local(""), vec![]), Err(Refusal::ReadAgain));
    assert_eq!(commit(&ph.roots, &tok("a")), Err(Refusal::ReadAgain));
    assert_eq!(own(&ph), before);
}

#[test]
fn a_volume_gone_and_back() {
    let ph = start();
    let p = ph.dir.path();
    let before = tree(p);
    let without = roots_of(p, None);
    ready(&ph, "a").unwrap();
    assert!(matches!(commit(&without, &tok("a")), Err(Refusal::Unavailable { .. })));
    assert!(!left(&ph).iter().any(|p| p.ends_with("COMMITTED.json")));
    let committed = |_: Op, a: &Path, _: &Path| a.ends_with("ext/theme/v4/mine");
    killed_when(committed, || commit(&ph.roots, &tok("a")));
    let app = Role::App { launch: launch() };
    let (q, _) = platform(&without, recover(&without, &app));
    assert!(q.still_pending && matches!(q.reason, Some(Reason::Unavailable { .. })), "{q:?}");
    assert_eq!(fs::read(p.join("shared_prefs/p.xml")).unwrap(), b"a", "the volume there is done");
    assert_eq!(fs::read(p.join("ext/data/pinyin/customphrase")).unwrap(), b"old phrases");
    // another card: none of this restore's on it
    fs::rename(p.join("ext/.youmo-restore"), p.join("aside")).unwrap();
    let q = recover(&ph.roots, &app);
    assert!(q.still_pending && matches!(q.reason, Some(Reason::Unavailable { .. })), "{q:?}");
    fs::rename(p.join("aside"), p.join("ext/.youmo-restore")).unwrap();
    assert!(!recover(&ph.roots, &app).still_pending);
    assert_eq!(fs::read(p.join("ext/data/pinyin/customphrase")).unwrap(), b"a");

    assert!(undo_info(&without).unwrap().unavailable);
    assert!(matches!(undo(&without, &tok("u"), &launch(), &local("")), Err(Refusal::Unavailable { .. })));
    platform(&ph.roots, undo(&ph.roots, &tok("u"), &launch(), &local("")).unwrap());
    assert_eq!(tree(p), before, "kept meanwhile");
}

#[test]
fn another_volumes_staging_is_the_primarys() {
    let ph = start();
    let before = tree(ph.dir.path());
    ready(&ph, "a").unwrap();
    killed_when(|_, a, _| a.ends_with("files/.youmo-restore/a"), || discard(&ph.roots, &tok("a")));
    assert!(
        !ph.dir.path().join("ext/.youmo-restore/a").exists() && left(&ph).iter().any(|p| p.ends_with("a/owner.json"))
    );
    next_start(&ph);
    fs::create_dir_all(ph.dir.path().join("ext/.youmo-restore/x/staging")).unwrap();
    fs::create_dir_all(ph.dir.path().join("files/.youmo-undo/y")).unwrap();
    recover(&ph.roots, &Role::Keyboard);
    assert_eq!(tree(ph.dir.path()), before);
}

#[test]
fn a_snapshot_goes_when_it_expires_is_dropped_or_lacks_a_file() {
    let ph = start();
    restore(&ph, "a");
    NOW.set(Some(T0 + UNDO_MILLIS - 1));
    recover(&ph.roots, &Role::Keyboard);
    assert!(undo_info(&ph.roots).is_some());
    NOW.set(Some(T0 + UNDO_MILLIS));
    recover(&ph.roots, &Role::Keyboard);
    assert!(left(&ph).is_empty(), "{:?}", left(&ph));
    restore(&ph, "b");
    drop_undo(&ph.roots).unwrap();
    assert!(left(&ph).is_empty(), "{:?}", left(&ph));
    drop_undo(&ph.roots).unwrap();
    restore(&ph, "c");
    let now = own(&ph);
    let kept = left(&ph).into_iter().find(|p| p.ends_with("x.mb")).unwrap();
    fs::write(kept, "shorter or longer").unwrap();
    assert_eq!(undo(&ph.roots, &tok("u"), &launch(), &local("")), Err(Refusal::NothingToUndo));
    assert_eq!(undo_info(&ph.roots), None);
    assert!(left(&ph).is_empty() && own(&ph) == now);
}

#[test]
fn the_learning_goes_back_by_where_it_is() {
    let ph = start();
    restore(&ph, "a");
    let copy = merge(&ph, &format!("{T0}\n"));
    assert_eq!(undo_info(&ph.roots).unwrap().learning, LearningUndo::Latest);
    let p = undo(&ph.roots, &tok("u"), &launch(), &local("")).unwrap();
    assert_eq!(p.steps, [SETTINGS, INPUT_METHODS], "the rest first");
    platform_step_done(&ph.roots, "u", SETTINGS).unwrap();
    assert_eq!(platform_step_done(&ph.roots, "u", INPUT_METHODS).unwrap().steps, [LEARNING_REVERT]);
    // reverted, and killed before it was told: not asked again
    fs::remove_file(copy).unwrap();
    let p = recover(&ph.roots, &Role::Keyboard);
    assert!(p.steps.is_empty() && !p.still_pending, "{p:?}");

    restore(&ph, "b");
    restore(&ph, "c");
    assert_eq!(stashes(&ph), [T0.to_string(), (T0 + 1).to_string()], "in the order they were left");
    merge(&ph, &format!("{T0}\n{}\n", T0 + 1));
    assert_eq!(undo_info(&ph.roots).unwrap().learning, LearningUndo::NotUndone, "the copy is from before both");
    let p = undo(&ph.roots, &tok("u2"), &launch(), &local("")).unwrap();
    assert_eq!(p.steps, [SETTINGS, INPUT_METHODS]);
}

#[test]
fn a_stash_merged_before_the_rest_is_done_is_done() {
    for at in ["DONE.json", ".new-did"] {
        let ph = start();
        let last = move |op, a: &Path, b: &Path| {
            op == Op::Move && b.to_string_lossy().ends_with(at) && (at == "DONE.json" || is_last(a))
        };
        fn is_last(mark: &Path) -> bool {
            let of = |p: &Path| p.file_name().unwrap().to_str().unwrap().split('.').next().unwrap().parse::<usize>();
            let n = fs::read_dir(mark.parent().unwrap()).unwrap().count();
            of(mark) == Ok(n - 1)
        }
        killed_when(last, || restore(&ph, "a"));
        merge(&ph, &format!("{T0}\n"));
        assert!(!next_start(&ph).still_pending, "{at}");
    }
}

// the engine may merge it at once: words learned since would go with a restore given up
#[test]
fn the_learning_is_handed_over_last() {
    let ph = start();
    ready(&ph, "a").unwrap();
    let p = commit(&ph.roots, &tok("a")).unwrap();
    assert_eq!(p.steps, [SETTINGS, INPUT_METHODS]);
    assert!(stashes(&ph).is_empty());
    platform(&ph.roots, p);
    assert_eq!(stashes(&ph), [T0.to_string()]);
}

#[test]
fn the_lock_is_held_only_where_the_phone_changes() {
    let ph = start();
    inspect(saved(&backup("a")).path(), &ph.caps, &ph.roots, &tok("a"), &launch()).unwrap();
    prepare(&ph.roots, &tok("a"), &local(""), vec![]).unwrap();
    let held = lock(&ph.roots, None).unwrap();
    heartbeat(&ph.roots, &tok("a"));
    let began = Instant::now();
    assert!(!recover(&ph.roots, &Role::Keyboard).still_pending);
    assert!(began.elapsed() >= Duration::from_secs(2), "waited for, then let be");
    drop(held);
    commit(&ph.roots, &tok("a")).unwrap();
}

#[test]
fn a_step_out_of_its_place_is_refused() {
    let ph = start();
    begin(&ph.roots, &tok("a"), &launch()).unwrap();
    fs::write(ph.dir.path().join("files/.youmo-restore/a/f"), "f").unwrap();
    let step =
        |root: &str, rel: &str| Step { src: Some("f".into()), dst: Place { root: root.into(), rel: rel.into() } };
    let prepared = |steps: Vec<Step>| prepare(&ph.roots, &tok("a"), &local(""), steps);
    for s in [
        step("shared_prefs", ""),
        step("shared_prefs", "../x"),
        step("shared_prefs", "/x"),
        step("shared_prefs", ".youmo-undo/x"),
        step("nowhere", "x"),
    ] {
        assert_eq!(prepared(vec![s.clone()]), Err(Refusal::BadPath), "{s:?}");
    }
    let nested = vec![step("databases", "a"), step("databases", "a/b")];
    assert_eq!(prepared(nested), Err(Refusal::BadPath));
    for src in ["../a/f", "/etc/hosts"] {
        let s = Step { src: Some(src.into()), ..step("databases", "a") };
        assert_eq!(prepared(vec![s]), Err(Refusal::BadPath), "{src}");
    }
    prepared(vec![step("databases", "a"), step("databases", "ab")]).unwrap();
}

// the dialog's button tapped twice
#[test]
fn a_restore_committed_is_not_prepared_again() {
    let ph = start();
    inspect(saved(&backup("a")).path(), &ph.caps, &ph.roots, &tok("a"), &launch()).unwrap();
    assert_eq!(commit(&ph.roots, &tok("a")), Err(Refusal::ReadAgain), "not prepared");
    // the learning and the settings alone: every file staged is still there after the steps
    fs::remove_dir_all(ph.dir.path().join("files/.youmo-restore/a")).unwrap();
    begin(&ph.roots, &tok("b"), &launch()).unwrap();
    fs::write(ph.dir.path().join("files/.youmo-restore/b/f"), "f").unwrap();
    let dir = ph.dir.path().join("files/.youmo-restore/b");
    fs::write(dir.join("inspected.json"), r#"{"platform":["settings"]}"#).unwrap();
    fs::create_dir_all(dir.join("staging")).unwrap();
    fs::write(dir.join("staging/settings.json"), settings("b")).unwrap();
    prepare(&ph.roots, &tok("b"), &local("before"), vec![]).unwrap();
    assert_eq!(commit(&ph.roots, &tok("b")).unwrap().steps, [SETTINGS]);
    let committed = tree(&dir);
    assert_eq!(prepare(&ph.roots, &tok("b"), &local("restored"), vec![]), Err(Refusal::Busy));
    assert_eq!(tree(&dir), committed, "the settings an undo goes back to");

    for _ in 0..20 {
        let ph = start();
        let before = own(&ph);
        inspect(saved(&backup("a")).path(), &ph.caps, &ph.roots, &tok("a"), &launch()).unwrap();
        let run = || {
            NOW.set(Some(T0));
            prepare(&ph.roots, &tok("a"), &local("before"), vec![]).and_then(|()| commit(&ph.roots, &tok("a")))
        };
        let done = std::thread::scope(|s| [s.spawn(run), s.spawn(run)].map(|t| t.join().unwrap()));
        assert_eq!(done.iter().filter(|d| d.is_ok()).count(), 1, "{done:?}");
        assert!(!next_start(&ph).still_pending);
        let (p, wrote) = platform(&ph.roots, undo(&ph.roots, &tok("u"), &launch(), &local("")).unwrap());
        assert!(!p.still_pending, "{p:?}");
        assert_eq!((own(&ph), wrote.as_deref()), (before, Some("before")));
    }
}

// the keyboard given a step, put to sleep, and woken with the App through with it
#[test]
fn a_platforms_step_is_its_restores() {
    let ph = start();
    ready(&ph, "a").unwrap();
    let asleep = commit(&ph.roots, &tok("a")).unwrap();
    assert!(platform_step_begins(&ph.roots, &asleep.turn, SETTINGS).unwrap());
    platform_step_done(&ph.roots, &asleep.turn, SETTINGS).unwrap();
    assert!(!platform_step_begins(&ph.roots, &asleep.turn, SETTINGS).unwrap(), "done since");
    assert!(!next_start(&ph).still_pending);
    let undone = undo(&ph.roots, &tok("u"), &launch(), &local("")).unwrap();
    assert!(!platform_step_begins(&ph.roots, &asleep.turn, SETTINGS).unwrap(), "undone since");
    assert_eq!(platform_step_done(&ph.roots, &asleep.turn, SETTINGS).unwrap(), Pending::default());
    platform_step_failed(&ph.roots, &asleep.turn, true);
    let p = recover(&ph.roots, &Role::Keyboard);
    assert_eq!((&p.steps, &p.turn, p.reason), (&undone.steps, &undone.turn, None), "the undo's still to be written");
}

#[test]
fn the_keyboard_waits_two_seconds_at_most() {
    let ph = start();
    restore(&ph, "a");
    let _held = lock(&ph.roots, None).unwrap();
    let at = Instant::now();
    assert!(drop_undo(&ph.roots.clone().keyboard()).is_err());
    assert!(at.elapsed() >= Duration::from_secs(2));
}

fn app(n: usize) -> Role {
    Role::App { launch: tok(&format!("launch-{n}")) }
}

/// Three starts in which the committed restore is not done.
fn three_starts(roots: &Roots) -> Pending {
    for n in 1..=2 {
        assert_eq!(recover(roots, &app(n)).fails, n as u64);
        let again = recover(roots, &app(n));
        assert_eq!((again.fails, again.can_abandon), (n as u64, false), "a start counts once");
        assert_eq!(recover(roots, &Role::Keyboard).fails, n as u64, "the keyboard's never");
        assert_eq!(abandon(roots), Err(Refusal::Busy));
    }
    let p = recover(roots, &app(3));
    assert!(p.can_abandon && p.still_pending && !p.abandoning, "{p:?}");
    p
}

/// The change that puts the dictionary in place fails; the emptied list's comes after it.
fn stuck(kind: io::ErrorKind) -> impl FnMut(Op, &Path, &Path) -> io::Result<()> {
    let file = "pinyin/dictionaries/词库.txt";
    move |op, a, b| match op == Op::Move && a.ends_with(format!("staging/data/{file}")) && b.ends_with(file) {
        true => Err(kind.into()),
        false => Ok(()),
    }
}

#[test]
fn a_restore_that_cannot_be_done_is_given_up() {
    for (kind, reason) in [(io::ErrorKind::StorageFull, Reason::NoRoom), (io::ErrorKind::NotFound, Reason::Other)] {
        let ph = start();
        let first = own(&ph);
        restore(&ph, "a");
        let before = own(&ph);
        ready(&ph, "b").unwrap();
        hooked(stuck(kind), || {
            let p = platform(&ph.roots, commit(&ph.roots, &tok("b")).unwrap()).0;
            assert_eq!((p.still_pending, p.reason), (true, Some(reason.clone())));
            assert_eq!(three_starts(&ph.roots).reason, Some(reason));
            let (p, wrote) = platform(&ph.roots, abandon(&ph.roots).unwrap());
            assert!(!p.still_pending && p.not_back.is_empty(), "{p:?}");
            assert_eq!(wrote.as_deref(), Some("before"));
        });
        assert_eq!(own(&ph), before);
        assert_eq!(undo_info(&ph.roots).unwrap().time, T0, "the last one's");
        platform(&ph.roots, undo(&ph.roots, &tok("u"), &launch(), &local("")).unwrap());
        assert_eq!(own(&ph), first);
    }
}

#[test]
fn a_giving_up_killed_anywhere() {
    let mut n = 0;
    loop {
        let ph = start();
        let before = tree(ph.dir.path());
        ready(&ph, "a").unwrap();
        hooked(stuck(io::ErrorKind::NotFound), || {
            platform(&ph.roots, commit(&ph.roots, &tok("a")).unwrap());
            three_starts(&ph.roots);
        });
        let done = killed_at(n, || platform(&ph.roots, abandon(&ph.roots).unwrap())).is_some();
        let given_up = !left(&ph).iter().any(|p| p.ends_with("COMMITTED.json"));
        assert!(!next_start(&ph).still_pending, "{n}");
        if given_up {
            assert!(tree(ph.dir.path()) == before, "{n}");
        } else {
            assert!(undo_info(&ph.roots).is_some(), "{n}: done, not given up");
        }
        if done {
            break;
        }
        n += 1;
    }
    assert!(n > 20, "{n}");
}

#[test]
fn an_undo_given_up_can_be_undone_again() {
    let ph = start();
    let before = own(&ph);
    restore(&ph, "a");
    let after = own(&ph);
    hooked(failing("a/4", "quickphrase.d"), || {
        platform(&ph.roots, undo(&ph.roots, &tok("u"), &launch(), &local("now")).unwrap());
        three_starts(&ph.roots);
        // put back by then, the user's to change and to delete
        fs::write(ph.dir.path().join("ext/data/pinyin/customphrase"), "old phrases and one more").unwrap();
        fs::remove_file(ph.dir.path().join("ext/data/pinyin/commonwords.txt")).unwrap();
        // one the restore replaced, not only took away
        fs::remove_file(ph.dir.path().join("shared_prefs/p.xml")).unwrap();
        let (p, wrote) = platform(&ph.roots, abandon(&ph.roots).unwrap());
        assert_eq!((p.still_pending, wrote.as_deref()), (false, Some("now")));
    });
    assert_eq!(own(&ph), after);
    platform(&ph.roots, undo(&ph.roots, &tok("u2"), &launch(), &local("")).unwrap());
    let mut changed = before;
    changed.insert("ext/data/pinyin/customphrase".into(), Some(b"old phrases and one more".to_vec()));
    changed.remove(Path::new("ext/data/pinyin/commonwords.txt"));
    changed.remove(Path::new("shared_prefs/p.xml"));
    assert_eq!(own(&ph), changed);
}

// what it could not put back is gone: not undone in part by the next
#[test]
fn an_undo_given_up_for_a_file_lost_leaves_none() {
    let ph = start();
    restore(&ph, "a");
    let after = own(&ph);
    hooked(failing("a/4", "quickphrase.d"), || undo(&ph.roots, &tok("u"), &launch(), &local("now")).unwrap());
    fs::remove_dir_all(ph.dir.path().join("ext/.youmo-undo/a/4")).unwrap();
    three_starts(&ph.roots);
    assert!(!platform(&ph.roots, abandon(&ph.roots).unwrap()).0.still_pending);
    assert_eq!(own(&ph), after);
    assert_eq!(undo_info(&ph.roots), None);
}

// nothing can be made, only moved: the files go back, the settings wait for room
#[test]
fn given_up_on_a_full_disk() {
    let given_up = || {
        let ph = start();
        let before = tree(ph.dir.path());
        ready(&ph, "a").unwrap();
        hooked(stuck(io::ErrorKind::StorageFull), || commit(&ph.roots, &tok("a")).unwrap());
        // where a directory is moved by its files, what that makes has the room kept for it and no more
        let room = token_dir(ph.roots.primary(), &tok("a")).join("room");
        assert_eq!(room.exists(), ONE_PARENT.get());
        let full = move |op: Op, a: &Path, _: &Path| {
            let moves = a.to_string_lossy().contains(".youmo-in") || a.ends_with(".youmo-restore.move.tmp");
            if op == Op::Make && (room.exists() || !moves) { Err(io::ErrorKind::StorageFull.into()) } else { Ok(()) }
        };
        hooked(full, || {
            assert!(recover(&ph.roots, &app(1)).can_abandon, "the count not written");
            let p = abandon(&ph.roots).unwrap();
            assert_eq!(p.steps, [SETTINGS, INPUT_METHODS]);
            platform_step_failed(&ph.roots, "a/back", true);
            for p in [recover(&ph.roots, &app(2)), abandon(&ph.roots).unwrap()] {
                assert!(p.still_pending && p.abandoning && !p.can_abandon, "{p:?}");
                assert_eq!(p.reason, Some(Reason::NoRoom));
            }
            assert_eq!(own(&ph).get(Path::new("shared_prefs/p.xml")), Some(&Some(b"<map/>".to_vec())));
            assert_eq!(fs::read(ph.dir.path().join("ext/theme/v4/mine/theme.xml")).unwrap(), b"<theme/>");
        });
        assert!(!next_start(&ph).still_pending);
        assert_eq!(tree(ph.dir.path()), before);
    };
    given_up();
    one_parent(given_up);
}

// Android's backup rules leave out none of the names such a move makes
#[test]
fn a_directory_is_moved_by_its_files_on_harmony_alone() {
    let ph = start();
    ready(&ph, "a").unwrap();
    let none = |op: Op, a: &Path, b: &Path| match op == Op::Move && a.is_dir() && a.parent() != b.parent() {
        true => Err(io::ErrorKind::PermissionDenied.into()),
        false => Ok(()),
    };
    let refused = hooked(none, || commit(&ph.roots, &tok("a")).unwrap_err());
    assert!(matches!(refused, Refusal::Unwritable { .. }), "{refused:?}");
}

// the other half let go of with a restore's directory: told of again at every lock, it would stop them all
#[test]
fn half_a_move_is_put_aside_not_deleted() {
    one_parent(|| {
        let ph = start();
        let themes = ph.dir.path().join("ext/theme/v4");
        fs::create_dir(themes.join(".youmo-in")).unwrap();
        fs::write(themes.join(".youmo-in/a.png"), "a").unwrap();
        fs::write(ph.roots.primary().join(".youmo-restore.move"), r#"["gone/a","ext/theme/v4/a"]"#).unwrap();
        drop(lock(&ph.roots, None).unwrap());
        assert_eq!(fs::read(themes.join(".youmo-stray-0/a.png")).unwrap(), b"a");
        assert!(!themes.join(".youmo-in").exists() && !disk::carrying(&ph.roots));
    });
}

// it read as JSON, and every start ended in a panic
#[test]
fn a_journal_with_a_stash_and_no_step_does_not_read() {
    let ph = start();
    ready(&ph, "a").unwrap();
    let dir = ph.dir.path().join("files/.youmo-restore/a");
    let bad = r#"{"v":1,"undo_of":null,"steps":[],"platform":[],"stash":"1","made":[]}"#;
    fs::write(dir.join("COMMITTED.json"), bad).unwrap();
    fs::write(dir.join(JOURNAL_COPY), bad).unwrap();
    assert!(three_starts(&ph.roots).unreadable);
    assert!(!abandon(&ph.roots).unwrap().still_pending);
}

// what is on it waits for it, in no other restore's way
#[test]
fn given_up_without_its_volume() {
    type At = fn(Op, &Path, &Path) -> bool;
    let ats: [At; 3] = [
        // a place with neither
        |_, a, b| a.ends_with("staging/data/pinyin/customphrase") && b.ends_with("ext/data/pinyin/customphrase"),
        |_, a, _| a.ends_with("COMMITTED.json"),
        // the card's `undo/` moved out already
        |_, _, b| b.ends_with("CURRENT"),
    ];
    for (n, at) in ats.into_iter().enumerate() {
        let ph = start();
        let p = ph.dir.path();
        let without = roots_of(p, None);
        let before = tree(p);
        killed_when(at, || restore(&ph, "a"));
        fs::rename(p.join("ext"), p.join("out")).unwrap();
        three_starts(&without);
        let q = platform(&without, abandon(&without).unwrap()).0;
        assert!(!q.still_pending, "{n}: {q:?}");
        assert!(q.not_back.contains(&"data/pinyin/customphrase".to_owned()), "{n}: {q:?}");
        assert!(!q.not_back.iter().any(|i| i.starts_with("shared_prefs")), "{n}: {q:?}");
        // a volume's are begun together
        assert!(q.not_back.iter().any(|i| i.ends_with("commonwords.txt")), "{n}: {q:?}");
        assert_eq!(fs::read(p.join("shared_prefs/p.xml")).unwrap(), b"<map/>");
        assert!(!p.join("files/.youmo-restore/a/staging").exists());
        // another meanwhile
        begin(&without, &tok("b"), &launch()).unwrap();
        discard(&without, &tok("b"));
        recover(&without, &app(4));

        fs::rename(p.join("out"), p.join("ext")).unwrap();
        assert_eq!(begin(&ph.roots, &tok("c"), &launch()), Err(Refusal::Busy), "{n}: first what was there");
        assert_eq!(undo_info(&ph.roots), None);
        let q = recover(&ph.roots, &app(5));
        assert!(!q.still_pending && q.did_steps, "{n}: {q:?}");
        assert_eq!(tree(p), before, "{n}");
    }
}

#[test]
fn an_undo_given_up_without_its_volume() {
    let ph = start();
    let p = ph.dir.path();
    let without = roots_of(p, None);
    let before = own(&ph);
    restore(&ph, "a");
    let after = own(&ph);
    killed_when(
        |_, a, b| a.ends_with("a/4") && b.ends_with("quickphrase.d"),
        || undo(&ph.roots, &tok("u"), &launch(), &local("now")),
    );
    fs::write(p.join("ext/theme/v4/mine/theme.xml"), "<theme>changed</theme>").unwrap();
    three_starts(&without);
    assert!(!platform(&without, abandon(&without).unwrap()).0.still_pending);
    assert!(undo_info(&without).unwrap().unavailable);
    assert!(!recover(&ph.roots, &app(4)).still_pending);
    assert_eq!(own(&ph), after);
    platform(&ph.roots, undo(&ph.roots, &tok("u2"), &launch(), &local("")).unwrap());
    let mut changed = before;
    changed.insert("ext/theme/v4/mine/theme.xml".into(), Some(b"<theme>changed</theme>".to_vec()));
    assert_eq!(own(&ph), changed);
}

// the steps done, and the card gone for good before the snapshot was made
#[test]
fn given_up_after_its_steps() {
    let ph = start();
    let before = tree(ph.dir.path());
    let last = |op: Op, _: &Path, b: &Path| op == Op::Move && b.ends_with("CURRENT");
    killed_when(last, || restore(&ph, "a"));
    hooked(
        move |op, a, b| if last(op, a, b) { Err(io::ErrorKind::StorageFull.into()) } else { Ok(()) },
        || {
            three_starts(&ph.roots);
            platform(&ph.roots, abandon(&ph.roots).unwrap());
        },
    );
    assert_eq!(tree(ph.dir.path()), before);
}

// taken back twice: the phone's own, back in a place the restore's was deleted from, is not a new one
#[test]
fn given_up_after_the_user_deleted_what_was_restored() {
    let ph = start();
    let before = tree(ph.dir.path());
    ready(&ph, "a").unwrap();
    hooked(stuck(io::ErrorKind::NotFound), || commit(&ph.roots, &tok("a")).unwrap());
    fs::remove_dir_all(ph.dir.path().join("ext/theme/v4/mine")).unwrap();
    hooked(stuck(io::ErrorKind::NotFound), || three_starts(&ph.roots));
    abandon(&ph.roots).unwrap();
    assert!(!next_start(&ph).still_pending);
    assert_eq!(tree(ph.dir.path()), before);
}

#[test]
fn a_staged_file_lost_after_the_commit_costs_the_phone_nothing() {
    let ph = start();
    let before = tree(ph.dir.path());
    let at = |op, _: &Path, b: &Path| op == Op::Move && b.ends_with("undo/3");
    killed_when(at, || restore(&ph, "a"));
    fs::remove_file(ph.dir.path().join("ext/.youmo-restore/a/staging/data/pinyin/customphrase")).unwrap();
    let p = platform(&ph.roots, recover(&ph.roots, &app(1))).0;
    assert_eq!((p.still_pending, p.reason), (true, Some(Reason::Other)), "not told as done");
    assert_eq!(fs::read(ph.dir.path().join("ext/data/pinyin/customphrase")).unwrap(), b"old phrases");
    recover(&ph.roots, &app(2));
    assert!(recover(&ph.roots, &app(3)).can_abandon);
    assert!(!platform(&ph.roots, abandon(&ph.roots).unwrap()).0.still_pending);
    assert_eq!(tree(ph.dir.path()), before);
}

// killed at any change past the commit, then files lost from the card: all new, or given up and all old
#[test]
fn files_lost_after_a_kill_anywhere() {
    let empty = |dir: PathBuf| {
        for n in disk::names(&dir).unwrap() {
            let p = dir.join(n);
            fs::remove_dir_all(&p).or_else(|_| fs::remove_file(&p)).unwrap();
        }
    };
    let new = restored();
    for lost in ["staging", "staging/data/pinyin", "undo"] {
        let (mut n, mut done, mut back, mut undone) = (0, 0, 0, 0);
        loop {
            let ph = start();
            let old = own(&ph);
            ready(&ph, "a").unwrap();
            let whole = killed_at(n, || platform(&ph.roots, commit(&ph.roots, &tok("a")).unwrap())).is_some();
            n += 1;
            let committed = left(&ph).iter().any(|p| p.ends_with("COMMITTED.json") || p.ends_with("DONE.json"));
            if !committed && !whole {
                continue;
            }
            empty(ph.dir.path().join("ext/.youmo-restore/a").join(lost));
            let mut p = Pending::default();
            for i in 1..=3 {
                p = platform(&ph.roots, recover(&ph.roots, &app(i))).0;
            }
            if p.still_pending {
                assert!(p.can_abandon && lost != "undo", "{lost} {n}: {p:?}");
                assert!(!platform(&ph.roots, abandon(&ph.roots).unwrap()).0.still_pending, "{lost} {n}");
                assert!(own(&ph) == old, "{lost} {n}: all old");
                back += 1;
            } else {
                assert!(own(&ph) == new, "{lost} {n}: all new");
                done += 1;
                if undo_info(&ph.roots).is_some() {
                    platform(&ph.roots, undo(&ph.roots, &tok("u"), &launch(), &local("")).unwrap());
                    assert!(own(&ph) == old, "{lost} {n}: undone");
                    undone += 1;
                }
            }
            if whole {
                break;
            }
        }
        match lost {
            "undo" => assert!(undone > 5 && done > undone + 5, "{done} {undone}"),
            _ => assert!(back > 5 && done > 5 && undone == done, "{lost}: {back} {done} {undone}"),
        }
    }
}

#[test]
fn a_step_that_fails_leaves_the_phones_own_in_place() {
    let ph = start();
    let p = ph.dir.path().join("ext/data/pinyin/customphrase");
    ready(&ph, "a").unwrap();
    hooked(failing("pinyin/customphrase", "pinyin/customphrase"), || {
        commit(&ph.roots, &tok("a")).unwrap();
        assert_eq!(fs::read(&p).unwrap(), b"old phrases");
        fs::write(&p, "one more").unwrap();
        recover(&ph.roots, &app(1));
        assert_eq!(fs::read(&p).unwrap(), b"one more", "the user's since");
    });
    assert!(!next_start(&ph).still_pending);
    assert_eq!(fs::read(&p).unwrap(), b"a");
    platform(&ph.roots, undo(&ph.roots, &tok("u"), &launch(), &local("")).unwrap());
    assert_eq!(fs::read(&p).unwrap(), b"one more");
}

#[test]
fn an_undo_takes_the_learning_back_last() {
    let ph = start();
    restore(&ph, "a");
    let copy = merge(&ph, &format!("{T0}\n"));
    hooked(failing("a/4", "quickphrase.d"), || {
        let p = platform(&ph.roots, undo(&ph.roots, &tok("u"), &launch(), &local("now")).unwrap()).0;
        assert!(p.still_pending && p.steps.is_empty(), "{p:?}");
        three_starts(&ph.roots);
        assert!(!platform(&ph.roots, abandon(&ph.roots).unwrap()).0.still_pending);
    });
    assert_eq!(undo_info(&ph.roots).unwrap().learning, LearningUndo::Latest);

    // handed out, it may be done: no way back, until it is told failed with the copy still there
    let handed = || {
        let p = undo(&ph.roots, &tok("u2"), &launch(), &local("now")).unwrap();
        platform_step_done(&ph.roots, "u2", &p.steps[0]).unwrap();
        platform_step_done(&ph.roots, "u2", &p.steps[1]).unwrap()
    };
    assert_eq!(handed().steps, [LEARNING_REVERT]);
    (1..=3).for_each(|n| assert!(!recover(&ph.roots, &app(n)).can_abandon));
    assert_eq!(abandon(&ph.roots), Err(Refusal::Busy));
    platform_step_failed(&ph.roots, "u2", false);
    assert!(recover(&ph.roots, &app(4)).can_abandon);
    assert!(platform_step_begins(&ph.roots, "u2", LEARNING_REVERT).unwrap());
    assert!(!recover(&ph.roots, &app(4)).can_abandon, "tried again");
    platform_step_failed(&ph.roots, "u2", false);
    assert!(recover(&ph.roots, &app(4)).can_abandon);
    fs::remove_file(copy).unwrap();
    assert_eq!(abandon(&ph.roots), Err(Refusal::Busy), "done, and not told");
    assert!(!recover(&ph.roots, &app(5)).still_pending);
    assert_eq!(undo_info(&ph.roots), None);
}

// stuck past its steps, the learning merged: given up, its words go too
#[test]
fn a_restore_given_up_takes_its_learning_back() {
    let ph = start();
    let last = |op, _: &Path, b: &Path| op == Op::Move && b.ends_with("CURRENT");
    killed_when(last, || restore(&ph, "a"));
    let copy = merge(&ph, &format!("{T0}\n"));
    hooked(
        move |op, a, b| if last(op, a, b) { Err(io::ErrorKind::StorageFull.into()) } else { Ok(()) },
        || {
            three_starts(&ph.roots);
            abandon(&ph.roots).unwrap();
        },
    );
    platform_step_done(&ph.roots, "a/back", SETTINGS).unwrap();
    assert_eq!(platform_step_done(&ph.roots, "a/back", INPUT_METHODS).unwrap().steps, [LEARNING_REVERT]);
    // killed before it is told: not asked twice
    fs::remove_file(copy).unwrap();
    let p = recover(&ph.roots, &app(4));
    assert!(!p.still_pending && p.steps.is_empty(), "{p:?}");
}

#[test]
fn a_card_not_read_is_no_snapshot_damaged() {
    let ph = start();
    let p = ph.dir.path();
    let before = own(&ph);
    restore(&ph, "a");
    // another card in the slot
    fs::rename(p.join("ext/.youmo-undo"), p.join("aside")).unwrap();
    recover(&ph.roots, &Role::Keyboard);
    assert!(undo_info(&ph.roots).unwrap().unavailable);
    assert!(matches!(undo(&ph.roots, &tok("u"), &launch(), &local("")), Err(Refusal::Unavailable { .. })));
    fs::rename(p.join("aside"), p.join("ext/.youmo-undo")).unwrap();
    // one whose files are not read
    let mode = |m| youmo_os_file::testing::set_mode(&p.join("ext/.youmo-undo/a"), m);
    mode(0o000);
    recover(&ph.roots, &Role::Keyboard);
    mode(0o755);
    assert!(!undo_info(&ph.roots).unwrap().unavailable);
    platform(&ph.roots, undo(&ph.roots, &tok("u"), &launch(), &local("")).unwrap());
    assert_eq!(own(&ph), before);
}

#[test]
fn a_journal_that_does_not_read() {
    for (stage, given_up) in [("COMMITTED.json", false), ("ROLLBACK.json", true)] {
        let ph = start();
        let before = own(&ph);
        ready(&ph, "a").unwrap();
        let dir = ph.dir.path().join("files/.youmo-restore/a");
        hooked(stuck(io::ErrorKind::NotFound), || {
            commit(&ph.roots, &tok("a")).unwrap();
            if given_up {
                three_starts(&ph.roots);
                abandon(&ph.roots).unwrap();
            }
        });
        let good = fs::read(dir.join(stage)).unwrap();
        fs::write(dir.join(stage), &good[..good.len() / 2]).unwrap();
        let p = hooked(stuck(io::ErrorKind::NotFound), || recover(&ph.roots, &app(4)));
        assert!(p.still_pending && !p.unreadable && p.steps.len() == 2, "its copy: {p:?}");
        // a later build's
        fs::write(dir.join(stage), r#"{"v":2}"#).unwrap();
        fs::write(dir.join("journal-copy.json"), r#"{"v":2}"#).unwrap();
        let now = own(&ph);
        (5..7).for_each(|n| drop(recover(&ph.roots, &app(n))));
        let p = recover(&ph.roots, &app(7));
        assert!(p.unreadable && p.can_abandon, "{p:?}");
        assert!(dir.join(stage).exists());
        let p = abandon(&ph.roots).unwrap();
        let aside = ["files", "ext"].map(|v| ph.dir.path().join(v).join(".youmo-kept/a"));
        assert_eq!(p, Pending { kept: aside.to_vec(), ..Pending::default() });
        assert!(own(&ph) == now, "the phone as it was");
        assert!(left(&ph).iter().all(|p| p.to_string_lossy().contains(".youmo-kept")), "{:?}", left(&ph));
        kept_whole(&ph, &before);
        let phrases = |t: &Tree| t[Path::new("ext/data/pinyin/customphrase")].clone();
        assert_eq!(phrases(&now) == phrases(&before), given_up);
        restore(&ph, "b");
        drop_undo(&ph.roots).unwrap();
        assert_eq!(kept_aside(&ph.roots), aside, "the only copy there may be");
        drop_kept(&ph.roots).unwrap();
        assert!(left(&ph).is_empty(), "{:?}", left(&ph));
    }
}

/// Every file of `before` is on the phone, kept aside or in a snapshot to be undone.
fn kept_whole(ph: &Phone, before: &Tree) {
    let (now, left) = (own(ph), tree(ph.dir.path()));
    let undo = ph.roots.primary().join(UNDO_DIR).join("CURRENT").exists();
    let kept = |p: &Path| {
        let p = p.to_string_lossy();
        p.contains(".youmo-kept") || (undo && p.contains(".youmo-undo"))
    };
    let kept: Vec<_> = left.iter().filter(|(p, _)| kept(p)).collect();
    for (p, b) in before.iter().filter(|(_, b)| b.is_some()) {
        assert!(now.get(p) == Some(b) || kept.iter().any(|(_, k)| *k == b), "{p:?} is nowhere");
    }
}

#[test]
fn given_up_unread_anywhere_the_phones_files_are_kept() {
    given_up_unread(&[(false, false), (false, true), (true, false), (true, true)]);
}

fn given_up_unread(cases: &[(bool, bool)]) {
    for &(undone, out) in cases {
        let t = if undone { "u" } else { "a" };
        for n in 0.. {
            let mut ph = start();
            let before = own(&ph);
            if undone {
                restore(&ph, "a");
            } else {
                ready(&ph, "a").unwrap();
            }
            let roots = ph.roots.clone();
            let done = killed_at(n, move || {
                let p = if undone { undo(&roots, &tok(t), &launch(), &local("")) } else { commit(&roots, &tok(t)) };
                platform(&roots, p.unwrap())
            });
            let dir = ph.roots.primary().join(RESTORE_DIR).join(t);
            let Some(stage) = ["COMMITTED.json", "DONE.json"].into_iter().find(|s| dir.join(s).exists()) else {
                if done.is_some() {
                    break;
                }
                continue;
            };
            fs::write(dir.join(stage), "").unwrap();
            fs::write(dir.join("journal-copy.json"), "").unwrap();
            let with = ph.roots.clone();
            if out {
                ph.roots = roots_of(ph.dir.path(), None);
            }
            (2..5).for_each(|n| drop(recover(&ph.roots, &app(n))));
            assert!(!abandon(&ph.roots).unwrap().kept.is_empty());
            ph.roots = with;
            recover(&ph.roots, &app(5));
            kept_whole(&ph, &before);
            assert!(!ph.dir.path().join("ext/.youmo-restore").exists());
        }
    }
}

#[test]
fn a_leftover_on_the_card_holds_up_nothing() {
    let ph = start();
    let p = ph.dir.path();
    restore(&ph, "a");
    fs::create_dir_all(p.join("ext/.youmo-restore/x/staging")).unwrap();
    NOW.set(Some(T0 + UNDO_MILLIS));
    let ext = p.join("ext");
    let fixed = move |op: Op, a: &Path, _: &Path| match op == Op::Move
        && a.parent().is_some_and(|d| d == ext.join(".youmo-restore") || d == ext.join(".youmo-undo"))
    {
        true => Err(io::ErrorKind::ReadOnlyFilesystem.into()),
        false => Ok(()),
    };
    hooked(fixed, || {
        recover(&ph.roots, &Role::Keyboard);
        assert!(!p.join("files/.youmo-undo").exists(), "expired");
        ready(&ph, "b").unwrap();
    });
}

#[test]
fn a_clock_behind_for_a_moment_takes_no_snapshot() {
    let ph = start();
    restore(&ph, "a");
    NOW.set(Some(0));
    recover(&ph.roots, &Role::Keyboard);
    NOW.set(Some(T0 + 48 * HOUR));
    assert!(undo_info(&ph.roots).is_some());
}

// Android gzips a text dictionary at its next start; the user turns one off: the same one by another name
#[test]
fn a_dictionary_goes_back_whatever_its_file_is_called_since() {
    for (own_file, since) in [
        (None, "词库.txt.gz"),
        (None, "词库.txt.disable"),
        (Some("词库.txt.gz"), "词库.txt.gz"),
        (Some("词库.txt.gz.disable"), "词库.txt.gz"),
        (Some("词库.txt"), "词库.txt.gz.disable"),
    ] {
        let ph = start();
        let dir = ph.dir.path().join("ext/data/pinyin/dictionaries");
        if let Some(f) = own_file {
            fs::create_dir_all(&dir).unwrap();
            fs::write(dir.join(f), "the phone's").unwrap();
            fs::write(dir.join("词库二.txt.gz"), "another").unwrap();
        }
        let before = own(&ph);
        restore(&ph, "a");
        let files = disk::names(&dir).unwrap();
        assert_eq!(files.iter().filter(|f| f.starts_with("词库.")).collect::<Vec<_>>(), ["词库.txt"]);
        fs::rename(dir.join("词库.txt"), dir.join(since)).unwrap();
        platform(&ph.roots, undo(&ph.roots, &tok("u"), &launch(), &local("")).unwrap());
        assert_eq!(own(&ph), before, "{own_file:?} {since}");
    }
}

/// The dictionaries named 词库, each by its file and what it holds.
fn dictionaries(ph: &Phone) -> Vec<(String, String)> {
    let dir = ph.dir.path().join("ext/data/pinyin/dictionaries");
    let files = disk::names(&dir).unwrap().into_iter().filter(|f| f.starts_with("词库."));
    files.map(|f| (f.clone(), fs::read_to_string(dir.join(f)).unwrap())).collect()
}

#[test]
fn given_up_a_dictionary_goes_by_whatever_its_file_is_called_since() {
    let phones = |f: &str| (f.to_owned(), "the phone's".to_owned());
    let files = ["词库.txt", "词库.txt.disable", "词库.txt.gz", "词库.txt.gz.disable"];
    for own_file in [None].into_iter().chain(files.map(Some)) {
        for since in files {
            // killed at each change of the giving up, for one pair of names
            let kills =
                if (own_file, since) == (Some("词库.txt.gz"), "词库.txt.gz.disable") { 0 } else { 1_000_000 };
            let begin = || {
                let ph = start();
                let dir = ph.dir.path().join("ext/data/pinyin/dictionaries");
                fs::create_dir_all(&dir).unwrap();
                if let Some(f) = own_file {
                    fs::write(dir.join(f), "the phone's").unwrap();
                }
                (ph, dir)
            };
            for n in kills.. {
                let (ph, dir) = begin();
                let before = own(&ph);
                ready(&ph, "a").unwrap();
                let stuck = || failing("staging/themes/mine", "v4/mine");
                hooked(stuck(), || {
                    platform(&ph.roots, commit(&ph.roots, &tok("a")).unwrap());
                    three_starts(&ph.roots);
                });
                fs::rename(dir.join("词库.txt"), dir.join(since)).unwrap();
                let done = killed_at(n, || platform(&ph.roots, abandon(&ph.roots).unwrap()));
                if done.is_none() {
                    platform(&ph.roots, recover(&ph.roots, &app(4)));
                    // not given up yet
                    if undo_info(&ph.roots).is_some() {
                        continue;
                    }
                }
                assert_eq!(own(&ph), before, "{own_file:?} {since} {n}");
                if done.is_some() {
                    break;
                }
            }
            // an undo: the phone's own, put back and called something else, kept for the next one
            let Some(own_file) = own_file else { continue };
            for n in kills.. {
                let (ph, dir) = begin();
                restore(&ph, "a");
                // the restored one under another name too, gone from there by the undo
                fs::rename(dir.join("词库.txt"), dir.join("词库.txt.gz.disable")).unwrap();
                hooked(failing("a/4", "quickphrase.d"), || {
                    platform(&ph.roots, undo(&ph.roots, &tok("u"), &launch(), &local("now")).unwrap());
                    three_starts(&ph.roots);
                });
                assert_eq!(dictionaries(&ph), [phones(own_file)]);
                fs::rename(dir.join(own_file), dir.join(since)).unwrap();
                let done = hooked(failing("a/4", "quickphrase.d"), || {
                    let done = killed_at(n, || platform(&ph.roots, abandon(&ph.roots).unwrap()));
                    HOOK.set(Some(Box::new(failing("a/4", "quickphrase.d"))));
                    if done.is_none() {
                        platform(&ph.roots, recover(&ph.roots, &app(4)));
                        if recover(&ph.roots, &app(4)).can_abandon {
                            platform(&ph.roots, abandon(&ph.roots).unwrap());
                        }
                    }
                    done
                });
                let restored = [("词库.txt.gz.disable".to_owned(), "a".to_owned())];
                assert_eq!(dictionaries(&ph), restored, "{own_file} {since} {n}");
                platform(&ph.roots, undo(&ph.roots, &tok("u2"), &launch(), &local("")).unwrap());
                assert_eq!(dictionaries(&ph), [phones(since)], "{own_file} {since} {n}");
                if done.is_some() {
                    break;
                }
            }
        }
    }
}

// the backup of a phone that had both files of one: Android gzips the phone's own into the second's name
#[test]
fn the_phones_dictionary_renamed_to_one_the_restore_added_is_put_back_there() {
    let ph = start();
    let dir = ph.dir.path().join("ext/data/pinyin/dictionaries");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("词库.txt"), "the phone's").unwrap();
    let names = ["data/pinyin/dictionaries/词库.txt", "data/pinyin/dictionaries/词库.txt.gz", "data/quickphrase.d/"];
    let kinds = ["dictionary", "dictionary", "quickphrase"];
    let zip = written(
        "ohos",
        &[],
        kinds.iter().zip(names).map(|(k, n)| it(k, n)).collect(),
        &[(names[0], b"a"), (names[1], b"b"), ("data/quickphrase.d/x.mb", b"x")],
    );
    inspect(saved(&zip).path(), &ph.caps, &ph.roots, &tok("a"), &launch()).unwrap();
    prepare(&ph.roots, &tok("a"), &local("before"), vec![]).unwrap();
    platform(&ph.roots, commit(&ph.roots, &tok("a")).unwrap());
    hooked(failing("a/2", "quickphrase.d"), || {
        platform(&ph.roots, undo(&ph.roots, &tok("u"), &launch(), &local("now")).unwrap());
        assert!(three_starts(&ph.roots).can_abandon);
        fs::rename(dir.join("词库.txt"), dir.join("词库.txt.gz")).unwrap();
        platform(&ph.roots, abandon(&ph.roots).unwrap());
    });
    let file = |f: &str, b: &str| (f.to_owned(), b.to_owned());
    assert_eq!(dictionaries(&ph), [file("词库.txt", "a"), file("词库.txt.gz", "b")]);
    platform(&ph.roots, undo(&ph.roots, &tok("u2"), &launch(), &local("")).unwrap());
    assert_eq!(dictionaries(&ph), [file("词库.txt.gz", "the phone's")]);
}

#[test]
fn the_settings_from_before_lost_do_not_hold_up_a_giving_up() {
    for (damaged, late) in [(1, false), (1, true), (2, false), (2, true)] {
        let ph = start();
        let before = own(&ph);
        ready(&ph, "a").unwrap();
        let dir = ph.dir.path().join("files/.youmo-restore/a");
        hooked(stuck(io::ErrorKind::NotFound), || {
            platform(&ph.roots, commit(&ph.roots, &tok("a")).unwrap());
            three_starts(&ph.roots);
            let lose = || {
                fs::write(dir.join("undo/settings-before.json"), "{").unwrap();
                if damaged == 2 {
                    fs::remove_file(dir.join("settings-before-copy.json")).unwrap();
                }
            };
            if !late {
                lose();
            }
            let mut p = abandon(&ph.roots).unwrap();
            if late {
                lose();
                p = recover(&ph.roots, &app(4));
            }
            assert_eq!(p.not_back.len(), if damaged == 2 { 2 } else { 0 }, "{p:?}");
            let (p, wrote) = platform(&ph.roots, p);
            assert_eq!((p.still_pending, wrote.is_some()), (false, damaged == 1));
        });
        assert_eq!(own(&ph), before);
        restore(&ph, "b");
    }
}

#[test]
fn a_card_that_does_not_answer_is_not_out() {
    let ph = start();
    let before = own(&ph);
    ready(&ph, "a").unwrap();
    let dir = ph.dir.path().join("ext/.youmo-restore/a");
    let mode = |m| youmo_os_file::testing::set_mode(&dir, m);
    hooked(stuck(io::ErrorKind::NotFound), || {
        platform(&ph.roots, commit(&ph.roots, &tok("a")).unwrap());
        three_starts(&ph.roots);
        mode(0);
        let p = platform(&ph.roots, abandon(&ph.roots).unwrap()).0;
        mode(0o755);
        assert!(p.still_pending && p.abandoning && p.not_back.is_empty(), "{p:?}");
    });
    assert!(!next_start(&ph).still_pending);
    assert_eq!(own(&ph), before);
    // one that answers again only now
    fs::create_dir_all(dir.join("undo")).unwrap();
    fs::write(dir.join("undo/1"), "the phone's").unwrap();
    slot::let_go_elsewhere(&ph.roots, &tok("a")).unwrap();
    assert!(dir.join("undo/1").exists());
    fs::remove_file(dir.join("undo/1")).unwrap();
    slot::let_go_elsewhere(&ph.roots, &tok("a")).unwrap();
    assert!(!dir.exists());
}

#[test]
fn taken_back_on_another_volume_is_synced_before_its_mark() {
    use std::cell::RefCell;
    use std::rc::Rc;
    let ph = start();
    ready(&ph, "a").unwrap();
    hooked(stuck(io::ErrorKind::NotFound), || {
        platform(&ph.roots, commit(&ph.roots, &tok("a")).unwrap());
        three_starts(&ph.roots);
    });
    let log: Rc<RefCell<Vec<(Op, PathBuf)>>> = Rc::default();
    let step: Rc<RefCell<PathBuf>> = Rc::default();
    let (seen, its) = (log.clone(), step.clone());
    let write = move |op, a: &Path, b: &Path| {
        if op == Op::Move && b.ends_with("ext/data/pinyin/customphrase") {
            *its.borrow_mut() = Path::new("a/steps").join(a.file_name().unwrap());
        }
        seen.borrow_mut().push((op, b.to_path_buf()));
        Ok(())
    };
    hooked(write, || abandon(&ph.roots).unwrap());
    let (log, step) = (log.borrow(), step.borrow());
    let back = log.iter().position(|(op, b)| *op == Op::Move && b.ends_with("ext/data/pinyin/customphrase")).unwrap();
    let mark = log[back..].iter().position(|(op, b)| *op == Op::Move && b.ends_with(&*step));
    for d in ["ext/data/pinyin", "ext/.youmo-restore/a/undo", "ext/.youmo-restore/a/staging/data/pinyin"] {
        assert!(log[back..][..mark.unwrap()].contains(&(Op::Sync, ph.dir.path().join(d))), "{d}");
    }
}

// a power cut keeps a rename and loses what it names, unless that was synced first
#[test]
fn all_a_stage_rests_on_is_synced_before_it() {
    use std::cell::RefCell;
    use std::rc::Rc;
    let ph = start();
    let p = ph.dir.path().to_path_buf();
    let log: Rc<RefCell<Vec<(Op, PathBuf)>>> = Rc::default();
    let seen = log.clone();
    let mut staged = Vec::new();
    hooked(
        move |op, _, b| {
            seen.borrow_mut().push((op, b.to_path_buf()));
            Ok(())
        },
        || {
            ready(&ph, "a").unwrap();
            staged = left(&ph).into_iter().filter(|f| is_under(f, "a/staging") && !f.ends_with("a/staging")).collect();
            platform(&ph.roots, commit(&ph.roots, &tok("a")).unwrap());
        },
    );
    let log = log.borrow();
    let at = |f: &str| log.iter().position(|(op, b)| *op == Op::Move && b.ends_with(f)).unwrap();
    let synced = |from: usize, to: usize, f: &Path| log[from..to].iter().any(|(op, b)| *op == Op::Sync && b == f);
    let (committed, done) = (at("COMMITTED.json"), at("DONE.json"));
    let token = p.join("files/.youmo-restore/a");
    // the settings are read into `platform.json`
    staged.retain(|f| !f.ends_with("settings.json") && !f.ends_with("input-methods.json"));
    assert!(staged.len() > 15, "{staged:?}");
    staged.extend(
        [
            "journal.json",
            "journal-copy.json",
            "platform.json",
            "undo/settings-before.json",
            "settings-before-copy.json",
        ]
        .map(|f| token.join(f)),
    );
    staged.push(token.join("steps"));
    for v in ["files", "ext"].map(|v| p.join(v)) {
        staged.extend(["", ".youmo-restore", ".youmo-restore/a", ".youmo-restore/a/undo"].map(|d| v.join(d)));
        staged.push(v.join(".youmo-restore/a/staging"));
    }
    for f in &staged {
        let f: PathBuf = f.components().collect();
        assert!(synced(0, committed, &f), "{f:?} before the commit");
    }
    for d in [
        "ext/.youmo-restore/a/undo",
        "files/.youmo-restore/a/undo",
        "ext/data/pinyin",
        "ext/data/pinyin/dictionaries",
        "ext/data/data",
        "ext/theme/v4",
        "files/layouts",
        "files",
        "files/engine/learn.restore",
        "files/engine",
        "shared_prefs",
    ] {
        assert!(synced(committed, done, &p.join(d)), "{d} before it is done");
    }
    assert!(synced(committed, log.len(), &token), "the commit itself");
    let mark = log.iter().position(|(op, b)| *op == Op::Move && b.ends_with("ext/data/pinyin/customphrase")).unwrap();
    let out = |b: &Path| b.parent() == Some(&token.join("steps")) && b.to_string_lossy().ends_with(".out");
    let before = log[..mark].iter().rposition(|(op, b)| *op == Op::Move && out(b));
    assert!(synced(before.unwrap(), mark, &token.join("steps")), "a mark before another volume's change");
}

#[test]
fn every_change_waits_for_the_lock() {
    type Made = fn(&Phone);
    type Run = fn(&Phone);
    let committed: Made = |ph| drop(commit(&ph.roots, &tok("a")).unwrap());
    let given_up: Made = |ph| {
        hooked(stuck(io::ErrorKind::NotFound), || {
            commit(&ph.roots, &tok("a")).unwrap();
            three_starts(&ph.roots);
        });
    };
    let done: Made = |ph| drop(platform(&ph.roots, commit(&ph.roots, &tok("a")).unwrap()));
    let expired: Made = |ph| {
        platform(&ph.roots, commit(&ph.roots, &tok("a")).unwrap());
        NOW.set(Some(T0 + UNDO_MILLIS));
    };
    let cases: [(&str, Made, Run); 12] = [
        ("prepare", |_| {}, |ph| prepare(&ph.roots, &tok("a"), &local("again"), vec![]).unwrap()),
        (
            "inspect",
            |_| {},
            |ph| {
                inspect(saved(&backup("b")).path(), &ph.caps, &ph.roots, &tok("b"), &launch()).unwrap();
            },
        ),
        ("begin", |_| {}, |ph| begin(&ph.roots, &tok("b"), &launch()).unwrap()),
        ("commit", |_| {}, |ph| drop(commit(&ph.roots, &tok("a")).unwrap())),
        ("discard", |_| {}, |ph| discard(&ph.roots, &tok("a"))),
        ("recover", |_| {}, |ph| drop(recover(&ph.roots, &app(9)))),
        ("platform_step_done", committed, |ph| drop(platform_step_done(&ph.roots, "a", SETTINGS).unwrap())),
        ("platform_step_failed", committed, |ph| platform_step_failed(&ph.roots, "a", true)),
        ("abandon", given_up, |ph| drop(abandon(&ph.roots).unwrap())),
        ("undo", done, |ph| drop(undo(&ph.roots, &tok("u"), &launch(), &local("")).unwrap())),
        ("drop_undo", done, |ph| drop_undo(&ph.roots).unwrap()),
        ("undo_info", expired, |ph| assert_eq!(undo_info(&ph.roots), None)),
    ];
    for (name, made, run) in cases {
        let ph = start();
        ready(&ph, "a").unwrap();
        made(&ph);
        let before = tree(ph.dir.path());
        let now = NOW.get();
        let held = lock(&ph.roots, None).unwrap();
        std::thread::scope(|s| {
            let t = s.spawn(|| {
                NOW.set(now);
                run(&ph);
            });
            std::thread::sleep(Duration::from_millis(150));
            let waited = !t.is_finished() && tree(ph.dir.path()) == before;
            drop(held);
            t.join().unwrap();
            assert!(waited, "{name}");
        });
        assert!(tree(ph.dir.path()) != before, "{name}: changed once let go of");
    }
}

// two processes: the keyboard does a restore's rest as the App reads another backup
#[test]
fn another_backup_waits_for_the_keyboards_recovery() {
    use std::sync::mpsc::channel;
    let ph = start();
    killed_when(|op, a, _| op == Op::Move && a.ends_with("COMMITTED.json"), || restore(&ph, "a"));
    let (at, reached) = channel();
    let (go, gone_on) = channel::<()>();
    std::thread::scope(|s| {
        let keyboard = s.spawn(|| {
            NOW.set(Some(T0));
            let pause = move |op: Op, a: &Path, _: &Path| {
                if op == Op::Move && a.ends_with("COMMITTED.json") {
                    at.send(()).unwrap();
                    gone_on.recv().unwrap();
                }
                Ok(())
            };
            hooked(pause, || recover(&ph.roots, &Role::Keyboard))
        });
        reached.recv().unwrap();
        let other = s.spawn(|| {
            NOW.set(Some(T0));
            ready(&ph, "b")
        });
        std::thread::sleep(Duration::from_millis(150));
        let apart = !ph.dir.path().join("files/.youmo-restore/b").exists();
        go.send(()).unwrap();
        assert!(apart, "nothing of the other's yet");
        assert!(!keyboard.join().unwrap().still_pending);
        other.join().unwrap().unwrap();
    });
    assert!(own(&ph) == restored());
    let dirs = disk::names(&ph.dir.path().join("files/.youmo-restore")).unwrap();
    assert_eq!(dirs, ["b"]);
}

#[test]
fn an_undo_given_up_killed_anywhere() {
    let after = restored();
    let more = "ext/data/pinyin/customphrase";
    let mut n = 0;
    loop {
        let ph = start();
        let mut before = own(&ph);
        before.insert(more.into(), Some(b"old phrases and one more".to_vec()));
        restore(&ph, "a");
        hooked(failing("a/4", "quickphrase.d"), || {
            platform(&ph.roots, undo(&ph.roots, &tok("u"), &launch(), &local("now")).unwrap());
            three_starts(&ph.roots);
        });
        fs::write(ph.dir.path().join(more), "old phrases and one more").unwrap();
        let done = killed_at(n, || platform(&ph.roots, abandon(&ph.roots).unwrap())).is_some();
        let given_up = !left(&ph).iter().any(|p| p.ends_with("COMMITTED.json"));
        assert!(!next_start(&ph).still_pending, "{n}");
        if given_up {
            assert!(own(&ph) == after, "{n}: given up");
            platform(&ph.roots, undo(&ph.roots, &tok("u2"), &launch(), &local("")).unwrap());
        }
        assert!(own(&ph) == before, "{n}: undone");
        if done {
            break;
        }
        n += 1;
    }
    assert!(n > 20, "{n}");
}

// the giving up without the card, then the start it is back in
#[test]
fn a_volume_taken_back_killed_anywhere() {
    for back in [false, true] {
        let mut n = 0;
        loop {
            let ph = start();
            let p = ph.dir.path();
            let without = roots_of(p, None);
            let before = tree(p);
            killed_when(|_, a, _| a.ends_with("COMMITTED.json"), || restore(&ph, "a"));
            three_starts(&without);
            let give_up = || platform(&without, abandon(&without).unwrap());
            let done = if back {
                give_up();
                killed_at(n, || recover(&ph.roots, &app(4))).is_some()
            } else {
                killed_at(n, give_up).is_some()
            };
            if left(&ph).iter().any(|p| p.ends_with("COMMITTED.json")) {
                n += 1;
                continue;
            }
            platform(&without, recover(&without, &app(5)));
            assert!(!next_start(&ph).still_pending, "{back} {n}");
            assert!(tree(p) == before, "{back} {n}");
            if done {
                break;
            }
            n += 1;
        }
        assert!(n > 10, "{back} {n}");
    }
}

#[test]
fn an_undos_own_directories_are_synced_before_its_commit() {
    use std::cell::RefCell;
    use std::rc::Rc;
    let ph = start();
    restore(&ph, "a");
    let synced: Rc<RefCell<Vec<PathBuf>>> = Rc::default();
    let seen = synced.clone();
    killed_when(
        move |op, _, b| {
            if op == Op::Sync {
                seen.borrow_mut().push(b.to_path_buf());
            }
            b.ends_with("COMMITTED.json")
        },
        || undo(&ph.roots, &tok("u"), &launch(), &local("")),
    );
    for d in ["ext", "ext/.youmo-restore", "ext/.youmo-restore/u", "ext/.youmo-restore/u/undo"] {
        assert!(synced.borrow().contains(&ph.dir.path().join(d)), "{d}");
    }
}

/// `n` files of the platform's own in `ext/data/many/`, half of them over the phone's; those put there and taken back.
fn many(n: usize) -> (Phone, Vec<Step>) {
    let ph = start();
    begin(&ph.roots, &tok("a"), &launch()).unwrap();
    let (phone, staged) = (ph.dir.path().join("ext/data/many"), ph.dir.path().join("ext/.youmo-restore/a/m"));
    fs::create_dir_all(&phone).unwrap();
    fs::create_dir_all(&staged).unwrap();
    let step = |i: usize| {
        if i.is_multiple_of(2) {
            fs::write(phone.join(i.to_string()), "old").unwrap();
        }
        fs::write(staged.join(i.to_string()), "new").unwrap();
        Step { src: Some(format!("m/{i}")), dst: Place { root: "external".into(), rel: format!("data/many/{i}") } }
    };
    let steps = (0..n).map(step).collect();
    (ph, steps)
}

// each a sync or two, thousands of files held up the App's start for ten seconds
#[test]
fn another_volumes_files_are_not_synced_one_by_one() {
    use std::cell::Cell;
    use std::rc::Rc;
    let (ph, steps) = many(40);
    let before = own(&ph);
    prepare(&ph.roots, &tok("a"), &local(""), steps).unwrap();
    let count = |run: &mut dyn FnMut()| {
        let n: Rc<Cell<usize>> = Rc::default();
        let seen = n.clone();
        let counted = move |op, _: &Path, _: &Path| {
            seen.set(seen.get() + usize::from(op == Op::Sync));
            Ok(())
        };
        hooked(counted, run);
        n.get()
    };
    let last = |op: Op, _: &Path, b: &Path| op == Op::Move && b.ends_with("many/39");
    let fails =
        move |op: Op, a: &Path, b: &Path| if last(op, a, b) { Err(io::ErrorKind::Other.into()) } else { Ok(()) };
    let stuck = hooked(fails, || commit(&ph.roots, &tok("a")).unwrap());
    assert!(stuck.still_pending && stuck.did_steps);
    hooked(fails, || three_starts(&ph.roots));
    let back = count(&mut || assert!(!abandon(&ph.roots).unwrap().still_pending));
    assert!(back < 30, "{back} as it is given up");
    assert_eq!(own(&ph), before);

    let (ph, steps) = many(40);
    prepare(&ph.roots, &tok("a"), &local(""), steps).unwrap();
    let there = count(&mut || assert!(!commit(&ph.roots, &tok("a")).unwrap().still_pending));
    assert!(there < 30, "{there} as it is done");
    assert!((0..40).all(|i| fs::read(ph.dir.path().join(format!("ext/data/many/{i}"))).unwrap() == b"new"));
}

#[test]
fn another_databases_journal_is_not_left_beside_the_phones() {
    for given_up in [false, true] {
        let ph = start();
        let p = ph.dir.path().to_path_buf();
        let db = |f: &str| p.join("databases").join(f);
        fs::create_dir_all(p.join("databases")).unwrap();
        fs::write(db("clbdb"), "phone's").unwrap();
        fs::write(db("clbdb-journal"), "phone's").unwrap();
        fs::write(db("other-wal"), "phone's").unwrap();
        let before = own(&ph);
        begin(&ph.roots, &tok("a"), &launch()).unwrap();
        for f in ["db", "last"] {
            fs::write(p.join("files/.youmo-restore/a").join(f), "backup's").unwrap();
        }
        let step = |src: Option<&str>, root: &str, rel: &str| Step {
            src: src.map(str::to_owned),
            dst: Place { root: root.into(), rel: rel.into() },
        };
        let steps = vec![
            step(Some("db"), "databases", "clbdb"),
            step(None, "databases", "clbdb-journal"),
            step(Some("last"), "shared_prefs", "last.xml"),
        ];
        prepare(&ph.roots, &tok("a"), &local(""), steps).unwrap();
        let fails = move |op: Op, _: &Path, b: &Path| match given_up && op == Op::Move && b.ends_with("last.xml") {
            true => Err(io::ErrorKind::Other.into()),
            false => Ok(()),
        };
        hooked(fails, || {
            assert_eq!(commit(&ph.roots, &tok("a")).unwrap().still_pending, given_up);
            // killed with it open
            for j in ["clbdb-journal", "clbdb-wal", "clbdb-shm"] {
                fs::write(db(j), "backup's").unwrap();
            }
            if given_up {
                three_starts(&ph.roots);
            }
        });
        let back = match given_up {
            true => abandon(&ph.roots),
            false => undo(&ph.roots, &tok("u"), &launch(), &local("")),
        };
        assert!(!back.unwrap().still_pending);
        assert_eq!(own(&ph), before, "given up: {given_up}");
    }
}

#[test]
fn a_file_where_the_backup_has_a_directory_is_taken_away_and_put_back() {
    for given_up in [false, true] {
        let ph = start();
        let pinyin = ph.dir.path().join("ext/data/pinyin");
        fs::remove_dir_all(&pinyin).unwrap();
        fs::write(&pinyin, "a file").unwrap();
        let before = own(&ph);
        ready(&ph, "a").unwrap();
        if given_up {
            hooked(stuck(io::ErrorKind::Other), || {
                platform(&ph.roots, commit(&ph.roots, &tok("a")).unwrap());
                three_starts(&ph.roots);
                assert!(pinyin.is_dir());
                platform(&ph.roots, abandon(&ph.roots).unwrap());
            });
        } else {
            let done = platform(&ph.roots, commit(&ph.roots, &tok("a")).unwrap()).0;
            assert!(!done.still_pending, "{done:?}");
            assert!(pinyin.join("customphrase").is_file());
            let undone = platform(&ph.roots, undo(&ph.roots, &tok("u"), &launch(), &local("")).unwrap()).0;
            assert!(!undone.still_pending, "{undone:?}");
        }
        assert_eq!(own(&ph), before, "given up: {given_up}");
    }
}

// mounted read-only, or full on its own partition
#[test]
fn a_volume_that_takes_nothing_holds_up_only_what_goes_there() {
    let ph = start();
    let ext = ph.dir.path().join("ext");
    let refuses = move |op: Op, _: &Path, b: &Path| match op != Op::Sync && b.starts_with(&ext) {
        true => Err(io::ErrorKind::ReadOnlyFilesystem.into()),
        false => Ok(()),
    };
    hooked(refuses, || {
        assert!(matches!(ready(&ph, "a"), Err(Refusal::Unavailable { .. })));
        begin(&ph.roots, &tok("b"), &launch()).unwrap();
        let staged = ph.dir.path().join("files/.youmo-restore/b/f");
        fs::write(staged, "f").unwrap();
        let step = |root: &str| Step { src: Some("f".into()), dst: Place { root: root.into(), rel: "f".into() } };
        let there = prepare(&ph.roots, &tok("b"), &local(""), vec![step("external")]);
        assert!(matches!(there, Err(Refusal::Unavailable { .. })), "{there:?}");
        prepare(&ph.roots, &tok("b"), &local(""), vec![step("shared_prefs")]).unwrap();
        assert!(!commit(&ph.roots, &tok("b")).unwrap().still_pending);
    });
}

#[test]
fn a_directory_that_cannot_be_written_is_told_as_that() {
    let ph = start();
    let refuses = |op: Op, _: &Path, b: &Path| match op == Op::Move && b.ends_with("ext/data/.youmo-probe-a") {
        true => Err(io::ErrorKind::PermissionDenied.into()),
        false => Ok(()),
    };
    let refused = hooked(refuses, || ready(&ph, "a"));
    assert_eq!(refused, Err(Refusal::Unwritable { item: "data/".into() }));
}

#[test]
fn a_directory_given_no_other_parent_is_moved_by_its_files() {
    one_parent(a_restore_and_back);
}

fn a_restore_and_back() {
    let ph = start();
    let p = ph.dir.path();
    for f in ["mine/fonts/a.ttf", "mine/layouts/b.xml"] {
        let f = p.join("ext/theme/v4").join(f);
        fs::create_dir_all(f.parent().unwrap()).unwrap();
        fs::write(f, "old").unwrap();
    }
    let before = tree(p);
    restore(&ph, "a");
    assert_eq!(fs::read(p.join("ext/theme/v4/mine/theme.xml")).unwrap(), theme_xml());
    assert!(!p.join("ext/theme/v4/mine/fonts").exists(), "replaced whole");
    assert_eq!(disk::names(&p.join("ext/theme/v4")).unwrap(), ["mine", "new-a"]);
    assert_eq!(stashes(&ph), [T0.to_string()]);
    platform(&ph.roots, undo(&ph.roots, &tok("u"), &launch(), &local("now")).unwrap());
    recover(&ph.roots, &Role::Keyboard);
    assert_eq!(tree(p), before, "byte for byte, no directory more");
}

#[test]
fn such_a_restore_killed_anywhere() {
    one_parent(a_restore_killed_anywhere);
}

#[test]
fn such_a_recovery_killed_anywhere() {
    one_parent(a_recovery_killed_anywhere);
}

#[test]
fn such_an_undo_killed_anywhere() {
    one_parent(an_undo_killed_anywhere);
}

#[test]
fn such_a_giving_up_killed_anywhere() {
    one_parent(a_giving_up_killed_anywhere);
}

#[test]
fn such_an_undo_given_up_killed_anywhere() {
    one_parent(an_undo_given_up_killed_anywhere);
}

#[test]
fn such_a_one_given_up_unread_keeps_the_phones_files() {
    one_parent(|| given_up_unread(&[(false, false), (true, false)]));
}

// the theme's files, or the directories made for them
#[test]
fn such_a_move_that_fails_leaves_both_as_they_were() {
    one_parent(|| {
        for op in [Op::Make, Op::Move] {
            let ph = start();
            let before = own(&ph);
            ready(&ph, "a").unwrap();
            let fails = move |o: Op, a: &Path, b: &Path| {
                let staged = a.ends_with("staging/themes/.youmo-out/theme.xml");
                let moving = staged && b.ends_with("v4/.youmo-in/theme.xml");
                let making = a.ends_with("v4/.youmo-in");
                // the probe's is made
                let past = || a.ancestors().any(|d| d.join(".youmo-restore/a/COMMITTED.json").exists());
                match o == op && (if op == Op::Make { making } else { moving }) && past() {
                    true => Err(io::ErrorKind::StorageFull.into()),
                    false => Ok(()),
                }
            };
            hooked(fails, || {
                let p = platform(&ph.roots, commit(&ph.roots, &tok("a")).unwrap()).0;
                assert_eq!((p.still_pending, p.reason), (true, Some(Reason::NoRoom)), "{op:?}");
                let mine = ph.dir.path().join("ext/theme/v4/mine/theme.xml");
                // putting it back needs the same room where none can be made: it waits in `undo/`
                assert_eq!(mine.exists(), op == Op::Move, "{op:?}");
                assert!(!tree(ph.dir.path()).keys().any(|p| p.ends_with(".youmo-in") || p.ends_with(".youmo-out")));
            });
            assert!(!next_start(&ph).still_pending);
            platform(&ph.roots, undo(&ph.roots, &tok("u"), &launch(), &local("")).unwrap());
            assert_eq!(own(&ph), before, "{op:?}");
        }
    });
}

// between the kill and the next start the user imports a theme of the same name
#[test]
fn such_a_move_whose_place_is_taken_since_is_taken_back() {
    one_parent(|| {
        let ph = start();
        ready(&ph, "a").unwrap();
        let place = |_: Op, a: &Path, b: &Path| a.ends_with("v4/.youmo-in") && b.ends_with("new-a");
        killed_when(place, || commit(&ph.roots, &tok("a")));
        let new = ph.dir.path().join("ext/theme/v4/new-a");
        fs::create_dir(&new).unwrap();
        fs::write(new.join("theme.xml"), "imported").unwrap();
        assert!(!next_start(&ph).still_pending);
        assert_eq!(fs::read_to_string(new.join("theme.xml")).unwrap(), theme_named("new-a"));
        platform(&ph.roots, undo(&ph.roots, &tok("u"), &launch(), &local("")).unwrap());
        assert_eq!(fs::read_to_string(new.join("theme.xml")).unwrap(), "imported", "the user's, kept for the undo");
    });
}

// a file moves there and a directory does not, by its files neither
#[test]
fn a_directory_that_takes_no_directory_is_found_before_the_commit() {
    one_parent(|| {
        let ph = start();
        let before = own(&ph);
        ready(&ph, "a").unwrap();
        let none = |op: Op, a: &Path, _: &Path| match op == Op::Make && a.ends_with("v4/.youmo-in") {
            true => Err(io::ErrorKind::PermissionDenied.into()),
            false => Ok(()),
        };
        let refused = hooked(none, || commit(&ph.roots, &tok("a")).unwrap_err());
        assert_eq!(refused, Refusal::Unwritable { item: "themes/".into() });
        assert_eq!(own(&ph), before);
    });
}

#[test]
fn a_setting_goes_with_the_theme_left_out() {
    let left = |name: &str| {
        let mut ph = phone();
        ph.caps.platform = Platform::Ohos;
        let settings =
            r#"{"v":1,"values":{"auto_pairs":false,"dark_mode_theme":"pixel#dark","light_mode_theme":"user:t"}}"#;
        let theme = theme_named(name);
        let items = vec![it("settings", "settings.json"), it("theme", "themes/t/")];
        let zip = written(
            "android",
            &[],
            items,
            &[("settings.json", settings.as_bytes()), ("themes/t/theme.xml", theme.as_bytes())],
        );
        inspect(saved(&zip).path(), &ph.caps, &ph.roots, &tok("a"), &launch()).unwrap();
        let keys = leave_theme(&ph.roots, &tok("a"), "t").unwrap();
        prepare(&ph.roots, &tok("a"), &LocalState::default(), vec![]).unwrap();
        (keys, commit(&ph.roots, &tok("a")).unwrap().settings_json.unwrap().replace('\n', ""))
    };
    let rest = r#"{"v":1,"values":{"auto_pairs":false,"dark_mode_theme":"pixel#dark","dark_mode_theme_kept":false}}"#;
    assert_eq!(left("薄荷"), (vec!["light_mode_theme".to_owned()], rest.to_owned()));
    // the phone's own of that name stays, and can be chosen
    let (keys, json) = left("mine");
    assert!(keys.is_empty() && json.contains("user:mine"), "{json}");
}

#[test]
fn a_theme_the_platform_cannot_open_is_left_out() {
    let ph = start();
    let (p, t) = (ph.dir.path(), tok("a"));
    inspect(saved(&backup("a")).path(), &ph.caps, &ph.roots, &t, &launch()).unwrap();
    leave_theme(&ph.roots, &t, "mine").unwrap();
    assert!(leave_theme(&ph.roots, &t, "../mine").is_err() && leave_theme(&ph.roots, &tok("b"), "mine").is_err());
    let before = fs::read(p.join("ext/theme/v4/mine/theme.xml")).ok();
    prepare(&ph.roots, &t, &local("before"), Vec::new()).unwrap();
    platform(&ph.roots, commit(&ph.roots, &t).unwrap());
    assert_eq!(fs::read(p.join("ext/theme/v4/mine/theme.xml")).ok(), before);
    assert!(undo_info(&ph.roots).is_some());
}
