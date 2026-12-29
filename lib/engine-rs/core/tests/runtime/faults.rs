// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! What the engines do when the disk refuses the learning record a write.

use crate::small::*;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering::SeqCst};
use youmo_engine::learn::control::backup_ops::{BackupOp, BackupResult};
use youmo_engine::learn::control::learning_control::Span;
use youmo_engine::learn::control::learning_op::{CandidateAct, LearningOp, LearningResult, NO_UNDO, OnCandidate};
use youmo_engine::platform::{StdFiles, UserFiles};
use youmo_engine::runtime::upkeep::Start;
use youmo_engine::runtime::{Engines, UserWordKind};
use youmo_engine::session::Offer;
use youmo_engine::text::{Text, u16s};
use youmo_engine::user::word_lists;

// 拟 picked under ni: a commit learned
fn pick(e: &mut Engines<'_>) {
    e.keys(PINYIN, "ni");
    assert_eq!(e.pick(PINYIN, "拟"), "拟");
}

fn undo_of(r: LearningResult) -> i64 {
    match r {
        LearningResult::Done(t) if t != NO_UNDO => t,
        r => panic!("{r:?}"),
    }
}

fn saving(e: &mut Engines<'_>) -> bool {
    match e.apply(Some(PINYIN), &LearningOp::Overview) {
        LearningResult::Overview(o) => o.saving,
        r => panic!("{r:?}"),
    }
}

// the ⋯ panel's answer: saving, rewrites, whole
fn disk_says(e: &mut Engines<'_>) -> (bool, bool, bool) {
    match e.apply(Some(PINYIN), &LearningOp::Saving) {
        LearningResult::Saving { saving, rewrites, whole, .. } => (saving, rewrites, whole),
        r => panic!("{r:?}"),
    }
}

#[test]
fn an_act_the_disk_refuses_is_told_once_and_done_in_memory() {
    let disk = Disk::new();
    let w = World::new().on(disk.files());
    w.run(|e| {
        pick(e);
        assert_eq!(e.afresh(PINYIN, "ni"), ["你", "拟"]);
        assert!(e.offered(PINYIN, 1, Offer::Forget));
        disk.refusing.next.store(true, SeqCst);
        undo_of(e.act(PINYIN, CandidateAct::Delete, 1, "拟"));
        assert_eq!(w.told().len(), 1);
        assert!(!e.offered(PINYIN, 1, Offer::Forget));
        disk.refusing.next.store(true, SeqCst);
        undo_of(e.act(PINYIN, CandidateAct::Pin, 1, "拟"));
        assert_eq!(w.told().len(), 2);
        assert_eq!(e.afresh(PINYIN, "ni"), ["拟", "你"]);
    });
}

#[test]
fn what_is_learned_but_not_kept_is_told_once_whatever_the_cause() {
    // [refused]: kept at first, the disk refusing a later write
    let told = |files: Option<Arc<dyn UserFiles>>, refuse: Option<&Disk>| {
        let mut w = World::new();
        w.files = files;
        let told = Arc::new(AtomicU32::new(0));
        let t = told.clone();
        let unkept: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
            t.fetch_add(1, SeqCst);
        });
        w.start = Start { unkept: Some(unkept), ..Start::default() }.into();
        w.run(|e| {
            let mut seen = Vec::new();
            if let Some(disk) = refuse {
                pick(e);
                assert_eq!(told.load(SeqCst), 0, "kept so far");
                disk.refusing.next.store(true, SeqCst);
            }
            for _ in 0..2 {
                pick(e);
                seen.push(told.load(SeqCst));
            }
            e.keys(PINYIN, "ni");
            e.act(PINYIN, CandidateAct::Delete, 1, "拟");
            seen.push(told.load(SeqCst));
            seen
        })
    };
    let (disk, unopened, kept) = (Disk::new(), Disk::new(), Disk::new());
    std::fs::create_dir_all(unopened.dir.join(youmo_engine::learn::log::FILE).join("x")).unwrap();
    let absent: Arc<dyn UserFiles> = Arc::new(StdFiles::new(kept.dir.join("engine")));
    assert_eq!(told(None, None), [1, 1, 1], "no user directory");
    assert_eq!(told(Some(absent), None), [1, 1, 1], "a user directory not there");
    assert_eq!(told(Some(unopened.files()), None), [1, 1, 1], "a record that does not open");
    assert_eq!(told(Some(disk.files()), Some(&disk)), [1, 1, 1], "a write refused");
    assert_eq!(told(Some(kept.files()), None), [0, 0, 0], "all of it kept");
}

#[test]
fn a_record_that_stopped_taking_writes_is_not_saving_till_it_opens_again() {
    let disk = Disk::new();
    let w = World::new().on(disk.files());
    w.run(|e| {
        pick(e);
        assert!(saving(e));
        disk.refusing.opens.store(true, SeqCst);
        disk.refusing.next.store(true, SeqCst);
        pick(e);
        assert_eq!(w.told().len(), 2);
        assert!(!saving(e));
        assert_eq!(disk_says(e), (false, true, false));
        disk.refusing.opens.store(false, SeqCst);
        pick(e);
        assert_eq!(disk_says(e), (true, true, true));
    });
}

#[test]
fn a_delete_the_disk_refused_is_taken_back_in_memory() {
    let disk = Disk::new();
    let w = World::new().on(disk.files());
    w.run(|e| {
        pick(e);
        assert_eq!(e.afresh(PINYIN, "ni"), ["你", "拟"]);
        disk.refusing.full.store(true, SeqCst);
        let undo = undo_of(e.act(PINYIN, CandidateAct::Delete, 1, "拟"));
        assert!(!e.offered(PINYIN, 1, Offer::Forget));
        let said = w.told().len();
        assert_eq!(e.apply(Some(PINYIN), &LearningOp::Undo(undo)), LearningResult::Done(NO_UNDO));
        assert_eq!(w.told().len(), said, "nothing rewritten, nothing more said of the disk");
        assert_eq!(e.afresh(PINYIN, "ni"), ["你", "拟"]);
        assert!(e.offered(PINYIN, 1, Offer::Forget));
        assert_eq!(e.apply(Some(PINYIN), &LearningOp::Undo(undo)), LearningResult::Unavailable);
    });
}

// 拟好 shown as 你好 is (as a conversion shows 国 as 國): deleted with it, yet the one pressed is refused
#[test]
fn a_refused_delete_takes_its_look_alike_back_whatever_else_is_unwritten() {
    for learned_since in [false, true] {
        let disk = Disk::new();
        let w = World::new().on(disk.files());
        w.run(|e| {
            assert!(e.add_word("你好", "ni hao") && e.add_word("拟好", "ni hao"));
            // the record in use, what its first use writes written: the forget is then all the disk refuses
            e.keys(PINYIN, "ni");
            e.reset(PINYIN);
            disk.refusing.full.store(true, SeqCst);
            if learned_since {
                pick(e);
            }
            let shown = e.afresh(PINYIN, "nihao");
            let at = shown.iter().position(|t| t == "你好").unwrap() as i32;
            assert!(shown.contains(&"拟好".to_string()), "{shown:?}");
            let mut acts: Vec<Text> = Vec::new();
            let delete = LearningOp::OnCandidate(OnCandidate::new(CandidateAct::Delete, at, u16s("你好")));
            let alike = |_: &mut Engines<'_>, t: &[u16]| u16s(&text(t).replace('拟', "你"));
            let done = e.learning_with(Some(PINYIN), &delete, &alike, &mut |e, event, i, t| {
                acts.push(t.to_vec());
                i != at && e.press_shown(PINYIN, event, i)
            });
            assert_eq!(done, LearningResult::Unavailable);
            assert!(acts.contains(&u16s("拟好")));
            let mut words = e.words(UserWordKind::Added);
            words.sort();
            assert_eq!(words, ["你好", "拟好"], "learned since: {learned_since}");
            if learned_since {
                assert_eq!(e.afresh(PINYIN, "ni"), ["你", "拟"]);
                assert!(e.offered(PINYIN, 1, Offer::Forget), "拟 still learned");
            }
        });
    }
}

#[test]
fn an_undo_whose_rewrite_fails_says_so_and_changes_nothing() {
    let disk = Disk::new();
    let w = World::new().on(disk.files());
    w.run(|e| {
        pick(e);
        e.keys(PINYIN, "ni");
        let undo = undo_of(e.act(PINYIN, CandidateAct::Delete, 1, "拟"));
        // a directory where the rewrite is written makes it fail
        let aside = format!("{}.compacting", youmo_engine::learn::log::FILE);
        std::fs::create_dir_all(disk.dir.join(aside).join("in the way")).unwrap();
        let (record, said) = (disk.record(), w.told().len());
        assert_eq!(e.apply(Some(PINYIN), &LearningOp::Undo(undo)), LearningResult::Failed);
        assert_eq!(w.told().len(), said + 1, "said once");
        assert!(!e.offered(PINYIN, 1, Offer::Forget), "still forgotten");
        assert_eq!(disk.record(), record);
        assert_eq!(disk_says(e), (true, true, true));
        assert_eq!(e.apply(Some(PINYIN), &LearningOp::Undo(undo)), LearningResult::Unavailable);
        assert_eq!(w.told().len(), said + 1);
    });
}

fn backup(e: &mut Engines<'_>, op: BackupOp) -> BackupResult {
    match e.apply(None, &LearningOp::Backup(op)) {
        LearningResult::Backup(b) => b,
        r => panic!("{r:?}"),
    }
}

#[test]
fn a_clear_the_record_cannot_take_fails_and_leaves_the_backups() {
    for clear in [LearningOp::ClearRecent(Span::TenMinutes), LearningOp::ClearLearned(false)] {
        let (disk, install) = (Disk::new(), Disk::new());
        let w = World::new().on(disk.files());
        // an install with an id: its backups are written as they come due, on the first typing day
        w.start.borrow_mut().install_file = Some(install.files().file("learn.install"));
        w.run(|e| {
            pick(e);
            let copy = backup(e, BackupOp::Copy).bytes.expect("a copy");
            assert!(backup(e, BackupOp::Restore(copy)).ok);
            let kept = backup(e, BackupOp::Kept);
            assert!(kept.can_revert, "a copy before the restore");
            let names = |b: &BackupResult| b.backups.iter().map(|b| b.name.clone()).collect::<Vec<_>>();
            let own: Vec<String> = kept.backups.iter().filter(|b| b.own).map(|b| b.name.clone()).collect();
            assert_eq!(own.len(), 1, "{kept:?}");
            disk.refusing.opens.store(true, SeqCst);
            disk.refusing.next.store(true, SeqCst);
            pick(e);
            let record = disk.record();
            assert_eq!(e.apply(Some(PINYIN), &clear), LearningResult::Failed, "{clear:?}");
            assert_eq!(disk.record(), record);
            let left = backup(e, BackupOp::Kept);
            assert!(left.can_revert && names(&left).contains(&own[0]), "{clear:?}: {left:?}");
        });
    }
}

#[test]
fn what_a_full_disk_refused_is_all_saved_once_there_is_room() {
    let disk = Disk::new();
    let w = World::new().on(disk.files());
    w.run(|e| {
        pick(e);
        assert!(saving(e));
        assert_eq!(disk_says(e), (true, true, true));
        disk.refusing.full.store(true, SeqCst);
        pick(e);
        assert_eq!(disk_says(e), (false, true, false));
        let mut told = w.told();
        told.dedup();
        assert_eq!(told, ["full"], "the file was cut back and opened again");
        pick(e);
        assert!(!saving(e));
        disk.refusing.full.store(false, SeqCst);
        pick(e);
        assert!(saving(e));
        assert_eq!(disk_says(e), (true, true, true));
    });
}

#[test]
fn a_clear_that_rewrites_the_record_has_it_saving_again() {
    for (written_first, clear, saves) in [
        (true, LearningOp::ClearLearned(false), true),
        (true, LearningOp::ClearRecent(Span::TenMinutes), true),
        // nothing of that time in the file: no rewrite, nothing told of the disk
        (false, LearningOp::ClearRecent(Span::TenMinutes), false),
    ] {
        let disk = Disk::new();
        World::new().on(disk.files()).run(|e| {
            // the record opened, whatever is learned
            assert!(saving(e));
            if written_first {
                pick(e);
            }
            disk.refusing.full.store(true, SeqCst);
            pick(e);
            assert!(!saving(e));
            disk.refusing.full.store(false, SeqCst);
            assert!(matches!(e.apply(Some(PINYIN), &clear), LearningResult::Cleared(_)), "{clear:?}");
            assert_eq!(saving(e), saves, "{clear:?}, written first: {written_first}");
        });
    }
}

// its words would be lost to a rewrite
#[test]
fn a_list_of_the_users_that_does_not_read_is_not_said_to_be_whole() {
    for (list, whole) in [(None, true), (Some(word_lists::ADDED), false), (Some(word_lists::BLOCKED), false)] {
        let disk = Disk::new();
        if let Some(list) = list {
            std::fs::create_dir_all(disk.dir.join(list).join("in the way")).unwrap();
        }
        World::new().on(disk.files()).run(|e| {
            pick(e);
            assert_eq!(disk_says(e), (true, whole, whole), "{list:?}");
        });
    }
}

#[test]
fn a_clear_of_everything_the_disk_keeps_the_mark_of_is_not_done_again_at_the_next_start() {
    let disk = Disk::new();
    let w = World::new().on(disk.files());
    let held = |e: &mut Engines<'_>| {
        let learned = e.afresh(PINYIN, "ni") == ["你", "拟"] && e.offered(PINYIN, 1, Offer::Forget);
        e.reset(PINYIN);
        (learned, e.words(UserWordKind::Added))
    };
    w.run(|e| {
        *disk.refusing.deletes.lock().unwrap() = Some("learn.clearing");
        assert!(matches!(e.apply(None, &LearningOp::ClearLearned(true)), LearningResult::Cleared(_)));
        assert!(disk.dir.join("learn.clearing").exists());
        pick(e);
        assert!(e.add_word("妮浩", "ni hao"));
    });
    assert_eq!(w.run(held), (true, vec!["妮浩".to_string()]));
    // a mark left with something in it is a clear half done
    std::fs::write(disk.dir.join("learn.clearing"), "all\n").unwrap();
    assert_eq!(w.run(held), (false, vec![]));
}

#[test]
fn a_clear_of_everything_fails_where_learning_waiting_to_be_restored_is_not_deleted() {
    let disk = Disk::new();
    World::new().on(disk.files()).run(|e| {
        pick(e);
        std::fs::create_dir_all(disk.dir.join("learn.restore/1")).unwrap();
        *disk.refusing.deletes.lock().unwrap() = Some("learn.restore");
        assert_eq!(e.apply(None, &LearningOp::ClearLearned(true)), LearningResult::Failed);
        *disk.refusing.deletes.lock().unwrap() = None;
        assert!(matches!(e.apply(None, &LearningOp::ClearLearned(true)), LearningResult::Cleared(_)));
        assert!(!disk.dir.join("learn.restore/1").exists());
    });
}

#[test]
fn a_clear_of_everything_whose_lists_stay_on_the_disk_is_not_done_till_they_go() {
    let disk = Disk::new();
    let w = World::new().on(disk.files());
    w.run(|e| {
        assert!(e.add_word("妮浩", "ni hao") && e.block_word("拟", "ni"));
        let refused = disk.dir.join("words.added.new");
        std::fs::create_dir_all(refused.join("x")).unwrap();
        assert_eq!(e.apply(None, &LearningOp::ClearLearned(true)), LearningResult::Failed);
        std::fs::remove_dir_all(refused).unwrap();
        assert!(matches!(e.apply(None, &LearningOp::ClearLearned(true)), LearningResult::Cleared(_)));
    });
    assert_eq!(w.run(|e| e.words(UserWordKind::Added)), Vec::<String>::new());
}

// @Uat("PR-76")
#[test]
fn a_clear_of_everything_takes_a_restored_backup_that_did_not_read_too() {
    let disk = Disk::new();
    let (stash, aside) = (disk.dir.join("learn.restore/1"), disk.dir.join("learn.restore.unreadable"));
    std::fs::create_dir_all(&stash).unwrap();
    std::fs::write(stash.join("learning.fxlb"), "of a later build").unwrap();
    std::fs::write(stash.join("words.added"), "妮浩 ni'hao\n").unwrap();
    World::new().on(disk.files()).run(|e| {
        pick(e);
        assert!(aside.join("words.added").exists());
        // what is learned alone, and a span of it, leave what a restore brought
        for op in [LearningOp::ClearRecent(Span::TenMinutes), LearningOp::ClearLearned(false)] {
            assert!(matches!(e.apply(None, &op), LearningResult::Cleared(_)));
            assert!(aside.exists(), "{op:?}");
        }
        std::fs::create_dir_all(disk.dir.join("learn.restore/2")).unwrap();
        *disk.refusing.deletes.lock().unwrap() = Some("learn.restore/2");
        assert_eq!(e.apply(None, &LearningOp::ClearLearned(true)), LearningResult::Failed);
        assert!(!aside.exists(), "though another did not go");
        std::fs::create_dir_all(&aside).unwrap();
        *disk.refusing.deletes.lock().unwrap() = Some("learn.restore.unreadable");
        assert_eq!(e.apply(None, &LearningOp::ClearLearned(true)), LearningResult::Failed);
        *disk.refusing.deletes.lock().unwrap() = None;
        assert!(matches!(e.apply(None, &LearningOp::ClearLearned(true)), LearningResult::Cleared(_)));
        assert!(!aside.exists());
    });
}
