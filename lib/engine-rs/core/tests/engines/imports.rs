// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Another input method's list imported: after the first and before the dictionary's words as long, never in a
//! sentence, undone by batch.

use crate::fixture::{Dir, Files, With, World, done, record, run, shown};
use std::collections::HashSet;
use std::fs;
use std::path::Path;
use youmo_engine::learn::control::learning_op::{CandidateAct, MenuItem, WordKind};
use youmo_engine::learn::control::{BackupOp, LearningOp, LearningResult, Span};
use youmo_engine::pinyin::Fuzzy;
use youmo_engine::runtime::UserWordKind;
use youmo_engine::runtime::im::{PINYIN, WUBI};
use youmo_engine::runtime::keyboard::{AGAIN, event};
use youmo_engine::runtime::settings::EngineSettings;
use youmo_engine::runtime::word_import::Imported;
use youmo_engine::text::{lossy, u16s};

fn files() -> Files {
    Files::with_words(&[
        ("王", -2.0, "wang"),
        ("汪", -3.0, "wang"),
        ("小明", -2.5, "xiao ming"),
        ("小", -2.5, "xiao"),
        ("明", -3.0, "ming"),
        ("吃饭", -3.0, "chi fan"),
        ("资", -1.5, "zi"),
        ("支", -3.0, "zhi"),
    ])
}

const LIST: [&str; 5] = [
    "# a list of another input method's",
    "汪晓明 wang'xiao'ming 5",
    "'wang'xiao'ming 王晓鸣 9",
    "小明 xiao'ming 3",
    "!明 ming",
];

impl World<'_, '_> {
    fn import(&mut self, lines: &[&str]) -> Imported {
        let lines: Vec<String> = lines.iter().map(|l| l.to_string()).collect();
        self.engines.import_words(&lines, "a.txt")
    }

    /// Every candidate of [keys], typed after a reset.
    fn every(&mut self, keys: &str) -> Vec<String> {
        self.reset(PINYIN);
        self.keys(PINYIN, keys);
        let out = self.all(PINYIN);
        self.reset(PINYIN);
        out
    }

    fn imported(&mut self) -> Vec<String> {
        self.engines.imported_words(None).iter().map(|w| lossy(&w.text)).collect()
    }
}

fn at(shown: &[String], text: &str) -> usize {
    shown.iter().position(|t| t == text).unwrap_or_else(|| panic!("{text} in {shown:?}"))
}

#[test]
fn imported_words_go_before_the_dictionarys_but_the_first_by_their_count_and_never_in_a_sentence() {
    run(&files(), With::default(), |w| {
        // offered from the next key: a session made before the import is made again
        w.every("wangxiaoming");
        assert_eq!(w.import(&LIST), Imported { blocked: 1, imported: 2, ..Imported::default() });
        let all = w.every("wangxiaoming");
        assert_eq!(all[0], "王小明");
        assert!(at(&all, "王晓鸣") < at(&all, "汪晓明") && at(&all, "汪晓明") < at(&all, "汪小明"), "{all:?}");
        // a word the input starts with, never inside a sentence nor after another word
        let longer = w.every("wangxiaomingchifan");
        let with: HashSet<&str> = longer.iter().map(String::as_str).filter(|t| t.contains('晓')).collect();
        assert_eq!(with, HashSet::from(["汪晓明", "王晓鸣"]));
        let short = w.every("wxm");
        assert!(at(&short, "王小明") < at(&short, "汪晓明"), "{short:?}");
        // on none of the user's lists nor in their export
        assert_eq!(w.words(UserWordKind::Blocked), ["明"]);
        assert!(w.words(UserWordKind::Added).is_empty() && w.words(UserWordKind::Learned).is_empty());
        assert_eq!(w.engines.export_words(), ["!明 ming"]);
        assert_eq!(w.imported(), ["王晓鸣", "汪晓明"]);
    });
}

#[test]
fn imported_words_are_sorted_between_keys_where_pinyin_is_typed() {
    run(&files(), With::default(), |w| {
        let warmed = |w: &mut World, im: &str| {
            w.context(im, "");
            while w.engines.warm_up() {}
            let lexicon = w.engines.lexicon().borrow();
            lexicon.main.borrow().as_ref().is_some_and(|side| side.model.imports_sorted())
        };
        w.every("wang");
        w.import(&LIST);
        assert!(!warmed(w, WUBI), "no key of a table's asks for them");
        assert!(warmed(w, PINYIN));
        let all = w.every("wangxiaoming");
        assert!(at(&all, "王晓鸣") < at(&all, "汪晓明"), "{all:?}");
    });
}

#[test]
fn an_imported_word_goes_before_one_reached_only_by_a_fuzzy_reading() {
    let settings = EngineSettings { fuzzy: vec![Fuzzy::ZZh], ..shown() };
    run(&files(), With::settings(settings), |w| {
        assert_eq!(w.import(&["子 zi 5"]).imported, 1);
        let all = w.every("zi");
        assert!(at(&all, "资") < at(&all, "子") && at(&all, "子") < at(&all, "支"), "{all:?}");
    });
}

#[test]
fn an_imported_word_picked_twice_is_the_users_and_stays_when_the_batch_is_undone() {
    let dir = Dir::new();
    run(&files(), With::dir(&dir), |w| {
        w.import(&LIST);
        (0..2).for_each(|_| w.picked(PINYIN, "wangxiaoming", "汪晓明"));
        w.afresh(PINYIN);
        assert_eq!(w.every("wangxiaoming")[0], "汪晓明");
        assert!(w.words(UserWordKind::Learned).contains(&"汪晓明".to_string()));
        assert_eq!(w.imported(), ["王晓鸣"]);
        let batch = w.engines.import_batches().remove(0);
        assert_eq!((lossy(&batch.file), batch.count, batch.left), ("a.txt".into(), 2, 1));
        assert_eq!(w.engines.drop_import(batch.id), Some(1));
        let after = w.every("wangxiaoming");
        assert!(after[0] == "汪晓明" && !after.contains(&"王晓鸣".to_string()), "{after:?}");
        assert!(w.engines.import_batches().is_empty());
        assert!(w.engines.restore_import(batch.id));
        assert!(w.every("wangxiaoming").contains(&"王晓鸣".to_string()));
    });
    run(&files(), With::dir(&dir), |w| {
        assert_eq!(w.imported(), ["王晓鸣"]);
        assert!(w.every("wangxiaoming").contains(&"王晓鸣".to_string()));
    });
    // filed as typed
    assert!(record(&dir).word_uses[&u16s("汪晓明")].keys().map(|r| lossy(r)).eq(["wang xiao ming".to_string()]));
}

#[test]
fn a_dictionary_word_misread_or_a_line_of_letters_is_not_imported() {
    run(&files(), With::default(), |w| {
        let out = w.import(&["小明 xiao'meng 3", "hello", "汪晓明 wang'xiao'ming"]);
        assert_eq!((out.imported, out.unread), (1, 1));
        assert_eq!(w.imported(), ["汪晓明"]);
    });
}

#[test]
fn the_users_own_export_comes_back_added_not_imported() {
    run(&files(), With::default(), |w| {
        let out = w.import(&["# youmo-words 1", "# header", "汪晓明 wang'xiao'ming"]);
        assert_eq!(out, Imported { added: 1, ..Imported::default() });
        assert_eq!(w.words(UserWordKind::Added), ["汪晓明"]);
        assert!(w.imported().is_empty());
        assert_eq!(w.import(&LIST).imported, 1);
        assert_eq!(w.imported(), ["王晓鸣"]);
    });
}

#[test]
fn the_words_imported_leave_out_those_added_by_hand_or_blocked() {
    run(&files(), With::default(), |w| {
        w.import(&LIST);
        assert!(w.engines.add_word("汪晓明", "wang xiao ming"));
        assert_eq!(w.imported(), ["王晓鸣"]);
        assert!(w.engines.block_word("王晓鸣", "wang xiao ming"));
        assert!(w.imported().is_empty());
        assert_eq!(w.engines.import_batches()[0].left, 0);
    });
}

#[test]
fn a_word_typed_once_is_imported_again_after_its_list_is_undone() {
    run(&files(), With::default(), |w| {
        w.import(&LIST);
        w.picked(PINYIN, "wangxiaoming", "汪晓明");
        let batch = w.engines.import_batches()[0].id;
        assert_eq!(w.engines.drop_import(batch), Some(2));
        assert_eq!(w.import(&LIST).imported, 2);
        assert!(w.every("wangxiaoming").contains(&"汪晓明".to_string()));
    });
}

#[test]
fn a_page_of_imported_words_at_a_code_goes_by_their_order() {
    let texts = [
        "汪晓明",
        "王晓鸣",
        "望小名",
        "忘晓铭",
        "网晓敏",
        "旺小鸣",
        "往晓明",
        "枉小铭",
        "罔晓名",
        "亡小敏",
        "惘晓鸣",
        "尪小明",
    ];
    let lines: Vec<String> = texts.iter().enumerate().map(|(i, t)| format!("{t} wang'xiao'ming {}", 100 - i)).collect();
    run(&files(), With::default(), |w| {
        assert_eq!(w.engines.import_words(&lines, "a.txt").imported, 12);
        assert_eq!(w.imported(), texts);
        let shown = w.every("wangxiaoming");
        let ours: Vec<&String> = shown.iter().filter(|t| texts.contains(&t.as_str())).collect();
        assert_eq!(ours.len(), 12, "{ours:?}");
        assert_eq!(ours[..10], texts[..10]);
    });
}

// a rewrite renumbers the imported words' places, and the model is made again with them
#[test]
fn a_rewritten_records_imports_are_still_dropped_and_imported_by_batch() {
    let elsewhere = Dir::new();
    let other = run(&files(), With::dir(&elsewhere), |w| w.backup(BackupOp::Copy).bytes.unwrap());
    for op in [LearningOp::ClearRecent(Span::Today), LearningOp::Backup(BackupOp::Restore(other))] {
        let dir = Dir::new();
        run(&files(), With::dir(&dir), |w| {
            w.import(&LIST);
            w.picked(PINYIN, "wangxiaoming", "汪晓明");
            let out = w.learning(PINYIN, &op);
            assert!(matches!(out, LearningResult::Cleared(_) | LearningResult::Backup(_)), "{out:?}");
            let left: Vec<(String, String)> =
                w.engines.imported_words(None).iter().map(|w| (lossy(&w.text), lossy(&w.pinyin))).collect();
            let reading = "wang xiao ming".to_string();
            assert_eq!(left, [("王晓鸣".to_string(), reading.clone()), ("汪晓明".to_string(), reading)]);
            let batch = w.engines.import_batches()[0].id;
            assert!(w.engines.drop_import(batch).is_some());
            let none = |shown: &[String]| !shown.iter().any(|t| t.contains('晓'));
            assert!(none(&w.every("wangxiaoming")));
            w.import(&["望小名 wang'xiao'ming 3"]);
            let again = w.every("wangxiaoming");
            assert!(again.contains(&"望小名".to_string()) && none(&again), "{again:?}");
        });
    }
}

#[test]
fn clearing_all_takes_the_imports_too() {
    let dir = Dir::new();
    run(&files(), With::dir(&dir), |w| {
        w.import(&LIST);
        w.engines.apply(None, &LearningOp::ClearLearned(true));
        assert!(w.engines.import_batches().is_empty());
        assert!(!w.every("wangxiaoming").iter().any(|t| t.contains('晓')));
    });
}

#[test]
fn an_undo_while_typing_keeps_the_input() {
    let dir = Dir::new();
    run(&files(), With::dir(&dir), |w| {
        w.import(&LIST);
        (0..2).for_each(|_| w.picked(PINYIN, "wangxiaoming", "汪晓明"));
        w.afresh(PINYIN);
        w.keys(PINYIN, "wangxiaoming");
        let token = done(w.press(PINYIN, CandidateAct::Delete, "汪晓明"));
        w.event(PINYIN, event::CHAR, AGAIN);
        assert!(!w.all(PINYIN).contains(&"汪晓明".to_string()));
        w.undo(PINYIN, token);
        let again = w.event(PINYIN, event::CHAR, AGAIN);
        assert_eq!(lossy(&again.preedit).replace(' ', ""), "wangxiaoming");
        let all = w.all(PINYIN);
        assert!(all.contains(&"汪晓明".to_string()) && all.contains(&"王晓鸣".to_string()), "{all:?}");
    });
}

#[test]
fn an_imported_word_is_deleted_as_the_users() {
    let dir = Dir::new();
    run(&files(), With::dir(&dir), |w| {
        w.import(&LIST);
        w.keys(PINYIN, "wangxiaoming");
        let m = w.menu(PINYIN, "汪晓明");
        assert_eq!(m.kind, WordKind::Imported);
        assert!(m.items.contains(&MenuItem::Delete));
        done(w.press(PINYIN, CandidateAct::Delete, "汪晓明"));
        assert_eq!(w.imported(), ["王晓鸣"]);
    });
}

// @Uat("WD-88")
#[test]
fn an_imported_word_blocked_stays_so_over_a_restart_till_unblocked() {
    let dir = Dir::new();
    let has = |w: &mut World, on: bool| assert_eq!(w.every("chifan").contains(&"痴饭".to_string()), on);
    run(&files(), With::dir(&dir), |w| {
        assert_eq!(w.import(&["痴饭 chi'fan 5"]).imported, 1);
        w.keys(PINYIN, "chifan");
        done(w.press(PINYIN, CandidateAct::Block, "痴饭"));
        has(w, false);
    });
    run(&files(), With::dir(&dir), |w| {
        has(w, false);
        let blocked = w.engines.user_words(UserWordKind::Blocked);
        w.engines.remove_words(&blocked);
        has(w, true);
        assert!(w.engines.block_word("痴饭", "chi fan"));
        has(w, false);
    });
}

// @Uat("PY-117")
#[test]
fn a_mixed_sentence_blocked_stays_so_over_a_restart_till_unblocked() {
    let dir = Dir::new();
    let files = Files::with_words(&[
        ("我", -2.0, "wo"),
        ("的", -2.0, "de"),
        ("iPhone", -3.0, "I P H O N E"),
        ("我的", -2.0, "wo de"),
    ]);
    run(&files, With::dir(&dir), |w| {
        w.keys(PINYIN, "wodeiphone");
        done(w.press(PINYIN, CandidateAct::Block, "我的iPhone"));
        assert!(!w.every("wodeiphone").contains(&"我的iPhone".to_string()));
    });
    run(&files, With::dir(&dir), |w| {
        assert_eq!(w.words(UserWordKind::Blocked), ["我的iPhone"]);
        assert!(!w.every("wodeiphone").contains(&"我的iPhone".to_string()));
        let blocked = w.engines.user_words(UserWordKind::Blocked);
        w.engines.remove_words(&blocked);
        assert!(w.words(UserWordKind::Blocked).is_empty());
        assert!(w.every("wodeiphone").contains(&"我的iPhone".to_string()));
    });
}

// @Uat("WD-14n")
#[test]
fn a_share_in_percent_or_a_number_with_an_exponent_is_no_part_of_the_word() {
    let dir = Dir::new();
    run(&files(), With::dir(&dir), |w| {
        // tabs as Rime writes them; those with a frequency first
        let list =
            ["王晓明\twang xiao ming\t5%", "汪晓明 wang'xiao'ming 6.1e-05", "wang'xiao'ming 汪小鸣 12.5% 1.0E-6"];
        let done = w.import(&list);
        assert_eq!((done.imported, done.unread), (3, 0));
        assert_eq!(w.imported(), ["汪晓明", "汪小鸣", "王晓明"]);
        let shown = w.every("wangxiaoming");
        assert!(
            at(&shown, "汪晓明") < at(&shown, "汪小鸣") && at(&shown, "汪小鸣") < at(&shown, "王晓明"),
            "{shown:?}"
        );
        // as Python writes a large one
        let done = w.import(&["旺小命 wang'xiao'ming 1e+05"]);
        assert_eq!((done.imported, done.unread), (1, 0));
        assert!(w.imported().contains(&"旺小命".into()));
        // the words of a Rime file, its header's lines apart
        let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../uat/fixtures/rime-percent.dict.yaml");
        let file = fs::read_to_string(file).unwrap();
        let lines: Vec<&str> = file.lines().collect();
        assert_eq!((w.import(&lines).imported, w.imported().len()), (3, 7));
        // a first field is the word, whatever it looks like
        let done = w.import(&["5% wu"]);
        assert_eq!((done.imported, done.unread), (0, 1));
    });
}

#[test]
fn an_import_is_not_first_where_the_first_is_put_back_or_blocked() {
    let files = Files::with_words(&[("吃饭", -2.0, "chi fan"), ("迟饭", -3.0, "chi fan"), ("持饭", -4.0, "chi fan")]);
    for (act, then) in [
        (CandidateAct::Demote, ["迟饭", "痴饭", "持饭", "吃饭"].as_slice()),
        (CandidateAct::Block, ["迟饭", "痴饭", "持饭"].as_slice()),
    ] {
        run(&files, With::default(), |w| {
            assert_eq!(w.import(&["痴饭 chi'fan 5"]).imported, 1);
            assert_eq!(w.every("chifan")[..4], ["吃饭", "痴饭", "迟饭", "持饭"]);
            w.keys(PINYIN, "chifan");
            done(w.press(PINYIN, act, "吃饭"));
            assert_eq!(w.every("chifan")[..then.len()], *then, "{act:?}");
        });
    }
}

const ROUNDS: u64 = 40;

struct Random(u64);

impl Random {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as usize % n
    }
}

// @Uat("WD-137")
#[test]
fn a_word_added_imported_blocked_and_taken_off_in_any_order_is_offered_as_the_lists_say() {
    // one no dictionary has, one that is a sentence, the dictionary's own
    const WORDS: [(&str, &str); 3] =
        [("汪晓明", "wang xiao ming"), ("汪小明", "wang xiao ming"), ("小明", "xiao ming")];
    for seed in 1..=ROUNDS {
        let mut random = Random(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let dir = Dir::new();
        let mut done: Vec<String> = Vec::new();
        let check = |w: &mut World<'_, '_>, done: &[String]| {
            let blocked = w.words(UserWordKind::Blocked);
            let mut listed = w.words(UserWordKind::Added);
            listed.extend(w.imported());
            for (text, reading) in WORDS {
                let offered = w.every(&reading.replace(' ', "")).iter().any(|t| t == text);
                let held = blocked.iter().any(|t| t == text);
                assert!(!(held && offered), "{seed}: blocked {text} offered after {done:?}");
                let wanted = listed.iter().any(|t| t == text) && !held;
                assert!(offered || !wanted, "{seed}: {text} not offered after {done:?}");
            }
        };
        run(&files(), With::dir(&dir), |w| {
            let (mut batches, mut tokens) = (Vec::new(), Vec::new());
            for _ in 0..30 {
                let (text, reading) = WORDS[random.below(WORDS.len())];
                let gone = |w: &mut World<'_, '_>, kind: UserWordKind| {
                    let words: Vec<_> =
                        w.engines.user_words(kind).into_iter().filter(|u| lossy(&u.text) == text).collect();
                    w.learning(PINYIN, &LearningOp::RemoveWords(words))
                };
                let act = |w: &mut World<'_, '_>, act: CandidateAct| {
                    w.reset(PINYIN);
                    w.keys(PINYIN, &reading.replace(' ', ""));
                    let shown = w.all(PINYIN).iter().any(|t| t == text);
                    shown.then(|| w.press(PINYIN, act, text))
                };
                let op = random.below(11);
                done.push(format!("{op} {text}"));
                let result = match op {
                    0 => {
                        w.engines.add_word(text, reading);
                        None
                    }
                    1 | 2 => {
                        w.import(&[&format!("{text} {}", reading.replace(' ', "'"))]);
                        batches = w.engines.import_batches().iter().map(|b| b.id).chain(batches).collect();
                        None
                    }
                    3 => {
                        w.engines.block_word(text, reading);
                        None
                    }
                    4 => act(w, CandidateAct::Block),
                    5 => Some(gone(w, UserWordKind::Added)),
                    6 => Some(gone(w, UserWordKind::Blocked)),
                    7 => act(w, CandidateAct::Delete),
                    8 if !batches.is_empty() => {
                        let id = batches[random.below(batches.len())];
                        if w.engines.drop_import(id).is_none() {
                            w.engines.restore_import(id);
                        }
                        None
                    }
                    9 => {
                        if act(w, CandidateAct::Menu).is_some() {
                            w.picked(PINYIN, &reading.replace(' ', ""), text);
                        }
                        None
                    }
                    _ => {
                        if let Some(token) = tokens.pop() {
                            w.learning(PINYIN, &LearningOp::Undo(token));
                        }
                        None
                    }
                };
                if let Some(LearningResult::Done(token)) = result {
                    tokens.push(token);
                }
                check(w, &done);
            }
        });
        // read anew
        run(&files(), With::dir(&dir), |w| check(w, &done));
    }
}
