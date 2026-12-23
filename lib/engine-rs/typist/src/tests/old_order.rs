//! 0.7.3's table firsts, moved by the 调频 the user left on or off: never before the host says which, whatever it
//! calls first and wherever it is killed.

use super::{NOW, ZONE, full_pack, options};
use crate::typist::{Typist, WordKind};
use std::path::PathBuf;
use youmo_engine::learn::testing::{firsts_in, record_of_073, record_of_073_in};
use youmo_engine::runtime::im;
use youmo_pack::testing::scratch;

const FREQ: [(&str, &str); 1] = [("Wubi/OrderPolicy", "Freq")];

struct Phone {
    pack: PathBuf,
    user: PathBuf,
}

impl Phone {
    fn new(name: &str) -> Phone {
        Phone { pack: full_pack(name, false), user: scratch(&format!("{name}-user")) }
    }

    /// An engine opened on it, told by [f], and closed; what the record has of `fcu` after.
    fn run(&self, f: impl FnOnce(&mut Typist)) -> (Option<String>, Option<String>, bool) {
        let mut t = Typist::open(&self.pack, Some(&self.user), ZONE, NOW).unwrap();
        // the record read, as a key or a word page reads it
        t.user_words(WordKind::Learned).unwrap();
        f(&mut t);
        assert!(t.close(5000).unwrap());
        firsts_in(&self.user)
    }
}

fn first(any: bool) -> Option<String> {
    any.then(|| "云".to_string())
}

#[test]
fn an_old_first_stays_till_the_stored_settings_are_told_and_then_goes_by_them() {
    let phone = Phone::new("old-order");
    record_of_073(&phone.user);
    let as_it_was = (first(true), None, false);
    assert_eq!(phone.run(|_| ()), as_it_was, "killed before the settings, or a page that tells none");
    let others = |t: &mut Typist| {
        t.set_method(im::WUBI, true).unwrap();
        t.set_use_habits(true).unwrap();
        t.set_model_level("LOW").unwrap();
        t.set_settings("HIGH", &["L_N".to_string()]).unwrap();
    };
    assert_eq!(phone.run(others), as_it_was, "what else a host calls says nothing of 调频");
    let told = phone.run(|t| {
        others(t);
        t.set_options("HIGH", &options(&FREQ)).unwrap();
    });
    assert_eq!(told, (None, first(true), true));
    assert_eq!(phone.run(|t| t.set_options("HIGH", &[]).unwrap()), told, "once");
}

#[test]
fn an_old_first_goes_where_the_order_by_use_was_off_though_the_settings_are_the_defaults() {
    let phone = Phone::new("old-order-off");
    record_of_073(&phone.user);
    assert_eq!(phone.run(|t| t.set_options("HIGH", &[]).unwrap()), (None, None, true));
}

// a restore's settings are stored and its learning waits for the next start, which takes it in before any setting is told
#[test]
fn a_restored_old_first_waits_for_the_settings_restored_with_it() {
    let old = Phone::new("old-order-copied");
    record_of_073(&old.user);
    let copy = old.user.join("copy");
    old.run(|t| t.export_words(&copy).map(drop).unwrap());
    let phone = Phone::new("old-order-restored");
    assert_eq!(phone.run(|t| t.set_options("HIGH", &[]).unwrap()), (None, None, true));
    let stash = phone.user.join("learn.restore/1");
    let stashed = || {
        std::fs::create_dir_all(&stash).unwrap();
        std::fs::copy(&copy, stash.join("learning.fxlb")).unwrap();
    };
    stashed();
    assert_eq!(phone.run(|_| ()), (None, None, true));
    assert!(stash.exists(), "waits for the next start too");
    assert_eq!(phone.run(|t| t.set_options("HIGH", &options(&FREQ)).unwrap()), (None, first(true), true));
    assert!(!stash.exists());

    // a clear of everything takes one waiting with it: told after, it would bring back what was cleared
    stashed();
    let cleared = phone.run(|t| {
        assert!(t.clear_learned(true).unwrap());
        assert!(!stash.exists());
        t.set_options("HIGH", &options(&FREQ)).unwrap();
    });
    assert_eq!(cleared, (None, None, true));
}

// the notice [t]'s input method is due, asked in an incognito field first
fn told(t: &mut Typist, im: &str) -> bool {
    t.set_method(im, true).unwrap();
    assert!(!t.take_order_notice(false).unwrap(), "{im}: in an incognito field");
    t.take_order_notice(true).unwrap()
}

/// What a phone upgraded with [stored] is told: opened, killed before any of it is told, then in each of [ims] in turn.
fn notices(name: &str, old: bool, stored: &[(&str, &str)], ims: &[&str]) -> Vec<bool> {
    let phone = Phone::new(name);
    if old {
        record_of_073(&phone.user);
    }
    phone.run(|t| t.set_options("HIGH", &options(stored)).unwrap());
    let mut out = Vec::new();
    phone.run(|t| {
        t.set_options("HIGH", &options(stored)).unwrap();
        out.extend(ims.iter().map(|im| told(t, im)));
    });
    phone.run(|t| {
        t.set_options("HIGH", &options(stored)).unwrap();
        assert!(ims.iter().all(|im| !told(t, im)), "{name}: told again");
    });
    out
}

// @Uat("TBL-110")
#[test]
fn a_table_whose_order_changed_for_its_user_is_told_of_once_where_it_is_used() {
    let all = [im::PINYIN, im::CANGJIE, im::WUBI, im::WUBI, im::STROKE];
    assert_eq!(notices("notice", true, &[], &all), [false, false, true, false, false]);
    assert_eq!(notices("notice-on", true, &FREQ, &all), [false; 5], "its order by use was on");
    assert_eq!(notices("notice-new", false, &[], &all), [false; 5], "a new install");
    let strokes = [("Wubi/OrderPolicy", "Freq"), ("Stroke/OrderPolicy", "No")];
    assert_eq!(notices("notice-strokes", true, &strokes, &[im::WUBI, im::STROKE, im::STROKE]), [false, true, false]);
}

// @Uat("TBL-103")
#[test]
fn a_restored_backup_of_073_tells_of_the_order_where_the_table_is_first_used() {
    let old = Phone::new("notice-copied");
    record_of_073(&old.user);
    let copy = old.user.join("copy");
    old.run(|t| t.export_words(&copy).map(drop).unwrap());
    let restored = |name: &str, used: bool, stored: &[(&str, &str)]| {
        let phone = Phone::new(name);
        if used {
            record_of_073(&phone.user);
        }
        phone.run(|t| {
            t.set_options("HIGH", &options(stored)).unwrap();
            assert_eq!(told(t, im::WUBI), used && stored.is_empty(), "{name}: its own upgrade");
        });
        let stash = phone.user.join("learn.restore/1");
        std::fs::create_dir_all(&stash).unwrap();
        std::fs::copy(&copy, stash.join("learning.fxlb")).unwrap();
        // taken in by a start that is killed before anything is shown
        phone.run(|t| t.set_options("HIGH", &options(stored)).unwrap());
        assert!(!stash.exists(), "{name}");
        let mut out = Vec::new();
        for _ in 0..2 {
            phone.run(|t| {
                t.set_options("HIGH", &options(stored)).unwrap();
                out.extend([im::PINYIN, im::STROKE, im::WUBI].map(|im| told(t, im)));
            });
        }
        out
    };
    assert_eq!(restored("notice-restored", false, &[]), [false, false, true, false, false, false], "once");
    assert_eq!(restored("notice-restored-on", false, &FREQ), [false; 6], "its order by use was on");
    assert_eq!(restored("notice-restored-used", true, &[]), [false; 6], "told on this phone before");
}

// @Uat("TBL-110")
#[test]
fn the_notice_waits_while_the_habits_are_off() {
    let phone = Phone::new("notice-habits");
    record_of_073(&phone.user);
    phone.run(|t| {
        assert!(!told(t, im::WUBI), "before the settings");
        t.set_options("HIGH", &[]).unwrap();
        t.set_use_habits(false).unwrap();
        assert!(!told(t, im::WUBI));
        t.set_use_habits(true).unwrap();
        assert!(told(t, im::WUBI));
    });
}

#[test]
fn a_clear_of_everything_killed_half_way_is_finished_at_the_next_start_and_then_is_done() {
    let phone = Phone::new("clear-killed");
    let words = |t: &Typist| [WordKind::Added, WordKind::Blocked].map(|k| t.user_words(k).unwrap().len());
    let put = |t: &Typist| {
        t.put_word("甜王", "tian wang", false).unwrap();
        t.put_word("酸王", "suan wang", true).unwrap();
        assert_eq!(words(t), [1, 1]);
    };
    phone.run(|t| {
        assert!(t.clear_learned(true).unwrap());
        put(t);
    });
    phone.run(|t| assert_eq!(words(t), [1, 1], "a clear done leaves nothing to do"));
    // as a kill between the record and the lists left it
    std::fs::write(phone.user.join("learn.clearing"), "all\n").unwrap();
    phone.run(|t| {
        assert_eq!(words(t), [0, 0]);
        put(t);
    });
    phone.run(|t| assert_eq!(words(t), [1, 1]));
}

// 98's learning is filed apart from 86's
// @Uat("TBL-110")
#[test]
fn the_notice_is_of_the_wubi_typed_with() {
    for (used, now, told_of) in
        [(im::WUBI98, "98", true), (im::WUBI98, "86", false), (im::WUBI, "86", true), (im::WUBI, "98", false)]
    {
        let name = format!("notice-{used}-{now}");
        let phone = Phone { pack: full_pack(&name, true), user: scratch(&format!("{name}-user")) };
        record_of_073_in(&phone.user, used);
        phone.run(|t| {
            t.set_options("HIGH", &options(&[("WubiVersion", now)])).unwrap();
            assert_eq!(told(t, im::WUBI), told_of, "{used} used, {now} now");
        });
    }
}
