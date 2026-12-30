//! macOS and Linux: how the shell and the settings program reach the engine, and that there is one engine to a folder.
//! For a shell: [stream] over a socket or [inside] one process, behind a [dial::Dialler]; for the settings program
//! [admin]; for the engine [serve], with [lock] and [doors]; [watch] tells each that its file was replaced.
#![cfg(unix)]

#[cfg(feature = "settings")]
pub mod admin;
pub mod dial;
#[cfg(feature = "engine")]
pub mod doors;
pub mod folder;
#[cfg(feature = "engine")]
pub mod inside;
#[cfg(any(feature = "engine", feature = "settings"))]
pub mod lock;
#[cfg(feature = "engine")]
pub mod serve;
pub mod stream;
pub mod system;
pub mod watch;
