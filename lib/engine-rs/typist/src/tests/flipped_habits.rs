//! 「用我的输入习惯」 flipped by ⋯'s panel over what is typed, and 清掉最近 there.

use super::*;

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
    t.pick_nth(3, true).unwrap();
    assert_eq!(typed(&mut t, "ni").candidates, was);
    t.set_use_habits(true).unwrap();
    t.pick_nth(3, true).unwrap();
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
