// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The user's words as the user would notice them: what is typable, blocked, offered from the input's start alone,
//! and whose a word is.

use super::fixture::{entry, import, imports, words};
use super::long_completions::ImportKeys;
use super::long_words::Keys;
use super::model::{CHANGED_KEPT, PRIOR, UNSEEN};
use super::{Entry, UserModel};
use crate::data::NO_WORD;
use crate::lattice::{StartWords, UserWords};
use crate::learn::LearnRecord;
use crate::learn::record::Row;
use crate::text::u16s;

fn text(t: &[u16]) -> String {
    String::from_utf16_lossy(t)
}

fn texts(all: Vec<Vec<u16>>) -> Vec<String> {
    all.iter().map(|t| text(t)).collect()
}

/// Whether a sentence may use [word]: it is in the trie the decoder walks.
fn typable(m: &UserModel, word: &str, reading: &str) -> bool {
    let node = entry(word, reading).syllables.iter().fold(m.root(), |n, &s| if n < 0 { n } else { m.child(n, s) });
    node >= 0 && (0..m.word_count(node)).any(|i| text(&m.text_of(m.word(node, i))) == word)
}

/// The words [trie] offers at [reading].
fn at(trie: Option<&dyn StartWords>, reading: &str) -> Vec<i32> {
    let Some(trie) = trie else { return Vec::new() };
    let node =
        entry("的", reading).syllables.iter().fold(trie.root(), |n, &s| if n < 0 { n } else { trie.child(n, s) });
    if node < 0 { Vec::new() } else { (0..trie.word_count(node)).map(|i| trie.word(node, i)).collect() }
}

fn count(m: &mut UserModel, word: &Entry, n: f32) -> i32 {
    let id = m.id_as_typed(word);
    m.set_count(id, n, Some(word));
    id
}

// ---- words and their ids ----

#[test]
fn the_dictionarys_word_is_its_own_and_one_it_lacks_the_users() {
    let mut m = words().model();
    let base = words().data.vocabulary.size() as i32;
    assert!(m.id(&entry("你好", "ni hao")) < base);
    assert_eq!(m.size(), 0);
    let made = m.id(&entry("拟好", "ni hao"));
    // 好 read ni: the dictionary has it at hao alone
    let hao = m.id(&entry("好", "ni"));
    assert_eq!((made, hao, m.size()), (base, base + 1, 2));
    assert_eq!(m.id(&entry("拟好", "ni hao")), made);
    assert!(typable(&m, "拟好", "ni hao") && typable(&m, "好", "ni"));
    assert!(!typable(&m, "好", "ma") && !typable(&m, "拟好", "ni"));
}

#[test]
fn the_texts_whose_ids_changed_are_the_last_ones_till_more_than_are_kept() {
    let mut m = words().model();
    let before = m.ids_changed();
    m.id(&entry("拟好", "ni hao"));
    m.id(&entry("好吗", "hao ma"));
    let since = |m: &UserModel, at: i32| m.texts_changed_since(at).map(texts);
    assert_eq!(since(&m, before), Some(vec!["拟好".into(), "好吗".into()]));
    assert_eq!(since(&m, before + 1), Some(vec!["好吗".into()]));
    assert_eq!(since(&m, m.ids_changed()), Some(Vec::new()));
    for i in 0..CHANGED_KEPT {
        m.id(&entry(&format!("拟{i}"), ["ni", "ni hao", "ni hao ma"][i % 3]));
    }
    assert_eq!((since(&m, before), since(&m, before + 1)), (None, None));
    assert_eq!(since(&m, before + 2).map(|t| t.len()), Some(CHANGED_KEPT));
}

#[test]
fn the_own_texts_changed_are_told_and_each_own_text_found_at_its_place() {
    let mut m = words().model();
    let told = |m: &UserModel, at: i32| m.own_texts_changed_since(at).map(texts);
    let places = |m: &UserModel| {
        let own = m.own_texts();
        let at: Vec<Option<i32>> = own.iter().map(|t| m.own_text_at(t)).collect();
        assert!(at.iter().all(Option::is_some) && at.is_sorted(), "{at:?} {:?}", texts(own.clone()));
        texts(own)
    };
    let before = m.own_texts_changed();
    let (made, base) = (entry("拟好", "ni hao"), entry("你好", "ni hao"));
    m.id(&made);
    assert_eq!(told(&m, before), Some(Vec::new()), "an id is no own text");
    m.own(&made);
    m.own(&base);
    assert_eq!(places(&m), ["你好", "拟好"]);
    assert_eq!(told(&m, before), Some(vec!["拟好".into(), "你好".into()]));
    let at = m.own_texts_changed();
    m.block(&base);
    assert_eq!((places(&m), m.own_text_at(&u16s("你好"))), (vec!["拟好".into()], None));
    m.unblock(&base);
    m.disown(&made);
    assert_eq!((places(&m), m.own_text_at(&u16s("拟好"))), (vec!["你好".into()], None));
    assert_eq!(told(&m, at), Some(vec!["你好".into(), "你好".into(), "拟好".into()]));
    for i in 0..=CHANGED_KEPT {
        m.block(&entry(&format!("拟{i}"), "ni"));
    }
    assert_eq!(told(&m, at), None, "more than are kept: all of them anew");
}

#[test]
fn a_words_chance_is_its_share_of_the_counts_beside_what_is_kept_for_words_unseen() {
    let mut m = words().model();
    let (ni, hao, ma) = (entry("你", "ni"), entry("好", "hao"), entry("吗", "ma"));
    let (ni, hao) = (count(&mut m, &ni, 1.0), count(&mut m, &hao, 1.0));
    m.set_pair(ni, hao, 1.0, false);
    let ma = m.known(&ma);
    let alone = 1.0 / (2.0 + UNSEEN);
    assert_eq!(m.probability(NO_WORD, ni), alone);
    assert_eq!(m.probability(NO_WORD, ma), 0.0);
    assert_eq!(m.probability(ni, hao), (1.0 + PRIOR * alone) / (1.0 + PRIOR));
    assert_eq!(m.probability(hao, ni), PRIOR * alone / (1.0 + PRIOR));
    // after a word never typed, as alone
    assert_eq!(m.probability(ma, hao), alone);
}

#[test]
fn a_text_is_typed_whatever_its_reading() {
    let mut m = words().model();
    m.list(&entry("拟好", "ni hao"));
    assert!(!m.typed_text(&u16s("拟好")) && m.has_text(&u16s("拟好")));
    count(&mut m, &entry("拟好", "ni hao"), 1.0);
    count(&mut m, &entry("好", "ni"), 1.0);
    assert!(m.typed_text(&u16s("拟好")) && m.typed_text(&u16s("好")) && !m.typed_text(&u16s("你")));
    m.clear_counts();
    assert!(!m.typed_text(&u16s("拟好")) && !m.typed_text(&u16s("好")));
    assert!(m.has_text(&u16s("拟好")) && !m.has_text(&u16s("你")));
}

#[test]
fn a_word_made_is_found_by_its_text_at_the_reading_typed_most() {
    let mut m = words().model();
    let (a, ma) = (entry("好吗", "hao a"), entry("好吗", "hao ma"));
    m.own(&a);
    m.own(&ma);
    count(&mut m, &a, 1.0);
    count(&mut m, &ma, 2.0);
    let found = |m: &UserModel| m.new_entry_of(&u16s("好吗"));
    assert_eq!(found(&m), Some(ma.clone()));
    assert_eq!(m.new_entry_of(&u16s("吗好")), None);
    m.disown(&ma);
    assert_eq!(found(&m), Some(a.clone()));
    m.disown(&a);
    assert_eq!(found(&m), None);
    m.own(&ma);
    assert_eq!(found(&m), Some(ma));
}

// ---- the user's own, listed and added by hand ----

#[test]
fn a_word_of_the_users_dictionaries_stays_to_type_though_no_longer_theirs() {
    let mut m = words().model();
    let listed = entry("拟好", "ni hao");
    let id = m.list(&listed);
    assert_eq!(m.list(&listed), id);
    assert!(m.own_texts().is_empty() && m.reading(id).is_none());
    m.own(&listed);
    assert_eq!(texts(m.own_texts()), ["拟好"]);
    m.disown(&listed);
    assert!(m.own_texts().is_empty() && m.reading(id).is_none() && !m.owns(id));
    assert!(typable(&m, "拟好", "ni hao"));
    // one theirs alone goes with it
    let own = entry("好吗", "hao ma");
    m.own(&own);
    assert!(typable(&m, "好吗", "hao ma"));
    m.disown(&own);
    assert!(!typable(&m, "好吗", "hao ma") && !m.knows(&own));
}

#[test]
fn a_word_added_by_hand_taken_off_is_gone_at_once_unless_the_users_own() {
    let mut m = words().model();
    let (by_hand, both) = (entry("拟再", "ni zai"), entry("好再", "hao zai"));
    let id = m.list_by_hand(&by_hand);
    assert_eq!(m.reading(id), Some(by_hand.syllables.clone()));
    m.unlist(&by_hand);
    assert!(!typable(&m, "拟再", "ni zai"));
    m.list_by_hand(&both);
    m.own(&both);
    m.unlist(&both);
    assert!(typable(&m, "好再", "hao zai"));
    // the dictionary's own word is never listed: nothing to take off
    m.unlist(&entry("你", "ni"));
    assert!(m.knows(&entry("你", "ni")));
}

#[test]
fn a_word_of_two_readings_is_read_as_the_user_has_it_only_while_they_have_it() {
    let mut m = words().model();
    let (hang, xing) = (entry("行", "hang"), entry("行", "xing"));
    let id = m.own(&hang);
    assert!(id < words().data.vocabulary.size() as i32 && m.owns(id));
    // listed or blocked at the other: still read as owned
    m.list(&xing);
    m.block(&xing);
    m.unblock(&xing);
    assert_eq!(m.reading(id), Some(hang.syllables.clone()));
    m.own(&xing);
    assert_eq!(m.reading(id), Some(xing.syllables.clone()));
    m.disown(&xing);
    assert!(!m.owns(id) && !m.owns(NO_WORD) && m.reading(id).is_none());
}

#[test]
fn the_texts_shared_are_the_users_apart_from_their_dictionaries_and_a_change_says() {
    let mut m = words().model();
    let before = m.changes;
    m.list(&entry("拟好", "ni hao"));
    assert_eq!(texts(m.listed_texts()), ["拟好"]);
    m.own(&entry("好吗", "hao ma"));
    m.own(&entry("你好", "ni hao"));
    // by id, so the dictionary's first
    assert_eq!(texts(m.own_texts()), ["你好", "好吗"]);
    let learned = m.changes;
    assert!(learned > before);
    m.own(&entry("你好", "ni hao"));
    assert_eq!(m.changes, learned);
    m.block(&entry("好吗", "hao ma"));
    assert_eq!(texts(m.own_texts()), ["你好"]);
    assert!(m.changes > learned);
}

#[test]
fn the_settings_list_is_in_the_order_the_words_came() {
    let mut m = words().model();
    let made: Vec<String> = "甲乙丙丁戊己庚辛壬癸子".chars().map(|c| format!("拟{c}")).collect();
    for t in &made {
        m.own(&entry(t, "ni hao"));
    }
    m.own(&entry("你好", "ni hao"));
    let own: Vec<String> = m.own_words().iter().map(|(e, _)| text(&e.text)).collect();
    assert_eq!(own, [vec!["你好".to_string()], made].concat());
}

// ---- blocked ----

#[test]
fn a_word_is_blocked_in_the_reading_it_was_blocked_in() {
    let mut m = words().model();
    let dictionary = &words().data.dictionary;
    let node = |r: &str| entry("的", r).syllables.iter().fold(0, |n, &s| dictionary.child(n, s));
    let (hang, xing) = (entry("行", "hang"), entry("行", "xing"));
    let id = m.own(&hang);
    assert!(m.block(&hang));
    // blocked again in the same reading: one reading blocked still
    assert!(m.block(&hang) && m.block(&xing));
    assert!(m.blocked(id, node("hang")) && m.blocked(id, node("xing")));
    assert!(!m.blocked(id, node("ni")));
    m.unblock(&xing);
    // neither predicted nor shared while one is
    assert!(m.blocked(id, node("hang")) && !m.blocked(id, node("xing")) && m.blocked_anyhow(id));
    assert!(m.own_texts().is_empty());
    m.unblock(&hang);
    assert!(!m.blocked(id, node("hang")) && !m.blocked_anyhow(id));
    assert_eq!(texts(m.own_texts()), ["行"]);
}

#[test]
fn a_word_blocked_before_it_is_made_is_blocked_as_it_is_made_each_time() {
    let mut m = words().model();
    let word = entry("拟好", "ni hao");
    assert!(!m.block(&word));
    let id = m.own(&word);
    assert!(m.blocked(id, -1) && m.own_words().is_empty());
    m.disown(&word);
    let again = m.own(&word);
    assert!(again != id && m.blocked(again, -1));
    m.unblock(&word);
    assert!(!m.blocked(again, -1));
    assert_eq!(m.own_words(), [(word, 0.0)]);
}

// ---- imported ----

#[test]
fn an_imported_word_is_offered_from_the_start_alone() {
    let mut m = words().model();
    m.attach_imports(&imports(&[("妮好", "ni hao"), ("拟浩", "ni hao"), ("妮", "ni")]));
    let word = entry("妮好", "ni hao");
    let id = m.known(&word);
    assert_eq!(text(&m.text_of(id)), "妮好");
    assert!(m.start_only(id) && m.is_imported(&word) && m.origin(&word) == Row::IMPORTED);
    assert!(!typable(&m, "妮好", "ni hao"));
    assert!(at(m.start_words(), "ni hao").contains(&id));
    // not the user's choice: scored as it is, at no reading of theirs
    assert!(!m.chosen(id) && m.reading(id).is_none() && m.own_words().is_empty());
    assert_eq!(m.model_word_of(id), id);
    let ni = m.known(&entry("妮", "ni"));
    assert!(m.start_only(ni));
}

#[test]
fn an_imported_word_owned_listed_or_added_by_hand_is_a_whole_word_till_that_ends() {
    type Step = fn(&mut UserModel, &Entry);
    let rows: [(i32, bool, Step, Step); 3] = [
        (Row::NONE, true, |m, e| _ = m.own(e), |m, e| m.disown(e)),
        (Row::DICTIONARY, false, |m, e| _ = m.list(e), |m, e| m.unlist(e)),
        (Row::ADDED, true, |m, e| _ = m.list_by_hand(e), |m, e| m.unlist(e)),
    ];
    for (origin, chosen, starts, ends) in rows {
        let mut m = words().model();
        m.attach_imports(&imports(&[("妮好", "ni hao")]));
        let word = entry("妮好", "ni hao");
        let id = m.known(&word);
        starts(&mut m, &word);
        assert!(!m.start_only(id) && typable(&m, "妮好", "ni hao"), "{origin}");
        assert_eq!((m.origin(&word), m.chosen(id)), (origin, chosen));
        ends(&mut m, &word);
        assert!(m.start_only(id) && !typable(&m, "妮好", "ni hao"), "{origin}");
        assert_eq!(m.known(&word), id);
    }
}

#[test]
fn an_imported_word_the_user_took_stays_once_its_batch_is_undone() {
    let mut m = words().model();
    let mut all = imports(&[("妮好", "ni hao")]);
    m.attach_imports(&all);
    let word = entry("妮好", "ni hao");
    let id = m.own(&word);
    all.apply(&LearnRecord::ImportUndo { batch: 1 });
    m.imports_changed(&all);
    assert!(typable(&m, "妮好", "ni hao") && m.start_words().is_none());
    assert_eq!(text(&m.text_of(id)), "妮好");
    m.disown(&word);
    assert!(!typable(&m, "妮好", "ni hao") && !m.start_only(id) && !m.knows(&word));
}

#[test]
fn an_import_the_users_dictionary_lists_is_that_word() {
    let mut m = words().model();
    let word = entry("妮好", "ni hao");
    m.list(&word);
    m.attach_imports(&imports(&[("妮好", "ni hao")]));
    assert_eq!(m.origin(&word), Row::DICTIONARY);
    assert!(at(m.start_words(), "ni hao").is_empty());
}

#[test]
fn the_start_trie_is_made_again_only_as_words_come() {
    let mut m = words().model();
    let mut all = imports(&[("妮好", "ni hao"), ("拟浩", "ni hao")]);
    m.attach_imports(&all);
    assert_eq!(at(m.start_words(), "ni hao").len(), 2);
    let other = m.known(&entry("拟浩", "ni hao"));
    all.forget(&u16s("拟浩"));
    m.imports_changed(&all);
    // left in the trie made, but offered no more
    assert!(at(m.start_words(), "ni hao").contains(&other) && !m.start_only(other));
    import(&mut all, 2, &[("鲸园", "jing yuan")]);
    m.imports_changed(&all);
    assert_eq!(at(m.start_words(), "jing yuan").len(), 1);
}

#[test]
fn an_imported_word_blocked_before_it_was_looked_up_is_unblocked_whole() {
    let mut m = words().model();
    m.attach_imports(&imports(&[("我爱", "wo ai")]));
    let word = entry("我爱", "wo ai");
    assert!(m.block(&word));
    let id = m.known(&word);
    assert!(m.blocked(id, -1));
    m.unblock(&word);
    assert!(!m.blocked(id, -1));
    // blocked before it was imported
    let mut m = words().model();
    assert!(!m.block(&word));
    m.attach_imports(&imports(&[("我爱", "wo ai")]));
    let id = m.known(&word);
    assert!(m.blocked(id, -1));
    m.unblock(&word);
    assert!(!m.blocked(id, -1));
}

#[test]
fn a_word_blocked_before_its_import_is_blocked_as_it_comes_and_counted_once() {
    let word = entry("我爱", "wo ai");
    let list = imports(&[("我爱", "wo ai")]);
    let blocked = |m: &UserModel| {
        let ids = at(m.start_words(), "wo ai");
        assert_eq!(ids.len(), 1);
        m.blocked(ids[0], -1)
    };
    let mut m = words().model();
    assert!(!m.block(&word));
    m.attach_imports(&list);
    assert!(blocked(&m));
    m.imports_changed(&list);
    m.unblock(&word);
    assert!(!blocked(&m));
    assert!(m.block(&word) && blocked(&m));
    // imported while unblocked, and looked up by nothing before
    let mut m = words().model();
    m.attach_imports(&list);
    assert!(m.block(&word) && blocked(&m));
    m.unblock(&word);
    assert!(m.block(&word) && blocked(&m));
}

// @Uat("WD-137")
#[test]
fn a_block_made_or_lifted_while_its_import_is_taken_back_holds_once_it_is_imported_again() {
    let word = entry("我爱", "wo ai");
    let (list, none) = (imports(&[("我爱", "wo ai")]), imports(&[]));
    let offered = |m: &UserModel| at(m.start_words(), "wo ai").iter().any(|&id| !m.blocked(id, -1));
    for blocked in [false, true] {
        let mut m = words().model();
        m.attach_imports(&list);
        assert!(offered(&m));
        if blocked {
            m.block(&word);
        }
        m.attach_imports(&none);
        if blocked {
            m.unblock(&word)
        } else {
            assert!(!m.block(&word), "no such word now")
        }
        m.attach_imports(&list);
        assert_eq!(offered(&m), blocked);
    }
}

// ---- merged dictionaries ----

#[test]
fn a_merged_word_is_its_dictionarys_and_none_of_the_users_trie() {
    let mut m = words().merged(&["妮好 ni'hao 0.01", "泥 ni 0.1", "你 ni 0.5"]);
    let word = entry("妮好", "ni hao");
    let id = m.known(&word);
    assert!(m.is_merged(id) && text(&m.text_of(id)) == "妮好" && m.origin(&word) == Row::DICTIONARY);
    assert!(m.knows_text(&u16s("妮好")) && !typable(&m, "妮好", "ni hao"));
    assert_eq!(at(m.merged_words(), "ni hao"), [id]);
    assert!(m.reading(id).is_none() && m.model_word_of(id) == id && m.own_words().is_empty());
    // against its dictionary's best, 你 0.5, though the base has that one
    assert!((m.merged_score(id) - 0.02f32.log10()).abs() < 1e-5);
    assert!(m.listed_texts().is_empty());
}

#[test]
fn a_word_the_base_has_is_offered_from_the_base_alone_and_stays_blocked() {
    let mut m = words().merged(&["你 ni 0.5", "泥 ni 0.1"]);
    let ni = m.known(&entry("你", "ni"));
    assert!(ni < words().data.vocabulary.size() as i32);
    let offered = |m: &UserModel| texts(at(m.merged_words(), "ni").into_iter().map(|w| m.text_of(w)).collect());
    assert_eq!(offered(&m), ["泥"]);
    assert!(m.block(&entry("你", "ni")) && m.blocked_anyhow(ni));
    assert_eq!(offered(&m), ["泥"]);
}

#[test]
fn a_merged_word_blocked_typed_owned_or_added_is_one_word_throughout() {
    let mut m = words().merged(&["妮好 ni'hao 0.01"]);
    let word = entry("妮好", "ni hao");
    let id = m.known(&word);
    assert!(m.block(&word) && m.blocked(id, -1));
    m.unblock(&word);
    assert!(!m.blocked(id, -1));
    // what the decoder asks at each key, kept as these change
    assert!(!m.any_merged_chosen() && !m.any_merged_counted());
    assert_eq!(m.own(&word), id);
    assert!(m.chosen(id) && m.any_merged_chosen());
    assert_eq!(m.reading(id), Some(word.syllables.clone()));
    // scored as theirs, no longer by the file's rank
    assert!(m.merged_score(id).is_nan());
    m.disown(&word);
    assert!(!m.chosen(id) && !m.any_merged_chosen() && m.known(&word) == id);
    assert_eq!(m.list_by_hand(&word), id);
    assert!(m.added_by_hand(id) && m.chosen(id) && m.any_merged_chosen());
    m.unlist(&word);
    assert!(!m.added_by_hand(id) && !m.chosen(id) && !m.any_merged_chosen());
    m.set_count(id, 2.0, Some(&word));
    assert!(m.any_merged_counted());
    m.clear_counts();
    assert!(!m.any_merged_counted());
    assert_eq!(m.ids_of_text(&word.text), [id]);
    assert_eq!((at(m.merged_words(), "ni hao"), m.size()), (vec![id], 0));
}

#[test]
fn an_import_a_merged_dictionary_has_is_the_dictionarys() {
    let mut m = words().merged(&["妮好 ni'hao 0.01"]);
    m.attach_imports(&imports(&[("妮好", "ni hao"), ("拟浩", "ni hao")]));
    let word = entry("妮好", "ni hao");
    let offered = |m: &UserModel| texts(at(m.start_words(), "ni hao").into_iter().map(|w| m.text_of(w)).collect());
    assert_eq!(offered(&m), ["拟浩"]);
    // asked before any id was made for it, and after
    for _ in 0..2 {
        assert!(!m.is_imported(&word) && m.origin(&word) == Row::DICTIONARY);
        let id = m.known(&word);
        assert!(m.is_merged(id) && !m.start_only(id));
    }
    assert_eq!(offered(&m), ["拟浩"]);
}

#[test]
fn merged_words_are_found_by_their_text_those_the_base_has_as_the_bases() {
    let mut m = words().merged(&["妮好 ni'hao 0.5", "妮 ni 0.1", "你 ni 0.5", "鬲 ni 0.01", "鬲 hao 0.1"]);
    let of_text = |m: &UserModel, t: &str| {
        let mut out = Vec::new();
        m.for_each_merged_of_text(&u16s(t), &mut |w| out.push(text(&m.text_of(w))));
        out
    };
    assert_eq!((of_text(&m, "妮"), of_text(&m, "你")), (vec!["妮".to_string()], vec![]));
    let ids = m.ids_of_text(&u16s("妮好"));
    assert!(ids.len() == 1 && m.is_merged(ids[0]));
    let ni = m.known(&entry("你", "ni"));
    assert_eq!(m.ids_of_text(&u16s("你")), [ni]);
    assert_eq!(m.new_entry_of(&u16s("妮好")), Some(entry("妮好", "ni hao")));
    // at its best ranked reading
    assert_eq!(m.new_entry_of(&u16s("鬲")), Some(entry("鬲", "hao")));
    assert_eq!(m.new_entry_of(&u16s("没有")), None);
    // the tables read the file themselves: only words added to it are listed for them
    m.list_by_hand(&entry("拟好", "ni hao"));
    assert_eq!(texts(m.listed_texts()), ["拟好"]);
}

#[test]
fn a_stale_files_word_the_base_has_now_is_left_to_the_base() {
    for stale in [true, false] {
        let m = words().merged_before(&["你 ni 0.5", "妮 ni 0.1"], stale);
        let blocked: Vec<(String, bool)> =
            at(m.merged_words(), "ni").into_iter().map(|w| (text(&m.text_of(w)), m.blocked_anyhow(w))).collect();
        assert_eq!(blocked, [("你".to_string(), stale), ("妮".to_string(), false)]);
    }
}

// ---- the tree of imported words ----

/// Every word of [trie] with its reading, a reading before those it starts.
fn spelled(trie: &dyn StartWords, node: i32, read: &mut Vec<i32>, out: &mut Vec<(Vec<i32>, i32)>) {
    out.extend((0..trie.word_count(node)).map(|i| (read.clone(), trie.word(node, i))));
    let first = trie.first_child(node);
    for child in first..first + trie.child_count(node) {
        read.push(trie.syllable(child));
        spelled(trie, child, read, out);
        read.pop();
    }
}

#[test]
fn the_imported_words_tree_is_each_asked_for_by_itself() {
    let readings = ["ni", "hao", "ma", "jie", "le", "liao", "hang", "xing", "a", "zuo"];
    let characters = ["你", "好", "吗", "解", "了", "行"];
    let mut seed = 81u64;
    let mut any = |n: usize| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 33) as usize % n
    };
    let mut left_out = 0;
    for round in 0..60 {
        let mut word = || {
            let n = 1 + any(6);
            let text: String = (0..n).map(|_| characters[any(6)]).collect();
            let reading: Vec<&str> = (0..n).map(|_| readings[any(if round % 2 == 0 { 10 } else { 2 })]).collect();
            (text, reading.join(" "))
        };
        let of_file: Vec<String> = (0..20).map(|_| word()).map(|(t, r)| format!("{t}\t{r}")).collect();
        let lines: Vec<&str> = of_file.iter().map(String::as_str).collect();
        let mut m = if round % 3 == 0 { words().model() } else { words().merged(&lines) };
        let mut taken: Vec<(String, String)> = (0..200).map(|_| word()).collect();
        taken.push(("你好".into(), "ni hao".into()));
        taken.extend(of_file.iter().map(|l| l.split_once('\t').unwrap()).map(|(t, r)| (t.into(), r.into())));
        let owned: Vec<Entry> = taken.iter().step_by(7).map(|(t, r)| entry(t, r)).collect();
        owned.iter().step_by(2).for_each(|e| _ = m.own(e));
        let pairs: Vec<(&str, &str)> = taken.iter().map(|(t, r)| (t.as_str(), r.as_str())).collect();
        let mut all = imports(&pairs[..150]);
        import(&mut all, 2, &pairs[100..]);
        if round % 4 == 0 {
            all.apply(&LearnRecord::ImportUndo { batch: 1 });
        }
        m.attach_imports(&all);
        owned.iter().skip(1).step_by(2).for_each(|e| _ = m.own(e));

        // before a word is asked for, which gives it its id
        let mut found = Vec::new();
        if let Some(trie) = m.start_words() {
            spelled(trie, trie.root(), &mut Vec::new(), &mut found);
        }
        let keys = ImportKeys(&all);
        let mut wanted: Vec<(Vec<i32>, i32)> = Vec::new();
        for p in (0..all.places() as i32).filter(|&p| all.has(p)) {
            let read: Vec<i32> = (0..keys.length(p)).map(|at| keys.syllable(p, at)).collect();
            let id = m.known(&Entry::new(all.text(p as usize).to_vec(), read.clone()));
            if id == m.import_id(p) { wanted.push((read, id)) } else { left_out += 1 }
        }
        wanted.sort();
        assert_eq!(found, wanted, "round {round}");
    }
    assert!(left_out > 60, "{left_out} were other words");
}
