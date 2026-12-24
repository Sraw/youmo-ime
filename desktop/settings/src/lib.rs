//! What the settings program has on more than one system.

#[cfg(unix)]
pub mod door;
pub mod kinds;
#[cfg(target_os = "macos")]
pub mod passed;
