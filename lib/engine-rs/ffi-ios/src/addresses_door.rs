//! 网址/邮箱后缀 for Swift (kept's `addresses`, HarmonyOS's too): the keyboard's strip, and the book for the app's page
//! and backups. The book is the file `addresses` in [dir], the App Group's `addresses` directory, under kept's lock.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use youmo_board::address_book::{AddressField, AddressLists};
use youmo_kept::addresses::{self, Strip, read_of};
use youmo_kept::files::Kept;

use crate::field_door::Around;
use crate::{TypingError, failed};

fn told<T>(done: io::Result<T>) -> Result<T, TypingError> {
    done.map_err(|e| failed(e.to_string()))
}

fn kept(dir: &str) -> Kept {
    Kept::new(PathBuf::from(dir))
}

/// Tapped: [delete_before] UTF-16 units before the cursor and [delete_after] after it go, [text] in their place, the
/// cursor [cursor] units into it.
#[derive(Debug, PartialEq, Eq, uniffi::Record)]
pub struct AddressOffer {
    pub shown: String,
    pub text: String,
    pub cursor: u32,
    pub delete_before: u32,
    pub delete_after: u32,
}

#[derive(uniffi::Record)]
pub struct RememberedAddress {
    pub address: String,
    pub count: i32,
}

/// A backup's two strings, Android's `address.counts` and `address.remembered`.
#[derive(uniffi::Record)]
pub struct AddressData {
    pub counts: String,
    pub addresses: String,
}

fn field_of(kind: &str) -> Option<AddressField> {
    match kind {
        "email" => Some(AddressField::Email),
        "url" => Some(AddressField::Url),
        _ => None,
    }
}

fn read(around: Option<Around>) -> youmo_board::address_learning::Read {
    read_of(around.as_ref().map(|a| (a.before.as_str(), a.selected.as_str(), a.after.as_str())))
}

/// The keyboard's, one for its process.
#[derive(uniffi::Object)]
pub struct AddressStrip(Mutex<Strip>);

#[uniffi::export]
impl AddressStrip {
    #[uniffi::constructor]
    pub fn new(dir: String) -> Arc<Self> {
        Arc::new(Self(Mutex::new(Strip::new(kept(&dir)))))
    }

    /// A field starts, [name] naming it among the others, [kind] the scene's (email, url or text), [around] read where it
    /// is an address's and learned from: the one left before learned if it was changed. [learns] false where nothing is
    /// (a password's, a private field, the habits off). The lists as the settings store them, a line each, nil for the
    /// default ones. False where the book could not be read or written: nothing learned then.
    #[allow(clippy::too_many_arguments)]
    pub fn start(
        &self,
        name: String,
        kind: String,
        around: Option<Around>,
        learns: bool,
        email: Option<String>,
        url: Option<String>,
        remember: bool,
    ) -> bool {
        crate::panics::calm(
            || false,
            || {
                let stored = crate::address_lists_door::address_suffixes(email, url);
                let lists = AddressLists { email: stored.email, url: stored.url };
                let mut strip = self.0.lock().unwrap_or_else(|e| e.into_inner());
                strip.start(&name, field_of(&kind), read(around), learns, lists, remember).is_ok()
            },
        )
    }

    /// The field read again as it changed: nil where it gave nothing, or the cursor selects.
    pub fn seen(&self, around: Option<Around>) {
        crate::panics::calm(
            || {},
            || {
                self.0.lock().unwrap_or_else(|e| e.into_inner()).seen(read(around));
            },
        )
    }

    /// What the bar offers for the text around the cursor; `habits` off: the suffixes in order alone; `remembers` off:
    /// no address offered.
    pub fn suggest(&self, before: String, after: String, habits: bool, remembers: bool) -> Vec<AddressOffer> {
        crate::panics::calm(Vec::new, || {
            let offer = |s: youmo_board::address_suggestions::AddressSuggestion| AddressOffer {
                shown: s.shown,
                text: s.text,
                cursor: s.cursor as u32,
                delete_before: s.delete_before as u32,
                delete_after: s.delete_after as u32,
            };
            let strip = self.0.lock().unwrap_or_else(|e| e.into_inner());
            strip.suggest(&before, &after, habits, remembers).into_iter().map(offer).collect()
        })
    }

    /// Whether the field is an address's, to be read as it changes.
    pub fn reads(&self) -> bool {
        crate::panics::calm(|| false, || self.0.lock().unwrap_or_else(|e| e.into_inner()).field().is_some())
    }

    /// The app may go without another word, or be back at once: the field learned as it is, till [Self::resume].
    pub fn pause(&self, remember: bool) -> bool {
        crate::panics::calm(|| false, || self.0.lock().unwrap_or_else(|e| e.into_inner()).pause(remember).is_ok())
    }

    /// The same field goes on: what [Self::pause] learned taken back.
    pub fn resume(&self) -> bool {
        crate::panics::calm(|| false, || self.0.lock().unwrap_or_else(|e| e.into_inner()).resume().is_ok())
    }

    /// The field turned secret: nothing of it is learned.
    pub fn unlearn(&self) -> bool {
        crate::panics::calm(|| false, || self.0.lock().unwrap_or_else(|e| e.into_inner()).unlearn().is_ok())
    }
}

#[uniffi::export]
pub fn addresses_remembered(dir: String) -> Result<Vec<RememberedAddress>, TypingError> {
    let of = |a: youmo_board::address_book::RememberedAddress| RememberedAddress { address: a.address, count: a.count };
    told(addresses::remembered(&kept(&dir))).map(|all| all.into_iter().map(of).collect())
}

/// One address, or all where nil.
#[uniffi::export]
pub fn forget_addresses(dir: String, address: Option<String>) -> Result<(), TypingError> {
    told(addresses::forget(&kept(&dir), address.as_deref())).map(|_| ())
}

#[uniffi::export]
pub fn address_data(dir: String) -> Result<AddressData, TypingError> {
    told(addresses::data(&kept(&dir))).map(|(counts, addresses)| AddressData { counts, addresses })
}

#[uniffi::export]
pub fn put_address_data(dir: String, data: AddressData, merge: bool) -> Result<(), TypingError> {
    told(addresses::put(&kept(&dir), &data.counts, &data.addresses, merge)).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn around(text: &str) -> Option<Around> {
        Some(Around { before: text.into(), selected: String::new(), after: String::new() })
    }

    // the app's restore of a settings backup on iOS: its learning left waiting, merged as the next engine opens
    // @Uat("PR-46")
    #[test]
    fn a_backups_addresses_are_merged_as_the_engine_opens_and_go_with_a_revert() {
        let home = tempfile::tempdir().unwrap();
        let at = |p: &str| home.path().join(p).to_string_lossy().into_owned();
        let data = home.path().join("data");
        std::fs::create_dir_all(data.join("engine")).unwrap();
        let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../parity/fixture.data");
        std::fs::copy(fixture, data.join("engine/pinyin.data")).unwrap();
        let open = |user: &str| crate::Keyboard::on_store(at("data"), at(user), 0, 0, false, None).unwrap();
        let names = |book: &str| -> Vec<String> {
            addresses_remembered(at(book)).unwrap().into_iter().map(|a| a.address).collect()
        };

        addresses::put(&kept(&at("book-a")), "", "2\tli@qq.com", false).unwrap();
        back_up_addresses(at("user-a"), at("book-a"));
        let k = open("user-a");
        k.export_words(at("copy")).unwrap();
        assert!(k.close(5000).unwrap());

        let stash = home.path().join("user-b/learn.restore/1000");
        std::fs::create_dir_all(&stash).unwrap();
        std::fs::rename(at("copy"), stash.join("learning.fxlb")).unwrap();
        addresses::put(&kept(&at("book-b")), "", "1\tzhang@163.com", false).unwrap();
        back_up_addresses(at("user-b"), at("book-b"));
        let k = open("user-b");
        assert_eq!(names("book-b"), ["zhang@163.com", "li@qq.com"]);
        k.revert_restore().unwrap();
        assert_eq!(names("book-b"), ["zhang@163.com"]);
        assert!(k.close(5000).unwrap());
    }

    #[test]
    fn an_email_left_in_one_field_is_offered_in_the_next() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path().to_string_lossy().to_string();
        let s = AddressStrip::new(d.clone());
        assert!(s.start("mail".into(), "email".into(), around(""), true, None, None, true));
        assert!(s.reads());
        s.seen(around("zhang@qq.com"));
        assert!(s.start("other".into(), "email".into(), around(""), true, None, None, true));
        let offered = s.suggest("zh".into(), String::new(), true, true);
        assert_eq!(offered[0].text, "zhang@qq.com", "{offered:?}");
        assert_eq!(addresses_remembered(d.clone()).unwrap().len(), 1);
        forget_addresses(d.clone(), None).unwrap();
        assert!(addresses_remembered(d).unwrap().is_empty());
        // a text field reads nothing
        assert!(s.start("text".into(), "text".into(), None, true, None, None, true));
        assert!(!s.reads());
    }

    #[test]
    fn a_suffix_is_offered_after_the_at() {
        let dir = tempfile::tempdir().unwrap();
        let s = AddressStrip::new(dir.path().to_string_lossy().to_string());
        s.start("mail".into(), "email".into(), around("a@"), false, None, None, true);
        let offered = s.suggest("a@".into(), String::new(), true, true);
        assert_eq!(offered[0].shown, "@qq.com");
        assert_eq!((offered[0].delete_before, offered[0].text.as_str()), (0, "qq.com"));
    }
}

/// The book in [dir] rides in the learning backups of the engines on [user_dir], as Android's does: before an engine
/// opens there, in each process.
#[uniffi::export]
pub fn back_up_addresses(user_dir: String, dir: String) {
    crate::panics::calm(
        || {},
        || {
            addresses::back_up_with(Path::new(&user_dir), kept(&dir));
        },
    )
}
