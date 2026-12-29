// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
//! The address suggestions on iOS and HarmonyOS (Android's `AddressStore` and `AddressStrip`): the book is a file in the
//! directory the app and the keyboard share, not the app's settings, as the keyboard learns into it and the app's 地址后缀
//! page forgets out of it, each under [Kept]'s lock. The count of forgettings is kept in it too: the keyboard reads it as a
//! field starts, so an address forgotten while the field was open is not learned again from it.
use crate::files::Kept;
use std::io;
use std::path::Path;
use youmo_board::address_book::{AddressBook, AddressField, AddressLists, RememberedAddress};
use youmo_board::address_learning::{AddressLearning, Left, Read};
use youmo_board::address_suggestions::{AddressSuggestion, suggest};
use youmo_typist::address_backups;
use youmo_typist::typist::{self, Level};

pub const FILE: &str = "addresses";

/// An address is shorter: more read is a text that is no address, learned from not at all (AddressStrip.READ).
pub const READ: usize = 256;

// neither part has one: their lines are a count, a tab and an entry
const SPLIT: char = '\0';

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Stored {
    pub book: AddressBook,
    pub forgotten: i32,
}

impl Stored {
    fn parse(text: &str) -> Self {
        let mut parts = text.split(SPLIT);
        let forgotten = parts.next().and_then(|n| n.parse().ok()).unwrap_or(0);
        let (counts, addresses) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
        Self { book: AddressBook::parse(counts, addresses), forgotten }
    }

    fn text(&self) -> String {
        format!("{}{SPLIT}{}{SPLIT}{}", self.forgotten, self.book.serialize_counts(), self.book.serialize_addresses())
    }
}

/// What is there; nothing where there is no file. One not text is taken for none, as a bad line is.
pub fn read(kept: &Kept) -> io::Result<Stored> {
    let bytes = kept.reading(|k| k.read(FILE))?;
    Ok(bytes.map(|b| Stored::parse(&String::from_utf8_lossy(&b))).unwrap_or_default())
}

/// [change] over what is there now, under the lock: the other process's change since is kept.
pub fn update(kept: &Kept, change: impl FnOnce(&mut Stored)) -> io::Result<Stored> {
    kept.locked(|k| {
        let mut stored = k.read(FILE)?.map(|b| Stored::parse(&String::from_utf8_lossy(&b))).unwrap_or_default();
        change(&mut stored);
        k.replace(FILE, stored.text().as_bytes())?;
        Ok(stored)
    })
}

/// The app's: one remembered address forgotten, or all of them, not learned again from the field open now.
pub fn forget(kept: &Kept, address: Option<&str>) -> io::Result<Stored> {
    update(kept, |s| {
        s.forgotten += 1;
        match address {
            Some(a) => s.book.forget(a),
            None => s.book.forget_addresses(),
        }
    })
}

pub fn remembered(kept: &Kept) -> io::Result<Vec<RememberedAddress>> {
    read(kept).map(|s| s.book.addresses)
}

/// A backup's two strings, as Android's `address.counts` and `address.remembered`.
pub fn data(kept: &Kept) -> io::Result<(String, String)> {
    read(kept).map(|s| (s.book.serialize_counts(), s.book.serialize_addresses()))
}

/// A restore's: merged into what is there, or in its place.
pub fn put(kept: &Kept, counts: &str, addresses: &str, merge: bool) -> io::Result<Stored> {
    let theirs = AddressBook::parse(counts, addresses);
    update(kept, |s| {
        if merge {
            s.book.merge(&theirs);
        } else {
            s.book = theirs;
        }
    })
}

/// The book in [kept] rides in the learning backups of the engines on [user_dir], as Android's does: called before an
/// engine opens there, as a restore left waiting is merged as it opens. One that does not read is in no backup.
pub fn back_up_with(user_dir: &Path, kept: Kept) {
    let put_into = kept.clone();
    address_backups::register(
        user_dir,
        move || {
            data(&kept).inspect_err(|e| typist::to_sink(Level::Error, "addresses not backed up", &e.to_string())).ok()
        },
        move |counts, addresses, merge| {
            if let Err(e) = put(&put_into, counts, addresses, merge) {
                typist::to_sink(Level::Error, "addresses not restored", &e.to_string());
            }
        },
    );
}

/// What a field holds, as read: None where nothing could be, the whole only if each part is shorter than [READ].
pub fn read_of(text: Option<(&str, &str, &str)>) -> Read {
    match text {
        None => Read::Nothing,
        Some((before, selected, after)) => {
            let short = |t: &str| t.encode_utf16().count() < READ;
            if short(before) && short(selected) && short(after) {
                Read::Text(format!("{before}{selected}{after}"))
            } else {
                Read::TooLong
            }
        }
    }
}

/// The keyboard's: the field it is in, what it learned and offers there. The lists and the book as the field started.
#[derive(Debug)]
pub struct Strip {
    kept: Kept,
    field: Option<AddressField>,
    learns: bool,
    lists: AddressLists,
    book: AddressBook,
    // the book without its addresses, offered while they are not remembered
    bare: AddressBook,
    learning: AddressLearning,
    paused: Option<Paused>,
}

/// What [Strip::pause] learned.
#[derive(Debug)]
struct Paused {
    text: String,
    before: AddressBook,
    after: AddressBook,
}

impl Strip {
    pub fn new(kept: Kept) -> Self {
        Self {
            kept,
            field: None,
            learns: false,
            lists: AddressLists::default(),
            book: AddressBook::default(),
            bare: AddressBook::default(),
            learning: AddressLearning::default(),
            paused: None,
        }
    }

    /// A field starts (`name` as the context memory names it): the one left before learned if it was changed. `learns`
    /// false where nothing is (a password's, the habits off): read for the suggestions alone. Lists None for the default
    /// ones. The book not read (before the first unlock): nothing learned.
    pub fn start(
        &mut self,
        name: &str,
        field: Option<AddressField>,
        held: Read,
        learns: bool,
        lists: AddressLists,
        remember: bool,
    ) -> io::Result<()> {
        if !self.learning.same_field(name, field.filter(|_| learns), &held) {
            self.left_as_paused();
        }
        self.resume().ok();
        self.field = field;
        let stored = read(&self.kept);
        let learned = self.learns;
        self.learns = learns && stored.is_ok();
        // unread, the field left is not learned from: the forgettings may not be the field's, as at the end
        let forgotten = stored.as_ref().map_or(-1, |s| s.forgotten);
        let stored = stored.unwrap_or_default();
        self.lists = lists;
        let left = self.learning.start(name, field.filter(|_| self.learns), held, forgotten);
        // the field left was learned from as it started, not as this one does
        let learned = match left.filter(|_| learned) {
            Some(left) => self.learn(&left, remember),
            None => Ok(stored.clone()),
        };
        self.keep(learned.as_ref().map_or(stored.book, |s| s.book.clone()));
        learned.map(|_| ())
    }

    fn keep(&mut self, book: AddressBook) {
        let mut bare = book.clone();
        bare.forget_addresses();
        (self.book, self.bare) = (book, bare);
    }

    // a field left with the text [Strip::pause] learned stays learned: taken back and learned again, a write that fails
    // between would lose it
    fn left_as_paused(&mut self) {
        let left = self.learning.left().filter(|_| self.learns);
        if self.paused.as_ref().is_some_and(|p| left.is_some_and(|l| l.text == p.text)) {
            self.paused = None;
            self.learning = AddressLearning::default();
        }
    }

    // what [Strip::pause] learned of the same field and could not take back goes in the same write
    fn learn(&mut self, left: &Left, remember: bool) -> io::Result<Stored> {
        let stored = update(&self.kept, |s| {
            self.paused.iter().for_each(|p| take_back(&mut s.book, p));
            s.book.left(left.field, &left.text, &self.lists, remember, &left.started)
        })?;
        self.paused = None;
        Ok(stored)
    }

    pub fn field(&self) -> Option<AddressField> {
        self.field
    }

    /// The field read again as its cursor moved.
    pub fn seen(&mut self, held: Read) {
        if self.learns {
            self.learning.seen(held);
        }
    }

    /// `habits` off: the suffixes in order alone; `remembers` off: no address offered, kept for when it is on again.
    pub fn suggest(&self, before: &str, after: &str, habits: bool, remembers: bool) -> Vec<AddressSuggestion> {
        let Some(field) = self.field else { return Vec::new() };
        let book = habits.then_some(if remembers { &self.book } else { &self.bare });
        suggest(field, before, after, &self.lists, book, READ)
    }

    /// The app may go without another word, or be back at once: the field learned as it is, till [Self::resume].
    pub fn pause(&mut self, remember: bool) -> io::Result<()> {
        self.resume()?;
        if !self.learns || self.learning.left().is_none() {
            return Ok(());
        }
        let mut paused = None;
        update(&self.kept, |s| {
            let Some(left) = self.learning.held(s.forgotten) else { return };
            let before = s.book.clone();
            s.book.left(left.field, &left.text, &self.lists, remember, &left.started);
            // as the file will have it, its counts in another order
            paused = Some(Paused { text: left.text, before, after: Stored::parse(&s.text()).book });
        })?;
        self.paused = paused;
        Ok(())
    }

    /// The same field goes on: what [Self::pause] learned taken back; where it is not written, by the next to write.
    pub fn resume(&mut self) -> io::Result<()> {
        let Some(paused) = &self.paused else { return Ok(()) };
        update(&self.kept, |s| take_back(&mut s.book, paused))?;
        self.paused = None;
        Ok(())
    }

    /// The field turned secret: nothing of it is learned, the suggestions stay.
    pub fn unlearn(&mut self) -> io::Result<()> {
        self.learns = false;
        self.resume()
    }

    /// The keyboard going away: the field as left learned.
    pub fn end(&mut self, remember: bool) -> io::Result<()> {
        self.left_as_paused();
        self.resume().ok();
        self.field = None;
        // unread, nothing is learned: the forgettings may not be the field's
        let forgotten = read(&self.kept).map(|s| s.forgotten).unwrap_or(-1);
        match self.learning.end(forgotten) {
            Some(left) if self.learns => self.learn(&left, remember).map(|_| ()),
            _ => Ok(()),
        }
    }
}

// [book] without what made [after] of [before]: as it was, or, another since (forgotten in the app, a backup put back),
// less what was counted and the addresses that leaves with none
fn take_back(book: &mut AddressBook, Paused { before, after, .. }: &Paused) {
    if book == after {
        *book = before.clone();
        return;
    }
    for (key, n) in &after.counts {
        let more = n - before.count(key);
        book.counts.iter_mut().filter(|(k, _)| k == key && more > 0).for_each(|(_, c)| *c -= more);
    }
    book.counts.retain(|(_, c)| *c > 0);
    let of = |book: &AddressBook, a: &str| book.addresses.iter().find(|b| b.address == a).map_or(0, |b| b.count);
    for a in &mut book.addresses {
        a.count -= (of(after, &a.address) - of(before, &a.address)).max(0);
    }
    book.addresses.retain(|a| a.count > 0);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strip(dir: &tempfile::TempDir) -> Strip {
        Strip::new(Kept::new(dir.path().into()).with_locked_reads(false))
    }

    fn text(t: &str) -> Read {
        Read::Text(t.into())
    }

    fn kept(s: &Strip) -> Vec<(String, i32)> {
        remembered(&s.kept).unwrap().into_iter().map(|a| (a.address, a.count)).collect()
    }

    // iOS: Control Center or an alert, or the app swiped away under it
    #[test]
    fn paused_a_field_is_learned_till_it_goes_on() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = strip(&dir);
        let start = |s: &mut Strip, name: &str| {
            s.start(name, Some(AddressField::Email), text(""), true, AddressLists::default(), true).unwrap();
        };
        let one = |a: &str| vec![(a.to_string(), 1)];
        start(&mut s, "a");
        s.seen(text("zhang@gmail.co"));
        s.pause(true).unwrap();
        s.pause(true).unwrap();
        assert_eq!(kept(&s), one("zhang@gmail.co"));
        s.resume().unwrap();
        assert!(kept(&s).is_empty());
        s.seen(text("zhang@gmail.com"));
        s.pause(true).unwrap();
        s.end(true).unwrap();
        assert_eq!(kept(&s), one("zhang@gmail.com"), "once");

        // the same field started again, no resume told: not a field left, whose half address would stay
        start(&mut s, "d");
        s.seen(text("zhao@gmail.co"));
        s.pause(true).unwrap();
        s.start("d", Some(AddressField::Email), text("zhao@gmail.co"), true, AddressLists::default(), true).unwrap();
        s.seen(text("zhao@gmail.com"));
        s.end(true).unwrap();
        assert_eq!(kept(&s).into_iter().filter(|a| a.0.starts_with("zhao")).collect::<Vec<_>>(), one("zhao@gmail.com"));

        // forgotten in the app meanwhile: not put back
        start(&mut s, "b");
        s.seen(text("li@qq.com"));
        s.pause(true).unwrap();
        forget(&s.kept, None).unwrap();
        s.resume().unwrap();
        s.end(true).unwrap();
        assert!(kept(&s).is_empty());

        start(&mut s, "c");
        s.seen(text("wang@qq.com"));
        s.pause(true).unwrap();
        s.unlearn().unwrap();
        s.pause(true).unwrap();
        s.end(true).unwrap();
        assert!(kept(&s).is_empty(), "turned secret");
    }

    // iOS: a field that shows its password (or turns out to be one) after the keyboard was away; the process may be killed
    // before another word
    #[test]
    fn a_field_turned_secret_leaves_none_of_what_a_pause_learned() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = strip(&dir);
        s.start("a", Some(AddressField::Email), text(""), true, AddressLists::default(), true).unwrap();
        s.seen(text("zhang@gmail.com"));
        s.pause(true).unwrap();
        assert_eq!(kept(&s), [("zhang@gmail.com".to_string(), 1)]);
        s.unlearn().unwrap();
        assert!(kept(&s).is_empty());
        s.pause(true).unwrap();
        assert!(kept(&s).is_empty(), "away again");
    }

    #[test]
    fn what_a_pause_learned_is_taken_back_once_it_can_be_written_and_from_a_book_changed_since() {
        for (busy, changed) in [(true, false), (false, true), (true, true)] {
            for secret in [false, true] {
                let dir = tempfile::tempdir().unwrap();
                let book = Kept::new(dir.path().into()).with_locked_reads(true);
                put(&book, "2\t@gmail.com", "2\tli@gmail.com", false).unwrap();
                let mut s = Strip::new(book.clone());
                let email = Some(AddressField::Email);
                s.start("a", email, text(""), true, AddressLists::default(), true).unwrap();
                s.seen(text("li@gmail.com zhang@gmail.co"));
                s.pause(true).unwrap();
                if changed {
                    put(&book, "", "1\twang@qq.com", true).unwrap();
                }
                if busy {
                    let _held = book.hold().unwrap();
                    assert!(s.resume().is_err());
                }
                s.seen(text("li@gmail.com zhang@gmail.com"));
                if secret {
                    s.unlearn().unwrap();
                }
                s.end(true).unwrap();
                let mut now = remembered(&book).unwrap();
                now.retain(|a| a.address != "wang@qq.com");
                now.sort_by(|a, b| a.address.cmp(&b.address));
                let told: Vec<_> = now.iter().map(|a| (a.address.as_str(), a.count)).collect();
                let expected =
                    if secret { &[("li@gmail.com", 2)][..] } else { &[("li@gmail.com", 3), ("zhang@gmail.com", 1)] };
                let why = format!("busy {busy}, changed {changed}, secret {secret}");
                assert_eq!(told, expected, "{why}");
                let counts = if secret { "2\t@gmail.com" } else { "4\t@gmail.com" };
                assert_eq!(data(&book).unwrap().0, counts, "{why}");
            }
        }
    }

    // the book held as the field ends or another starts: by the start after it what stands is what a pause learned
    // whole, less one typed on since
    #[test]
    fn a_field_left_while_the_book_is_held_keeps_what_a_pause_learned_only_where_it_ended_on_that() {
        let mut wrong = Vec::new();
        for (whole, by_start, locked_reads) in (0..8).map(|row| (row & 1 == 0, row & 2 == 0, row & 4 == 0)) {
            let dir = tempfile::tempdir().unwrap();
            let book = Kept::new(dir.path().into()).with_locked_reads(locked_reads);
            let mut s = Strip::new(book.clone());
            let start = |s: &mut Strip, name: &str| {
                s.start(name, Some(AddressField::Email), text(""), true, AddressLists::default(), true)
            };
            start(&mut s, "a").unwrap();
            s.seen(text(if whole { "zhang@gmail.com" } else { "zhang@gmail.co" }));
            s.pause(true).unwrap();
            s.seen(text("zhang@gmail.com"));
            {
                let _held = book.hold().unwrap();
                assert!(s.resume().is_err());
                _ = if by_start { start(&mut s, "b") } else { s.end(true) };
            }
            start(&mut s, "c").unwrap();
            let now = (kept(&s), data(&book).unwrap().0);
            let expected = if whole {
                (vec![("zhang@gmail.com".to_string(), 1)], "1\t@gmail.com".into())
            } else {
                Default::default()
            };
            if now != expected {
                wrong.push(format!("whole {whole}, by_start {by_start}, locked_reads {locked_reads}: {now:?}"));
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    fn shown(s: &Strip, before: &str) -> Vec<String> {
        s.suggest(before, "", true, true).into_iter().map(|s| s.shown).collect()
    }

    #[test]
    fn an_email_typed_in_a_field_is_offered_in_the_next_and_kept_in_the_file() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = strip(&dir);
        let email = Some(AddressField::Email);
        s.start("mail", email, text(""), true, AddressLists::default(), true).unwrap();
        s.seen(text("zhang@qq.com"));
        s.start("other", email, text(""), true, AddressLists::default(), true).unwrap();
        assert!(shown(&s, "zh").contains(&"zhang@qq.com".to_string()), "{:?}", shown(&s, "zh"));
        // another keyboard (the app's page) reads the same
        let kept = Kept::new(dir.path().into()).with_locked_reads(false);
        assert_eq!(remembered(&kept).unwrap().len(), 1);
    }

    #[test]
    fn what_the_app_put_in_and_a_field_not_learned_from_teach_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = strip(&dir);
        let email = Some(AddressField::Email);
        s.start("reply", email, text("li@163.com"), true, AddressLists::default(), true).unwrap();
        s.start("secret", email, text(""), false, AddressLists::default(), true).unwrap();
        s.seen(text("wang@qq.com"));
        s.end(true).unwrap();
        let kept = Kept::new(dir.path().into()).with_locked_reads(false);
        assert_eq!(read(&kept).unwrap(), Stored::default());
    }

    #[test]
    fn an_address_forgotten_while_its_field_is_open_is_not_learned_as_it_is_left() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = strip(&dir);
        let kept = Kept::new(dir.path().into()).with_locked_reads(false);
        s.start("mail", Some(AddressField::Email), text(""), true, AddressLists::default(), true).unwrap();
        s.seen(text("zhang@qq.com"));
        forget(&kept, None).unwrap();
        s.end(true).unwrap();
        assert!(remembered(&kept).unwrap().is_empty());
    }

    #[test]
    fn a_field_left_as_the_next_starts_unread_is_not_learned_from() {
        let dir = tempfile::tempdir().unwrap();
        let kept = Kept::new(dir.path().into()).with_locked_reads(true);
        let mut s = Strip::new(kept.clone());
        let email = Some(AddressField::Email);
        s.start("mail", email, text(""), true, AddressLists::default(), true).unwrap();
        s.seen(text("zhang@qq.com"));
        forget(&kept, None).unwrap();
        {
            // the app at the book: this read waits and fails
            let _held = kept.hold().unwrap();
            s.start("other", email, text(""), true, AddressLists::default(), true).unwrap();
        }
        s.end(true).unwrap();
        assert!(remembered(&kept).unwrap().is_empty());
    }

    #[test]
    fn the_suffixes_come_in_their_order_with_habits_off_and_addresses_not_while_not_remembered() {
        let dir = tempfile::tempdir().unwrap();
        let kept = Kept::new(dir.path().into()).with_locked_reads(false);
        put(&kept, "9\t@gmail.com", "3\tzhang@gmail.com", false).unwrap();
        let mut s = strip(&dir);
        s.start("mail", Some(AddressField::Email), text(""), true, AddressLists::default(), true).unwrap();
        let of = |habits, remembers| -> Vec<String> {
            s.suggest("zhang@", "", habits, remembers).into_iter().map(|s| s.shown).collect()
        };
        assert_eq!(of(true, true)[0], "zhang@gmail.com");
        assert_eq!(of(false, true)[0], "@qq.com");
        assert!(!of(true, false).iter().any(|a| a.contains("zhang")), "{:?}", of(true, false));
        assert_eq!(of(true, false)[0], "@gmail.com");
    }

    #[test]
    fn a_text_longer_than_read_is_too_long_and_none_read_is_nothing() {
        let long = "a".repeat(READ);
        assert_eq!(read_of(Some(("ab", "", "c"))), text("abc"));
        assert_eq!(read_of(Some((&long, "", ""))), Read::TooLong);
        assert_eq!(read_of(None), Read::Nothing);
    }

    #[test]
    fn a_restore_merges_into_the_book_or_takes_its_place() {
        let dir = tempfile::tempdir().unwrap();
        let kept = Kept::new(dir.path().into()).with_locked_reads(false);
        put(&kept, "", "2\ta@qq.com", false).unwrap();
        put(&kept, "", "1\tb@qq.com", true).unwrap();
        assert_eq!(remembered(&kept).unwrap().len(), 2);
        put(&kept, "", "1\tc@qq.com", false).unwrap();
        assert_eq!(data(&kept).unwrap(), (String::new(), "1\tc@qq.com".into()));
    }
}
