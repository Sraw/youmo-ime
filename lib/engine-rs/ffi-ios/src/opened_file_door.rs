//! What a file another app opens with this one is (`backup`'s `opened_file`), for `onOpenURL`.

use crate::panics::calm;
use youmo_backup::opened_file;

#[derive(uniffi::Enum, Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpenedFile {
    Pack,
    Backup,
    Theme,
    Layout,
    Scheme,
    Dictionary,
    Other,
}

/// How much of a file [opened_file] looks at.
#[uniffi::export]
pub fn opened_file_head() -> u32 {
    opened_file::HEAD as u32
}

/// [head]: the file's first [opened_file_head] bytes, or all of it; [name] its name.
#[uniffi::export]
pub fn opened_file(head: Vec<u8>, name: String) -> OpenedFile {
    calm(
        || OpenedFile::Other,
        || match opened_file::of(&head, Some(&name)) {
            opened_file::OpenedFile::Pack => OpenedFile::Pack,
            opened_file::OpenedFile::Backup => OpenedFile::Backup,
            opened_file::OpenedFile::Theme => OpenedFile::Theme,
            opened_file::OpenedFile::Layout => OpenedFile::Layout,
            opened_file::OpenedFile::Scheme => OpenedFile::Scheme,
            opened_file::OpenedFile::Dictionary => OpenedFile::Dictionary,
            opened_file::OpenedFile::Other => OpenedFile::Other,
        },
    )
}
