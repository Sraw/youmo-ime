//! What a file another app opens with this one is (`backup`'s `opened_file`), for the ability's `viewData`.
use napi_derive_ohos::napi;
use napi_ohos::bindgen_prelude::Uint8Array;
use youmo_backup::opened_file::{self, OpenedFile};

/// How much of a file [opened_file] looks at.
#[napi(catch_unwind)]
pub fn opened_file_head() -> u32 {
    opened_file::HEAD as u32
}

/// [head]: the file's first [opened_file_head] bytes, or all of it; [name] its name. "" for nothing the app imports.
#[napi(catch_unwind)]
pub fn opened_file(head: Uint8Array, name: String) -> String {
    match opened_file::of(&head, Some(&name)) {
        OpenedFile::Pack => "pack",
        OpenedFile::Backup => "backup",
        OpenedFile::Theme => "theme",
        OpenedFile::Layout => "layout",
        OpenedFile::Scheme => "scheme",
        OpenedFile::Dictionary => "dictionary",
        OpenedFile::Other => "",
    }
    .to_string()
}
