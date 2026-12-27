//! The word pages' 删除, 撤销 and 编辑, over opens of one directory as the app and the keyboard take turns at it.

use super::*;
use crate::typist::{Removed, TakenBack, WordRow};
use std::fs;
use youmo_engine::learn::LearnRecord;

// made as [make_a_word] does, twice, of the characters of [text]
fn learn(t: &mut Typist, text: &str) {
    for _ in 0..2 {
        type_apart(t, text);
    }
}

fn type_apart(t: &mut Typist, text: &str) {
    t.show_whole_list().unwrap();
    let mut shown = typed(t, "women");
    for c in text.chars().map(String::from) {
        let at = shown.candidates.iter().position(|x| *x == c).unwrap_or_else(|| panic!("{c}: {:?}", shown.candidates))
            as i32;
        shown = t.pick_nth(at, true).unwrap();
    }
    assert_eq!(shown.commit, text);
}

fn learned(t: &Typist) -> Vec<WordRow> {
    t.user_words(WordKind::Learned).unwrap()
}

// everything the record in [dir] comes to, with what this build does not list
fn state(dir: &Path) -> Vec<LearnRecord> {
    youmo_engine::learn::log::replay(&fs::read(dir.join("learn.log")).unwrap()).snapshot(0)
}

fn on<T>(p: &Path, dir: &Path, f: impl FnOnce(&mut Typist) -> T) -> T {
    let mut t = Typist::open(p, Some(dir), ZONE, NOW).unwrap();
    let out = f(&mut t);
    assert!(t.close(5000).unwrap());
    out
}

// @Uat("WD-126")
#[test]
fn a_removal_is_undone_whole_by_a_later_engine_and_what_was_learned_since_stays() {
    let minute = || std::time::UNIX_EPOCH.elapsed().unwrap().as_secs() / 60;
    // what is learned keeps its minute: the two logs are alike only if one minute saw both
    while {
        let began = minute();
        undone_by_a_later_engine(&|| minute() == began)
    } {}
}

/// Whether it is to be done again, as [comparable] said no.
fn undone_by_a_later_engine(comparable: &dyn Fn() -> bool) -> bool {
    let p = pack("undone-later");
    let dir = scratch("undone-later-user");
    let (kept, removed) = (dir.join("kept"), dir.join("removed"));
    on(&p, &kept, |t| {
        learn(t, "京乩");
        t.put_word("亭乩", "wo men", false).unwrap();
    });
    fs::create_dir_all(&removed).unwrap();
    for f in fs::read_dir(&kept).unwrap().map(Result::unwrap).filter(|f| f.path().is_file()) {
        fs::copy(f.path(), removed.join(f.file_name())).unwrap();
    }
    let before = on(&p, &removed, |t| learned(t));
    assert_eq!(before[0].text, "京乩");
    let gone = on(&p, &removed, |t| t.remove_words(WordKind::Learned, &before).unwrap());
    // the keyboard's turn
    on(&p, &removed, |t| {
        assert!(learned(t).is_empty(), "deleted");
        learn(t, "七乩");
        assert_eq!(learned(t).len(), 1, "not learned back");
    });
    on(&p, &kept, |t| learn(t, "七乩"));
    assert_ne!(state(&removed), state(&kept));
    on(&p, &removed, |t| assert_eq!(t.undo_removal(gone.undo.as_ref().unwrap()).unwrap(), TakenBack::Done));
    if !comparable() {
        return true;
    }
    assert_eq!(state(&removed), state(&kept), "as if never removed");
    let rows = |dir: &Path| on(&p, dir, |t| learned(t));
    assert_eq!(rows(&removed), rows(&kept));
    on(&p, &removed, |t| {
        assert_eq!(t.undo_removal(gone.undo.as_ref().unwrap()).unwrap(), TakenBack::Gone, "once");
    });
    false
}

// @Uat("WD-126")
#[test]
fn a_word_typed_again_since_its_removal_comes_back_as_it_was() {
    let p = pack("undone-typed");
    let dir = scratch("undone-typed-user");
    let before = on(&p, &dir, |t| {
        learn(t, "京乩");
        learned(t).remove(0)
    });
    let gone = on(&p, &dir, |t| t.remove_words(WordKind::Learned, std::slice::from_ref(&before)).unwrap());
    on(&p, &dir, |t| {
        type_apart(t, "京乩");
        assert!(learned(t).is_empty(), "typed once is not learned back");
    });
    let after = on(&p, &dir, |t| {
        assert_eq!(t.undo_removal(&gone.undo.unwrap()).unwrap(), TakenBack::Done);
        learned(t).remove(0)
    });
    assert_eq!(after, before);
}

// @Uat("WD-126")
#[test]
fn words_removed_go_back_to_their_places_and_blocks() {
    let p = pack("undone-lists");
    let dir = scratch("undone-lists-user");
    let words = ["京乩", "亭乩", "京们"];
    on(&p, &dir, |t| {
        for w in words {
            t.put_word(w, "wo men", false).unwrap();
        }
        t.put_word("你", "ni", true).unwrap();
        t.put_word("泥", "ni", true).unwrap();
    });
    let list = |kind| on(&p, &dir, |t| t.user_words(kind).unwrap());
    for (kind, some) in [(WordKind::Added, 0..2), (WordKind::Blocked, 0..1), (WordKind::Added, 0..3)] {
        let before = list(kind);
        let gone = on(&p, &dir, |t| t.remove_words(kind, &before[some.clone()]).unwrap());
        assert_eq!(gone.count, some.len());
        let texts = |rows: &[WordRow]| rows.iter().map(|w| w.text.clone()).collect::<Vec<_>>();
        assert_eq!(texts(&list(kind)), texts(&before[some.end..]));
        on(&p, &dir, |t| assert_eq!(t.undo_removal(&gone.undo.unwrap()).unwrap(), TakenBack::Done));
        // a blocked one goes after the others, as Android's does
        let sorted = |mut rows: Vec<WordRow>| {
            rows.sort_by_key(|w| (kind == WordKind::Blocked).then(|| w.text.clone()));
            rows
        };
        assert_eq!(sorted(list(kind)), sorted(before));
    }
    on(&p, &dir, |t| assert!(typed(t, "women").candidates.contains(&"亭乩".to_string())));
}

#[test]
fn a_removal_cleared_since_or_unread_is_not_undone() {
    let p = pack("undone-cleared");
    let dir = scratch("undone-cleared-user");
    on(&p, &dir, |t| {
        learn(t, "京乩");
        let gone = t.remove_words(WordKind::Learned, &learned(t)).unwrap().undo.unwrap();
        for unread in ["", "zz", "00", &gone[..gone.len() - 4], &format!("{gone}\nof a later build")] {
            assert_eq!(t.undo_removal(unread).unwrap(), TakenBack::Gone, "{unread}");
        }
        assert!(t.clear_learned(true).unwrap());
        assert_eq!(t.undo_removal(&gone).unwrap(), TakenBack::Gone);
        assert!(learned(t).is_empty());
        let none = t.remove_words(WordKind::Learned, &[]).unwrap();
        assert_eq!(none, Removed { count: 0, undo: None });
    });
}

// @Uat("WD-127")
#[test]
fn a_word_is_edited_to_another_reading_or_text_and_left_where_it_does_not_read() {
    let p = pack("edited");
    let mut t = Typist::open(&p, None, ZONE, NOW).unwrap();
    learn(&mut t, "京乩");
    let row = learned(&t).remove(0);
    for (text, pinyin, said) in [("京乩", "wo", WordPut::Invalid), ("abc", "", WordPut::Unknown)] {
        assert_eq!(t.edit_word(WordKind::Learned, &row, text, pinyin).unwrap(), said);
    }
    // the same said again changes nothing
    let same = t.edit_word(WordKind::Learned, &row, " 京乩 ", "wo'men").unwrap();
    assert_eq!((same, learned(&t)), (WordPut::Put("wo'men".into()), vec![row.clone()]));
    // the same text under other readings, which the old one's deletion must not take
    t.put_word("京乩", "ni wo", false).unwrap();
    assert_eq!(t.edit_word(WordKind::Learned, &row, "京乩", "ni men").unwrap(), WordPut::Put("ni men".into()));
    assert!(learned(&t).is_empty());
    let both = ["ni wo", "ni men"].map(|p| ("京乩".to_string(), p.to_string()));
    assert_eq!(texts_of(&t, WordKind::Added), both);
    for typing in ["niwo", "nimen"] {
        assert!(typed(&mut t, typing).candidates.contains(&"京乩".to_string()), "{typing}");
        t.reset().unwrap();
    }
    t.remove_words(WordKind::Added, &t.user_words(WordKind::Added).unwrap()[..1]).unwrap();
    let row = t.user_words(WordKind::Added).unwrap().remove(0);
    assert_eq!(t.edit_word(WordKind::Added, &row, "亭乩", "").unwrap(), WordPut::Put("wo men".into()));
    assert_eq!(texts_of(&t, WordKind::Added), [("亭乩".to_string(), "wo men".to_string())]);
}

// @Uat("WD-127")
#[test]
fn an_edit_into_a_word_there_already_leaves_one_and_into_a_blocked_one_lets_it_through() {
    let p = pack("edited-into");
    let mut t = Typist::open(&p, None, ZONE, NOW).unwrap();
    for w in ["亭乩", "七乩"] {
        t.put_word(w, "wo men", false).unwrap();
    }
    learn(&mut t, "京乩");
    let row = learned(&t).remove(0);
    assert_eq!(t.edit_word(WordKind::Learned, &row, "亭乩", "wo men").unwrap(), WordPut::Put("wo men".into()));
    assert_eq!((learned(&t).len(), texts(&t, WordKind::Added)), (0, vec!["亭乩".to_string(), "七乩".to_string()]));
    t.put_word("京们", "wo men", true).unwrap();
    let row = t.user_words(WordKind::Added).unwrap().remove(0);
    assert_eq!(t.edit_word(WordKind::Added, &row, "京们", "wo men").unwrap(), WordPut::Put("wo men".into()));
    assert_eq!(texts(&t, WordKind::Added), ["七乩", "京们"]);
    assert!(texts(&t, WordKind::Blocked).is_empty());
}

#[test]
#[ignore = "a measurement: cargo test --release -p youmo-typist twenty_thousand -- --ignored --nocapture"]
fn twenty_thousand_words_are_removed_and_put_back() {
    let p = pack("many-removed");
    let dir = scratch("many-removed-user");
    let words = |t: &Typist| t.user_words(WordKind::Added).unwrap();
    let syllables = ["wo", "men", "ni"];
    let word = |i: usize| {
        let cp = |n: usize| char::from_u32(0x4e00 + n as u32).unwrap();
        format!("{}{}\t{} {}\n", cp(i / 200), cp(300 + i % 200), syllables[i % 3], syllables[i % 2])
    };
    let mut t = Typist::open(&p, Some(&dir), ZONE, NOW).unwrap();
    let list: String = (0..20_000).map(word).collect();
    for line in list.lines() {
        let (text, pinyin) = line.split_once('\t').unwrap();
        assert!(matches!(t.put_word(text, pinyin, false).unwrap(), WordPut::Put(_)));
    }
    let at = Instant::now();
    let rows = words(&t);
    println!("{} listed in {:?}", rows.len(), at.elapsed());
    let at = Instant::now();
    let gone = t.remove_words(WordKind::Added, &rows).unwrap();
    println!("{} removed in {:?}, undo {} bytes", gone.count, at.elapsed(), gone.undo.as_ref().unwrap().len());
    let at = Instant::now();
    assert_eq!(t.undo_removal(&gone.undo.unwrap()).unwrap(), TakenBack::Done);
    println!("put back in {:?}", at.elapsed());
    assert_eq!(words(&t).len(), rows.len());
    assert!(t.close(60_000).unwrap());
}

// @Uat("WD-126")
#[test]
fn a_deletion_undone_is_not_written_again_from_beside_the_record() {
    let p = pack("undone-kept");
    let dir = scratch("undone-kept-user");
    on(&p, &dir, |t| {
        learn(t, "京乩");
        t.put_word("亭乩", "wo men", false).unwrap();
    });
    for kind in [WordKind::Added, WordKind::Learned] {
        let before = state(&dir);
        let gone = on(&p, &dir, |t| {
            let rows = t.user_words(kind).unwrap();
            t.remove_words(kind, &rows).unwrap()
        });
        // opened since, as by the keyboard: the deletion is kept beside the record too
        on(&p, &dir, |t| assert!(t.user_words(kind).unwrap().is_empty()));
        assert_ne!(state(&dir), before, "{kind:?}");
        assert!(fs::read_to_string(dir.join("learn.log.kept")).unwrap().lines().count() > 1, "{kind:?}");
        on(&p, &dir, |t| assert_eq!(t.undo_removal(gone.undo.as_ref().unwrap()).unwrap(), TakenBack::Done));
        for _ in 0..2 {
            on(&p, &dir, |t| assert_eq!(t.user_words(kind).unwrap().len(), 1));
        }
        assert_eq!(state(&dir), before, "{kind:?}");
    }
}

fn folded(dir: &Path) {
    let log = fs::read(dir.join("learn.log")).unwrap();
    let mut out = Vec::new();
    assert!(youmo_engine::learn::log::fold(&log, i32::MAX, &mut out).unwrap());
    fs::write(dir.join("learn.log"), &out).unwrap();
}

fn texts(t: &Typist, kind: WordKind) -> Vec<String> {
    t.user_words(kind).unwrap().into_iter().map(|w| w.text).collect()
}

// @Uat("WD-126")
#[test]
fn a_removal_the_record_has_folded_in_is_undone_all_the_same() {
    let p = pack("undone-folded");
    let dir = scratch("undone-folded-user");
    on(&p, &dir, |t| {
        learn(t, "京乩");
        t.put_word("亭乩", "wo men", false).unwrap();
        t.put_word("七乩", "wo men", false).unwrap();
        type_apart(t, "亭乩");
        type_apart(t, "京乩");
    });
    for kind in [WordKind::Added, WordKind::Learned] {
        let was = state(&dir);
        let before = on(&p, &dir, |t| t.user_words(kind).unwrap());
        assert!(!before.is_empty());
        let gone = on(&p, &dir, |t| t.remove_words(kind, &before).unwrap().undo.unwrap());
        folded(&dir);
        assert!(on(&p, &dir, |t| t.user_words(kind).unwrap()).is_empty());
        assert_eq!(on(&p, &dir, |t| t.undo_removal(&gone).unwrap()), TakenBack::Done);
        on(&p, &dir, |t| assert_eq!(t.user_words(kind).unwrap(), before, "as they were, uses and day"));
        assert_eq!(state(&dir), was, "with their places under each code, the words around them and their runs");
    }
    on(&p, &dir, |t| {
        let gone = t.remove_words(WordKind::Learned, &learned(t)).unwrap().undo.unwrap();
        learn(t, "京乩");
        assert!(t.user_words(WordKind::Learned).unwrap().is_empty(), "deleted: not learned back");
        assert!(t.close(5000).unwrap());
        folded(&dir);
        *t = Typist::open(&p, Some(&dir), ZONE, NOW).unwrap();
        assert!(t.clear_learned(true).unwrap());
        assert_eq!(t.undo_removal(&gone).unwrap(), TakenBack::Gone, "cleared since");
    });
}

// @Uat("WD-126")
#[test]
fn what_was_learned_since_a_fold_stays_as_a_removal_is_undone() {
    let p = pack("undone-folded-since");
    let [kept, removed] = ["kept", "removed"].map(|d| scratch(&format!("undone-folded-since-{d}-user")));
    for dir in [&kept, &removed] {
        on(&p, dir, |t| learn(t, "京乩"));
    }
    let gone = on(&p, &removed, |t| t.remove_words(WordKind::Learned, &learned(t)).unwrap().undo.unwrap());
    folded(&removed);
    for dir in [&kept, &removed] {
        on(&p, dir, |t| learn(t, "七乩"));
    }
    assert_eq!(on(&p, &removed, |t| t.undo_removal(&gone).unwrap()), TakenBack::Done);
    let rows = |dir: &Path| on(&p, dir, |t| learned(t));
    assert_eq!(rows(&removed), rows(&kept));
    // but for the id of each
    let learnt = |dir| state(dir).into_iter().filter(|r| !matches!(r, LearnRecord::Unknown { .. })).collect::<Vec<_>>();
    assert_eq!(learnt(&removed), learnt(&kept));
}

// @Uat("WD-126")
#[test]
fn an_undo_the_disk_refuses_the_lists_of_is_done_when_asked_again() {
    let p = pack("undone-full");
    for list in ["words.added", "words.blocked"] {
        let dir = scratch(&format!("undone-full-{list}-user"));
        let kind = if list == "words.blocked" { WordKind::Blocked } else { WordKind::Added };
        let was = on(&p, &dir, |t| {
            for w in ["亭乩", "七乩"] {
                t.put_word(w, "wo men", kind == WordKind::Blocked).unwrap();
            }
            t.user_words(kind).unwrap()
        });
        let gone = on(&p, &dir, |t| t.remove_words(kind, &was[..1]).unwrap().undo.unwrap());
        let full = dir.join(format!("{list}.new"));
        fs::create_dir_all(full.join("x")).unwrap();
        let undone = |t: &mut Typist| t.undo_removal(&gone).unwrap();
        on(&p, &dir, |t| {
            for _ in 0..2 {
                assert_eq!(undone(t), TakenBack::Failed, "{list}");
                assert_eq!(texts(t, kind), [was[1].text.as_str()], "{list}: not back in memory alone");
            }
        });
        fs::remove_dir_all(&full).unwrap();
        assert_eq!(on(&p, &dir, undone), TakenBack::Done, "{list}");
        let sorted = |t: &mut Typist| {
            let mut all = texts(t, kind);
            all.sort();
            all
        };
        assert_eq!(on(&p, &dir, sorted), ["七乩", "亭乩"], "{list}");
    }
}

// @Uat("WD-126")
#[test]
fn a_word_with_a_tab_or_a_lines_end_in_it_is_put_back_with_the_rest() {
    let p = pack("undone-tab");
    let t = Typist::open(&p, None, ZONE, NOW).unwrap();
    // a tab reads as a character of its own
    for (text, pinyin) in [("京\t乩", "wo men ni"), ("亭\n乩", "wo men ni"), ("七\\t乩", "wo men ni ni")] {
        assert!(matches!(t.put_word(text, pinyin, false).unwrap(), WordPut::Put(_)), "{text:?}");
    }
    assert!(matches!(t.put_word("\t亭\t乩", "wo men ni", true).unwrap(), WordPut::Put(_)));
    for kind in [WordKind::Added, WordKind::Blocked] {
        let before = t.user_words(kind).unwrap();
        assert!(!before.is_empty());
        let gone = t.remove_words(kind, &before).unwrap().undo.unwrap();
        assert!(t.user_words(kind).unwrap().is_empty());
        assert_eq!(t.undo_removal(&gone).unwrap(), TakenBack::Done);
        assert_eq!(t.user_words(kind).unwrap(), before);
    }
}

// @Uat("WD-127")
#[test]
fn an_edit_the_disk_refuses_leaves_the_word_as_it_was() {
    for (name, kind) in [("learned", WordKind::Learned), ("added", WordKind::Added)] {
        for full in [&["words.added.new"][..], &["words.added.new", "learn.log.compacting", "learn.log.kept.new"]] {
            for (text, pinyin) in [("亭乩", "wo men"), ("京乩", "ni men")] {
                let p = pack("edit-full");
                let dir = scratch(&format!("edit-full-{name}-{}-user", full.len()));
                let was = on(&p, &dir, |t| {
                    if kind == WordKind::Learned {
                        learn(t, "京乩")
                    } else {
                        drop(t.put_word("京乩", "wo men", false))
                    }
                    t.user_words(kind).unwrap()
                });
                // no room for a new file, room for a record's 20 bytes
                full.iter().for_each(|f| fs::create_dir_all(dir.join(f).join("x")).unwrap());
                let mut t = Typist::open(&p, Some(&dir), ZONE, NOW).unwrap();
                let refused = t.refused();
                t.edit_word(kind, &was[0], text, pinyin).unwrap();
                assert!(t.refused() > refused, "said");
                assert_eq!(t.user_words(kind).unwrap(), was, "{name} {full:?} {text}");
                let _ = t.close(5000);
                full.iter().for_each(|f| fs::remove_dir_all(dir.join(f)).unwrap());
                on(&p, &dir, |t| {
                    assert_eq!(t.user_words(kind).unwrap(), was, "{name} {full:?} {text}");
                    let all = [texts(t, WordKind::Added), texts(t, WordKind::Learned)].concat();
                    assert_eq!(all, ["京乩"], "no word more");
                });
            }
        }
    }
}

// @Uat("WD-127")
#[test]
fn a_word_edited_is_never_off_both_lists_whenever_it_is_killed() {
    for (text, pinyin) in [("亭乩", "wo men"), ("京乩", "ni men")] {
        let p = pack("edit-killed");
        let dir = scratch("edit-killed-user");
        on(&p, &dir, |t| learn(t, "京乩"));
        let log = fs::read(dir.join("learn.log")).unwrap();
        on(&p, &dir, |t| t.edit_word(WordKind::Learned, &learned(t)[0], text, pinyin).unwrap());
        on(&p, &dir, |t| {
            assert_eq!((texts(t, WordKind::Added), learned(t)), (vec![text.to_string()], vec![]));
            assert!(typed(t, &pinyin.replace(' ', "")).candidates.contains(&text.to_string()), "typed by its reading");
        });
        // killed before the record took the deletion: the list had the new word by then
        fs::write(dir.join("learn.log"), &log).unwrap();
        let _ = fs::remove_file(dir.join("learn.log.kept"));
        on(&p, &dir, |t| {
            assert_eq!(
                (texts(t, WordKind::Added), texts(t, WordKind::Learned)),
                (vec![text.into()], vec!["京乩".into()])
            );
        });
    }
}

// @Uat("WD-126")
#[test]
fn a_word_deleted_right_after_typing_on_a_slow_disk_is_put_back() {
    struct Slowed;
    impl Drop for Slowed {
        fn drop(&mut self) {
            youmo_engine_ffi::slow_engine_writes(0);
        }
    }
    let p = pack("undone-slow");
    let dir = scratch("undone-slow-user");
    let before = on(&p, &dir, |t| {
        let _slowed = Slowed;
        youmo_engine_ffi::slow_engine_writes(200);
        learn(t, "京乩");
        let before = learned(t);
        let gone = t.remove_words(WordKind::Learned, &before).unwrap();
        assert!(learned(t).is_empty());
        assert_eq!(t.undo_removal(&gone.undo.unwrap()).unwrap(), TakenBack::Done);
        assert_eq!(learned(t), before);
        before
    });
    assert_eq!(before.len(), 1);
    on(&p, &dir, |t| assert_eq!(learned(t), before));
}

#[test]
fn a_batch_taken_back_is_put_back_by_an_engine_opened_since_but_for_words_there_again() {
    let (p, dir) = (pack("batch-undo"), youmo_pack::testing::scratch("batch-undo-files"));
    let open = || Typist::open(&p, Some(&dir.join("user")), ZONE, NOW).unwrap();
    let import = |t: &Typist, text: &str, name: &str| {
        let list = dir.join("list");
        std::fs::write(&list, text).unwrap();
        t.import_prepared(&list, name, Some(text.lines().count())).unwrap()
    };
    let batches = |t: &Typist| {
        let rows = t.import_batches().unwrap();
        rows.into_iter().map(|b| (b.file, b.left)).collect::<Vec<_>>()
    };
    let mut t = open();
    import(&t, "你泥 ni'ni 5\n泥你 ni'ni 3\n", "表.txt");
    let all = batches(&t);
    let gone = t.remove_import(&t.import_batches().unwrap()[0]).unwrap();
    assert_eq!((gone.count, batches(&t)), (2, vec![]));
    let undo = gone.undo.unwrap();
    t.close(0).unwrap();
    let mut t = open();
    assert_eq!(t.undo_removal(&undo), Ok(TakenBack::Done));
    assert_eq!(batches(&t), all);
    assert_eq!(t.undo_removal(&undo), Ok(TakenBack::Gone), "there already");
    // taken back again, and another import there since, which has one of its words and may have its number
    let undo = t.remove_import(&t.import_batches().unwrap()[0]).unwrap().undo.unwrap();
    t.close(0).unwrap();
    let mut t = open();
    import(&t, "泥你 ni'ni 1\n", "别的.txt");
    assert_eq!(t.undo_removal(&undo), Ok(TakenBack::Done));
    let both = vec![("表.txt".to_string(), 1), ("别的.txt".to_string(), 1)];
    assert_eq!(batches(&t), both);
    t.close(0).unwrap();
    assert_eq!(batches(&open()), both);
}

#[test]
fn a_batch_all_of_another_goes_and_comes_back_and_leaves_its_words() {
    let (p, dir) = (pack("batch-shared"), youmo_pack::testing::scratch("batch-shared-files"));
    let open = || Typist::open(&p, Some(&dir.join("user")), ZONE, NOW).unwrap();
    let import = |t: &Typist, text: &str, name: &str| {
        let list = dir.join("list");
        std::fs::write(&list, text).unwrap();
        t.import_prepared(&list, name, Some(text.lines().count())).unwrap()
    };
    let batches = |t: &Typist| {
        let rows = t.import_batches().unwrap();
        rows.into_iter().map(|b| (b.file, b.left)).collect::<Vec<_>>()
    };
    let named = |name: &str, left: i32| (name.to_string(), left);
    let mut t = open();
    import(&t, "你泥 ni'ni 5\n", "小.txt");
    import(&t, "你泥 ni'ni 5\n泥你 ni'ni 3\n", "大.txt");
    assert_eq!(batches(&t), [named("大.txt", 1), named("小.txt", 1)]);
    let gone = t.remove_import(&t.import_batches().unwrap()[1]).unwrap();
    assert_eq!((gone.count, batches(&t)), (0, vec![named("大.txt", 2)]));
    let undo = gone.undo.unwrap();
    t.close(0).unwrap();
    // out of the file, and back from an engine opened since
    let mut t = open();
    assert_eq!(batches(&t), [named("大.txt", 2)]);
    assert_eq!(t.undo_removal(&undo), Ok(TakenBack::Done));
    let words: i32 = batches(&t).iter().map(|b| b.1).sum();
    assert_eq!((t.undo_removal(&undo), words), (Ok(TakenBack::Gone), 2));
    let all = t.import_batches().unwrap();
    assert_eq!(t.purge_imports(&all), Ok(2));
    t.close(0).unwrap();
    assert_eq!(batches(&open()), []);
}

#[test]
fn a_batch_is_not_put_back_past_the_most_words_imported() {
    let (p, dir) = (pack("batch-undo-full"), youmo_pack::testing::scratch("batch-undo-full-files"));
    let t = Typist::open(&p, Some(&dir.join("user")), ZONE, NOW).unwrap();
    let import = |text: &str, name: &str| {
        let list = dir.join("list");
        std::fs::write(&list, text).unwrap();
        t.import_prepared(&list, name, Some(text.lines().count())).unwrap()
    };
    let batches = || t.import_batches().unwrap().into_iter().map(|b| (b.file, b.left)).collect::<Vec<_>>();
    import("你泥 ni'ni 5\n泥你 ni'ni 3\n", "表.txt");
    let undo = t.remove_import(&t.import_batches().unwrap()[0]).unwrap().undo.unwrap();
    import("泥泥 ni'ni 1\n", "别的.txt");
    let alone = batches();
    assert_eq!(t.undo_removal_within(&undo, 2), Ok(TakenBack::Full));
    assert_eq!(batches(), alone, "nothing changed");
    assert_eq!(t.undo_removal_within(&undo, 3), Ok(TakenBack::Done));
    assert_eq!(batches().iter().map(|b| b.1).sum::<i32>(), 3);
    // a word the user's own by then is none of them
    let of = |file: &str| t.import_batches().unwrap().into_iter().find(|b| b.file == file).unwrap();
    let undo = t.remove_import(&of("表.txt")).unwrap().undo.unwrap();
    assert!(matches!(t.put_word("你泥", "ni ni", false), Ok(WordPut::Put(_))));
    assert_eq!(t.undo_removal_within(&undo, 2), Ok(TakenBack::Done));
    // nor is one that adds none refused, however many there are
    let undo = t.remove_import(&of("表.txt")).unwrap().undo.unwrap();
    assert!(matches!(t.put_word("泥你", "ni ni", false), Ok(WordPut::Put(_))));
    assert_eq!(t.undo_removal_within(&undo, 0), Ok(TakenBack::Done));
}
