//! A keyboard's typing for the platforms past Android: [typist::Typist] over the Android binding's engine
//! (`youmo-engine-ffi`'s `RustEngine`, its files from `youmo-pack`'s [DataSource]). The bindings (`ffi-ios`'s UniFFI,
//! `ffi-ohos`'s N-API) only convert, so this crate's tests hold everything but the conversions.

pub mod address_backups;
pub mod bar_toggles;
pub mod base_dictionaries;
pub mod card;
pub mod clips;
pub mod common_words;
pub mod english_words;
pub mod fonts;
pub mod host;
pub mod import_work;
pub mod kept_backups;
pub mod menu;
pub mod methods;
pub mod opener;
pub mod phrases;
pub mod rare_chars;
pub mod table_board;
pub mod touch;
pub mod typist;
pub mod voice;
pub mod voice_ask;
pub mod word_files;
pub mod word_rows;

pub use youmo_pack::DataSource;

#[cfg(test)]
mod card_tests;
#[cfg(test)]
mod host_tests;
#[cfg(test)]
mod ink_tests;
#[cfg(test)]
mod press_tests;
#[cfg(test)]
mod tests;
