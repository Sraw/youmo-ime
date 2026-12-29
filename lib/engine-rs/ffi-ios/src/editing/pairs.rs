//! 括号成对输入 through the proxy: the pair goes in and the cursor back into it, a closer typed before its own steps over
//! it, ⌫ in an empty pair takes both.
use super::tests::{at, field, looks, said};
use super::*;

/// A field started at [before]|[after], paired, and its clock.
fn paired(before: &str, after: &str) -> (Editing, std::rc::Rc<std::cell::Cell<i64>>) {
    let (mut e, t) = field(&at(before, "", after));
    e.pairs(true);
    (e, t)
}

#[test]
fn a_pair_goes_in_round_the_cursor_and_its_closer_steps_over() {
    let (mut e, t) = paired("a", "");
    assert_eq!(said(e.type_text("(", &at("a", "", ""))), "+() @-1");
    t.set(1100);
    assert_eq!(e.told(&at("a(", "", ")"), News::Text), Told::Own);
    assert_eq!(said(e.type_text("x", &at("a(", "", ")"))), "+x");
    t.set(1200);
    assert_eq!(e.told(&at("a(x", "", ")"), News::Text), Told::Own);
    assert_eq!(said(e.type_text(")", &at("a(x", "", ")"))), "@1");
    t.set(1300);
    assert_eq!(e.told(&at("a(x)", "", ""), News::Selection), Told::Own);
    // none open: a closer as it is
    assert_eq!(said(e.type_text(")", &at("a(x)", "", ""))), "+)");
}

// @Uat("TB-351")
#[test]
fn a_paste_goes_in_as_it_is() {
    // a whole pair, an opener alone, a closer before its own: none paired, the cursor after
    let (mut e, t) = paired("a", "");
    assert_eq!(said(e.paste("（）", &at("a", "", ""))), "+（）");
    t.set(1100);
    e.told(&at("a（）", "", ""), News::Text);
    assert_eq!(said(e.paste("（", &at("a（）", "", ""))), "+（");
    let (mut e, _) = paired("(", ")");
    assert_eq!(said(e.paste(")", &at("(", "", ")"))), "+)");
}

#[test]
fn backspace_in_an_empty_pair_takes_its_closer_too() {
    let (mut e, t) = paired("", "");
    assert_eq!(said(e.type_text("（", &at("", "", ""))), "+（） @-1");
    t.set(1100);
    e.told(&at("（", "", "）"), News::Text);
    assert_eq!(said(e.backspace(&at("（", "", "）"))), "@1 < <");
    // not once something is in it
    let (mut e, t) = paired("", "");
    e.type_text("（", &at("", "", ""));
    t.set(1100);
    e.told(&at("（", "", "）"), News::Text);
    e.type_text("我", &at("（", "", "）"));
    t.set(1200);
    e.told(&at("（我", "", "）"), News::Text);
    assert_eq!(said(e.backspace(&at("（我", "", "）"))), "<");
}

#[test]
fn a_run_on_one_key_takes_its_brackets_closer_too() {
    let (mut e, t) = paired("", "");
    e.type_text("（", &at("", "", ""));
    t.set(1100);
    e.told(&at("（", "", "）"), News::Text);
    looks(&mut e, &at("（", "", "）"));
    assert_eq!(said(e.replace("～", "（", &at("（", "", "）"))), "@1 < < +～");
    // a pair typed whole
    let (mut e, t) = paired("", "");
    e.type_text("（）", &at("", "", ""));
    t.set(1100);
    e.told(&at("（", "", "）"), News::Text);
    looks(&mut e, &at("（", "", "）"));
    assert_eq!(said(e.replace("～", "（）", &at("（", "", "）"))), "@1 < < +～");
    // a closer of the user's own stays
    let (mut e, _) = paired("（", "）");
    looks(&mut e, &at("（", "", "）"));
    assert_eq!(said(e.replace("～", "（", &at("（", "", "）"))), "< +～");
}

#[test]
fn no_pair_before_a_letter_nor_where_it_is_off() {
    let (mut e, _) = paired("", "abc");
    assert_eq!(said(e.type_text("(", &at("", "", "abc"))), "+(");
    let (mut e, _) = field(&at("", "", ""));
    assert_eq!(said(e.type_text("(", &at("", "", ""))), "+(");
    // nor over a selection
    let (mut e, _) = paired("a", "");
    e.told(&at("", "a", ""), News::Selection);
    assert_eq!(said(e.type_text("(", &at("", "a", ""))), "+(");
}

#[test]
fn the_mark_a_key_types_after_a_candidate_is_paired() {
    let (mut e, t) = paired("", "");
    let none = at("", "", "");
    assert_eq!(said(e.reply_to("你好（", "", 0, &[], &none, Some("("), 0)), "+你好 +（） @-1");
    t.set(1100);
    assert_eq!(e.told(&at("你好（", "", "）"), News::Text), Told::Own);
    // a pick of the closer steps over it
    let seen = at("你好（", "", "）");
    assert_eq!(said(e.reply_to("）", "", 0, &[], &seen, None, 0)), "@1");
    // a candidate's own mark is not
    let (mut e, _) = paired("", "");
    assert_eq!(said(e.reply_to("你好（", "", 0, &[], &none, None, 0)), "+你好（");
    // nor while English's word is typed
    let (mut e, _) = paired("", "");
    assert_eq!(said(e.reply_to("(", "a", 0, &[], &none, Some("a"), 0)), "+(a");
}

#[test]
fn a_field_showing_a_window_of_its_text_keeps_the_pair() {
    let (mut e, t) = paired("abc", "");
    assert_eq!(said(e.type_text("(", &at("abc", "", ""))), "+() @-1");
    t.set(1100);
    // shown three units before the cursor
    assert_eq!(e.told(&at("bc(", "", ")"), News::Text), Told::Own);
    assert_eq!(said(e.backspace(&at("bc(", "", ")"))), "@1 < <");
}

#[test]
fn a_move_forgets_the_pairs() {
    let (mut e, t) = paired("a", "");
    e.type_text("(", &at("a", "", ""));
    t.set(1100);
    e.told(&at("a(", "", ")"), News::Text);
    t.set(3000);
    assert_eq!(e.told(&at("", "", "a()"), News::Selection), Told::Moved);
    t.set(4000);
    assert_eq!(e.told(&at("a(", "", ")"), News::Selection), Told::Moved);
    assert_eq!(said(e.type_text(")", &at("a(", "", ")"))), "+)");
}

#[test]
fn the_engines_own_pair_is_stepped_over_too() {
    let (mut e, t) = paired("", "");
    let none = at("", "", "");
    assert_eq!(said(e.reply_to("“”", "", 0, &[], &none, Some("\""), 1)), "+“”");
    assert_eq!(e.back(1), 1);
    t.set(1100);
    assert_eq!(e.told(&at("“", "", "”"), News::Text), Told::Own);
    assert!(e.quote_open());
    assert_eq!(said(e.backspace(&at("“", "", "”"))), "@1 < <");
    assert!(!e.quote_open());
    // a pick of the engine's own pair, its cursor moved back by the engine: not paired again
    let (mut e, _) = paired("", "");
    assert_eq!(said(e.reply_to("“”", "", 0, &[], &none, None, 1)), "+“”");
}

#[test]
fn no_pair_in_a_field_that_shows_no_text() {
    let none = at("", "", "");
    let (mut e, t) = paired("", "");
    e.type_text("the ", &none);
    e.told(&none, News::Text);
    t.set(3000);
    assert_eq!(said(e.type_text("(", &none)), "+(");
}
