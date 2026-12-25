// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! What an engine does as it starts and over the learning's backups.

use crate::fixture::{Dir, Files, With, World, done, record, run, strings};
use std::cell::RefCell;
use std::fs;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use youmo_engine::learn::backup::AddressData;
use youmo_engine::learn::control::BackupOp;
use youmo_engine::learn::control::learning_op::{CandidateAct, LearningOp};
use youmo_engine::runtime::UserWordKind::{Added, Blocked, Learned};
use youmo_engine::runtime::im::PINYIN;
use youmo_engine::runtime::upkeep::Start;
use youmo_engine::store::{Background, Executor, Writer};
use youmo_engine::text::{lossy, u16s};

const STASHES: &str = "learn.restore";
const ASIDE: &str = "learn.restore.unreadable";
const BACKUP: &str = "learning.fxlb";

/// A restored backup's files, waiting for the next start.
fn stash(dir: &Dir, time: i64) -> PathBuf {
    let stash = dir.path().join(STASHES).join(time.to_string());
    fs::create_dir_all(&stash).unwrap();
    stash
}

/// The backup of a phone that puts 拟 first at ni.
fn learned_elsewhere() -> Vec<u8> {
    let dir = Dir::new();
    run(&Files::default(), With::dir(&dir), |w| {
        (0..2).for_each(|_| w.picked(PINYIN, "ni", "拟"));
        assert_eq!(w.offered(PINYIN, "ni")[0], "拟");
        w.backup(BackupOp::Copy).bytes.unwrap()
    })
}

#[test]
fn a_restored_backup_over_256_mb_is_set_aside_unread() {
    let bytes = learned_elsewhere();
    for (megabytes, first, told) in [(255, "拟", 0), (256, "你", 1)] {
        let dir = Dir::new();
        let stash = stash(&dir, 1000);
        fs::write(stash.join(BACKUP), &bytes).unwrap();
        let rest = fs::File::create(stash.join("rest")).unwrap();
        rest.set_len(megabytes << 20).unwrap();
        run(&Files::default(), With::dir(&dir), |w| {
            let errors = w.errors();
            assert_eq!(errors.iter().filter(|e| e.contains("too large")).count(), told, "{errors:?}");
            assert_eq!(w.offered(PINYIN, "ni")[0], first);
        });
        assert!(!dir.path().join(STASHES).exists());
        assert_eq!(dir.path().join(ASIDE).join(BACKUP).exists(), told > 0);
    }
}

const SYLLABLES: [&str; 20] = [
    "ba", "bo", "ca", "ce", "da", "de", "fa", "fo", "ga", "ge", "ha", "he", "ka", "ke", "la", "le", "ma", "me", "na",
    "ne",
];

/// The [j]th likeliest of the four characters read as the [i]th syllable.
fn char_at(i: usize, j: usize) -> String {
    char::from_u32(0x4E00 + (i * 4 + j) as u32).unwrap().to_string()
}

fn twenty() -> Files {
    let all: Vec<(String, f32, &str)> =
        (0..20).flat_map(|i| (0..4).map(move |j| (char_at(i, j), -2.0 - j as f32, SYLLABLES[i]))).collect();
    let all: Vec<(&str, f32, &str)> = all.iter().map(|(t, p, s)| (t.as_str(), *p, *s)).collect();
    Files::with_words(&all)
}

/// The first three of each syllable.
fn firsts(w: &mut World) -> Vec<Vec<String>> {
    SYLLABLES.iter().map(|s| first3(w, s)).collect()
}

fn first3(w: &mut World, keys: &str) -> Vec<String> {
    w.cleared(PINYIN);
    w.offered(PINYIN, keys).into_iter().take(3).collect()
}

/// Every other syllable's third picked twice, so first now; the others' fourth once, so second.
fn corrected(w: &mut World) {
    for (i, s) in SYLLABLES.iter().enumerate() {
        let (times, j) = if i % 2 == 0 { (2, 2) } else { (1, 3) };
        (0..times).for_each(|_| w.picked(PINYIN, s, &char_at(i, j)));
    }
}

/// Another phone's backup once [f] was done on it.
fn elsewhere(f: impl FnOnce(&mut World)) -> Vec<u8> {
    let dir = Dir::new();
    run(&twenty(), With::dir(&dir), |w| {
        f(w);
        w.backup(BackupOp::Copy).bytes.unwrap()
    })
}

#[test]
fn a_backup_restored_on_a_new_phone_keeps_the_first_three_of_twenty_corrected_inputs() {
    let dir = Dir::new();
    let (before, bytes) = run(&twenty(), With::dir(&dir), |w| {
        let fresh = firsts(w);
        corrected(w);
        let learned = firsts(w);
        assert_ne!(fresh, learned);
        assert_eq!(learned[0][0], char_at(0, 2));
        (learned, w.backup(BackupOp::Copy).bytes.unwrap())
    });
    let new = Dir::new();
    run(&twenty(), With::dir(&new), |w| {
        // a second restore of the same changes nothing
        for _ in 0..2 {
            assert!(w.backup(BackupOp::Restore(bytes.clone())).ok);
            assert_eq!(firsts(w), before);
        }
    });
}

#[test]
fn the_words_added_and_blocked_come_back_from_a_backup() {
    let held = char_at(0, 1) + &char_at(1, 1);
    let bytes = elsewhere(|w| {
        assert!(w.engines.add_word("巴波", "ba bo"));
        assert!(w.engines.block_word(&held, "ba bo"));
    });
    let new = Dir::new();
    run(&twenty(), With::dir(&new), |w| {
        w.backup(BackupOp::Restore(bytes));
        assert_eq!(w.words(Added), ["巴波"]);
        assert_eq!(w.words(Blocked), [held]);
    });
}

#[test]
fn a_settings_restores_words_always_put_in_by_voice_join_the_phones() {
    let dir = Dir::new();
    run(&twenty(), With::dir(&dir), |w| assert!(w.engines.add_word("巴波", "ba bo")));
    fs::write(dir.path().join("words.voice-always"), "巴波\n").unwrap();
    let theirs = char_at(2, 1) + &char_at(3, 1);
    let stash = stash(&dir, 1000);
    fs::write(stash.join("words.added"), format!("{theirs} ca'ce\n")).unwrap();
    // 不在 is on neither list
    fs::write(stash.join("words.voice-always"), format!("{theirs}\n不在\n")).unwrap();
    run(&twenty(), With::dir(&dir), |w| {
        assert!(!dir.path().join(STASHES).exists());
        let mut marked: Vec<String> =
            w.engines.user_words(Added).iter().filter(|w| w.voice_always).map(|w| lossy(&w.text)).collect();
        marked.sort();
        let mut both = vec!["巴波".to_string(), theirs];
        both.sort();
        assert_eq!(marked, both);
    });
}

#[test]
fn a_restore_is_taken_back_whole() {
    let bytes = elsewhere(|w| {
        corrected(w);
        assert!(w.engines.add_word("巴波", "ba bo") && w.engines.add_word("卡波", "ka bo"));
        w.engines.lexicon().borrow_mut().put_voice_always(&["卡波".to_string()], true);
    });
    let dir = Dir::new();
    run(&twenty(), With::dir(&dir), |w| {
        // the phone's own too, voice not told to always put it in
        assert!(w.engines.add_word("卡波", "ka bo"));
        let always = |w: &mut World| w.engines.lexicon().borrow().voice_always();
        w.picked(PINYIN, "ba", &char_at(0, 3));
        let before = firsts(w);
        w.backup(BackupOp::Restore(bytes));
        assert_ne!(firsts(w), before);
        assert_eq!(always(w), ["卡波"]);
        assert!(w.backup(BackupOp::Kept).can_revert);
        assert!(w.backup(BackupOp::Revert).ok);
        assert_eq!(firsts(w), before);
        assert_eq!(w.words(Added), ["卡波"]);
        assert!(always(w).is_empty());
        assert!(!w.backup(BackupOp::Kept).can_revert);
        // it learns on
        (0..2).for_each(|_| w.picked(PINYIN, "bo", &char_at(1, 3)));
        assert_eq!(first3(w, "bo")[0], char_at(1, 3));
    });
}

/// Work kept till the test runs it.
#[derive(Default)]
struct Waiting(Mutex<Vec<Background>>);

impl Executor for Waiting {
    fn execute(&self, task: Background) -> Result<(), Background> {
        self.0.lock().unwrap().push(task);
        Ok(())
    }
}

#[test]
fn a_backup_is_made_on_the_first_typing_day_in_the_background() {
    let (dir, install) = (Dir::new(), Dir::new());
    let waiting = Arc::new(Waiting::default());
    let start = |of: &Dir, background: Option<Arc<dyn Executor>>| Start {
        install_file: Some(of.files().file("learn.install")),
        background,
        ..Start::default()
    };
    run(&twenty(), With { start: start(&install, Some(waiting.clone())), ..With::dir(&dir) }, |w| {
        assert!(w.backup(BackupOp::Kept).backups.is_empty());
        w.picked(PINYIN, "ba", &char_at(0, 2));
        assert!(w.backup(BackupOp::Kept).backups.is_empty());
        let tasks = std::mem::take(&mut *waiting.0.lock().unwrap());
        assert_eq!(tasks.len(), 1);
        tasks.into_iter().for_each(|t| t());
        let kept = w.backup(BackupOp::Kept).backups;
        assert_eq!(kept.len(), 1);
        assert!(kept[0].own);
    });
    // the app installed again: its id gone with it, the backup another install's
    let again = Dir::new();
    run(&twenty(), With { start: start(&again, None), ..With::dir(&dir) }, |w| {
        assert!(!w.backup(BackupOp::Kept).backups[0].own);
    });
}

/// A disk that answers only who waits for it.
#[derive(Default)]
struct Asked(Mutex<Vec<Background>>);

impl Executor for Asked {
    fn execute(&self, task: Background) -> Result<(), Background> {
        self.0.lock().unwrap().push(task);
        Ok(())
    }
}

impl Writer for Asked {
    fn settle(&self, _timeout: Duration) -> bool {
        let tasks = std::mem::take(&mut *self.0.lock().unwrap());
        tasks.into_iter().for_each(|t| t());
        true
    }
}

#[test]
fn a_backup_a_restore_and_a_clear_wait_for_what_typing_left_to_write() {
    use youmo_engine::learn::log::replay;
    let (dir, install) = (Dir::new(), Dir::new());
    let uses = || replay(&fs::read(dir.path().join("learn.log")).unwrap()).word_uses.len();
    let start = Start {
        install_file: Some(install.files().file("learn.install")),
        writer: Some(Arc::new(Asked::default())),
        ..Start::default()
    };
    run(&twenty(), With { start, ..With::dir(&dir) }, |w| {
        // the day's first is backed up at once, from the file
        w.picked(PINYIN, "ba", &char_at(0, 2));
        let kept = w.backup(BackupOp::Kept).backups;
        assert_eq!((kept.len(), uses()), (1, 1));
        w.picked(PINYIN, "ne", &char_at(19, 1));
        assert_eq!(uses(), 1, "waits");
        let now = firsts(w);
        // a restore merges into the file: what waited is in it
        let bytes = elsewhere(corrected);
        assert!(w.backup(BackupOp::Restore(bytes)).ok);
        assert!(w.backup(BackupOp::Revert).ok);
        assert_eq!((uses(), firsts(w)), (2, now));
        w.picked(PINYIN, "ne", &char_at(19, 2));
        w.engines.apply(None, &LearningOp::ClearLearned(true));
        w.engines.close();
        assert_eq!(uses(), 0);
    });
}

#[test]
fn a_settings_restores_learning_is_merged_at_the_start_once() {
    let bytes = elsewhere(corrected);
    let learned = {
        let dir = Dir::new();
        run(&twenty(), With::dir(&dir), |w| {
            corrected(w);
            firsts(w)
        })
    };
    let dir = Dir::new();
    let before = run(&twenty(), With::dir(&dir), |w| {
        w.picked(PINYIN, "ne", &char_at(19, 1));
        firsts(w)
    });
    fs::write(stash(&dir, 1000).join(BACKUP), &bytes).unwrap();
    let merged = run(&twenty(), With::dir(&dir), |w| {
        assert!(!dir.path().join(STASHES).exists());
        let now = firsts(w);
        assert_eq!(now[..19], learned[..19]);
        assert!([1, 3].iter().all(|&j| now[19].contains(&char_at(19, j))), "{:?}", now[19]);
        assert!(w.backup(BackupOp::Kept).can_revert);
        now
    });
    // killed before the stash was gone: the second time changes nothing, nor the copy before the first
    fs::write(stash(&dir, 1000).join(BACKUP), &bytes).unwrap();
    run(&twenty(), With::dir(&dir), |w| {
        assert_eq!(firsts(w), merged);
        assert!(w.backup(BackupOp::Revert).ok);
        assert_eq!(firsts(w), before);
    });
}

#[test]
fn a_record_that_does_not_open_takes_no_restore_and_the_stash_waits() {
    let bytes = elsewhere(corrected);
    let dir = Dir::new();
    // a directory where the record should be
    fs::create_dir_all(dir.path().join("learn.log")).unwrap();
    fs::write(stash(&dir, 1000).join(BACKUP), &bytes).unwrap();
    run(&twenty(), With::dir(&dir), |w| {
        assert!(dir.path().join(STASHES).join("1000").join(BACKUP).exists());
        assert!(!w.backup(BackupOp::Restore(bytes)).ok);
        assert!(!w.backup(BackupOp::Kept).can_revert);
    });
}

#[test]
fn a_stash_that_does_not_read_is_set_aside_told_once_and_the_next_still_merged() {
    let bytes = elsewhere(corrected);
    let dir = Dir::new();
    fs::write(stash(&dir, 1000).join(BACKUP), [1, 2, 3]).unwrap();
    fs::write(stash(&dir, 2000).join(BACKUP), &bytes).unwrap();
    run(&twenty(), With::dir(&dir), |w| {
        let errors = w.errors();
        assert_eq!(errors.iter().filter(|e| e.contains("set aside")).count(), 1, "{errors:?}");
        assert_eq!(first3(w, "ba")[0], char_at(0, 2));
    });
    assert!(dir.path().join(ASIDE).join(BACKUP).exists());
    assert!(!dir.path().join(STASHES).exists());
    run(&twenty(), With::dir(&dir), |w| assert!(w.errors().is_empty()));
}

#[test]
fn an_earlier_builds_zip_is_read_as_another_installs_record() {
    let other = Dir::new();
    let learned = run(&twenty(), With::dir(&other), |w| {
        corrected(w);
        firsts(w)
    });
    let dir = Dir::new();
    fs::copy(other.path().join("learn.log"), stash(&dir, 1000).join("learn.log")).unwrap();
    run(&twenty(), With::dir(&dir), |w| assert_eq!(firsts(w), learned));
}

#[test]
fn an_old_builds_zip_is_set_aside_unread_its_words_too() {
    let dir = Dir::new();
    let stash = stash(&dir, 1000);
    fs::write(stash.join("pinyin.user"), b"FXUL").unwrap();
    fs::write(stash.join("words.added"), "巴波 ba'bo\n").unwrap();
    run(&twenty(), With::dir(&dir), |w| {
        assert_eq!(w.errors().len(), 1);
        assert!(w.words(Added).is_empty());
    });
    assert!(!dir.path().join(STASHES).exists());
    assert!(dir.path().join(ASIDE).exists());
}

#[test]
fn a_file_that_is_no_backup_changes_nothing() {
    let dir = Dir::new();
    run(&twenty(), With::dir(&dir), |w| {
        corrected(w);
        let before = firsts(w);
        assert!(!w.backup(BackupOp::Restore(b"no backup".to_vec())).ok);
        assert_eq!(firsts(w), before);
        assert!(!w.backup(BackupOp::Kept).can_revert);
    });
}

#[test]
fn an_exports_words_restored_are_taken_back() {
    let dir = Dir::new();
    run(&twenty(), With::dir(&dir), |w| {
        assert!(w.backup(BackupOp::Restore("# youmo-words 1\n巴波 ba'bo\n".into())).ok);
        assert_eq!(w.words(Added), ["巴波"]);
        assert!(w.backup(BackupOp::Revert).ok);
        assert!(w.words(Added).is_empty());
    });
}

/// Restores that put 拟好 on the hand-added list.
fn ni_hao_added() -> [Vec<u8>; 2] {
    let dir = Dir::new();
    let backup = run(&Files::default(), With::dir(&dir), |w| {
        assert!(w.engines.add_word("拟好", "ni hao"));
        w.backup(BackupOp::Copy).bytes.unwrap()
    });
    [backup, "# youmo-words 1\n拟好 ni'hao\n".into()]
}

// @Uat("PR-118")
#[test]
fn a_word_the_user_had_before_a_restore_added_it_is_theirs_after_going_back() {
    let typed: fn(&mut World) = |w| w.typed_ni_hao();
    let imported: fn(&mut World) = |w| assert_eq!(w.engines.import_words(&["拟好 ni'hao 5".into()], "a").imported, 1);
    let pinned: fn(&mut World) = |w| {
        w.typed_ni_hao();
        w.keys(PINYIN, "nihao");
        done(w.press(PINYIN, CandidateAct::Pin, "拟好"));
        w.afresh(PINYIN);
    };
    for before in [typed, imported, pinned] {
        for restored in ni_hao_added() {
            let dir = Dir::new();
            let shown = run(&Files::default(), With::dir(&dir), |w| {
                before(w);
                let (was, shown) = (record(&dir).snapshot(0).split_off(1), w.offered(PINYIN, "nihao"));
                assert!(shown.contains(&"拟好".to_string()));
                assert!(w.backup(BackupOp::Restore(restored)).ok);
                assert_eq!(w.words(Added), ["拟好"]);
                assert!(w.backup(BackupOp::Revert).ok);
                assert!(w.words(Added).is_empty());
                let now = record(&dir);
                assert!(!now.buried.contains(&u16s("拟好")));
                // but for the head, which keeps when it was
                assert_eq!(now.snapshot(0)[1..], was);
                assert_eq!(w.offered(PINYIN, "nihao"), shown);
                shown
            });
            run(&Files::default(), With::dir(&dir), |w| assert_eq!(w.offered(PINYIN, "nihao"), shown));
        }
    }
}

// @Uat("PR-118")
#[test]
fn a_word_only_a_restore_brought_goes_with_it_and_comes_back_from_the_next() {
    let other = Dir::new();
    let learned = run(&Files::default(), With::dir(&other), |w| {
        w.typed_ni_hao();
        w.backup(BackupOp::Copy).bytes.unwrap()
    });
    for wrong in ni_hao_added() {
        let dir = Dir::new();
        run(&Files::default(), With::dir(&dir), |w| {
            let was = w.offered(PINYIN, "nihao");
            assert!(w.backup(BackupOp::Restore(wrong)).ok);
            assert_eq!(w.offered(PINYIN, "nihao")[0], "拟好");
            assert!(w.backup(BackupOp::Revert).ok);
            assert_eq!(w.offered(PINYIN, "nihao"), was);
            assert!(record(&dir).buried.is_empty());
            assert!(w.backup(BackupOp::Restore(learned.clone())).ok);
            assert_eq!(w.words(Learned), ["拟好"]);
        });
    }
}

// @Uat("PR-118")
#[test]
fn going_back_puts_the_lists_back_without_unblocking_or_unpinning() {
    let dir = Dir::new();
    run(&Files::default(), With::dir(&dir), |w| {
        assert!(w.engines.add_word("拟好", "ni hao"));
        assert!(w.engines.block_word("拟好", "ni hao"));
        assert!(w.engines.block_word("角", "jiao"));
        w.keys(PINYIN, "jue");
        done(w.press(PINYIN, CandidateAct::Pin, "角"));
        w.afresh(PINYIN);
        let pins = record(&dir).pins.len();
        assert_eq!(pins, 1);
        assert!(w.backup(BackupOp::Restore(learned_elsewhere())).ok);
        // since the restore: one added deleted, one blocked offered again
        let words: Vec<_> = w.engines.user_words(Added);
        w.engines.remove_words(&words);
        let words: Vec<_> = w.engines.user_words(Blocked).into_iter().filter(|w| w.text == u16s("角")).collect();
        w.engines.remove_words(&words);
        assert_eq!((w.words(Added), w.words(Blocked)), (vec![], vec!["拟好".to_string()]));
        assert!(w.backup(BackupOp::Revert).ok);
        assert_eq!((w.words(Added), w.words(Blocked)), (vec!["拟好".into()], vec!["拟好".into(), "角".into()]));
        assert_eq!(record(&dir).pins.len(), pins);
        assert!(!w.offered(PINYIN, "nihao").contains(&"拟好".to_string()));
    });
}

#[test]
fn with_no_user_directory_nothing_is_restored() {
    let bytes = elsewhere(corrected);
    run(&twenty(), With::default(), |w| {
        let before = firsts(w);
        assert!(!w.backup(BackupOp::Restore(bytes)).ok);
        assert_eq!(firsts(w), before);
        assert_eq!(w.commit(PINYIN, "ba"), char_at(0, 0));
        assert!(w.words(Added).is_empty());
        assert!(w.errors().is_empty());
    });
}

#[test]
fn the_address_bars_learning_goes_with_a_backup() {
    let address = |counts: &str| AddressData { counts: u16s(counts), addresses: u16s("a.cn") };
    let start = |now: AddressData, put: Rc<RefCell<Vec<(String, bool)>>>| {
        let now = RefCell::new(now);
        Start {
            addresses: Some(Box::new(move || {
                let a = now.borrow();
                Some(AddressData { counts: a.counts.clone(), addresses: a.addresses.clone() })
            })),
            put_addresses: Some(Box::new(move |a, merge| put.borrow_mut().push((lossy(&a.counts), merge)))),
            ..Start::default()
        }
    };
    let (old, new) = (Dir::new(), Dir::new());
    let bytes = run(&twenty(), With { start: start(address("theirs"), Rc::default()), ..With::dir(&old) }, |w| {
        w.backup(BackupOp::Copy).bytes.unwrap()
    });
    let put: Rc<RefCell<Vec<(String, bool)>>> = Rc::default();
    run(&twenty(), With { start: start(address("own"), put.clone()), ..With::dir(&new) }, |w| {
        assert!(w.backup(BackupOp::Restore(bytes)).ok);
        assert!(w.backup(BackupOp::Revert).ok);
    });
    // merged into the phone's, then the phone's own put back whole
    assert_eq!(*put.borrow(), [("theirs".to_string(), true), ("own".to_string(), false)]);
}

#[test]
fn what_a_start_merges_and_what_is_typed_after_are_in_the_one_record() {
    let bytes = elsewhere(|w| {
        assert_eq!(w.commit(PINYIN, "ba"), char_at(0, 0));
    });
    let dir = Dir::new();
    fs::write(stash(&dir, 1000).join(BACKUP), bytes).unwrap();
    run(&twenty(), With::dir(&dir), |w| {
        assert_eq!(w.commit(PINYIN, "bo"), char_at(1, 0));
        assert!(w.errors().is_empty());
    });
    let mut texts = strings(&record(&dir).stats().keys().map(|k| k.text.clone()).collect::<Vec<_>>());
    texts.sort();
    assert_eq!(texts, [char_at(0, 0), char_at(1, 0)]);
}

fn copy_all(from: &std::path::Path, to: &std::path::Path) {
    fs::create_dir_all(to).unwrap();
    for f in fs::read_dir(from).unwrap().map(|f| f.unwrap()) {
        let to = to.join(f.file_name());
        if f.path().is_dir() { copy_all(&f.path(), &to) } else { fs::copy(f.path(), to).map(|_| ()).unwrap() }
    }
}

#[test]
fn what_a_merge_brought_of_imports_is_noted_though_it_was_killed_before_the_note() {
    let import = |w: &mut World, file: &str, lines: &[&str]| {
        w.engines.import_words(&lines.iter().map(|l| l.to_string()).collect::<Vec<_>>(), file);
    };
    let ids = |w: &mut World| {
        w.engines.import_batches().iter().map(|b| (lossy(&b.file), b.id)).collect::<std::collections::HashMap<_, _>>()
    };
    let (theirs, both) = (["八你 ba'ni 5"], ["你八 ni'ba 5"]);
    let other = Dir::new();
    let address = || Some(AddressData { counts: u16s("theirs"), addresses: u16s("a.cn") });
    let start =
        Start { addresses: Some(Box::new(address)), put_addresses: Some(Box::new(|_, _| {})), ..Start::default() };
    let bytes = run(&twenty(), With { start, ..With::dir(&other) }, |w| {
        import(w, "theirs.txt", &theirs);
        import(w, "both.txt", &both);
        w.backup(BackupOp::Copy).bytes.unwrap()
    });

    let (dir, killed) = (Dir::new(), Dir::new());
    run(&twenty(), With::dir(&dir), |w| import(w, "both.txt", &both));
    fs::write(stash(&dir, 1000).join(BACKUP), &bytes).unwrap();
    let (from, to) = (dir.path().to_path_buf(), killed.path().to_path_buf());
    let put = move |_: &AddressData, merged: bool| {
        if merged {
            copy_all(&from, &to)
        }
    };
    let noting = || Start { notes_restored: true, ..Start::default() };
    let note = |dir: &Dir| fs::read_to_string(dir.path().join("learn.restored"));
    run(
        &twenty(),
        With {
            start: Start { addresses: Some(Box::new(address)), put_addresses: Some(Box::new(put)), ..noting() },
            ..With::dir(&dir)
        },
        |w| {
            let line = format!("{} ", ids(w)["theirs.txt"]);
            assert!(note(&dir).unwrap().starts_with(&line) && note(&dir).unwrap().lines().count() == 1);
            assert!(w.backup(BackupOp::Revert).ok);
            assert!(note(&dir).is_err(), "its batches' ids are given anew");
        },
    );

    assert!(note(&killed).is_err() && killed.path().join(STASHES).join("1000").exists());
    let again = Dir::new();
    copy_all(killed.path(), again.path());
    let line = run(&twenty(), With { start: noting(), ..With::dir(&killed) }, |w| {
        assert_eq!(w.engines.import_batches().len(), 2);
        format!("{} ", ids(w)["theirs.txt"])
    });
    assert!(note(&killed).unwrap().starts_with(&line) && note(&killed).unwrap().lines().count() == 1);
    assert!(!killed.path().join(STASHES).exists());

    // a list of the user's that reads the same is there too: which was brought is not known
    run(&twenty(), With::dir(&again), |w| {
        let had = w.engines.import_batches().len();
        import(w, "theirs.txt", &["八八 ba'ba 5"]);
        assert_eq!(w.engines.import_batches().len(), had + 1);
    });
    fs::write(stash(&again, 1000).join(BACKUP), &bytes).unwrap();
    let one = run(&twenty(), With::dir(&again), |w| {
        let b = w.engines.import_batches().iter().find(|b| lossy(&b.file) == "theirs.txt").unwrap().clone();
        format!("1000\n{} {} theirs.txt\n", b.count, b.local_day)
    });
    fs::write(again.path().join("learn.restoring"), one).unwrap();
    fs::write(stash(&again, 1000).join(BACKUP), &bytes).unwrap();
    run(&twenty(), With { start: noting(), ..With::dir(&again) }, |_| ());
    assert!(note(&again).is_err());
}
