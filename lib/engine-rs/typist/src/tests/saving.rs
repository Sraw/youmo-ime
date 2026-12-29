//! What a change says where the disk refuses some of it or a file did not read, and that trying again puts it right.

use super::*;
use std::fs;
use std::process::Command;
use youmo_engine::learn::LearnRecord;
use youmo_engine::learn::backup::backups::{BEFORE_RESTORE, BEFORE_RESTORE_PLAN, BEFORE_RESTORE_UNSAVED, DIR};
use youmo_engine::learn::records::encode;
use youmo_engine::store::RecordFormat;
use youmo_engine::text::u16s;
use youmo_engine_ffi::{RsBackupOp, RsSpan};

const FULL_DISK: &str = "YOUMO_FULL_DISK";

fn added(t: &Typist) -> Vec<String> {
    texts_of(t, WordKind::Added).into_iter().map(|w| w.0).collect()
}

fn learned(t: &Typist) -> Vec<String> {
    texts_of(t, WordKind::Learned).into_iter().map(|w| w.0).collect()
}

fn op(t: &Typist, op: RsLearningOp) -> RsLearningResult {
    t.engine.learning(t.time(), None, op, None, None).unwrap()
}

// (saving, rewrites, whole)
fn saving(t: &Typist) -> (bool, bool, bool) {
    match op(t, RsLearningOp::Saving) {
        RsLearningResult::Saving { saving, rewrites, whole, .. } => (saving, rewrites, whole),
        other => panic!("{other:?}"),
    }
}

/// A store of [own] added by hand, and a kept backup of an install that had 你泥 added and 京乩 learned.
fn with_backup(name: &str) -> (PathBuf, PathBuf, String) {
    let (p, dir) = (pack(name), scratch(&format!("{name}-files")));
    let (user, copy) = (dir.join("user"), dir.join("copy"));
    let mut other = Typist::open(&p, Some(&dir.join("other")), ZONE, NOW).unwrap();
    other.put_word("你泥", "ni ni", false).unwrap();
    make_a_word(&mut other);
    other.export_words(&copy).unwrap();
    other.close(5000).unwrap();
    let mut t = Typist::open(&p, Some(&user), ZONE, NOW).unwrap();
    t.put_word("泥你", "ni ni", false).unwrap();
    t.close(5000).unwrap();
    fs::create_dir_all(user.join(DIR)).unwrap();
    fs::rename(&copy, user.join(DIR).join("learn-1.fxlb")).unwrap();
    (p, user, "learn-1.fxlb".to_string())
}

#[test]
fn a_record_damaged_since_it_was_opened_is_cleared_from_memory() {
    let (p, user) = (pack("damaged-clear"), scratch("damaged-clear-files").join("user"));
    let open = || Typist::open(&p, Some(&user), ZONE, NOW).unwrap();
    let mut t = open();
    t.put_word("你泥", "ni ni", false).unwrap();
    let was = 4;
    let word = typed(&mut t, "ni").candidates[was].clone();
    t.pick(was as i32, &word, true).unwrap();
    let log = user.join("learn.log");
    let mut bytes = fs::read(&log).unwrap();
    bytes[RecordFormat::HEADER_SIZE + 6] ^= 1;
    fs::write(&log, bytes).unwrap();
    // what was typed lately is in the file alone: not cleared, and said as what a restart puts right
    let recent = op(&t, RsLearningOp::ClearRecent { span: RsSpan::Hour });
    assert!(matches!(recent, RsLearningResult::Failed), "{recent:?}");
    assert_eq!(saving(&t), (true, false, true));
    assert_eq!(t.clear_learned(false), Ok(true));
    assert_eq!(saving(&t), (true, true, true));
    assert_eq!(added(&t), ["你泥"]);
    t.close(5000).unwrap();
    assert_eq!((rank_after(&p, &user, &word), added(&open())), (was, vec!["你泥".to_string()]));
}

#[test]
fn an_automatic_backup_is_not_made_of_a_damaged_record() {
    let (p, user) = (pack("damaged-auto"), scratch("damaged-auto-files").join("user"));
    let mut t = Typist::open(&p, Some(&user), ZONE, NOW).unwrap();
    t.set_auto_backup(false).unwrap();
    make_a_word(&mut t);
    let log = user.join("learn.log");
    let mut bytes = fs::read(&log).unwrap();
    bytes[RecordFormat::HEADER_SIZE + 6] ^= 1;
    fs::write(&log, bytes).unwrap();
    t.set_auto_backup(true).unwrap();
    make_a_word(&mut t);
    t.close(5000).unwrap();
    let t = Typist::open(&p, Some(&user), ZONE, NOW).unwrap();
    assert_eq!(t.kept_backups(), Ok((vec![], None)));
}

#[test]
fn a_restore_not_all_saved_is_done_again_and_still_goes_back_to_before_the_first_try() {
    // by the engine that tried (Android's) and by another (iOS's)
    for again in [false, true] {
        let (p, user, backup) = with_backup(if again { "retry-anew" } else { "retry" });
        let open = || Typist::open(&p, Some(&user), ZONE, NOW).unwrap();
        let blocked = user.join("words.added.new");
        fs::create_dir_all(blocked.join("x")).unwrap();
        let mut t = open();
        assert_eq!(t.restore_kept(&backup, MAX_WORDS), Ok((ImportDone::Unsaved, 0)));
        fs::remove_dir_all(&blocked).unwrap();
        if again {
            t.close(5000).unwrap();
            t = open();
            assert_eq!(added(&t), ["泥你"]);
        }
        assert_eq!(t.restore_kept(&backup, MAX_WORDS), Ok((ImportDone::Restored, 0)));
        t.close(5000).unwrap();
        let mut t = open();
        assert_eq!((added(&t), learned(&t)), (vec!["泥你".into(), "你泥".into()], vec!["京乩".to_string()]));

        // going back not all saved stays possible
        fs::create_dir_all(blocked.join("x")).unwrap();
        assert_eq!(t.revert_restore(), Ok(ImportDone::Unsaved));
        assert!(t.kept_backups().unwrap().1.is_some());
        fs::remove_dir_all(&blocked).unwrap();
        if again {
            // finished as the next engine opens
            t.close(5000).unwrap();
            t = open();
        } else {
            assert_eq!(t.revert_restore(), Ok(ImportDone::Restored));
        }
        assert!(t.kept_backups().unwrap().1.is_none());
        t.close(5000).unwrap();
        let t = open();
        assert_eq!((added(&t), learned(&t)), (vec!["泥你".to_string()], vec![]));
    }
}

#[test]
fn a_revert_not_all_saved_is_finished_by_its_own_engine_or_the_next_one_opened_and_keeps_what_came_after() {
    // its own engine (Android's) finishes it at a commit; else (iOS's page, closed) the next engine opened, the disk
    // freed or not by then: what is added and typed after that is never gone back over
    for (anew, freed) in [(false, true), (true, true), (true, false)] {
        let name = format!("revert-{anew}-{freed}");
        let (p, user, backup) = with_backup(&name);
        let open = || Typist::open(&p, Some(&user), ZONE, NOW).unwrap();
        let blocked = user.join("words.added.new");
        let mut t = open();
        assert_eq!(t.restore_kept(&backup, MAX_WORDS), Ok((ImportDone::Restored, 0)));
        fs::create_dir_all(blocked.join("x")).unwrap();
        assert_eq!(t.revert_restore(), Ok(ImportDone::Unsaved));
        if anew {
            _ = t.close(5000);
        }
        if freed {
            fs::remove_dir_all(&blocked).unwrap();
        }
        if anew {
            t = open();
            assert_eq!(added(&t), ["泥你"], "{name}: put back as the keyboard opens");
        }
        let word = make_a_word(&mut t);
        if freed {
            assert_eq!(t.put_word("泥泥", "ni ni", false), Ok(WordPut::Put("ni ni".into())));
            assert!(t.kept_backups().unwrap().1.is_none(), "{name}: done, the copy gone");
            assert!(t.revert_restore().is_err(), "{name}: nothing left to go back to");
        } else {
            fs::remove_dir_all(&blocked).unwrap();
            // tried again: only written, nothing gone back over again
            assert_eq!(t.revert_restore(), Ok(ImportDone::Restored));
            assert!(t.kept_backups().unwrap().1.is_none());
        }
        t.close(5000).unwrap();
        let t = open();
        let mut words = vec!["泥你".to_string()];
        if freed {
            words.push("泥泥".into());
        }
        assert_eq!((added(&t), learned(&t)), (words, vec![word]), "{name}");
    }
}

#[test]
fn a_revert_killed_after_its_record_went_back_is_redone_as_the_next_engine_opens_and_keeps_what_is_typed_after() {
    let (p, user, backup) = with_backup("revert-killed");
    let open = || Typist::open(&p, Some(&user), ZONE, NOW).unwrap();
    let blocked = user.join("words.added.new");
    let mut t = open();
    assert_eq!(t.restore_kept(&backup, MAX_WORDS), Ok((ImportDone::Restored, 0)));
    fs::create_dir_all(blocked.join("x")).unwrap();
    assert_eq!(t.revert_restore(), Ok(ImportDone::Unsaved));
    _ = t.close(5000);
    // as a kill leaves it before the record's step is marked done: the record went back, the mark says it did not
    fs::write(user.join(DIR).join(BEFORE_RESTORE_UNSAVED), "revert").unwrap();
    fs::remove_dir_all(&blocked).unwrap();
    let mut t = open();
    assert!(t.kept_backups().unwrap().1.is_none(), "done as it opened");
    let word = make_a_word(&mut t);
    assert!(t.revert_restore().is_err());
    t.close(5000).unwrap();
    let t = open();
    assert_eq!((added(&t), learned(&t)), (vec!["泥你".to_string()], vec![word]));
}

/// A 退回's plan this engine did not carry out (left by one given up whose plan's deletion was refused) is done from the
/// disk, not taken for this engine's own: an unsaved restore's `left` never drops the copy with nothing gone back.
#[test]
fn a_revert_plan_this_engine_did_not_carry_out_is_done_not_dropped() {
    let (p, user, backup) = with_backup("plan-not-carried");
    let blocked = user.join("words.added.new");
    let t = Typist::open(&p, Some(&user), ZONE, NOW).unwrap();
    fs::create_dir_all(blocked.join("x")).unwrap();
    assert_eq!(t.restore_kept(&backup, MAX_WORDS), Ok((ImportDone::Unsaved, 0)));
    fs::remove_dir_all(&blocked).unwrap();
    // the plan as such a 退回 leaves it, by the restore's mark
    fs::copy(user.join(DIR).join(&backup), user.join(DIR).join(BEFORE_RESTORE_PLAN)).unwrap();
    assert_eq!(t.revert_restore(), Ok(ImportDone::Restored));
    assert_eq!((added(&t), learned(&t)), (vec!["泥你".to_string()], vec![]));
}

/// A 退回's plan or copy that does not read as an engine starts gives the 退回 up (deleting alone), so restores do not
/// wait on it for ever and nothing later goes back over what is typed.
#[test]
fn a_revert_whose_plan_or_copy_does_not_read_as_an_engine_starts_is_given_up() {
    for unread in [BEFORE_RESTORE_PLAN, BEFORE_RESTORE] {
        let (p, user, backup) = with_backup(&format!("unread-{unread}"));
        let open = || Typist::open(&p, Some(&user), ZONE, NOW).unwrap();
        let mut t = open();
        assert_eq!(t.restore_kept(&backup, MAX_WORDS), Ok((ImportDone::Restored, 0)));
        t.close(5000).unwrap();
        let kept = user.join(DIR);
        fs::copy(kept.join(BEFORE_RESTORE), kept.join(BEFORE_RESTORE_PLAN)).unwrap();
        fs::write(kept.join(BEFORE_RESTORE_UNSAVED), "revert").unwrap();
        fs::write(kept.join(unread), "garbled").unwrap();
        let mut t = open();
        assert!(!kept.join(BEFORE_RESTORE_PLAN).exists() && !kept.join(BEFORE_RESTORE_UNSAVED).exists(), "{unread}");
        let word = make_a_word(&mut t);
        assert_eq!(t.restore_kept(&backup, MAX_WORDS), Ok((ImportDone::Restored, 0)), "{unread}");
        assert!(learned(&t).contains(&word), "{unread}");
        t.close(5000).unwrap();
    }
}

// @Uat("WD-46")
#[test]
fn a_restore_finished_by_a_later_write_is_not_the_next_ones_first_try() {
    let (p, user, backup) = with_backup("finished-later");
    let blocked = user.join("words.added.new");
    fs::create_dir_all(blocked.join("x")).unwrap();
    let mut t = Typist::open(&p, Some(&user), ZONE, NOW).unwrap();
    assert_eq!(t.restore_kept(&backup, MAX_WORDS), Ok((ImportDone::Unsaved, 0)));
    let first = t.kept_backups().unwrap().1;
    assert!(first.is_some_and(|made| made > 0), "{first:?}");
    fs::remove_dir_all(&blocked).unwrap();
    // a commit writes what the disk refused: the restore is done
    let word = make_a_word(&mut t);
    t.put_word("泥泥", "ni ni", false).unwrap();
    assert_eq!(t.restore_kept(&backup, MAX_WORDS), Ok((ImportDone::Restored, 0)));
    assert!(t.kept_backups().unwrap().1 > first, "a copy of the phone now");
    assert_eq!(t.revert_restore(), Ok(ImportDone::Restored));
    assert_eq!(added(&t), ["泥你", "你泥", "泥泥"]);
    assert!(learned(&t).contains(&word), "{:?}", learned(&t));
}

#[test]
fn a_restore_done_is_not_the_next_ones_first_try() {
    let (p, user, backup) = with_backup("restored-twice");
    let t = Typist::open(&p, Some(&user), ZONE, NOW).unwrap();
    for _ in 0..2 {
        assert_eq!(t.restore_kept(&backup, MAX_WORDS), Ok((ImportDone::Restored, 0)));
    }
    assert_eq!(t.revert_restore(), Ok(ImportDone::Restored));
    assert_eq!(added(&t), ["泥你", "你泥"]);
}

#[test]
fn a_list_that_did_not_read_is_neither_backed_up_nor_gone_back_to_as_empty() {
    let (p, user, backup) = with_backup("unread-list");
    let open = || Typist::open(&p, Some(&user), ZONE, NOW).unwrap();
    let (list, copy) = (user.join("words.added"), user.join(DIR).join(BEFORE_RESTORE));
    let mut t = open();
    t.restore_kept(&backup, MAX_WORDS).unwrap();
    t.close(5000).unwrap();
    let before = fs::read(&copy).unwrap();
    set_mode(&[&list], 0o000);
    let mut t = open();
    set_mode(&[&list], 0o600);
    assert!(added(&t).is_empty());
    // read again only by an engine opened anew
    assert_eq!(saving(&t), (true, false, false));
    assert!(t.restore_kept(&backup, MAX_WORDS).is_err());
    assert!(t.revert_restore().is_err());
    assert!(t.export_words(&user.join("export")).is_err());
    make_a_word(&mut t);
    assert!(fs::read(&copy).unwrap() == before, "the copy as it was");
    t.close(5000).unwrap();
    let mut t = open();
    assert_eq!(added(&t), ["泥你", "你泥"]);
    assert_eq!(t.kept_backups().unwrap().0.len(), 1, "none made without the list");
    assert_eq!(t.revert_restore(), Ok(ImportDone::Restored));
    assert_eq!(added(&t), ["泥你"]);
    t.close(5000).unwrap();

    // 全部清空 deletes it unread
    set_mode(&[&list], 0o000);
    let mut t = open();
    assert_eq!(t.clear_learned(true), Ok(true));
    t.close(5000).unwrap();
    assert!(added(&open()).is_empty());
}

/// [test] again, alone in a process whose files may grow no longer than the record is, and a little.
fn on_a_full_disk(test: &str, p: &Path, user: &Path) {
    // Windows limits no process's file sizes; a full disk there is a small volume only an administrator makes
    if cfg!(windows) {
        eprintln!("skipped {test} on a full disk: Windows has no `ulimit -f`");
        return;
    }
    let blocks = fs::metadata(user.join("learn.log")).unwrap().len() / 512 + 2;
    let run = "trap '' XFSZ; ulimit -f \"$0\"; exec \"$@\"";
    let out = Command::new("/bin/sh")
        .args(["-c", run, &blocks.to_string()])
        .arg(std::env::current_exe().unwrap())
        .args(["--exact", &format!("tests::saving::{test}"), "--nocapture"])
        .env(FULL_DISK, p)
        .env("YOUMO_FULL_DISK_USER", user)
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&out.stderr) + String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success() && said.contains("1 passed"), "{said}");
}

fn full_disk() -> Option<(Typist, PathBuf)> {
    let (p, user) = (std::env::var_os(FULL_DISK)?, std::env::var_os("YOUMO_FULL_DISK_USER")?);
    let user = PathBuf::from(user);
    Some((Typist::open(Path::new(&p), Some(&user), ZONE, NOW).unwrap(), user.parent().unwrap().to_path_buf()))
}

// [words] written to [at] already where none are given
fn import(t: &Typist, at: &Path, words: &str) -> ImportDone {
    if !words.is_empty() {
        fs::write(at, words).unwrap();
    }
    t.import_prepared(at, &at.file_name().unwrap().to_string_lossy(), Some(1)).unwrap()
}

// made-up words the fixture spells, [n] of them
fn many(n: usize) -> String {
    let c = ["你", "泥"];
    (0..n).map(|i| (0..8).map(|b| c[i >> b & 1]).collect::<String>() + " ni'ni'ni'ni'ni'ni'ni'ni 5\n").collect()
}

// @Uat("WD-84")
#[test]
fn unkept_learning_is_told_once() {
    let learn = |t: &mut Typist, words: usize| {
        for _ in 0..words {
            typed(t, "ni");
            t.pick(4, &t.candidates(4, 1).unwrap()[0], true).unwrap();
            t.reset().unwrap();
        }
    };
    if let Some((mut t, _)) = full_disk() {
        learn(&mut t, 400);
        assert!(!saving(&t).2, "written behind the keys");
        assert_eq!(t.learning_saved(), saving(&t).0);
        assert!(t.take_unkept() && !t.take_unkept());
        return;
    }
    let (p, dir) = (pack("unkept"), scratch("unkept-files"));
    let user = dir.join("user");
    let mut t = Typist::open(&p, Some(&user), ZONE, NOW).unwrap();
    learn(&mut t, 1);
    assert!(saving(&t).2 && !t.take_unkept() && t.learning_saved());
    assert!(t.close(5000).unwrap());
    on_a_full_disk("unkept_learning_is_told_once", &p, &user);
}

#[test]
fn an_act_the_disk_refused_is_told_by_what_became_of_it() {
    for (taken_back, words, why) in [
        (RsLearningResult::Done { undo: 0 }, "没存下：腾出空间，再试一次", "as before the act"),
        (RsLearningResult::Failed, "没全存下：键盘重启后可能只做成一半，请腾出空间", "a part of it on the disk"),
        (RsLearningResult::Unavailable, "没存下：键盘重启后就没了，请腾出空间", "done here, on no disk"),
    ] {
        assert_eq!(crate::menu::refused_words(&taken_back), words, "{why}");
    }
}

// @Uat("WD-84")
#[test]
fn what_a_menu_does_that_the_record_refuses_is_taken_back() {
    if let Some((mut t, _)) = full_disk() {
        // till not the shortest record fits
        for n in (1..200).rev() {
            let item = |text: String| RsLearningOp::RemoveItems {
                items: vec![RsListedItem {
                    code: None,
                    prev: "".into(),
                    text: text.as_str().into(),
                    reading: "".into(),
                    blocked: false,
                    demoted: false,
                }],
            };
            while matches!(op(&t, item("x".repeat(n))), RsLearningResult::Done { .. }) && saving(&t).0 {}
        }
        let shown = typed(&mut t, "ni").candidates;
        for label in ["固定首位", "往后排", "忘掉学到的"] {
            let l = (0..shown.len())
                .flat_map(|i| t.menu(i as i32, &shown[i], true, true).unwrap())
                .rfind(|l| l.label == label)
                .unwrap_or_else(|| panic!("{label}"));
            let id = l.then.last().map_or(l.id, |sure| sure.id);
            let done = t.menu_act(id).unwrap();
            assert_eq!((done.said.as_str(), done.undo), ("没存下：腾出空间，再试一次", 0), "{label}");
            assert_eq!(done.reply.candidates, shown, "{label}");
        }
        assert!(t.list_items(ItemList::Pins).unwrap().is_empty());
        return;
    }
    let (p, dir) = (pack("menu-full"), scratch("menu-full-files"));
    let user = dir.join("user");
    let mut t = Typist::open(&p, Some(&user), ZONE, NOW).unwrap();
    for _ in 0..3 {
        typed(&mut t, "ni");
        let word = t.candidates(4, 1).unwrap().remove(0);
        t.pick(4, &word, true).unwrap();
        t.reset().unwrap();
    }
    t.close(5000).unwrap();
    on_a_full_disk("what_a_menu_does_that_the_record_refuses_is_taken_back", &p, &user);
}

#[test]
fn an_import_the_disk_refuses_is_not_done_and_a_smaller_one_after_it_is() {
    if let Some((t, dir)) = full_disk() {
        assert_eq!(import(&t, &dir.join("large"), ""), ImportDone::Unsaved);
        assert!(t.import_batches().unwrap().is_empty());
        let small = import(&t, &dir.join("small"), "你泥泥 ni'ni'ni 5\n");
        assert_eq!(small, ImportDone::Words { imported: 1, added: 0, blocked: 0, unread: 0 });
        assert_eq!(saving(&t), (true, true, true));
        let batch = t.import_batches().unwrap().remove(0);
        assert!(batch.file == "small" && t.kept(|t| t.drop_import(&batch)).unwrap() == Some(Some(1)));
        return;
    }
    let (p, dir) = (pack("large-refused"), scratch("large-refused-files"));
    let user = dir.join("user");
    fs::write(dir.join("large"), many(250)).unwrap();
    let mut t = Typist::open(&p, Some(&user), ZONE, NOW).unwrap();
    make_a_word(&mut t);
    // closed waiting for its writes, else the second process may find the store still held
    t.close(5000).unwrap();
    on_a_full_disk("an_import_the_disk_refuses_is_not_done_and_a_smaller_one_after_it_is", &p, &user);
}

#[test]
fn a_deletion_the_disk_refuses_is_not_done() {
    let remove = |t: &Typist, kind| {
        let rows = t.user_words(kind).unwrap();
        t.kept(|t| t.remove_words(kind, &rows)).unwrap().map(|r| r.count)
    };
    let drop = |t: &Typist| {
        let batch = t.import_batches().unwrap().remove(0);
        t.kept(|t| t.drop_import(&batch)).unwrap().flatten()
    };
    if let Some((t, _)) = full_disk() {
        let item = |n: usize| RsLearningOp::RemoveItems {
            items: vec![RsListedItem {
                code: None,
                prev: "".into(),
                text: "x".repeat(n).as_str().into(),
                reading: "".into(),
                blocked: false,
                demoted: false,
            }],
        };
        // till not the shortest record fits
        for n in (1..200).rev() {
            while matches!(op(&t, item(n)), RsLearningResult::Done { .. }) && saving(&t).0 {}
        }
        assert!(matches!(op(&t, item(1)), RsLearningResult::Failed));
        assert_eq!((remove(&t, WordKind::Learned), learned(&t)), (None, vec!["京乩".to_string()]));
        assert_eq!((drop(&t), t.import_batches().unwrap().len()), (None, 1));
        return;
    }
    let (p, user) = (pack("refused"), scratch("refused-files").join("user"));
    let open = || Typist::open(&p, Some(&user), ZONE, NOW).unwrap();
    let mut t = open();
    make_a_word(&mut t);
    import(&t, &user.join("../list"), "你泥泥 ni'ni'ni 5\n");
    t.put_word("你泥", "ni ni", false).unwrap();
    t.put_word("泥你", "ni ni", true).unwrap();
    t.close(5000).unwrap();
    on_a_full_disk("a_deletion_the_disk_refuses_is_not_done", &p, &user);

    let mut t = open();
    for (kind, file) in [(WordKind::Added, "words.added.new"), (WordKind::Blocked, "words.blocked.new")] {
        fs::create_dir_all(user.join(file).join("x")).unwrap();
        assert_eq!((remove(&t, kind), texts_of(&t, kind).len()), (None, 1));
        fs::remove_dir_all(user.join(file)).unwrap();
        assert_eq!((remove(&t, kind), texts_of(&t, kind).len()), (Some(1), 0));
    }
    assert_eq!((remove(&t, WordKind::Learned), drop(&t)), (Some(1), Some(1)));
    t.close(5000).unwrap();
    let t = open();
    assert!(added(&t).is_empty() && learned(&t).is_empty() && t.import_batches().unwrap().is_empty());
}

#[test]
fn batches_sharing_a_word_leave_the_record_together() {
    let (p, user) = (pack("shared-batches"), scratch("shared-batches-files").join("user"));
    let mut t = Typist::open(&p, Some(&user), ZONE, NOW).unwrap();
    make_a_word(&mut t);
    t.close(5000).unwrap();
    // as a merged backup may bring it
    let mut log = fs::read(user.join("learn.log")).unwrap();
    for id in [1, 2] {
        log.extend(encode(&LearnRecord::ImportBatch { id, file: u16s("a"), local_day: 1, count: 2 }));
        for (order, text) in ["你泥泥", ["你泥你", "泥泥你"][id as usize - 1]].into_iter().enumerate() {
            let (text, reading) = (u16s(text), u16s("ni ni ni"));
            log.extend(encode(&LearnRecord::Imported { batch: id, order: order as i32, text, reading }));
        }
    }
    fs::write(user.join("learn.log"), log).unwrap();
    let mut t = Typist::open(&p, Some(&user), ZONE, NOW).unwrap();
    let all = t.import_batches().unwrap();
    assert_eq!(all.len(), 2, "{all:?}");
    t.purge_imports(&all).unwrap();
    t.close(5000).unwrap();
    let log = youmo_engine::learn::log::replay(&fs::read(user.join("learn.log")).unwrap());
    assert_eq!((log.imports.size, log.imports.batches().len()), (0, 0));
}

#[test]
fn clearing_the_last_hour_forgets_a_pick_made_in_it() {
    let (p, user) = (pack("clear-recent"), scratch("clear-recent-files").join("user"));
    let mut t = Typist::open(&p, Some(&user), ZONE, NOW).unwrap();
    let was = 4;
    let word = typed(&mut t, "ni").candidates[was].clone();
    let at = |t: &mut Typist| {
        t.reset().unwrap();
        let r = typed(t, "ni").candidates.iter().position(|c| *c == word);
        t.reset().unwrap();
        r
    };
    t.reset().unwrap();
    typed(&mut t, "ni");
    t.pick(was as i32, &word, true).unwrap();
    assert!(at(&mut t).is_some_and(|i| i < was), "learned");
    assert_eq!(t.clear_recent("Hour").unwrap().unwrap().said, "已清掉");
    assert_eq!(at(&mut t), Some(was), "forgotten");
    assert!(t.clear_recent("Week").is_err());

    // no clear goes back past a restore, whose record is one piece
    let bytes = t.backup(RsBackupOp::Copy).unwrap().bytes.unwrap();
    t.backup(RsBackupOp::Restore { bytes }).unwrap();
    let since = t.time().now.div_euclid(60_000) as i32;
    let cleared = t.clear_recent("Hour").unwrap().unwrap();
    assert!((since - 1..=since + 1).contains(&cleared.from_minute));
    assert!(cleared.said.ends_with("以后学到的，再早的清不掉"), "{cleared:?}");
}

#[test]
fn a_clear_that_does_not_reach_as_far_as_asked_says_from_when() {
    // 00:20 in Shanghai
    let now = Time {
        now: 1_792_427_400_000 - 1_792_427_400_000 % 86_400_000 + (16 * 60 + 20) * 60_000,
        uptime: 0,
        offset: ZONE,
    };
    let minute = (now.now / 60_000) as i32;
    let said = |ago: i32, span| crate::typist::RecentCleared::from(minute - ago, span, now).said;
    assert_eq!([said(10, RsSpan::TenMinutes), said(60, RsSpan::Hour), said(20, RsSpan::Today)], ["已清掉"; 3]);
    assert_eq!(said(9, RsSpan::TenMinutes), "已清掉 00:11 以后学到的，再早的清不掉");
    assert_eq!(said(25, RsSpan::Hour), "已清掉 23:55 以后学到的，再早的清不掉");
    assert_eq!(said(19, RsSpan::Today), "已清掉 00:01 以后学到的，再早的清不掉");
}
