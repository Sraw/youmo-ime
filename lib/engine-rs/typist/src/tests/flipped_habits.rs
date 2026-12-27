//! 「用我的输入习惯」 flipped by ⋯'s panel over what is typed, and 清掉最近 there.

use super::*;
use std::collections::HashMap;
use youmo_engine::handwriting::InkReading;

fn at(r: &Reply, c: &str) -> i32 {
    r.candidates.iter().position(|x| x == c).unwrap() as i32
}

// typed on after the flip, each key takes what was typed before it; both ways
#[test]
fn what_is_typed_goes_on_after_the_habits_are_flipped() {
    let p = pack("flip");
    for to in [false, true] {
        let mut t = Typist::open(&p, None, ZONE, NOW).unwrap();
        let first = typed(&mut t, "women").candidates[0].clone();
        t.reset().unwrap();
        for (key, commit, preedit) in
            [(Key::Space, first.as_str(), ""), (Key::Enter, "women", ""), (Key::Backspace, "", "wo me")]
        {
            t.set_use_habits(!to).unwrap();
            typed(&mut t, "wo");
            t.set_use_habits(to).unwrap();
            let shown = typed(&mut t, "men");
            assert_eq!((shown.preedit.as_str(), shown.candidates[0].as_str()), ("wo men", first.as_str()), "{key:?}");
            let r = t.key(key, true).unwrap();
            assert_eq!((r.commit.as_str(), r.preedit.as_str()), (commit, preedit), "{key:?}");
            t.reset().unwrap();
        }
        // a candidate of the bar from before the flip
        t.set_use_habits(!to).unwrap();
        let third = typed(&mut t, "ni").candidates[2].clone();
        t.set_use_habits(to).unwrap();
        assert_eq!(t.pick(2, &third, true).unwrap().commit, third);
        assert_eq!(t.use_habits().unwrap(), to);
    }
}

#[test]
fn the_part_chosen_stays_and_the_word_is_not_learned() {
    let dir = scratch("flip-part");
    let mut t = Typist::open(&pack("flip-part-pack"), Some(&dir), ZONE, NOW).unwrap();
    for back in [false, true] {
        for _ in 0..2 {
            let shown = typed(&mut t, "women");
            let rest = t.pick_nth(at(&shown, "京"), true).unwrap();
            t.set_use_habits(false).unwrap();
            if back {
                t.set_use_habits(true).unwrap();
            }
            assert_eq!(t.pick_nth(at(&rest, "乩"), true).unwrap().commit, "京乩");
            t.reset().unwrap();
            t.set_use_habits(true).unwrap();
        }
    }
    assert_eq!(t.learned_words().unwrap(), Vec::<LearnedWord>::new());
    assert_eq!(make_a_word(&mut t), "京乩", "and learned again once they are back");
    assert_eq!(t.learned_words().unwrap().len(), 1);
}

// off, the next word is by no habits; the one typed at the flip is as it was
#[test]
fn the_habits_go_with_the_next_word() {
    let mut t = Typist::open(&pack("flip-next"), None, ZONE, NOW).unwrap();
    let was = typed(&mut t, "ni").candidates;
    t.pick_nth(4, true).unwrap();
    let learned = typed(&mut t, "ni").candidates;
    assert_ne!(learned, was);
    t.set_use_habits(false).unwrap();
    assert_eq!(t.pick_nth(3, true).unwrap().commit, learned[3]);
    assert_eq!(typed(&mut t, "ni").candidates, was);
    t.set_use_habits(true).unwrap();
    assert_eq!(t.pick_nth(3, true).unwrap().commit, was[3]);
    assert_eq!(typed(&mut t, "ni").candidates, learned, "neither word picked across a flip was learned");
}

#[test]
fn the_nine_keys_and_quick_input_go_on_too() {
    let mut t = Typist::open(&pack("flip-nine"), None, ZONE, NOW).unwrap();
    t.set_nine(true).unwrap();
    let nine = |t: &mut Typist, d: u32| t.key(Key::Char(nine_key(d).unwrap()), true).unwrap();
    nine(&mut t, 6);
    let first = nine(&mut t, 4).candidates[0].clone();
    t.reset().unwrap();
    nine(&mut t, 6);
    t.set_use_habits(false).unwrap();
    assert_eq!(nine(&mut t, 4).candidates[0], first);
    assert_eq!(t.key(Key::Space, true).unwrap().commit, first);
    t.set_nine(false).unwrap();
    t.quick_phrase(true).unwrap();
    typed(&mut t, "d");
    t.set_use_habits(true).unwrap();
    let r = typed(&mut t, "z");
    assert_eq!((r.quick_phrase, r.preedit.as_str()), (true, "dz"));
}

#[test]
fn a_tables_code_goes_on_too() {
    let mut t = Typist::open(&full_pack("flip-table", false), None, ZONE, NOW).unwrap();
    t.set_method(im::STROKE, true).unwrap();
    let whole = typed(&mut t, "hs").candidates;
    t.reset().unwrap();
    typed(&mut t, "h");
    t.set_use_habits(false).unwrap();
    assert_eq!(typed(&mut t, "s").candidates, whole);
}

// 联想 on the bar at the flip are picked still, and give way to the next letter
#[test]
fn predictions_shown_are_still_picked() {
    for pick in [true, false] {
        let mut t = Typist::open(&pack("flip-predict"), None, ZONE, NOW).unwrap();
        t.show_whole_list().unwrap();
        for _ in 0..5 {
            for keys in ["ni", "hao"] {
                typed(&mut t, keys);
                t.key(Key::Space, true).unwrap();
            }
        }
        typed(&mut t, "ni");
        let shown = t.key(Key::Space, true).unwrap();
        assert!(shown.predicting, "{shown:?}");
        t.set_use_habits(false).unwrap();
        if pick {
            assert_eq!(t.pick(0, &shown.candidates[0], true).unwrap().commit, shown.candidates[0]);
        }
        assert_eq!(typed(&mut t, "wo").preedit, "wo");
    }
}

fn offered(t: &Typist, shown: &Reply) -> Vec<u32> {
    (0..shown.candidates.len() as i32).map(|i| t.engine.offers(im::PINYIN.to_string(), i).unwrap()).collect()
}

fn listed(t: &Typist) -> [usize; 4] {
    [
        t.list_items(ItemList::Pins).unwrap().len(),
        t.list_items(ItemList::Demoted).unwrap().len(),
        texts_of(t, WordKind::Blocked).len(),
        t.learned_words().unwrap().len(),
    ]
}

// the long press's menu after a flip, a key typed since or not: what it says is done is on its list, and nothing else is
#[test]
fn the_menu_does_what_it_says_after_a_flip() {
    use RsCandidateAct::{Block, Delete, Demote, Pin};
    for (from, to) in [(true, false), (false, true)] {
        for more in ["", "n"] {
            let mut t = Typist::open(&pack("flip-menu"), Some(&scratch("flip-menu-user")), ZONE, NOW).unwrap();
            assert_eq!(make_a_word(&mut t), "京乩");
            t.reset().unwrap();
            t.set_use_habits(to).unwrap();
            let fresh = typed(&mut t, &format!("wome{more}"));
            let allowed = offered(&t, &fresh);
            t.reset().unwrap();
            t.set_use_habits(from).unwrap();
            typed(&mut t, "wome");
            t.set_use_habits(to).unwrap();
            let shown = if more.is_empty() { t.shown_now().clone() } else { typed(&mut t, more) };
            let now = offered(&t, &shown);
            assert!(now.iter().any(|&o| o != 0), "{to} {more:?}");
            for (c, o) in shown.candidates.iter().zip(&now) {
                let most = fresh.candidates.iter().position(|f| f == c).map(|i| allowed[i]);
                assert!(most.is_none_or(|m| o & !m == 0), "{to} {more:?} {c}: {o} of {most:?}");
            }
            for (act, list) in [(Pin, 0), (Demote, 1), (Delete, 3), (Block, 2)] {
                let shown = t.shown_now().clone();
                let was = listed(&t);
                for (i, text) in shown.candidates.iter().enumerate() {
                    let on = RsOnCandidate { act, index: i as i32, text: Utf16::from(text.as_str()) };
                    let time = Time { now: 1_700_000_000_000, uptime: 0, offset: ZONE };
                    let op = RsLearningOp::OnCandidate { on };
                    let r = t.engine.learning(time, Some(im::PINYIN.to_string()), op, None, None).unwrap();
                    let done = matches!(r, RsLearningResult::Done { .. });
                    let mut now = listed(&t);
                    assert_eq!(now[list] != was[list], done, "{to} {more:?} {act:?} {text}");
                    now[list] = was[list];
                    if act == Block && done {
                        // the user's own word is forgotten with it
                        now[3] = was[3];
                    }
                    assert_eq!(now, was, "{to} {more:?} {act:?} {text}");
                    assert!(to || act == Block || !done, "{more:?} {act:?} {text}");
                    if done {
                        break;
                    }
                }
            }
            assert!(listed(&t)[2] > 0, "屏蔽 is there either way");
            // the next open is of the same files, and refused while these are written
            assert!(t.close(5000).unwrap());
        }
    }
}

// off and on again under what is typed: its session has the record, and is all there
#[test]
fn a_pin_is_kept_after_two_flips() {
    let mut t = Typist::open(&pack("flip-twice"), Some(&scratch("flip-twice-user")), ZONE, NOW).unwrap();
    typed(&mut t, "wo");
    t.set_use_habits(false).unwrap();
    t.set_use_habits(true).unwrap();
    typed(&mut t, "m");
    let text = t.shown_now().candidates[1].clone();
    let on = RsOnCandidate { act: RsCandidateAct::Pin, index: 1, text: Utf16::from(text.as_str()) };
    let time = Time { now: 1_700_000_000_000, uptime: 0, offset: ZONE };
    let r =
        t.engine.learning(time, Some(im::PINYIN.to_string()), RsLearningOp::OnCandidate { on }, None, None).unwrap();
    assert!(matches!(r, RsLearningResult::Done { .. }), "{r:?}");
    assert_eq!(listed(&t)[0], 1);
}

// English's marks close up to the word before them and two spaces make a full stop, across a flip as without one
#[test]
fn english_goes_on_after_its_word_across_a_flip() {
    let p = full_pack("flip-english", false);
    let run = |spaces: bool, flip: bool, told: bool, keys: &str, then: Key| {
        let mut t = Typist::open(&p, None, ZONE, NOW).unwrap();
        t.set_method(im::ENGLISH, true).unwrap();
        if !spaces {
            t.set_options("HIGH", &options(&[("EnglishAutoSpace", "False")])).unwrap();
        }
        if told {
            t.field("so ", None, false, true, true).unwrap();
        }
        typed(&mut t, keys);
        if flip {
            t.set_use_habits(false).unwrap();
        }
        let first = if then == Key::Space && spaces { t.key(then, true) } else { t.pick_nth(0, true) }.unwrap();
        if !spaces {
            assert_eq!(t.key(Key::Space, true).unwrap().commit, " ");
        }
        let next = t.key(then, true).unwrap();
        (first.commit, next.commit, next.delete_before)
    };
    for (keys, then) in [("th", Key::Char(',')), ("the", Key::Space)] {
        let as_ever = run(true, false, true, keys, then);
        assert_eq!(as_ever.2, 1, "{as_ever:?}");
        assert_eq!(run(true, true, true, keys, then), as_ever);
        assert_eq!(run(true, true, false, keys, then).2, 0, "a field not read is not told of");
    }
    let as_ever = run(false, false, true, "the", Key::Space);
    assert_eq!(as_ever.2, 1, "{as_ever:?}");
    assert_eq!(run(false, true, true, "the", Key::Space), as_ever);
}

#[test]
fn a_field_left_is_not_told_after_a_flip() {
    let mut t = Typist::open(&full_pack("flip-left", false), None, ZONE, NOW).unwrap();
    t.set_method(im::ENGLISH, true).unwrap();
    t.field("the ", None, false, true, true).unwrap();
    t.reset().unwrap();
    typed(&mut t, "t");
    t.key(Key::Backspace, true).unwrap();
    t.set_use_habits(false).unwrap();
    assert_eq!(t.key(Key::Char(','), true).unwrap().delete_before, 0);
}

// ⌫ takes the last letter away: nothing is shown, and the next word is by the habits as they are now
#[test]
fn nothing_left_of_what_was_typed_is_the_next_word() {
    let mut t = Typist::open(&pack("flip-emptied"), None, ZONE, NOW).unwrap();
    let was = typed(&mut t, "ni").candidates;
    t.pick_nth(4, true).unwrap();
    typed(&mut t, "n");
    t.set_use_habits(false).unwrap();
    let r = t.key(Key::Backspace, true).unwrap();
    assert_eq!((r.preedit.as_str(), r.candidates.len()), ("", 0));
    assert_eq!(typed(&mut t, "ni").candidates, was);
}

#[test]
fn what_is_written_goes_on_too() {
    let mut t = Typist::open(&pack("flip-ink"), None, ZONE, NOW).unwrap();
    let read = |texts: &[&str]| InkReading::new(texts.iter().map(|x| Utf16::from(*x).0).collect(), vec![0.9, 0.1]);
    let shown = t.ink(1, read(&["我", "找"]), true).unwrap().unwrap();
    assert!(shown.candidates.contains(&"找".to_string()), "{shown:?}");
    t.set_use_habits(false).unwrap();
    assert_eq!(t.pick_nth(at(&shown, "找"), true).unwrap().commit, "找");
    let next = t.ink(2, read(&["你", "他"]), true).unwrap().unwrap();
    assert_eq!(t.pick_nth(at(&next, "你"), true).unwrap().commit, "你");
}

#[test]
fn a_character_chosen_in_the_middle_stays_as_the_habits_are_flipped() {
    let p = full_pack("flip-syllable", false);
    for to in [false, true] {
        for listed_at_the_flip in [false, true] {
            let mut t = Typist::open(&p, None, ZONE, NOW).unwrap();
            t.set_use_habits(!to).unwrap();
            assert_eq!(typed(&mut t, "nihaoma").preedit, "ni hao ma");
            let other = t.tap_code(4).unwrap().candidates[1].clone();
            let chosen = t.pick_nth(1, true).unwrap();
            assert_eq!(chosen.preedit, format!("ni {other} ma"));
            if listed_at_the_flip {
                t.tap_code(4).unwrap();
            }
            t.set_use_habits(to).unwrap();
            let whole = if listed_at_the_flip { t.tap_code(4).unwrap() } else { chosen };
            assert_eq!(whole.preedit, format!("ni {other} ma"), "{to}");
            let committed = t.pick_nth(0, true).unwrap().commit;
            assert_eq!(committed.chars().nth(1).map(String::from), Some(other), "{committed}");
            assert_eq!(t.use_habits().unwrap(), to);
        }
    }
}

// before what is written over the keys, 清掉最近, a symbol of the panels
#[test]
fn what_is_typed_goes_in_whole_while_a_syllable_of_it_is_listed() {
    let p = full_pack("first-syllable", false);
    let read = |texts: &[&str]| InkReading::new(texts.iter().map(|x| Utf16::from(*x).0).collect(), vec![0.9, 0.1]);
    let mut went_in = HashMap::new();
    for at in [1, 4, 9] {
        for chosen in [false, true] {
            for by in ["first", "ink", "singles", "h", "s", "p", "n", "z"] {
                let stroke = by.len() == 1;
                let mut t = Typist::open(&p, None, ZONE, NOW).unwrap();
                let mut shown = typed(&mut t, "nihaoma");
                if chosen {
                    let last = t.tap_code(at).unwrap().candidates.len() as i32 - 1;
                    shown = t.pick_nth(last, true).unwrap();
                    assert!(shown.preedit != "ni hao ma", "{at}");
                }
                let whole = shown.candidates[0].clone();
                let listed = t.tap_code(at.min(shown.preedit.chars().count() as i32)).unwrap();
                assert!(listed.syllable_listed >= 0, "{at} {chosen} {by}: {} then {}", shown.preedit, listed.preedit);
                let got = match by {
                    "ink" => t.ink(1, read(&["我", "找"]), true).unwrap().unwrap(),
                    "first" => t.commit_first(true).unwrap(),
                    _ => {
                        let act = if stroke {
                            Key::Stroke(by.chars().next().unwrap())
                        } else {
                            Key::Filter(FilterAct::Singles(true))
                        };
                        // none of its characters starts so: nothing goes in, as with no syllable listed
                        if t.key(act, true).unwrap().candidates.is_empty() {
                            continue;
                        }
                        t.commit_first(true).unwrap()
                    }
                };
                // strokes drawn choose among the syllable's characters
                let is = if stroke { got.commit.chars().count() == 3 } else { got.commit == whole };
                assert!(is, "{at} {chosen} {by}: {:?}, {whole}", got.commit);
                *went_in.entry(if stroke { "stroke" } else { by }).or_insert(0) += 1;
            }
        }
    }
    assert_eq!(went_in.len(), 4, "{went_in:?}");
}
