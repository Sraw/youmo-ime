//! The address bar's book in the learning backups, as Android's `AddressStore` rides in them (the core's `BackupControl`
//! takes it out with a backup, merges it in with a restore and puts it back with a 退回恢复前). On iOS and HarmonyOS the
//! book is youmo-kept's file, and kept depends on this crate: the platform registers the book for a user directory
//! before an engine opens there, as a restore left waiting is merged as the engine opens.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use youmo_engine::text::lossy;
use youmo_engine_ffi::AddressData;

/// The book's two strings, Android's `address.counts` and `address.remembered`; None where it did not read, so a backup
/// carries none and nothing unread is written back.
pub type Get = dyn Fn() -> Option<(String, String)> + Send + Sync;
/// A restore's: the counts and addresses merged into the book, or put in its place.
pub type Put = dyn Fn(&str, &str, bool) + Send + Sync;

struct Book {
    get: Box<Get>,
    put: Box<Put>,
}

// by user directory, so engines on different ones (the tests') keep their own
fn books() -> &'static Mutex<HashMap<PathBuf, Arc<Book>>> {
    static BOOKS: OnceLock<Mutex<HashMap<PathBuf, Arc<Book>>>> = OnceLock::new();
    BOOKS.get_or_init(Mutex::default)
}

/// The book of the engines on [user_dir], from now on for the process; a second call's takes the place of the first.
pub fn register(
    user_dir: &Path,
    get: impl Fn() -> Option<(String, String)> + Send + Sync + 'static,
    put: impl Fn(&str, &str, bool) + Send + Sync + 'static,
) {
    let book = Arc::new(Book { get: Box::new(get), put: Box::new(put) });
    books().lock().unwrap_or_else(|p| p.into_inner()).insert(user_dir.to_path_buf(), book);
}

// not held while the book is read or written: a restore's merge may reach the book of another directory's engine
fn book(user_dir: Option<&Path>) -> Option<Arc<Book>> {
    books().lock().unwrap_or_else(|p| p.into_inner()).get(user_dir?).cloned()
}

pub(crate) fn data(user_dir: Option<&Path>) -> Option<AddressData> {
    let (counts, addresses) = (book(user_dir)?.get)()?;
    Some(AddressData { counts: counts.as_str().into(), addresses: addresses.as_str().into() })
}

pub(crate) fn put(user_dir: Option<&Path>, data: &AddressData, merge: bool) {
    if let Some(book) = book(user_dir) {
        (book.put)(&lossy(&data.counts.0), &lossy(&data.addresses.0), merge);
    }
}
