// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! What an address's field is offered over its keys, and what is learned as it is left.

use youmo_board::address_book::{AddressBook, AddressField, AddressLists};
use youmo_board::address_suggestions::{AddressSuggestion, suggest};

use AddressField::{Email, Url};

/// A field as the user has it, the cursor in it, with the address book the phone keeps.
struct Typing {
    field: AddressField,
    before: String,
    after: String,
    lists: AddressLists,
    book: AddressBook,
}

fn typing(field: AddressField, before: &str) -> Typing {
    Typing {
        field,
        before: before.into(),
        after: String::new(),
        lists: AddressLists::default(),
        book: AddressBook::default(),
    }
}

impl Typing {
    fn offers(&self) -> Vec<AddressSuggestion> {
        suggest(self.field, &self.before, &self.after, &self.lists, Some(&self.book), 1024)
    }

    fn shown(&self) -> Vec<String> {
        self.offers().into_iter().map(|s| s.shown).collect()
    }

    /// As the keyboard puts it in (ASCII alone here: a unit is a byte).
    fn tap(&mut self, shown: &str) -> &mut Self {
        let s = self.offers().into_iter().find(|s| s.shown == shown).unwrap_or_else(|| panic!("{shown} not offered"));
        self.before.truncate(self.before.len() - s.delete_before);
        self.after.drain(..s.delete_after);
        self.before.push_str(&s.text[..s.cursor]);
        self.after.insert_str(0, &s.text[s.cursor..]);
        self
    }

    fn text(&self) -> String {
        format!("{}|{}", self.before, self.after)
    }

    fn left(&mut self, field: AddressField, text: &str, started: &str) {
        self.book.left(field, text, &self.lists, true, started);
    }
}

// @Uat("KB-44")
#[test]
fn an_empty_email_field_offers_the_suffixes_the_cursor_staying_before_the_at() {
    let mut t = typing(Email, "");
    let seven = ["@qq.com", "@163.com", "@gmail.com", "@outlook.com", "@126.com", "@foxmail.com", "@icloud.com"];
    assert_eq!(seven, t.shown()[..]);
    assert_eq!("|@gmail.com", t.tap("@gmail.com").text());
}

// @Uat("KB-45")
#[test]
fn a_name_typed_gets_the_suffix_the_cursor_at_the_end_and_no_more_after() {
    let mut t = typing(Email, "zhang");
    assert_eq!("zhang@163.com|", t.tap("@163.com").text());
    assert!(t.shown().is_empty(), "{:?}", t.shown());
}

// @Uat("KB-46")
#[test]
fn after_the_at_the_letters_typed_filter_the_suffixes() {
    let mut t = typing(Email, "zhang@g");
    assert_eq!(["@gmail.com"], t.shown()[..]);
    assert_eq!("zhang@gmail.com|", t.tap("@gmail.com").text());
}

// @Uat("KB-47")
#[test]
fn a_url_field_gets_its_starts_then_the_suffixes_and_none_after_chinese() {
    let mut t = typing(Url, "");
    assert_eq!(["https://", "www."], t.shown()[..]);
    t.tap("https://");
    assert_eq!(["www."], t.shown()[..]);
    t.before.push_str("www.example");
    assert_eq!([".com", ".cn", ".com.cn", ".net", ".org"], t.shown()[..]);
    assert_eq!("https://www.example.cn|", t.tap(".cn").text());
    assert!(t.shown().is_empty(), "the host has one: {:?}", t.shown());
    assert!(typing(Url, "天气").shown().is_empty());
}

// @Uat("KB-48")
#[test]
fn the_users_own_suffixes_are_offered_in_their_order() {
    let lists = AddressLists::parse("work.cn\nqq.com", ".io");
    assert_eq!(["@work.cn", "@qq.com"], Typing { lists: lists.clone(), ..typing(Email, "") }.shown()[..]);
    assert_eq!([".io"], Typing { lists, ..typing(Url, "github") }.shown()[..]);
}

// @Uat("KB-49")
#[test]
fn an_address_typed_is_remembered_and_its_suffix_comes_first() {
    let mut t = typing(Email, "");
    t.left(Email, "zhang.san@outlook.com", "");
    assert_eq!(["zhang.san@outlook.com", "@outlook.com", "@qq.com"], t.shown()[..3]);
    t.before = "zh".into();
    assert_eq!("zhang.san@outlook.com", t.shown()[0]);
    assert_eq!("zhang.san@outlook.com|", t.tap("zhang.san@outlook.com").text(), "all of what was typed replaced");
    // not remembering: what is kept stays, the suffixes are counted all the same
    t.book.left(Email, "li@126.com", &t.lists, false, "");
    assert_eq!(["zhang.san@outlook.com"], t.book.addresses.iter().map(|a| &a.address[..]).collect::<Vec<_>>()[..]);
    assert_eq!(1, t.book.count("@126.com"));
    // of a URL its suffix alone
    t.left(Url, "https://python.org/doc", "");
    assert_eq!((1, 1), (t.book.count(".org"), t.book.addresses.len()));
}

// @Uat("KB-54")
#[test]
fn a_suffix_half_typed_is_finished_not_put_after() {
    let mut t = typing(Url, "baidu.c");
    assert_eq!([".com", ".cn", ".com.cn"], t.shown()[..]);
    assert_eq!("baidu.com|", t.tap(".com").text());
    assert!(t.shown().is_empty());
    let mut t = typing(Url, "sina.com.c");
    assert_eq!([".com.cn"], t.shown()[..]);
    assert_eq!("sina.com.cn|", t.tap(".com.cn").text());
    assert!(typing(Url, "sina.cn.c").shown().is_empty());
}

// @Uat("KB-58")
#[test]
fn only_the_address_added_to_what_the_field_started_with_is_learned() {
    let mut t = typing(Email, "");
    t.left(Email, "me@qq.com, li@163.com", "me@qq.com");
    assert_eq!(["li@163.com", "@163.com", "@qq.com"], t.shown()[..3]);
    assert_eq!((1, 1, 0), (t.book.addresses.len(), t.book.count("@163.com"), t.book.count("@qq.com")));
}

// @Uat("KB-59")
#[test]
fn a_url_the_field_started_with_is_not_counted_one_typed_is() {
    let mut t = typing(Url, "github");
    let page = "https://www.python.org/doc?a=1";
    t.left(Url, &format!("{page}&b=2"), page);
    assert_eq!(".com", t.shown()[0]);
    t.left(Url, "x.org", "");
    assert_eq!(".org", t.shown()[0]);
}

// @Uat("KB-50")
#[test]
fn without_the_habits_the_suffixes_are_in_the_lists_order_and_no_address_is_offered() {
    let mut t = typing(Email, "");
    t.left(Email, "zhang.san@outlook.com", "");
    let shown: Vec<_> = suggest(Email, "", "", &t.lists, None, 1024).into_iter().map(|s| s.shown).collect();
    assert_eq!(["@qq.com", "@163.com", "@gmail.com", "@outlook.com"], shown[..4]);
}
