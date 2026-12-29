// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::phrase_keys::{Taken, Ways};
use super::{CustomPhrases, Now, Offered, PhraseKeys};
use crate::pinyin::NineKeyLetters;
use std::cell::RefCell;
use std::rc::Rc;

/// Saves the user's phrases whole; an error is a refused save, which takes no effect.
pub type SavePhrases = Box<dyn FnMut(&CustomPhrases) -> std::io::Result<()>>;

/// The custom phrases pinyin, tables and English share, with keyboard edits saved whole (`PhraseBook.kt`).
/// Built-in phrases (`rq` date) show under keys the user has none of; an edit there adopts them, so deleting the
/// date turns it off. Built-ins are for full pinyin only: in 双拼 `sj`/`xq` spell syllables, so there user lines
/// matching a built-in are left out too. A clone is the same book, as Kotlin's one object every session holds.
#[derive(Clone)]
pub struct PhraseBook(Rc<RefCell<Book>>);

struct Book {
    user: CustomPhrases,
    built_in: CustomPhrases,
    save: SavePhrases,
    phrases: Rc<CustomPhrases>,
    // the user's without the built-ins they adopted
    own: Rc<CustomPhrases>,
}

impl PhraseBook {
    /// Words whose built-in phrases every Chinese input method offers beside them, by key.
    pub const WORD_KEYS: [(&'static str, &'static str); 3] = [("日期", "rq"), ("时间", "sj"), ("星期", "xq")];

    pub fn new(phrases: CustomPhrases, built_in: CustomPhrases, save: SavePhrases) -> Self {
        let own = Rc::new(Self::without_built_ins(&built_in, &phrases));
        let over = Rc::new(phrases.over(&built_in));
        PhraseBook(Rc::new(RefCell::new(Book { phrases: over, user: phrases, built_in, save, own })))
    }

    pub fn phrases(&self) -> Rc<CustomPhrases> {
        self.0.borrow().phrases.clone()
    }

    pub fn offered(&self, built_ins: bool) -> Rc<CustomPhrases> {
        let b = self.0.borrow();
        if built_ins { b.phrases.clone() } else { b.own.clone() }
    }

    /// `typed`: what is offered and the keys [typed] is: itself on letter keys; on grouped keys each key any of its
    /// letters, [taken] spelling a bar syllable.
    pub fn typed(
        &self,
        typed: &[u16],
        built_ins: bool,
        letters: Option<&NineKeyLetters>,
        ways: Ways,
        taken: Taken,
    ) -> (Rc<CustomPhrases>, Vec<String>) {
        let offered = self.offered(built_ins);
        // letters typed as themselves, unless each has its ways (乱序17)
        let all_ways = !typed.is_empty() && typed.iter().all(|&c| ways(c).is_some());
        let keys = if offered.is_empty() {
            Vec::new()
        } else if letters.is_some() || all_ways {
            PhraseKeys::of(typed, letters, ways, taken).map(|k| offered.keys_read(&k)).unwrap_or_default()
        } else {
            let t = String::from_utf16_lossy(typed);
            if offered.contains(&t) { vec![t] } else { Vec::new() }
        };
        (offered, keys)
    }

    /// `pin`: built-ins under [key] are adopted first, so pinning keeps them.
    pub fn pin(&self, key: &str, value: &str) {
        let to = {
            let b = self.0.borrow();
            b.user.adopting(key, &b.built_in).pinned(key, value)
        };
        self.change(to);
    }

    /// `remove`: removes [value] under [key]: an adopted built-in is turned off so it stays gone; deleting the last
    /// of the user's own gives the key back to the built-ins.
    pub fn remove(&self, key: &str, value: &str) {
        let to = {
            let b = self.0.borrow();
            let built_in_one = b.built_in.all().iter().any(|p| p.key == key && p.value == value);
            let mine = b.user.adopting(key, &b.built_in);
            if built_in_one { mine.turned_off(key, value) } else { mine.without(key, value) }
        };
        self.change(to);
    }

    /// `builtInsOf`: filled in at [now], the built-in phrases [word] stands for ([WORD_KEYS](Self::WORD_KEYS)), only
    /// those still offered under their key.
    pub fn built_ins_of(&self, word: &str, now: impl FnOnce() -> Now) -> Vec<Offered> {
        let Some(&(_, key)) = Self::WORD_KEYS.iter().find(|(w, _)| *w == word) else { return Vec::new() };
        let b = self.0.borrow();
        let built_in = b.built_in.all();
        b.phrases
            .offered_one(key, &now())
            .into_iter()
            .filter(|o| built_in.iter().any(|p| p.key == key && p.value == o.phrase.value))
            .collect()
    }

    fn without_built_ins(built_in: &CustomPhrases, phrases: &CustomPhrases) -> CustomPhrases {
        built_in.all().iter().fold(phrases.clone(), |p, b| p.without(&b.key, &b.value))
    }

    fn change(&self, to: CustomPhrases) {
        let mut b = self.0.borrow_mut();
        // a refused save takes no effect, rather than holding this run and vanishing at the next start
        if (b.save)(&to).is_err() {
            return;
        }
        b.phrases = Rc::new(to.over(&b.built_in));
        b.own = Rc::new(Self::without_built_ins(&b.built_in, &to));
        b.user = to;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    // a Saturday
    fn now() -> Now {
        Now::new(2026, 10, 17, 9, 5, 0)
    }

    struct Saving {
        book: PhraseBook,
        saved: Rc<RefCell<Vec<String>>>,
        refuse: Rc<Cell<bool>>,
    }

    // the built-in phrases under the user's [text]
    fn book(text: &str) -> Saving {
        let (saved, refuse) = (Rc::new(RefCell::new(Vec::new())), Rc::new(Cell::new(false)));
        let (s, r) = (saved.clone(), refuse.clone());
        let save = move |p: &CustomPhrases| {
            if r.get() {
                return Err(std::io::Error::other("refused"));
            }
            s.borrow_mut().push(written(p));
            Ok(())
        };
        let book = PhraseBook::new(CustomPhrases::parse(text), CustomPhrases::built_in(), Box::new(save));
        Saving { book, saved, refuse }
    }

    fn words(book: &PhraseBook, word: &str) -> Vec<String> {
        book.built_ins_of(word, now).into_iter().map(|o| o.text).collect()
    }

    fn written(p: &CustomPhrases) -> String {
        p.all().iter().map(|p| p.to_string()).collect::<Vec<_>>().join(" ")
    }

    impl Saving {
        fn offered(&self, built_ins: bool, key: &str) -> Vec<String> {
            let offered = self.book.offered(built_ins).offered_one(key, &now());
            offered.into_iter().map(|o| format!("{}:{}", o.index, o.text)).collect()
        }
    }

    const CLOCK: [&str; 2] = ["1:09:05", "2:09时05分"];

    #[test]
    fn the_date_time_and_weekday_are_built_in_after_the_first_candidate() {
        let b = book("");
        assert_eq!(
            b.offered(true, "rq"),
            ["1:2026年10月17日", "2:2026-10-17", "3:二〇二六年十月十七日", "4:农历丙午年九月初八"]
        );
        assert_eq!(b.offered(true, "sj"), CLOCK);
        assert_eq!(b.offered(true, "xq"), ["1:星期六", "2:周六"]);
        assert_eq!(b.offered(false, "xq"), [""; 0]);
    }

    #[test]
    fn the_users_phrases_take_a_built_in_keys_place_till_the_last_is_deleted() {
        let b = book("sj,1=三家");
        assert_eq!(b.offered(true, "sj"), ["0:三家"]);
        assert_eq!(b.offered(true, "xq"), ["1:星期六", "2:周六"]);
        b.book.remove("sj", "三家");
        assert_eq!(b.offered(true, "sj"), CLOCK);
    }

    #[test]
    fn a_built_in_phrase_deleted_is_turned_off_in_the_users_file_and_stays_gone() {
        let b = book("");
        b.book.remove("xq", "#星期$weekday_cn");
        assert_eq!(*b.saved.borrow(), ["xq,-2=#星期$weekday_cn xq,3=#周$weekday_cn"]);
        assert_eq!(b.offered(true, "xq"), ["2:周六"]);
        b.book.remove("xq", "#周$weekday_cn");
        assert_eq!(b.offered(true, "xq"), [""; 0]);
        // a phrase of the user's own that reads as one, the same
        let b = book("rq,1=日期\nrq,2=#$year年$month月$day日");
        b.book.remove("rq", "#$year年$month月$day日");
        assert_eq!(*b.saved.borrow(), ["rq,1=日期 rq,-2=#$year年$month月$day日"]);
    }

    // 双拼 spells syllables by sj and xq: there the user's own alone, whatever full pinyin adopted
    #[test]
    fn pinning_under_a_built_in_key_keeps_its_phrases_and_offers_them_on_full_pinyin_alone() {
        let b = book("");
        b.book.pin("sj", "时间");
        assert_eq!(*b.saved.borrow(), ["sj,1=时间 sj,2=#$fullhour:$minute sj,3=#$fullhour时$minute分"]);
        assert_eq!(b.offered(true, "sj"), ["0:时间", CLOCK[0], CLOCK[1]]);
        assert_eq!(b.offered(false, "sj"), ["0:时间"]);
        for value in ["#$fullhour:$minute", "#$fullhour时$minute分", "时间"] {
            b.book.remove("sj", value);
        }
        assert_eq!(b.offered(true, "sj"), [""; 0]);
        // a user's file read again: the adopted ones are no phrases of theirs there
        assert_eq!(book("sj,1=时间\nsj,2=#$fullhour:$minute").offered(false, "sj"), ["0:时间"]);
    }

    #[test]
    fn a_word_of_built_in_phrases_has_their_texts_but_those_deleted() {
        let b = book("");
        assert_eq!(words(&b.book, "星期"), ["星期六", "周六"]);
        assert_eq!(words(&b.book, "时候"), [""; 0]);
        b.book.remove("xq", "#周$weekday_cn");
        assert_eq!(words(&b.book, "星期"), ["星期六"]);
        assert_eq!(words(&book("rq,1=日前").book, "日期"), [""; 0]);
    }

    // @Uat("PR-42")
    #[test]
    fn each_change_is_saved_whole_and_a_refused_one_takes_no_effect() {
        let b = book("yx,1=邮箱");
        b.refuse.set(true);
        b.book.pin("yx", "游戏");
        b.book.remove("yx", "邮箱");
        assert_eq!(b.offered(true, "yx"), ["0:邮箱"]);
        b.refuse.set(false);
        b.book.pin("yx", "信箱");
        b.book.remove("yx", "邮箱");
        assert_eq!(*b.saved.borrow(), ["yx,1=信箱 yx,1=邮箱", "yx,1=信箱"]);
        assert_eq!(b.offered(true, "yx"), ["0:信箱"]);
    }
}
