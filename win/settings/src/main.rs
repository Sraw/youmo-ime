//! The settings program. The page in its window asks the engine's process for everything, through [engine]: this one
//! opens no engine, writes none of the user's data, and connects to nothing.
//!
//! `youmo-settings [home|quick]`: the page to begin with; a second one brings the first to the front and ends.
#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(not(windows))]
fn main() {
    eprintln!("Windows only");
    std::process::exit(2);
}

#[cfg(windows)]
mod alone;
#[cfg(windows)]
mod engine;
#[cfg(windows)]
mod files;
#[cfg(windows)]
mod system;
#[cfg(windows)]
mod window;

#[cfg(windows)]
fn main() {
    let asked = std::env::args().nth(1);
    let page = alone::PAGES.into_iter().find(|p| Some(*p) == asked.as_deref()).unwrap_or(alone::PAGES[0]);
    // the first one shows the page
    let Some(alone) = alone::begin(page) else { return };
    window::run(page, alone);
}
