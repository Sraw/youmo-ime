// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! What is offered after a commit: a lone word's emoji, then what may follow (联想), and the space that takes one.

use super::*;

// 个 commits itself by g, 丗乭丗丘 and 仁 follow it
fn following() -> Dictionary {
    dictionary(&["g 个", "ab 人", "ab 丁", "kkkk 𠀾𠀾", "hhhh 话"])
}

fn naming(typist: &Typist, options: TableOptions, emoji: &'static [(&str, &[&str])]) -> Typing {
    let table = following();
    let mut parts = typist.parts(&table, options);
    let named = |t: &str| emoji.iter().find(|(w, _)| *w == t).map_or(Vec::new(), |(_, e)| e.to_vec());
    parts.language.as_mut().unwrap().emoji = Box::new(move |t| named(t).into_iter().map(str::to_string).collect());
    typist.with(&table, parts)
}

fn two_a_page() -> TableOptions {
    TableOptions { page_size: 2, ..TableOptions::wubi() }
}

fn all(t: &mut Typing) -> Vec<String> {
    t.session.candidates(0, 50).iter().map(|c| lossy(&c.text)).collect()
}

#[test]
fn an_emoji_takes_the_words_place_and_its_pick_stays_learned() {
    let typist = Typist::new();
    let mut t = naming(&typist, TableOptions::wubi(), &[("𠀾𠀾", &["📢"]), ("话", &["📢"])]);
    // the app deletes code points: 𠀾 is one of them, two units
    assert_eq!(lossy(&t.keys("kkkk").commit), "𠀾𠀾");
    let s = t.act(Action::Select(0));
    assert_eq!((lossy(&s.commit), s.delete_before), ("📢".into(), 2));

    t.keys("hhhh");
    assert_eq!(lossy(&t.act(Action::Select(0)).commit), "📢");
    t.delete(1);
    t.act(Action::Ink { piece: -1, reading: None });
    assert_eq!(typist.uses("hhhh", "话"), 1);
}

#[test]
fn a_prediction_past_the_emoji_is_picked_by_its_own_place_and_ends_their_offer() {
    let typist = Typist::new();
    let mut t = naming(&typist, two_a_page(), &[("个", &["🗻", "📏"])]);
    assert_eq!(lossy(&t.keys("g").commit), "个");
    let shown = all(&mut t);
    assert_eq!(shown[..4], ["🗻", "📏", "丗乭丗丘", "仁"]);
    let none = t.act(Action::Pick(shown.len() as i32));
    assert_eq!((none.commit.len(), none.delete_before, all(&mut t)), (0, 0, shown));
    let picked = t.act(Action::Pick(2));
    assert_eq!((lossy(&picked.commit), picked.delete_before), ("丗乭丗丘".into(), 0));
    assert!(!all(&mut t).iter().any(|c| c == "🗻" || c == "📏"));
}

#[test]
fn a_long_press_counts_the_emoji_first() {
    let one_a_page = || TableOptions { page_size: 1, ..TableOptions::wubi() };
    let typist = Typist::new();
    let table = following();
    let mut parts = typist.parts(&table, one_a_page());
    let language = parts.language.as_mut().unwrap();
    let forgotten = Rc::new(RefCell::new(Vec::new()));
    let to = forgotten.clone();
    language.forgotten = Box::new(move |t| to.borrow_mut().push(lossy(t)));
    language.emoji = Box::new(|_| vec!["🗻".into()]);
    let mut t = typist.with(&table, parts);
    t.keys("g");
    assert_eq!(texts(&t.act(Action::NextPage).candidates), ["丗乭丗丘"]);
    assert_eq!(lossy(&t.act(Action::Select(0)).commit), "丗乭丗丘");
    t.act(Action::Reset);
    t.keys("g");
    assert_eq!((t.session.offers(0), t.session.offers(1).has(Offer::Forget)), (Offers::NONE, true));
    let why = t.session.why(1);
    let mut plain = naming(&typist, one_a_page(), &[]);
    plain.keys("g");
    assert!(why.is_some());
    assert_eq!(why, plain.session.why(0));
    t.act(Action::Forget(1));
    assert_eq!(*forgotten.borrow(), ["丗乭丗丘"]);
}

#[test]
fn a_prediction_blocked_is_the_one_pressed_and_only_where_the_table_could_block_it() {
    for (blockable, emoji, blocked) in
        [(true, true, vec!["丗乭丗丘"]), (true, false, vec!["丗乭丗丘"]), (false, false, vec![])]
    {
        let typist = Typist::new();
        let table = following();
        let mut parts = typist.parts(&table, TableOptions::wubi());
        parts.shared = Rc::new(Given { blockable, ..Given::default() });
        let language = parts.language.as_mut().unwrap();
        let told = Rc::new(RefCell::new(Vec::new()));
        let to = told.clone();
        language.block = Some(Box::new(move |e| to.borrow_mut().push(lossy(&e.text))));
        language.emoji = Box::new(move |_| if emoji { vec!["🗻".into()] } else { vec![] });
        let mut t = typist.with(&table, parts);
        t.keys("g");
        let at = i32::from(emoji);
        assert_eq!(t.session.offers(at).has(Offer::Block), blockable);
        t.act(Action::Block(at));
        assert_eq!(*told.borrow(), blocked);
    }
}

#[test]
fn a_key_ending_a_code_on_a_page_an_emoji_starts_commits_the_first_reading() {
    let typist = Typist::new();
    let table = dictionary(&["a 工", "a 戈", "aa 式"]);
    let mut parts = typist.parts(&table, TableOptions { page_size: 3, ..TableOptions::wubi() });
    parts.language.as_mut().unwrap().emoji =
        Box::new(|t| if t == "工" { vec!["🔧".into(), "🛠️".into(), "⚒️".into()] } else { vec![] });
    let mut t = typist.with(&table, parts);
    t.keys("a");
    assert_eq!(texts(&t.act(Action::NextPage).candidates)[0], "🛠️");
    assert_eq!(lossy(&t.keys(",").commit), "工");
}

#[test]
fn a_key_that_ends_what_may_follow_shows_the_first_page_again() {
    let typist = Typist::new();
    let mut t = typist.session(&following(), TableOptions { page_size: 1, ..TableOptions::wubi() });
    assert!(t.keys("g").predicting);
    assert!(t.act(Action::NextPage).has_previous_page);
    let back = t.act(Action::Backspace);
    assert_eq!((back.predicting, back.page, back.has_previous_page), (false, 0, false));
}

#[test]
fn a_space_takes_what_is_drawn_first_once_it_has_been_up_a_moment() {
    // (why, the switch, the wait before the space, committed); 个 waits for its space beside 高
    let rows = [
        ("off: a space as ever", false, 1000, (false, "")),
        ("on: the first", true, 1000, (true, "丗乭丗丘")),
        ("on, but they came just now", true, 100, (false, "")),
    ];
    let table = dictionary(&["g 个", "g 高"]);
    agree(rows.map(|(why, on, wait, (handled, commit))| {
        let options = TableOptions { space_picks_prediction: on, order_by_use: false, ..TableOptions::wubi() };
        let mut t = Typist::new().session(&table, options);
        let shown = t.keys("g ");
        let drawn = (shown.space_picks, shown.space_marks, shown.space_picks_in);
        assert_eq!(drawn, if on { (0, true, 300) } else { (-1, false, 0) }, "{why}");
        t.wait(wait);
        let s = t.act(Action::key(b' ' as u16));
        (why, (s.handled, lossy(&s.commit)), (handled, commit.to_string()))
    }));
}

#[test]
fn the_space_after_a_code_that_committed_itself_is_taken_within_a_second() {
    type Between = fn(&mut Typing);
    // (why, what comes between, whether the space is taken)
    let rows: [(&str, Between, bool); 6] = [
        ("at once", |_| {}, true),
        ("a second later", |t| t.wait(1000), true),
        ("later still: meant", |t| t.wait(1001), false),
        ("a second one", |t| assert!(t.act(Action::key(b' ' as u16)).handled), false),
        (
            "a Backspace between",
            |t| {
                t.act(Action::Backspace);
            },
            false,
        ),
        ("a key the app took for itself between", |t| t.session.passed_on(), false),
    ];
    let table = dictionary(&["wqiy 你"]);
    agree(rows.map(|(why, between, taken)| {
        let mut t = Typist::new().session(&table, TableOptions::wubi());
        assert_eq!(lossy(&t.keys("wqiy").commit), "你");
        between(&mut t);
        let s = t.act(Action::key(b' ' as u16));
        (why, (s.handled, s.commit.len()), (taken, 0))
    }));
}
