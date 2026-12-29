// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! 联想: what is offered after a commit, in the order of the user's picks, and the word it is learned after.

use crate::typist::{Learner, Lexicon, agree, few_words, lexicon, shown};
use std::rc::Rc;
use youmo_engine::data::NO_WORD;
use youmo_engine::lattice::{
    CharReadings, CoarseWords, ModelScores, PREDICTOR_LIMIT, PREDICTOR_USER_WEIGHT, Predictor, TextWords,
    char_readings_of,
};
use youmo_engine::learn::habit_ranker::Tier;
use youmo_engine::learn::{Code, Habits, Off, Row, Words};
use youmo_engine::session::predictions::{Gone, ModelWords, Parts, Predictions, WORDS_KEPT};
use youmo_engine::session::{Action, Clock, Offer, Session, UserSide, prediction_order};
use youmo_engine::text::{Text, lossy, u16s};
use youmo_engine::user::UserModel;

// how often a word or phrase is put in after another before it is offered there
const PAIRS: usize = 3;

/// 联想 over a lexicon as a table or handwriting keeps it, the user's picks learned.
struct Foretelling {
    l: Learner,
    user: UserSide<'static>,
    words: ModelWords<'static>,
    readings: CharReadings,
    p: Predictions,
    learning: bool,
    coarse: Option<CoarseWords>,
    // whether the sentence model is there
    predicts: bool,
}

impl Foretelling {
    fn new(of: Lexicon) -> Self {
        let l = Learner::new(of);
        let model = UserModel::new(&of.data.dictionary, &of.data.vocabulary, Some(of.index), None, false);
        Foretelling {
            user: UserSide::learning(model, l.log.clone()),
            words: TextWords::new(&of.data.model, of.index, ModelScores(&of.data.model)),
            readings: char_readings_of(&of.data.dictionary, &of.data.vocabulary),
            p: Predictions::default(),
            learning: true,
            coarse: None,
            predicts: true,
            l,
        }
    }

    fn with<T>(&mut self, f: impl FnOnce(&mut Predictions, &mut Parts) -> T) -> T {
        self.user.settle();
        let data = self.l.lexicon.data;
        let mut predictor = Predictor {
            model: &data.model,
            vocabulary: &data.vocabulary,
            dictionary: Some(&data.dictionary),
            user: Some(&self.user.model),
            user_weight: PREDICTOR_USER_WEIGHT,
            coarse: self.coarse.as_ref(),
            char_readings: &self.readings,
            after: Text::new(),
        };
        let mut parts = Parts {
            predictor: self.predicts.then_some(&mut predictor),
            words: Some(&self.words),
            user: Some(&self.user.model),
            habits: &*self.l.habits,
            simplify: &|t| t.to_vec(),
            learning: self.learning,
        };
        f(&mut self.p, &mut parts)
    }

    fn offered(&self) -> Vec<String> {
        self.p.offered.iter().map(|c| c.text.clone()).collect()
    }

    /// [text] put in, and what follows it.
    fn after(&mut self, text: &str) -> Vec<String> {
        self.p.wrote(&u16s(text), None, self.learning);
        self.predict()
    }

    fn predict(&mut self) -> Vec<String> {
        self.with(|p, parts| p.predict(parts));
        self.offered()
    }

    fn pick(&mut self, index: i32) -> Option<String> {
        let picked = self.with(|p, parts| p.pick(parts, index)).map(|t| lossy(&t));
        self.with(|p, parts| p.predict(parts));
        picked
    }

    // [text] picked after 你
    fn take(&mut self, text: &str) {
        self.p.forget_before();
        let all = self.after("你");
        let at = all.iter().position(|t| t == text).unwrap_or_else(|| panic!("{text} in {all:?}"));
        self.pick(at as i32);
    }

    fn offers(&mut self, index: i32) -> Vec<Offer> {
        self.with(|p, parts| p.offers(parts, index, true, &|_| true)).iter().collect()
    }

    fn word_before(&mut self) -> String {
        lossy(&self.with(|p, parts| p.word_before(parts)))
    }

    fn before(&self) -> String {
        lossy(&self.p.before)
    }

    fn tier(&self, index: i32) -> Option<Tier> {
        self.p.why(true, index).unwrap().tier
    }

    // [text] put in whole [n] times, under keys that say nothing
    fn used_whole(&mut self, n: usize, text: &str) {
        for _ in 0..n {
            self.l.log.lock().unwrap().record(vec![whole_row("hw", "", "", text, "")], &[], &[]);
        }
    }
}

fn whole_row(kind: &str, keys: &str, prev: &str, text: &str, reading: &str) -> Row {
    Row {
        flags: Row::PICK | Row::WHOLE,
        code: Code::new(u16s(kind), u16s(keys)),
        prev: u16s(prev),
        words: Words::of(u16s(text), u16s(reading)),
        how: b'A' as u16,
        origin: Row::DICTIONARY,
        shown: Text::new(),
    }
}

// after 你: 好 吗 呀 啊 你们, likeliest first; 们 after nothing
fn you() -> Foretelling {
    let words = [
        ("你", -2.0, "ni"),
        ("我", -2.0, "wo"),
        ("好", -2.5, "hao"),
        ("吗", -3.0, "ma"),
        ("呀", -3.0, "ya"),
        ("啊", -3.0, "a"),
        ("们", -3.0, "men"),
        ("你们", -3.0, "ni men"),
    ];
    let after = [("你", "好", -0.5), ("你", "吗", -1.0), ("你", "呀", -1.5), ("你", "啊", -2.0), ("你", "你们", -2.5)];
    Foretelling::new(lexicon(&words, &after))
}

// 山 after 高, then 人 where the user put it
fn high() -> Foretelling {
    let words =
        [("人", -2.0, "ren"), ("山", -3.0, "shan"), ("高", -3.0, "gao"), ("话", -3.0, "hua"), ("天", -2.5, "tian")];
    Foretelling::new(lexicon(&words, &[("高", "山", -0.2)]))
}

const MODELS: [&str; 5] = ["好", "吗", "呀", "啊", "你们"];

#[test]
fn a_word_picked_goes_before_those_never_picked_and_first_once_picked_twice_running() {
    let mut f = you();
    assert_eq!(f.after("你"), MODELS);
    assert!((0..5).all(|i| f.tier(i) == Some(Tier::Dictionary)));
    f.take("啊");
    f.p.forget_before();
    assert_eq!(f.after("你"), ["好", "啊", "吗", "呀", "你们"]);
    assert_eq!(f.tier(1), Some(Tier::Used));
    f.take("啊");
    f.p.forget_before();
    assert_eq!(f.after("你"), ["啊", "好", "吗", "呀", "你们"]);
    assert_eq!(f.tier(0), Some(Tier::FirstHere));
    // there is no more before than the word it follows
    f.p.forget_before();
    f.p.wrote(&u16s("我"), None, true);
    assert_eq!(f.after("你"), ["啊", "好", "吗", "呀", "你们"]);
    f.p.forget_before();
    assert!(!f.after("我").contains(&"啊".to_string()));
}

#[test]
fn the_first_picked_between_starts_the_run_again_and_the_more_used_goes_first() {
    for (picks, order) in [
        (&["啊", "好", "啊"][..], ["好", "啊", "吗", "呀", "你们"]),
        (&["呀", "好", "啊", "好", "啊", "好"], ["好", "啊", "呀", "吗", "你们"]),
    ] {
        let mut f = you();
        for p in picks {
            f.take(p);
        }
        f.p.forget_before();
        assert_eq!(f.after("你"), order, "{picks:?}");
    }
}

/// 们 picked after 你 once, offered then by what the user typed: out again where it is turned off or blocked.
#[test]
fn a_word_picked_that_is_no_longer_offered_is_put_back() {
    let mut f = you();
    let log = f.l.log.clone();
    log.lock().unwrap().record(vec![prediction_order::row(&u16s("们"), &u16s("你"), &u16s("好"))], &[], &[]);
    assert_eq!(f.after("你"), ["好", "们", "吗", "呀", "啊", "你们"]);
    assert_eq!(f.tier(1), Some(Tier::Used));
    f.user.model.set_predictions_off(Box::new(|prev, next| prev == u16s("你") && next == u16s("们")));
    assert_eq!(f.predict(), MODELS);
    f.user.model.set_predictions_off(Box::new(|_, _| false));
    assert_eq!(f.predict().len(), 6);
    f.user.model.block(&youmo_engine::user::Entry::new(u16s("们"), crate::typist::ids("men")));
    assert_eq!(f.predict(), MODELS);
}

// as a session that knows its words asks: what follows 你, learned after [learned_after]
fn offer(f: &mut Foretelling, learned_after: &str, habits: &dyn Habits) -> (String, Vec<String>) {
    let index = f.l.lexicon.index;
    f.with(|_, parts| {
        let id = |t: &[u16]| index.find(t);
        let (you, learned) = (id(&u16s("你")), id(&u16s(learned_after)));
        let predictor = parts.predictor.as_deref_mut().unwrap();
        let o = prediction_order::offer(predictor, &id, habits, NO_WORD, you, learned, &mut || NO_WORD, &[], &[]);
        (lossy(&o.after), o.candidates.iter().map(|c| c.text.clone()).collect())
    })
}

#[test]
fn a_word_put_back_after_the_whole_word_is_turned_off_after_it() {
    let mut f = you();
    let habits = f.l.habits.clone();
    f.l.log.lock().unwrap().record(vec![prediction_order::row(&u16s("们"), &u16s("你们"), &u16s("好"))], &[], &[]);
    let (after, all) = offer(&mut f, "你们", &*habits);
    assert!(after == "你们" && all.contains(&"们".to_string()), "{all:?}");
    f.user.model.set_predictions_off(Box::new(|prev, next| prev == u16s("你们") && next == u16s("们")));
    let (after, all) = offer(&mut f, "你们", &*habits);
    assert!(after == "你们" && !all.contains(&"们".to_string()), "{all:?}");
}

#[test]
fn nothing_learned_ranks_nothing() {
    let mut f = you();
    f.take("啊");
    f.take("啊");
    assert_eq!(offer(&mut f, "", &Off).1, MODELS);
    // more than the predictor's own page is ranked, so one picked from the second page is too
    const { assert!(prediction_order::RANKED > PREDICTOR_LIMIT) };
}

/// 你们, put in twice where it was no word of the dictionary's.
#[test]
fn a_word_of_the_users_goes_before_the_models_never_picked() {
    let mut f = you();
    for _ in 0..2 {
        let row = Row { origin: Row::NONE, ..whole_row("qp", "nimen", "", "你们", "ni men") };
        f.l.log.lock().unwrap().record(vec![row], &[], &[]);
    }
    assert_eq!(f.after("你"), ["好", "你们", "吗", "呀", "啊"]);
}

#[test]
fn a_word_put_in_after_another_three_times_is_offered_though_the_model_lacks_it() {
    let mut f = you();
    for (n, offered) in [(1, false), (2, false), (PAIRS, true)] {
        let typed = whole_row("qp", "men", "你", "们", "men");
        f.l.log.lock().unwrap().record(vec![typed], &[], &[]);
        f.p.forget_before();
        assert_eq!(f.after("你").contains(&"们".to_string()), offered, "{n}");
    }
    // written, with no reading
    for _ in 0..PAIRS {
        f.l.log.lock().unwrap().record(vec![whole_row("hw", "们", "我", "们", "")], &[], &[]);
    }
    f.p.forget_before();
    assert_eq!(f.after("我"), ["们"]);
}

#[test]
fn the_rest_of_a_phrase_goes_before_the_words_but_not_before_one_put_first_there() {
    let mut f = you();
    f.used_whole(PAIRS, "你好呀");
    assert_eq!(f.after("你"), ["好呀", "好", "吗", "呀", "啊", "你们"]);
    assert_eq!(lossy(&f.p.why(true, 0).unwrap().whole), "你好呀");
    assert!(f.p.why(true, 1).unwrap().whole.is_empty());
    for first in [["好呀", "好", "啊"], ["啊", "好呀", "好"]] {
        f.take("啊");
        f.p.forget_before();
        assert_eq!(f.after("你")[..3], first);
    }
    // a word of its text once, as the phrase
    let mut f = you();
    f.used_whole(PAIRS, "你你们");
    assert_eq!(f.after("你"), ["你们", "好", "吗", "呀", "啊"]);
    assert_eq!(lossy(&f.p.why(true, 0).unwrap().whole), "你你们");
}

// @Uat("PY-37")
#[test]
fn a_coarse_word_is_offered_neither_whole_nor_in_two_till_the_user_puts_it_in() {
    let mut f = you();
    let index = f.l.lexicon.index;
    let list = || {
        let words = CoarseWords::of(&["好".into(), "你吗".into()], |w| index.find(&u16s(w)));
        Some(words.with_alone(&["呀".into()]))
    };
    f.coarse = list();
    // 呀 coarse only alone: alone is how it would be offered
    assert_eq!(f.after("你"), ["啊", "你们"]);
    // 吗 put in after 你 often enough is theirs, 你吗 or not
    f.coarse = None;
    for _ in 0..PAIRS {
        let at = f.after("你").iter().position(|t| t == "吗").unwrap();
        f.pick(at as i32);
    }
    f.coarse = list();
    assert_eq!(f.after("你"), ["吗", "啊", "你们"]);
    // and 呀 once typed
    f.l.log.lock().unwrap().record(vec![whole_row("qp", "ya", "", "呀", "ya")], &[], &[]);
    assert!(f.after("你").contains(&"呀".to_string()));
}

#[test]
fn a_prediction_picked_is_learned_after_the_word_it_follows() {
    let mut f = high();
    assert_eq!(f.after("高")[0], "山");
    assert_eq!(f.pick(0).as_deref(), Some("山"));
    assert_eq!((lossy(&f.p.last_entry.as_ref().unwrap().text), f.before()), ("山".into(), "高山".into()));
    let code = prediction_order::code(&u16s("高"));
    assert_eq!(f.l.habits.uses(&code, &prediction_order::words(&u16s("山"))), 1);
    let log = f.l.log.lock().unwrap();
    let pairs: Vec<_> = log.state().pairs.keys().map(|p| (lossy(&p.prev), lossy(&p.next))).collect();
    assert_eq!(pairs, [("高".to_string(), "山".to_string())]);
}

/// The word it was offered after, though what is before the cursor went on since.
#[test]
fn why_a_prediction_is_there_names_the_word_it_was_offered_after() {
    let mut f = high();
    f.after("高");
    f.p.wrote(&u16s("山"), None, true);
    assert_eq!(f.p.why(true, 0).unwrap().code, Some(prediction_order::code(&u16s("高"))));
}

/// A message sent: its text still scores.
#[test]
fn a_field_cleared_has_no_word_before_until_something_is_put_in() {
    let mut f = high();
    f.p.learn_from(true);
    f.p.go_on_from(&u16s("高山"), true);
    assert_eq!((f.word_before(), f.before()), (String::new(), "高山".into()));
    f.p.deleted();
    assert_eq!((f.word_before(), f.before()), (String::new(), "高".into()));
    f.p.wrote(&u16s("山"), None, true);
    assert_eq!(f.word_before(), "山");
    f.p.learn_from(true);
    f.p.learn_from(false);
    f.p.go_on_from(&u16s("高"), true);
    assert_eq!(f.word_before(), "高");
}

#[test]
fn a_tap_past_the_offer_puts_in_nothing_and_the_offer_taken_away_keeps_the_word_before() {
    let mut f = high();
    let offered = f.after("高");
    assert_eq!(f.pick(offered.len() as i32), None);
    assert_eq!((f.offered(), f.before()), (offered, "高".into()));
    f.pick(0);
    f.p.unoffer();
    assert!(f.offered().is_empty());
    assert_eq!(lossy(&f.p.last_entry.as_ref().unwrap().text), "山");
}

#[test]
fn the_text_before_never_starts_in_the_middle_of_a_pair() {
    let mut f = high();
    let halves = |t: &[u16]| (0xDC00..0xE000).contains(&t[0]);
    f.p.go_on_from(&u16s(&format!("x😀{}", "a".repeat(127))), true);
    assert!(!halves(&f.p.before));
    // learning off, no more than the words it may go on from, and nothing a sentence is read after
    f.learning = false;
    f.p.go_on_from(&u16s(&format!("x😀{}", "a".repeat(WORDS_KEPT - 1))), false);
    assert!(!halves(&f.p.before) && f.p.before.len() < WORDS_KEPT);
    assert!(f.p.context(false).is_empty());
    assert!(f.after("高").is_empty());
}

// @Uat("PY-433")
#[test]
fn what_the_app_typed_is_learned_after_only_where_the_session_kept_its_text() {
    for (kept, cleared) in [(true, false), (false, true)] {
        let mut f = high();
        f.p.wrote(&u16s("高"), None, true);
        if kept {
            f.p.wrote(&u16s(","), None, true);
        } else {
            f.p.forget_before();
        }
        f.p.rank_after(&u16s("高，"), true);
        f.p.deleted();
        assert_eq!((f.p.before.clone(), f.p.cleared), (u16s("高"), cleared), "kept: {kept}");
    }
}

#[test]
fn a_space_after_chinese_ranks_as_a_comma_and_is_kept_as_typed() {
    let mut f = high();
    f.p.go_on_from(&u16s("高 "), true);
    assert_eq!((f.p.context(true), f.p.ranked_after(), f.p.before.clone()), (u16s("高，"), u16s("高，"), u16s("高 ")));
}

#[test]
fn without_a_model_nothing_is_offered() {
    let mut f = high();
    f.predicts = false;
    assert!(f.after("高").is_empty());
    f.p.forget_before();
    assert!(f.before().is_empty());
}

#[test]
fn what_the_app_deleted_is_no_longer_before() {
    let mut f = high();
    f.after("😀高");
    assert_eq!(f.pick(0).as_deref(), Some("山"));
    f.p.deleted();
    assert!(f.p.last_entry.is_none());
    let mut left = vec![f.before()];
    for _ in 0..3 {
        f.p.deleted();
        left.push(f.before());
    }
    assert_eq!(left, ["😀高", "😀", "", ""]);
}

#[test]
fn a_long_press_forgets_what_was_learned_of_a_prediction_or_blocks_it() {
    let mut f = high();
    f.after("高");
    assert_eq!(f.offers(0), [Offer::Block]);
    let press = |f: &mut Foretelling, offer: Offer| {
        let (mut forgotten, mut blocked) = (Vec::new(), Vec::new());
        let gone = f.with(|p, parts| p.press(parts, 0, offer, true, &|_| true));
        let done = gone.is_some();
        match gone {
            Some(Gone::Word(t)) => {
                forgotten.push(lossy(&t));
                f.l.habits.forget(&t);
            }
            Some(Gone::Blocked(e)) => blocked.push(lossy(&e.text)),
            Some(Gone::Phrase) | None => {}
        }
        f.with(|p, parts| p.predict(parts));
        (done, forgotten, blocked)
    };
    assert_eq!(press(&mut f, Offer::Forget), (false, vec![], vec![]));
    f.pick(0);
    f.p.forget_before();
    f.after("高");
    assert_eq!(f.offers(0), [Offer::Forget, Offer::Block]);
    assert_eq!(press(&mut f, Offer::Forget), (true, vec!["山".to_string()], vec![]));
    assert_eq!(f.offers(0), [Offer::Block]);
    assert_eq!(press(&mut f, Offer::Block), (true, vec![], vec!["山".to_string()]));
    // nothing is kept in a password's field: forgetting and blocking record the word
    f.learning = false;
    assert!(f.offers(0).is_empty());
    assert!(!press(&mut f, Offer::Block).0);
    // one the input method could not block, and one with no way to
    f.learning = true;
    assert!(f.with(|p, parts| p.offers(parts, 0, true, &|t| t.len() >= 2)).is_empty());
    assert!(f.with(|p, parts| p.offers(parts, 0, false, &|_| true)).is_empty());
}

#[test]
fn a_phrase_used_whole_three_times_goes_on_after_its_start() {
    let mut f = high();
    f.used_whole(PAIRS - 1, "高山人天");
    assert!(!f.after("高").contains(&"山人天".to_string()));
    f.used_whole(1, "高山人天");
    assert_eq!(f.predict()[0], "山人天");
    let why = f.p.why(true, 0).unwrap();
    assert_eq!((lossy(&why.whole), why.uses), ("高山人天".into(), PAIRS as i32));
    assert_eq!(f.offers(0), [Offer::Forget]);
    // picked, it is used whole once more
    assert_eq!(f.pick(0).as_deref(), Some("山人天"));
    assert_eq!(f.before(), "高山人天");
    let count = |f: &Foretelling| f.l.log.lock().unwrap().state().phrases.get(&u16s("高山人天")).map(|c| c.count);
    assert_eq!(count(&f), Some(PAIRS as i32 + 1));
}

#[test]
fn no_phrase_goes_on_where_nothing_is_learned_or_nothing_is_before() {
    let mut f = high();
    f.used_whole(PAIRS, "高山人天");
    let mut rests = |last: &str, learning: bool| -> Vec<String> {
        f.learning = learning;
        let found = f.with(|p, parts| p.continued(parts, &u16s("高"), &u16s(last)));
        found.iter().map(|c| lossy(&c.rest)).collect()
    };
    assert_eq!(rests("高", true), ["山人天"]);
    assert_eq!(rests("", true), [""; 0]);
    assert_eq!(rests("高", false), [""; 0]);
}

/// 龘 is no word of the model's: its phrase all the same, while it is what was put in last.
#[test]
fn a_phrase_goes_on_after_a_word_the_model_has_not() {
    let mut f = high();
    f.used_whole(PAIRS, "龘山人天");
    // a password's text is no word a phrase goes on after
    f.learning = false;
    f.p.wrote(&u16s("龘"), None, false);
    f.learning = true;
    assert!(f.predict().is_empty());
    assert_eq!(f.after("龘"), ["山人天"]);
    f.pick(0);
    assert_eq!(f.l.log.lock().unwrap().state().phrases.get(&u16s("龘山人天")).map(|c| c.count), Some(PAIRS as i32 + 1));
    f.p.go_on_from(&[], true);
    f.p.wrote(&u16s("龘"), None, true);
    f.p.deleted();
    assert!(f.predict().is_empty());
}

/// 空格选联想: not at once, so the space after the word just put in is a space.
// @Uat("PY-160")
#[test]
fn a_space_takes_the_first_prediction_shown_a_while_only_with_the_switch_on() {
    let typist = |on: bool| {
        let clock = Clock::shared();
        let at: Rc<Clock> = clock.clone();
        let mut s = Learner::new(few_words()).letters(|p| {
            p.prediction = true;
            p.space_picks_prediction = on;
            p.clock = clock;
        });
        s.keys("wo");
        let page = s.act(Action::Select(0));
        (s, page, at)
    };
    let rows = [
        ("off, the space is a space", false, 1000, false),
        ("shown a while, it is taken", true, 1000, true),
        ("a space right after the word is a space, not a code", true, 100, false),
    ];
    agree(rows.map(|(why, on, wait, takes)| {
        let (mut s, page, clock) = typist(on);
        let marked = (shown(&page), page.space_picks, page.space_marks, page.space_picks_in, s.s.reads(' ' as u16));
        clock.uptime.set(clock.uptime.get() + wait);
        let space = s.key(' ');
        // one that takes nothing is the app's to put in, no code of a word
        let told = (lossy(&space.commit), lossy(&space.preedit), space.handled);
        // once: the next space is a space, what follows still shown
        let once = takes.then(|| {
            let read = s.s.reads(' ' as u16);
            (shown(&space), space.space_picks, space.space_marks, read, lossy(&s.key(' ').commit))
        });
        let (picks, picks_in) = if on { (0, 300) } else { (-1, 0) };
        let expected = (
            (vec!["再".to_string()], picks, on, picks_in, on),
            (if takes { "再" } else { "" }.to_string(), String::new(), takes),
            takes.then(|| (vec!["见".to_string()], -1, true, false, String::new())),
        );
        (why, (marked, told, once), expected)
    }));
    // one tapped: what follows it came just now
    let (mut s, _, clock) = typist(true);
    clock.uptime.set(1000);
    assert_eq!(shown(&s.act(Action::Select(0))), ["见"]);
    clock.uptime.set(1100);
    let space = s.key(' ');
    assert!(space.commit.is_empty() && space.preedit.is_empty() && !space.handled, "{space:?}");
}

// 匐 is in the model as a part of 匍匐 alone
#[test]
fn what_follows_a_word_begun_in_a_text_read_is_offered_and_filed_under_nothing() {
    for (cleared, read_to, filed) in [(false, 0, vec!["匍匐"]), (true, 0, vec!["匍匐"]), (true, 1, vec![])] {
        let words = [("匍匐", -3.0, "pu fu"), ("前进", -3.0, "qian jin")];
        let mut f = Foretelling::new(lexicon(&words, &[("匍匐", "前进", -0.2)]));
        f.p.go_on_from(&u16s("匍"), true);
        f.p.learn_from(cleared);
        f.p.read_only(1, read_to);
        assert_eq!(f.after("匐"), ["前进"], "cleared {cleared}, read to {read_to}");
        assert_eq!(f.pick(0).as_deref(), Some("前进"));
        let log = f.l.log.lock().unwrap();
        assert_eq!(
            log.state().pairs.keys().map(|p| lossy(&p.prev)).collect::<Vec<_>>(),
            filed,
            "cleared {cleared}, read to {read_to}"
        );
    }
}
