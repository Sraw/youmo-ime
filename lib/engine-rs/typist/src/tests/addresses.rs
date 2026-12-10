//! The address book registered for a user directory rides in its learning backups as Android's does.

use super::*;
use crate::address_backups;
use std::fs;
use std::sync::Mutex;
use youmo_board::address_book::AddressBook;
use youmo_engine::learn::backup::backups::DIR;
use youmo_engine::learn::backup::learn_backup;
use youmo_engine::learn::backup::restore_stash;

type Shared = Arc<Mutex<AddressBook>>;

/// A book for [user_dir] as kept's: merged or replaced as told.
fn book(user_dir: &Path, counts: &str, addresses: &str) -> Shared {
    let book = Arc::new(Mutex::new(AddressBook::parse(counts, addresses)));
    let (get, put) = (book.clone(), book.clone());
    address_backups::register(
        user_dir,
        move || {
            let b = get.lock().unwrap();
            Some((b.serialize_counts(), b.serialize_addresses()))
        },
        move |counts, addresses, merge| {
            let theirs = AddressBook::parse(counts, addresses);
            let mut b = put.lock().unwrap();
            if merge { b.merge(&theirs) } else { *b = theirs }
        },
    );
    book
}

fn listed(book: &Shared) -> (String, String) {
    let b = book.lock().unwrap();
    (b.serialize_counts(), b.serialize_addresses())
}

/// A backup of an install that remembered li@qq.com and counted @qq.com, as its export wrote it.
fn exported(name: &str) -> (PathBuf, PathBuf, Vec<u8>) {
    let (p, dir) = (pack(name), scratch(&format!("{name}-files")));
    let other = dir.join("other");
    fs::create_dir_all(&other).unwrap();
    book(&other, "3\t@qq.com", "2\tli@qq.com");
    let mut t = Typist::open(&p, Some(&other), ZONE, NOW).unwrap();
    make_a_word(&mut t);
    let copy = dir.join("copy");
    t.export_words(&copy).unwrap();
    t.close(5000).unwrap();
    (p, dir.join("user"), fs::read(&copy).unwrap())
}

#[test]
fn a_restore_merges_the_backups_addresses_and_going_back_puts_the_phones_back() {
    let (p, user, bytes) = exported("addresses-restore");
    fs::create_dir_all(user.join(DIR)).unwrap();
    fs::write(user.join(DIR).join("learn-1.fxlb"), &bytes).unwrap();
    let phone = book(&user, "1\t@163.com", "1\tzhang@163.com");
    let mut t = Typist::open(&p, Some(&user), ZONE, NOW).unwrap();
    assert_eq!(t.restore_kept("learn-1.fxlb", MAX_WORDS).unwrap().0, ImportDone::Restored);
    assert_eq!(listed(&phone), ("1\t@163.com\n3\t@qq.com".to_string(), "1\tzhang@163.com\n2\tli@qq.com".to_string()));
    assert_eq!(t.revert_restore(), Ok(ImportDone::Restored));
    assert_eq!(listed(&phone), ("1\t@163.com".to_string(), "1\tzhang@163.com".to_string()));

    t.close(5000).unwrap();
}

#[test]
fn a_restore_left_waiting_is_merged_into_the_book_as_the_engine_opens() {
    let (p, user, bytes) = exported("addresses-stash");
    let stash = user.join(restore_stash::DIR).join("1000");
    fs::create_dir_all(&stash).unwrap();
    fs::write(stash.join(restore_stash::BACKUP), &bytes).unwrap();
    let phone = book(&user, "", "");
    let mut t = Typist::open(&p, Some(&user), ZONE, NOW).unwrap();
    assert_eq!(listed(&phone), ("3\t@qq.com".to_string(), "2\tli@qq.com".to_string()));
    assert!(!user.join(restore_stash::DIR).exists());
    t.close(5000).unwrap();
}

#[test]
fn without_a_book_a_backup_carries_no_addresses() {
    let (p, user) = (pack("addresses-none"), scratch("addresses-none-files"));
    let mut t = Typist::open(&p, Some(&user), ZONE, NOW).unwrap();
    make_a_word(&mut t);
    let copy = user.join("copy");
    t.export_words(&copy).unwrap();
    t.close(5000).unwrap();
    assert!(learn_backup::read(&fs::read(&copy).unwrap()).unwrap().addresses.is_none());
}
