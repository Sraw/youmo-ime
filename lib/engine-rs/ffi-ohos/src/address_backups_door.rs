//! The address book in the learning backups for ArkTS: kept's, as iOS's.

use napi_derive_ohos::napi;
use std::path::{Path, PathBuf};
use youmo_kept::addresses;
use youmo_kept::files::Kept;

/// The book in [dir] (kept's `addresses` file there) rides in the learning backups of the engines on [user_dir], as
/// Android's does: before an engine opens there, in each process.
#[napi(catch_unwind)]
pub fn back_up_addresses(user_dir: String, dir: String) {
    addresses::back_up_with(Path::new(&user_dir), Kept::new(PathBuf::from(dir)));
}
