//! A keyboard's typing for the platforms past Android: [typist::Typist] over the Android binding's engine
//! (`youmo-engine-ffi`'s `RustEngine`, its files from `youmo-pack`'s [DataSource]). The bindings (`ffi-ios`'s UniFFI,
//! `ffi-ohos`'s N-API) only convert, so this crate's tests hold everything but the conversions.

pub mod candidate_menu;
pub mod common_words;
pub mod host;
pub mod menu;
pub mod methods;
pub mod opener;
pub mod rare_chars;
pub mod table_board;
pub mod touch;
pub mod typist;
pub mod word_files;

pub use youmo_pack::DataSource;

#[cfg(test)]
mod host_tests;
#[cfg(test)]
mod ink_tests;
#[cfg(test)]
mod press_tests;
#[cfg(test)]
mod tests;
