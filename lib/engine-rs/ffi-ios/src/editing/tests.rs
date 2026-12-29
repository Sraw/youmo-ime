use super::fake_field::{FakeField, Habits, look};
use super::*;
use std::cell::Cell;
use std::rc::Rc;

pub(super) fn at(before: &str, selected: &str, after: &str) -> Context {
    Context { before: units(before), selected: units(selected), after: units(after) }
}

/// The field started at [seen] a while ago, and its clock.
pub(super) fn field(seen: &Context) -> (Editing, Rc<Cell<i64>>) {
    let t = Rc::new(Cell::new(0));
    let clock = t.clone();
    let mut e = Editing::clocked(Box::new(move || clock.get()));
    e.start(seen);
    t.set(1000);
    (e, t)
}

/// The writes, `no` for a reply refused.
pub(super) fn said(edits: impl Into<Option<Vec<Write>>>) -> String {
    let Some(edits) = edits.into() else { return "no".into() };
    let one = |e: &Write| match e {
        Write::Insert(text) => format!("+{text}"),
        Write::Delete => "<".into(),
        Write::Move(by) => format!("@{by}"),
    };
    edits.iter().map(one).collect::<Vec<_>>().join(" ")
}

/// [seen] with the cursor back over its last character.
fn back(seen: &Context) -> Context {
    let mut moved = seen.clone();
    let last = String::from_utf16_lossy(&seen.before).graphemes(true).next_back().map_or(0, |g| units(g).len());
    let passed = moved.before.split_off(seen.before.len() - last);
    moved.after.splice(0..0, passed);
    moved
}

/// A look where one may be made, the app having just what [seen] shows; whether it found the engine's text.
pub(super) fn looks(e: &mut Editing, seen: &Context) -> bool {
    if e.may_look(seen) {
        let move_back = e.look(seen);
        assert!(matches!(move_back[..], [Write::Move(..0)]), "{move_back:?}");
        assert!(e.looked(Some(&back(seen))).is_some());
    }
    e.found()
}

/// The engine's reply after a look.
fn sure(e: &mut Editing, text: &str, delete: i32, seen: &Context) -> String {
    looks(e, seen);
    said(e.write(text, delete, seen))
}

#[test]
fn its_own_edits_are_not_moves_and_a_tap_is() {
    let (mut e, t) = field(&at("", "", ""));
    assert_eq!(said(e.write("你好", 0, &at("", "", ""))), "+你好");
    e.told(&at("你好", "", ""), News::Text);
    assert_eq!(e.told(&at("你好", "", ""), News::Text), Told::Own);
    t.set(2000);
    // mid-word, then a selection
    assert_eq!(e.told(&at("你", "", "好"), News::Text), Told::Moved);
    assert_eq!(e.told(&at("你", "", "好"), News::Text), Told::Own);
    assert_eq!(e.told(&at("", "你", "好"), News::Text), Told::Moved);
}

#[test]
fn text_in_place_of_a_press_takes_a_selection_alone() {
    let (mut e, _) = field(&at("a👍", "👍", ""));
    assert_eq!(said(e.replace("(", "👍", &at("a👍", "👍", ""))), "+(");
    assert_eq!(e.field(), at("a👍(", "", ""));
}

#[test]
fn englishs_word_is_typed_and_corrected_in_the_field() {
    let (mut e, t) = field(&at("x ", "", ""));
    let mut seen = at("x ", "", "");
    let mut reply = |commit: &str, typed: &str, delete: i32, after: &str, ms: i64| {
        t.set(t.get() + ms);
        if !commit.is_empty() || delete > 0 {
            looks(&mut e, &seen);
        }
        let edits = said(e.reply(commit, typed, delete, &[], &seen));
        seen = at(after, "", "");
        edits
    };
    assert_eq!(reply("", "t", 0, "x t", 100), "+t");
    assert_eq!(reply("", "te", 0, "x te", 100), "+e");
    assert_eq!(reply("", "teh", 0, "x teh", 100), "+h");
    assert_eq!(reply("the ", "", 0, "x the ", 100), "< < +he ");
    // Backspace takes the correction back, the letters typed on
    assert_eq!(reply("", "teh", 4, "x teh", 100), "< < < +eh");
    assert_eq!(reply("", "te", 0, "x te", 100), "<");
    // committed as it is
    assert_eq!(reply("te", "", 0, "x te", 100), "");
    // corrected with no look: not deleted
    assert_eq!(reply("", "a", 0, "x tea", 100), "+a");
    assert_eq!(said(e.reply("b ", "", 0, &[], &at("x tea", "", ""))), "no");
}

#[test]
fn an_empty_key_mid_word_is_asked_for_like_any_other() {
    let (mut e, _) = field(&at("x ", "", ""));
    assert_eq!(said(e.reply("", "t", 0, &[], &at("x ", "", ""))), "+t");
    let english = youmo_engine::runtime::im::ENGLISH;
    let mark = e.ask(&at("x t", "", ""), english, Some("1"), None, true, true);
    assert_eq!(e.ask(&at("x t", "", ""), english, Some(""), None, true, true), mark);
}

#[test]
fn a_word_remembered_from_its_characters_is_there_already() {
    // the app spoke late, so none of it is surely the engine's
    let (mut e, t) = wrote(&at("", "", ""), "我", &at("我", "", ""));
    e.write("人", 0, &at("我", "", ""));
    t.set(3000);
    e.told(&at("我人", "", ""), News::Selection);
    assert_eq!(said(e.reply("我人", "", 2, &[], &at("我人", "", ""))), "");
    assert_eq!(said(e.reply("我们", "", 2, &[], &at("我人", "", ""))), "no");
}

#[test]
fn leaving_an_input_method_asks_for_nothing_of_its_last_text() {
    let hi = at("你好", "", "");
    let (mut e, t) = wrote(&at("", "", ""), "你好", &hi);
    t.set(3000);
    e.told(&hi, News::Selection);
    for im in ["engine-pinyin", "engine-wubi"] {
        assert_eq!(e.ask(&hi, im, None, None, true, true), Ready::Go, "{im}");
    }
    assert_eq!(e.ask(&at("", "", "你好"), "engine-pinyin", None, None, true, true), Ready::Reset);
}

#[test]
fn the_cursor_put_between_a_pair_is_its_own_move() {
    let (mut e, t) = field(&at("x", "", "y"));
    assert_eq!(said(e.write("“”", 0, &at("x", "", "y"))), "+“”");
    assert_eq!(e.back(1), 1);
    // the pair told first, then the move
    assert_ne!(e.told(&at("x“”", "", "y"), News::Text), Told::Moved);
    assert_eq!(e.told(&at("x“", "", "”y"), News::Selection), Told::Own);
    assert_eq!(said(e.write("好", 0, &at("x“", "", "”y"))), "+好");
    assert_eq!(e.told(&at("x“好", "", "”y"), News::Text), Told::Own);
    t.set(3000);
    assert_eq!(e.told(&at("x“好”", "", "y"), News::Selection), Told::Moved);
    // the engine takes back nothing across it, and there is nothing to go back over
    let (mut e, t) = field(&at("", "", ""));
    e.write("“”", 0, &at("", "", ""));
    e.back(1);
    t.set(2000);
    assert!(e.ready(&at("“", "", "”"), Deletes::Undo, false));
    let (mut e, _) = field(&at("", "", ""));
    assert_eq!(e.back(1), 0);
}

#[test]
fn a_selection_is_typed_over_or_deleted_whole() {
    let (mut e, _) = field(&at("a", "", "b"));
    assert_eq!(e.told(&at("", "a", "b"), News::Text), Told::Moved);
    // what it shares with the selection does not matter, nor does the engine delete beside one
    assert_eq!(said(e.write("ab", 1, &at("", "a", "b"))), "no");
    assert_eq!(said(e.write("ab", 0, &at("", "a", "b"))), "+ab");
    e.told(&at("ab", "", "b"), News::Text);
    assert_eq!(e.told(&at("a", "bb", ""), News::Text), Told::Moved);
    assert_eq!(said(e.backspace(&at("a", "bb", ""))), "<");
    e.told(&at("a", "", ""), News::Text);
    assert_eq!(e.told(&at("a", "", ""), News::Text), Told::Own);
    assert_eq!(e.field(), at("a", "", ""));
}

#[test]
fn a_backspace_takes_a_character_as_the_user_sees_it() {
    for one in ["😀", "👨\u{200d}👩\u{200d}👧", "👍🏽", "🇨🇳", "❤\u{fe0f}", "e\u{301}", "好"] {
        let full = format!("哈{one}");
        let (mut e, _) = field(&at(&full, "", "哈"));
        assert_eq!(said(e.backspace(&at(&full, "", "哈"))), "<");
        assert_eq!(e.field(), at("哈", "", "哈"), "{one}");
        // the next one before the field has shown the first
        assert_eq!(said(e.backspace(&at(&full, "", "哈"))), "<");
        assert_eq!(e.field(), at("", "", "哈"), "{one}");
    }
    // beside its like: no move of the cursor
    let (mut e, _) = field(&at("哈哈", "", "哈"));
    assert_eq!(said(e.backspace(&at("哈哈", "", "哈"))), "<");
    // nothing shown: the user's own Backspace all the same
    let (mut e, _) = field(&at("", "", ""));
    assert_eq!(said(e.backspace(&at("", "", ""))), "<");
}

#[test]
fn the_engine_deletes_only_what_it_wrote_and_the_field_shows() {
    let typed = |seen: &Context| {
        let (mut e, t) = field(&at("x ", "", ""));
        e.write("hi ", 0, &at("x ", "", ""));
        e.told(&at("x hi ", "", ""), News::Text);
        t.set(3000);
        sure(&mut e, ". ", 1, seen)
    };
    assert_eq!(typed(&at("x hi ", "", "")), "< +. ");
    // cut short, still shown
    assert_eq!(typed(&at(" ", "", "")), "no", "a window this small is not what was last shown: perhaps moved");
    // empty, elsewhere, another text, a selection
    for seen in [at("", "", ""), at("x ", "", "hi "), at("yy ", "", ""), at("x ", "hi ", "")] {
        assert_eq!(typed(&seen), "no", "{seen:?}");
    }
    // more than it wrote
    let (mut e, t) = field(&at("x ", "", ""));
    e.write("a", 0, &at("x ", "", ""));
    e.told(&at("x a", "", ""), News::Text);
    assert_eq!(sure(&mut e, "b", 2, &at("x a", "", "")), "no");
    assert_eq!(said(e.write("b", 0, &at("x a", "", ""))), "+b");
    // a digit past the engine came between
    e.told(&at("x ab", "", ""), News::Text);
    e.type_text("5", &at("x ab", "", ""));
    e.told(&at("x ab5", "", ""), News::Text);
    assert_eq!(sure(&mut e, "c", 1, &at("x ab5", "", "")), "no");
    assert_eq!(said(e.write("c", 0, &at("x ab5", "", ""))), "+c");
    // the user's deletion leaves the rest its own
    t.set(3000);
    e.write("de", 0, &at("x ab5c", "", ""));
    e.told(&at("x ab5cde", "", ""), News::Text);
    e.backspace(&at("x ab5cde", "", ""));
    e.told(&at("x ab5cd", "", ""), News::Text);
    assert_eq!(sure(&mut e, "", 2, &at("x ab5cd", "", "")), "< <");
}

#[test]
fn the_engine_never_deletes_part_of_a_character() {
    let family = "👨\u{200d}👩\u{200d}👧";
    let (mut e, _) = field(&at("", "", ""));
    e.write(&format!("{family}好"), 0, &at("", "", ""));
    let seen = at(&format!("{family}好"), "", "");
    assert_eq!(sure(&mut e, "", 2, &seen), "no");
    assert_eq!(said(e.write("", 6, &seen)), "< <");
    // what it wrote joined the user's character: not its own to take
    let (mut e, _) = field(&at("👍", "", ""));
    e.write("🏽", 0, &at("👍", "", ""));
    e.told(&at("👍🏽", "", ""), News::Text);
    assert_eq!(sure(&mut e, "", 1, &at("👍🏽", "", "")), "no");
}

#[test]
fn a_field_that_drops_a_space_keeps_its_letter() {
    let (mut e, t) = field(&at("", "", ""));
    e.write("word", 0, &at("", "", ""));
    e.told(&at("word", "", ""), News::Text);
    e.write(" ", 0, &at("word", "", ""));
    e.told(&at("word", "", ""), News::Text);
    assert_eq!(sure(&mut e, ".", 1, &at("word", "", "")), "no");
    assert_eq!(said(e.write(".", 0, &at("word", "", ""))), "+.");
    t.set(5000);
    e.told(&at("word.", "", ""), News::Text);
    assert_eq!(e.field(), at("word.", "", ""));
}

#[test]
fn states_passed_told_late_are_not_moves() {
    let (mut e, t) = field(&at("", "", ""));
    e.write("你", 0, &at("", "", ""));
    e.told(&at("", "", ""), News::Text);
    e.write("好", 0, &at("", "", ""));
    e.told(&at("", "", ""), News::Text);
    assert_eq!(e.told(&at("你", "", ""), News::Text), Told::Later(TOLD_WITHIN_MS + 1));
    assert_eq!(e.told(&at("你好", "", ""), News::Text), Told::Own);
    assert_eq!(e.told(&at("你", "", ""), News::Text), Told::Later(TOLD_WITHIN_MS + 1));
    // still so after the wait: the rest did not go in, and what is being typed stays
    t.set(1501);
    assert_eq!(e.told(&at("你", "", ""), News::Again), Told::Own);
    assert_eq!(e.field(), at("你", "", ""));
    assert_eq!(e.told(&at("", "", ""), News::Text), Told::Moved);
    // an app that never shows the text, long after
    e.write("吗", 0, &at("", "", ""));
    e.told(&at("", "", ""), News::Text);
    t.set(9000);
    assert_eq!(e.told(&at("", "", ""), News::Text), Told::Own);
    assert_eq!(said(e.write("a", 1, &at("", "", ""))), "no");
}

#[test]
fn a_field_cleared_by_its_app_is_moved() {
    let (mut e, _) = field(&at("", "", ""));
    e.write("你好", 0, &at("", "", ""));
    e.told(&at("你好", "", ""), News::Text);
    assert_eq!(e.told(&at("", "", ""), News::Text), Told::Moved);
    assert_eq!(said(e.write("a", 2, &at("", "", ""))), "no");
}

#[test]
fn text_cut_short_or_shown_longer_after_an_edit_is_its_own() {
    let (mut e, t) = field(&at("今天好", "", "后"));
    e.write("。", 0, &at("今天好", "", "后"));
    e.told(&at("今天好。", "", "后"), News::Text);
    assert_eq!(e.told(&at("好。", "", "后面"), News::Text), Told::Own);
    t.set(3000);
    // without an edit it is a move: 好。 also ends another line
    assert_eq!(e.told(&at("你好。", "", "后面"), News::Text), Told::Moved);
    // a deletion that brings the line before into what is shown
    let (mut e, _) = field(&at("b", "", ""));
    e.backspace(&at("b", "", ""));
    assert_eq!(e.told(&at("a。", "", ""), News::Text), Told::Later(TOLD_WITHIN_MS + 1));
}

#[test]
fn a_field_told_after_it_started_is_no_move() {
    let (mut e, t) = field(&at("", "", ""));
    e.start(&at("", "", ""));
    assert_eq!(e.told(&at("ab", "", "c"), News::Text), Told::Own);
    assert_eq!(e.field(), at("ab", "", "c"));
    t.set(3000);
    assert_eq!(e.told(&at("a", "", "bc"), News::Text), Told::Moved);
}

#[test]
fn an_app_rewriting_what_is_typed_is_taken_as_shown() {
    let shown = at("123-4", "", "");
    let (mut e, t) = wrote(&at("123", "", ""), "4", &shown);
    assert_eq!(sure(&mut e, "", 1, &shown), "no", "not surely its own");
    t.set(1501);
    assert_eq!(e.told(&shown, News::Again), Told::Own);
    assert_eq!(e.field(), shown);
    // the engine's 4 is not what is there
    assert!(!e.ready(&shown, Deletes::Nothing, true) && e.ready(&shown, Deletes::Nothing, false));
}

/// [text] written by the engine into [from], which then shows [to].
fn wrote(from: &Context, text: &str, to: &Context) -> (Editing, Rc<Cell<i64>>) {
    let (mut e, t) = field(from);
    e.write(text, 0, from);
    e.told(to, News::Text);
    (e, t)
}

#[test]
fn a_field_showing_no_text_resets_the_engine_before_the_key() {
    let none = at("", "", "");
    let (mut e, _) = wrote(&none, "the ", &none);
    assert_eq!(said(e.write("", 4, &none)), "no");
    let (mut e, t) = wrote(&none, "the ", &none);
    // what is being typed is not dropped for it
    let mut ready = |wanted| e.ready(&none, Deletes::Nothing, wanted);
    assert!(!ready(true) && ready(false) && !ready(false));
    assert_eq!(said(e.backspace(&none)), "<");
    t.set(3000);
    let (mut e, _) = wrote(&none, "the ", &at("the ", "", ""));
    assert_eq!(e.readiness(&at("the ", "", ""), Deletes::Last, false), Ready::Look);
    assert_eq!(sure(&mut e, "", 4, &at("the ", "", "")), "< < < <");
}

#[test]
fn a_field_showing_no_text_hands_the_engine_what_it_wrote_in_place_of_a_reset() {
    let none = at("", "", "");
    let (mut e, _) = wrote(&none, "the ", &none);
    assert_eq!(e.readiness(&none, Deletes::Nothing, false), Ready::Unseen("the ".into()));
    assert_eq!(e.readiness(&none, Deletes::Nothing, false), Ready::Go, "once");
    // where the engine would delete, still a reset
    let (mut e, _) = wrote(&none, "the ", &none);
    assert_eq!(e.readiness(&none, Deletes::Last, false), Ready::Reset);
}

#[test]
fn a_field_cleared_is_known_before_the_next_key() {
    let none = at("", "", "");
    // shown to the key before it is told
    let (mut e, _) = wrote(&none, "你好", &at("你好", "", ""));
    assert!(e.ready(&none, Deletes::Nothing, true));
    assert_eq!(e.told(&none, News::Text), Told::Own);
    // sent before the app told of the word
    let (mut e, t) = wrote(&none, "你好", &none);
    assert!(e.ready(&none, Deletes::Nothing, false));
    t.set(1501);
    assert_eq!(e.told(&none, News::Again), Told::Own);
}

#[test]
fn neither_silence_nor_news_confirms_a_write_only_a_look_does() {
    let (from, to) = (at("x ", "", ""), at("x the ", "", ""));
    for news in [News::Text, News::Selection, News::Again] {
        for wait in [0, SILENT_MS, 9000] {
            let (mut e, t) = field(&from);
            e.write("the ", 0, &from);
            t.set(1000 + wait);
            if wait < 9000 || news == News::Again {
                e.told(&to, news);
            }
            assert_eq!(said(e.write("", 4, &to)), "no", "{news:?} {wait}");
            assert_eq!(e.readiness(&to, Deletes::Undo, false), Ready::Look, "{news:?} {wait}");
            assert!(looks(&mut e, &to));
            assert_eq!(e.readiness(&to, Deletes::Undo, false), Ready::Go);
            assert_eq!(said(e.write("", 4, &to)), "< < < <");
            // for what was there then alone
            assert_eq!(said(e.write("", 1, &from)), "no");
        }
    }
}

#[test]
fn a_look_is_answered_by_the_text_told_after_its_move() {
    let (from, to) = (at("x ", "", "z"), at("x the ", "", "z"));
    let look = || {
        let (mut e, t) = field(&from);
        e.write("the ", 0, &from);
        assert_eq!(said(e.look(&to)), "@-1");
        (e, t)
    };
    // a web page tells the text as before the move first: no answer, whatever it shows
    let (mut e, _) = look();
    assert_eq!(e.looked(Some(&to)), None);
    assert_eq!(said(e.looked(Some(&at("x the", "", " z")))), "@1");
    assert!(e.found());
    // refused, and refused in part; the cursor went back, so it goes on again
    for told in [at("x", "", " z"), at("x t", "", "hz")] {
        let (mut e, _) = look();
        assert_eq!(said(e.looked(Some(&told))), "@1", "{told:?}");
        assert!(!e.found());
        assert_eq!(e.ask(&to, "engine-wubi", Some("backspace"), None, false, false), Ready::Reset);
    }
    // the app put the cursor elsewhere, or the user did: left there
    for told in [at("", "", "x the z"), at("x the z", "", ""), at("x ", "the", " z")] {
        let (mut e, t) = look();
        assert_eq!(e.looked(Some(&told)), None, "{told:?}");
        t.set(1000 + LOOK_MS);
        assert_eq!(said(e.looked(None)), "", "{told:?}");
        assert!(!e.found());
    }
    // a refusal told late, the move's answer after it, or none yet
    for answered in [true, false] {
        let (mut e, t) = look();
        assert_eq!(e.looked(Some(&at("x the", "", "z"))), None);
        t.set(1000 + if answered { 20 } else { LOOK_MS });
        let told = at("x th", "", "ez");
        assert_eq!(said(e.looked(answered.then_some(&told))), "@1");
        assert!(!e.found());
    }
    // no answer in time: the move may yet be made, so the one on goes after it
    for told in [None, Some(&at("", "", ""))] {
        let (mut e, t) = look();
        assert!(told.is_none() || e.looked(told).is_none());
        t.set(1000 + LOOK_MS);
        assert_eq!(said(e.looked(None)), "@1");
        assert!(!e.found());
    }
    let (mut e, t) = look();
    t.set(1000 + LOOK_MS);
    assert_eq!(said(e.looked(None)), "@1");
    assert!(!e.found() && e.write("", 4, &to).is_none());
}

#[test]
fn nothing_goes_on_at_the_start_of_a_full_field() {
    // `adn` refused before the text: no move back was made
    let (mut e, t) = field(&at("", "", "older"));
    e.write("adn", 0, &at("", "", "older"));
    e.look(&at("adn", "", "older"));
    assert_eq!(e.looked(Some(&at("adn", "", "older"))), None);
    assert_eq!((e.looked(Some(&at("", "", "older"))), e.look_ms()), (None, START_LOOK_MS));
    t.set(1000 + START_LOOK_MS);
    assert_eq!(said(e.looked(None)), "");
    assert!(!e.found());
}

#[test]
fn the_same_letters_in_the_users_text_are_not_the_engines() {
    // shown whole; cut to a line or a window; with nothing known before them
    for (before, shows, told) in [("my adn", "my adnadn", "my ad"), ("zz adn", "zz adnadn", "ad"), ("", "adn", "my ad")]
    {
        let (mut e, _) = field(&at(before, "", ""));
        e.write("adn", 0, &at(before, "", ""));
        e.look(&at(shows, "", ""));
        assert_eq!(said(e.looked(Some(&at(told, "", "n")))), "@1");
        assert!(!e.found(), "{before}");
    }
    // what is there is known from then on
    let (mut e, t) = field(&at("", "", ""));
    e.write("adn", 0, &at("", "", ""));
    e.look(&at("adn", "", ""));
    e.looked(Some(&at("my ad", "", "n")));
    t.set(1100);
    e.write("teh", 0, &at("my adn", "", ""));
    assert_eq!(sure(&mut e, "the", 3, &at("my adnteh", "", "")), "< < < +the");
}

/// It puts the cursor back, or tells nothing in time: for every caller.
#[test]
fn an_app_that_answers_no_look_is_looked_at_no_more() {
    for tells in [true, false] {
        let (mut e, t) = field(&at("", "", ""));
        let mut seen = at("", "", "");
        for n in 0..3 {
            t.set(t.get() + 1000);
            e.write("the ", 0, &seen);
            seen = at(&"the ".repeat(n + 1), "", "");
            let ready = if n < 2 { Ready::Look } else { Ready::Reset };
            assert_eq!(e.readiness(&seen, Deletes::Undo, false), ready, "{n}");
            assert_eq!(e.sure(Some(4), &seen), ready, "{n}");
            if n == 2 {
                assert_eq!(said(e.replace("\u{3002}", " ", &seen)), "+\u{3002}");
                break;
            }
            assert_eq!(e.replace("\u{3002}", " ", &seen), None);
            e.look(&seen);
            assert_eq!(e.looked(tells.then_some(&seen)), None);
            t.set(t.get() + LOOK_MS);
            assert_eq!(said(e.looked(None)), "@1");
            assert_eq!(e.sure(Some(4), &seen), Ready::Reset, "asked again at once");
        }
        // another field may answer
        e.start(&at("", "", ""));
        t.set(t.get() + 1000);
        e.write("the ", 0, &at("", "", ""));
        assert_eq!(e.sure(Some(4), &at("the ", "", "")), Ready::Look);
    }
}

#[test]
fn a_key_that_deletes_nothing_asks_for_no_look() {
    let english = youmo_engine::runtime::im::ENGLISH;
    let ask = |e: &mut Editing, seen: &str, key: &str| {
        e.ask(&at(seen, "", ""), english, Some(key), None, !e.word.is_empty(), false)
    };
    let typed = |word: &str, offered: &[String]| {
        let (mut e, t) = field(&at("x ", "", ""));
        e.reply("", word, 0, offered, &at("x ", "", ""));
        t.set(1100);
        (e, t)
    };
    // a word as typed, by any key
    let (mut e, t) = typed("ok", &["ok".into()]);
    for key in ["k", "backspace", "space", ","] {
        assert_eq!(ask(&mut e, "x ok", key), Ready::Go, "{key}");
    }
    e.reply("ok ", "", 0, &[], &at("x ok", "", ""));
    t.set(1300);
    // its Backspace is the user's own; a mark takes its space, a letter nothing
    assert_eq!(ask(&mut e, "x ok ", "backspace"), Ready::Go);
    assert_eq!(ask(&mut e, "x ok ", "a"), Ready::Go);
    assert_eq!(ask(&mut e, "x ok ", ","), Ready::Look);
    // a slip: at the key that corrects it, then at the Backspace that takes that back
    let (mut e, _) = typed("teh", &["the".into(), "teh".into()]);
    assert_eq!((ask(&mut e, "x teh", "backspace"), ask(&mut e, "x teh", "a")), (Ready::Go, Ready::Go));
    assert_eq!(ask(&mut e, "x teh", "space"), Ready::Look);
    assert!(looks(&mut e, &at("x teh", "", "")));
    assert_eq!(ask(&mut e, "x teh", "space"), Ready::Go);
    assert_eq!(said(e.reply("the ", "", 0, &[], &at("x teh", "", ""))), "< < +he ");
    assert_eq!(ask(&mut e, "x the ", "backspace"), Ready::Look);
    // a glide's word, taken back or put another for; a word offered next goes after it
    let (mut e, t) = field(&at("x ", "", ""));
    e.reply("hello ", "", 0, &[], &at("x ", "", ""));
    t.set(1100);
    let pick = |e: &mut Editing| e.ask(&at("x hello ", "", ""), english, None, Some("help"), false, true);
    assert_eq!((pick(&mut e), ask(&mut e, "x hello ", "backspace")), (Ready::Go, Ready::Go));
    e.glided();
    assert_eq!((pick(&mut e), ask(&mut e, "x hello ", "backspace")), (Ready::Look, Ready::Look));
}

#[test]
fn the_nine_keys_guess_is_looked_for_where_a_key_changes_it() {
    let (mut e, t) = field(&at("x ", "", ""));
    let mut seen = at("x ", "", "");
    for (typed, looked_for) in
        [("g", false), ("go", false), ("inn", true), ("inne", false), ("inn", false), ("good", true)]
    {
        t.set(t.get() + 200);
        assert_eq!(e.rewrites(typed, &seen), looked_for, "{typed}");
        if looked_for {
            assert!(looks(&mut e, &seen));
        }
        assert!(e.reply("", typed, 0, &[], &seen).is_some(), "{typed}");
        seen = at(&format!("x {typed}"), "", "");
    }
}

#[test]
fn less_shown_in_silence_holds_the_last_word_not_all() {
    let (mut e, t) = field(&at("x ", "", ""));
    e.write("one ", 0, &at("x ", "", ""));
    t.set(2000);
    e.write("two ", 0, &at("x one ", "", ""));
    t.set(3000);
    let less = at("e two ", "", "");
    assert_eq!(e.readiness(&less, Deletes::Undo, false), Ready::Look);
    assert_eq!(e.readiness(&less, Deletes::Last, false), Ready::Look);
    assert_eq!(e.readiness(&less, Deletes::Any, false), Ready::Reset);
}

#[test]
fn a_refusal_told_does_not_end_the_corrections_of_a_field() {
    let [a, d] = ["x ", "x a "].map(|s| at(s, "", ""));
    let (mut e, t) = field(&a);
    e.write("the ", 0, &a);
    e.told(&a, News::Text);
    t.set(2000);
    e.write("a ", 0, &a);
    e.told(&d, News::Text);
    t.set(3000);
    e.write("the ", 0, &d);
    let seen = at("x a the ", "", "");
    assert_eq!(sure(&mut e, "", 4, &seen), "< < < <");
}

#[test]
fn a_cursor_gone_and_back_confirms_nothing() {
    let (mut e, _) = field(&at("x ", "", ""));
    e.write("the ", 0, &at("x ", "", ""));
    e.told(&at("x", "", " the "), News::Selection);
    e.told(&at("x the ", "", ""), News::Text);
    assert!(e.write("", 4, &at("x the ", "", "")).is_none());
}

#[test]
fn a_word_shown_in_part_is_not_held() {
    let (mut e, t) = field(&at("x ", "", ""));
    e.write("the ", 0, &at("x ", "", ""));
    t.set(1100);
    e.backspace(&at("x the ", "", ""));
    t.set(1200);
    assert!(e.ready(&at("he", "", ""), Deletes::Undo, false));
}

#[test]
fn a_look_is_only_for_a_field_that_shows_what_was_written() {
    let (from, to) = (at("x ", "", "z"), at("x the ", "", "z"));
    let after = |seen: &Context| {
        let (mut e, _) = field(&from);
        e.write("the ", 0, &from);
        sure(&mut e, "", 4, seen)
    };
    assert_eq!((after(&to), after(&at(" the ", "", "z"))), ("< < < <".into(), "< < < <".into()));
    for seen in [at("x the ", "q", "z"), at("x th", "", "z"), from.clone(), at("the ", "", "z"), at("x the ", "", "")] {
        assert_eq!(after(&seen), "no", "{seen:?}");
    }
}

#[test]
fn a_confirmed_write_needs_a_ground_and_nothing_else_told() {
    let (from, to) = (at("x ", "", ""), at("x the ", "", ""));
    let write = |e: &mut Editing| drop(e.write("the ", 0, &from));
    // the cursor alone told, after an older text
    let (mut e, _) = field(&from);
    write(&mut e);
    e.told(&from, News::Text);
    e.told(&to, News::Selection);
    assert!(e.write("", 4, &to).is_none());
    // a part told first, or more of the text after
    let (mut e, _) = wrote(&from, "the ", &at("x th", "", ""));
    e.told(&to, News::Text);
    assert!(e.write("", 4, &to).is_none());
    let (mut e, _) = wrote(&from, "the ", &to);
    let more = at("z x the ", "", "");
    assert_eq!(e.told(&more, News::Text), Told::Own);
    assert!(e.write("", 4, &more).is_none());
    // just after the field started, or after a move just after an edit
    let (mut e, _) = field(&from);
    e.start(&from);
    write(&mut e);
    e.told(&to, News::Text);
    assert!(e.write("", 4, &to).is_none());
    let (mut e, t) = wrote(&from, "the ", &to);
    assert_eq!(e.told(&from, News::Text), Told::Moved);
    t.set(1300);
    write(&mut e);
    e.told(&to, News::Text);
    assert!(e.write("", 4, &to).is_none());
    // the same again at once, each told
    let (mut e, _) = wrote(&from, "the ", &to);
    for _ in 0..2 {
        assert_eq!(sure(&mut e, "", 4, &to), "< < < <");
        e.told(&from, News::Text);
        write(&mut e);
        e.told(&to, News::Text);
    }
}

#[test]
fn a_tap_after_a_write_the_app_took_in_silence_is_a_move() {
    for there in [at("", "", "x你好"), at("zx你好", "", "")] {
        let (mut e, t) = field(&at("x", "", ""));
        e.write("你好", 0, &at("x", "", ""));
        t.set(3000);
        assert_eq!(e.told(&at("x你好", "", ""), News::Again), Told::Own);
        assert_eq!(e.told(&there, News::Text), Told::Moved);
    }
}

#[test]
fn a_write_after_one_not_yet_told_is_not_confirmed() {
    let (mut e, t) = field(&at("x", "", ""));
    e.type_text("a", &at("x", "", ""));
    e.write("b", 0, &at("xa", "", ""));
    e.told(&at("xab", "", ""), News::Text);
    assert!(e.write("", 1, &at("xab", "", "")).is_none());
    // it is the next one's ground once nothing can come late
    t.set(1501);
    e.write("c", 0, &at("xab", "", ""));
    e.told(&at("xabc", "", ""), News::Text);
    assert_eq!(sure(&mut e, "", 1, &at("xabc", "", "")), "<");
}

#[test]
fn a_write_that_may_be_the_users_text_shown_anew_is_not_confirmed() {
    // shown shorter: as before the write, as a part of it would be, with nothing before it; shown longer
    for (from, text, to) in [
        ("x the ", "the ", "the "),
        ("baa", "aa", "aaa"),
        ("x ", "the ", "the "),
        ("a", "aa", "bbaaa"),
        ("x  ", " a", "  a"),
    ] {
        let (mut e, _) = wrote(&at(from, "", ""), text, &at(to, "", ""));
        assert!(e.write("", 1, &at(to, "", "")).is_none(), "{to}");
    }
    // other text after the cursor, or a selection
    let (mut e, _) = wrote(&at("x ", "", "y"), "the ", &at("x the ", "", "yz"));
    assert!(e.write("", 4, &at("x the ", "", "yz")).is_none());
    let (mut e, _) = wrote(&at("x ", "", ""), "the ", &at("x the ", "", ""));
    assert!(e.write("", 4, &at("x the ", "z", "")).is_none());
}

#[test]
fn a_key_deletes_the_last_text_and_a_pick_any_where_all_is_told() {
    let hi = at("x hi ", "", "");
    // the first unconfirmed, the second confirmed
    let (mut e, t) = field(&at("x", "", ""));
    e.write(" ", 0, &at("x", "", ""));
    t.set(1600);
    e.told(&at("x ", "", ""), News::Text);
    e.write("hi ", 0, &at("x ", "", ""));
    e.told(&hi, News::Text);
    assert_eq!(e.readiness(&hi, Deletes::Last, false), Ready::Look);
    assert!(e.ready(&hi, Deletes::Any, false) && !e.ready(&hi, Deletes::Any, false));

    let of = |im, key| Deletes::of(im, key, None, false);
    assert_eq!((of("engine-pinyin", Some("space")), of("engine-t9", None)), (Deletes::Nothing, Deletes::Nothing));
    assert_eq!((of("keyboard-us", Some("a")), of("keyboard-us", Some("backspace"))), (Deletes::Nothing, Deletes::Undo));
    assert_eq!((of("keyboard-us", Some(",")), of("engine-shuangpin", Some(","))), (Deletes::Last, Deletes::Nothing));
    let pick = |im, text| Deletes::of(im, None, Some(text), false);
    assert_eq!((pick("engine-wbx", "🙂"), pick("engine-wbx", "你")), (Deletes::Any, Deletes::Nothing));
    assert_eq!((pick("engine-wbx", "1️⃣"), pick("engine-wbx", "，")), (Deletes::Any, Deletes::Nothing));
    assert_eq!((pick("keyboard-us", "the"), of("engine-wbx", None)), (Deletes::Nothing, Deletes::Nothing));
    assert_eq!(Deletes::of("engine-wbx", Some("space"), None, true), Deletes::Nothing);
}

#[test]
fn a_tables_emoji_is_not_asked_for_where_the_cursor_left_its_word() {
    let hi = at("你好", "", "");
    let (mut e, t) = wrote(&at("", "", ""), "你好", &hi);
    t.set(3000);
    // the move not told
    assert_eq!(e.ask(&at("你", "", "好"), "engine-wubi", None, Some("👋"), false, true), Ready::Reset);
}

#[test]
fn a_tables_emoji_whose_word_is_no_longer_surely_the_engines_empties_the_bar() {
    let hi = at("你好", "", "");
    let (mut e, t) = wrote(&at("", "", ""), "你好", &hi);
    t.set(3000);
    // it may be of a tap on the same words elsewhere
    assert_eq!(e.told(&hi, News::Selection), Told::Own);
    assert_eq!(e.ask(&hi, "engine-wubi", None, Some("👋"), false, true), Ready::Reset);
}

#[test]
fn pinyin_keeps_what_it_knows_of_text_told_late() {
    // the app shows what was there before the write: perhaps late
    let (mut e, _) = wrote(&at("x", "", ""), "你好", &at("x", "", ""));
    assert!(!e.ready(&at("x", "", ""), Deletes::Nothing, false));
    // a key that may delete has it forgotten
    assert!(e.ready(&at("x", "", ""), Deletes::Last, false));
    // a callback with nothing new takes no more than the deletions
    let (mut e, t) = wrote(&at("x", "", ""), "你好", &at("x你好", "", ""));
    t.set(3000);
    assert_eq!(e.told(&at("x你好", "", ""), News::Selection), Told::Own);
    assert!(!e.ready(&at("x你好", "", ""), Deletes::Nothing, false));
    assert!(e.ready(&at("x你好", "", ""), Deletes::Last, false));
}

#[test]
fn a_field_cleared_after_return_is_sent() {
    let none = at("", "", "");
    let sent = |wait: i64| {
        let (mut e, t) = field(&at("你好", "", ""));
        e.enter("\n", &at("你好", "", ""));
        e.told(&at("你好\n", "", ""), News::Text);
        t.set(1000 + wait);
        e.told(&none, News::Text)
    };
    assert_eq!((sent(150), sent(700)), (Told::Own, Told::Moved));
}

#[test]
fn fewer_left_than_the_engine_asks_for_are_not_deleted() {
    let (mut e, _) = wrote(&at("", "", ""), "a", &at("a", "", ""));
    assert_eq!(said(e.write("", 2, &at("a", "", ""))), "no");
    let (mut e, _) = wrote(&at("今天", "", "后"), "the ", &at("今天the ", "", "后"));
    assert_eq!(e.told(&at("e ", "", "后面"), News::Text), Told::Own);
    assert_eq!(said(e.write("", 4, &at("e ", "", "后面"))), "no");
}

#[test]
fn a_selection_the_field_would_not_replace_is_deleted_at_the_first_backspace() {
    let all = at("", "12345678", "");
    let (mut e, t) = wrote(&all, "你", &all);
    t.set(3000);
    assert_eq!(said(e.backspace(&all)), "<");
    assert_eq!(e.field(), at("", "", ""));
}

#[test]
fn text_a_full_field_refused_is_not_found_in_the_users() {
    let full = at("the ", "", "");
    let (mut e, t) = wrote(&full, "the ", &full);
    assert_eq!(said(e.write("", 4, &full)), "no");
    t.set(3000);
    assert!(e.told(&full, News::Text) == Told::Own && e.write("", 4, &full).is_none());
    let (mut e, _) = wrote(&at("a ", "", ""), "hi ", &at("a ", "", ""));
    assert_eq!(said(e.write(",", 1, &at("a ", "", ""))), "no");
    // a part of it taken
    let (mut e, _) = wrote(&at("a", "", ""), "aa", &at("aa", "", ""));
    assert_eq!(said(e.write("", 2, &at("aa", "", ""))), "no");
    // nor once something after it went in
    let (mut e, _) = wrote(&full, "the ", &full);
    e.write(",", 0, &full);
    e.told(&at("the ,", "", ""), News::Text);
    assert_eq!(said(e.write("", 5, &at("the ,", "", ""))), "no");
    // a window sliding on is no refusal
    let (mut e, _) = wrote(&at("abcdefgh", "", ""), "hi ", &at("defghhi ", "", ""));
    assert_eq!(sure(&mut e, ",", 1, &at("defghhi ", "", "")), "< +,");
}

#[test]
fn a_long_word_taken_back_is_its_own_though_told_late() {
    let word = "responsibilities and ";
    let (mut e, _) = wrote(&at("", "", ""), word, &at(word, "", ""));
    assert_eq!(sure(&mut e, "", 21, &at(word, "", "")), ["<"; 21].join(" "));
    e.told(&at(word, "", ""), News::Text);
    assert_eq!(e.told(&at("", "", ""), News::Text), Told::Own);
}

#[test]
fn the_text_before_a_deleted_line_told_late_is_no_move() {
    let erased = || {
        let (mut e, _) = field(&at("b", "", "c"));
        e.backspace(&at("b", "", "c"));
        e.told(&at("", "", "c"), News::Text);
        e
    };
    assert_eq!(erased().told(&at("a。", "", "c"), News::Text), Told::Own);
    assert_eq!(erased().told(&at("a。", "", "d"), News::Text), Told::Moved);
    // an app's late rewrite looks like a tap at another line's end
    let (mut e, _) = wrote(&at("x:", "", ""), ")", &at("x:)", "", ""));
    assert_eq!(e.told(&at("x🙂", "", ""), News::Text), Told::Moved);
}

#[test]
fn text_past_the_engine_resets_it_once_nothing_is_being_typed() {
    let (mut e, _) = wrote(&at("", "", ""), "猴", &at("猴", "", ""));
    e.type_text("☆", &at("猴", "", ""));
    e.told(&at("猴☆", "", ""), News::Text);
    assert!(!e.ready(&at("猴☆", "", ""), Deletes::Nothing, true) && e.ready(&at("猴☆", "", ""), Deletes::Last, false));
    assert!(!e.ready(&at("猴☆", "", ""), Deletes::Last, false));
    // Return is the engine's own key, but does not make it know the symbol
    e.enter("\n", &at("猴☆", "", ""));
    e.told(&at("猴☆\n", "", ""), News::Text);
    assert!(!e.ready(&at("猴☆\n", "", ""), Deletes::Last, false));
    e.type_text("☆", &at("猴☆\n", "", ""));
    e.enter("\n", &at("猴☆\n☆", "", ""));
    e.told(&at("猴☆\n☆\n", "", ""), News::Text);
    assert!(e.ready(&at("猴☆\n☆\n", "", ""), Deletes::Last, false));
}

#[test]
fn a_run_on_one_nine_key_takes_back_its_last_letter_only_where_it_is_still_there() {
    let replaced = |e: &mut Editing, text: &str, replacing: &str, seen: &Context| {
        let first = e.replace(text, replacing, seen);
        if first.is_some() {
            return said(first);
        }
        e.look(seen);
        e.looked(Some(&back(seen)));
        format!("look {}", said(e.replace(text, replacing, seen)))
    };
    let (mut e, _) = field(&at("x", "", ""));
    assert_eq!(replaced(&mut e, "a", "", &at("x", "", "")), "+a");
    assert_eq!(replaced(&mut e, "b", "a", &at("xa", "", "")), "look < +b");
    // the cursor moved away from it: nothing of the field is taken
    assert_eq!(replaced(&mut e, "c", "b", &at("xb ", "", "")), "+c");
    assert_eq!(replaced(&mut e, "，", "", &at("", "", "")), "+，");
}

/// A field of [habits] with [start] in it, [word] then put in by the engine.
fn put(habits: Habits, start: &str, word: &str) -> (Editing, FakeField, Rc<Cell<i64>>) {
    let mut f = FakeField::new(habits, start, "");
    let (mut e, clock) = field(&f.proxy);
    f.next(1000);
    let writes = e.write(word, 0, &f.proxy).unwrap();
    f.make(&writes, 0, None);
    clock.set(2000);
    while let Some(r) = f.next(2000) {
        f.proxy = r.shown;
        e.told(&f.proxy, News::Text);
    }
    (e, f, clock)
}

/// A page's cursor goes over an emoji in one step, another app's by its units.
#[test]
fn a_look_beside_an_emoji_leaves_the_cursor_where_it_was() {
    for web in [true, false] {
        for last in
            ["\u{1f600}", "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}", "\u{1f1e8}\u{1f1f3}", "e\u{301}", "\u{20bb7}"]
        {
            // full, the word refused in silence
            let start = format!("older {last}");
            let room = start.chars().count();
            let (mut e, mut f, clock) =
                put(Habits { room, web, quiet: true, mute: true, ..Habits::of(20) }, &start, "adn");
            assert_eq!(e.readiness(&f.proxy, Deletes::Undo, false), Ready::Look);
            look(&mut e, &mut f, &clock);
            assert!(!e.found(), "{web} {last}");
            assert_eq!(f.settled(), start, "{web} {last}");
            // room, the emoji the keyboard's own
            let word = format!("omw {last}");
            let (mut e, f, _) = put(Habits { web, quiet: true, ..Habits::of(20) }, "older ", &word);
            // a native field's cursor would stop inside it
            assert_ne!(e.readiness(&f.proxy, Deletes::Undo, false), Ready::Look, "{web} {last}");
        }
    }
}

/// Kept on the bar it would be tapped in vain each time.
#[test]
fn a_pick_no_look_answers_for_empties_the_bar() {
    let english = youmo_engine::runtime::im::ENGLISH;
    let (mut e, t) = field(&at("", "", ""));
    let teh = at("teh", "", "");
    for n in 0..3 {
        e.start(&at("", "", ""));
        e.unanswered = n;
        t.set(t.get() + 1000);
        e.reply("", "teh", 0, &["the".into()], &at("", "", ""));
        let ready = if n < 2 { Ready::Look } else { Ready::Reset };
        assert_eq!(e.ask(&teh, english, None, Some("the"), true, true), ready, "{n}");
        // a table's emoji, in place of its word
        e.start(&at("", "", ""));
        e.unanswered = n;
        t.set(t.get() + 1000);
        e.write("开心", 0, &at("", "", ""));
        assert_eq!(e.ask(&at("开心", "", ""), "engine-wbx", None, Some("\u{1f600}"), false, true), ready, "{n}");
    }
}
