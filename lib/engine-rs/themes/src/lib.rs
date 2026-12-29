//! Themes outside the keyboard, for a platform whose app keeps them by id (iOS, HarmonyOS; Android's `ThemeFilesManager`
//! keeps them by name): `<themes>/<id>/` as a backup restores them, a setting naming one `user:<id>`. The platform
//! decodes images, opens fonts and decrypts ([Codec]); nothing else here is its.

mod chosen;
mod drawn;
pub mod guard;
mod import;
mod layouts;
pub use youmo_skin_zip::names;
pub mod png;
pub mod said;
pub mod skins;
mod store;
pub mod trial;

pub use chosen::{BUILT_IN, BuiltIn, Shown, Slots, built_in, kept, named, picked, shown};
pub use drawn::{Copy, DRAWN, Drawn, ToDraw, copy_name, drawn, may_try, ready, refusal, refuse, to_draw, tried};
pub use import::{Import, Opened, Refused, open, open_here};
pub use layouts::{Layouts, MAX_USER_LAYOUTS, Made};
pub(crate) use store::layout_files;
pub use store::stamp;
pub use store::{FileNames, Listed, delete, export, file_names, give_up, list, place, sweep, versions};

use std::path::Path;
pub use youmo_scene::skin::pixels::Pixels;

pub use youmo_backup::{THEME_XML, THEME_XML_BYTES, valid_id};
pub use youmo_scene::APP_VERSION;

/// What an import asks of the system.
pub trait Codec {
    /// By its header; none where the system could not open it.
    fn image_size(&self, file: &Path) -> Option<(u32, u32)>;

    fn font_reads(&self, file: &Path) -> bool;

    /// Whether the user has let the import go: a skin's conversion ends at its next picture.
    fn let_go(&self) -> bool {
        false
    }

    /// Not premultiplied; none for what is no image, or one past `most` pixels (told by its header, before decoding).
    fn image(&self, bytes: &[u8], most: u64) -> Option<Pixels>;

    /// AES-256-CBC with PKCS#7 by `skin::files::SOGOU_KEY` and `SOGOU_IV`; none where the padding is wrong, or from a
    /// codec without the cipher (the iPhone's, which the workspace's `--all-features` builds with this on).
    #[cfg(feature = "sealed-skins")]
    fn unseal(&self, _sealed: &[u8]) -> Option<Box<dyn std::io::Read + '_>> {
        None
    }

    /// How large the files of a sealed skin may be: a phone low on memory takes less than the limit.
    #[cfg(feature = "sealed-skins")]
    fn most_unsealed(&self) -> i32 {
        i32::MAX
    }
}
