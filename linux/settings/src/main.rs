//! The settings program. The page in its window asks the engine's process for everything: this one opens no engine,
//! writes nothing of the user's but which keys fcitx5 is to have back, and connects to nothing but the session's bus and the engine's socket.
//!
//! `youmo-settings [home|quick|add]`: the page to begin with; a second one brings the first to the front and ends.

#[cfg(not(target_os = "linux"))]
fn main() {
    eprintln!("Linux only");
    std::process::exit(2);
}

#[cfg(target_os = "linux")]
mod alone;
#[cfg(target_os = "linux")]
mod dark;
#[cfg(target_os = "linux")]
mod files;
#[cfg(target_os = "linux")]
mod window;

#[cfg(target_os = "linux")]
fn main() {
    youmo_linux_common::leaves_no_core_by_limit();
    youmo_linux_common::panics_say_where();
    // with NVIDIA's driver the window stays white by the faster way, which this page has no need of
    const SLOWER: &str = "WEBKIT_DISABLE_DMABUF_RENDERER";
    if std::env::var_os(SLOWER).is_none() {
        // SAFETY: no other thread yet.
        unsafe { std::env::set_var(SLOWER, "1") };
    }
    // tao would panic for want of one
    if gtk::init().is_err() {
        eprintln!("youmo-settings: 打不开设置窗口：没有显示器，或者连不上（看 WAYLAND_DISPLAY 和 DISPLAY）");
        std::process::exit(1);
    }
    let engine = youmo_settings_linux::engine::Engine::new();
    let asked = std::env::args().nth(1);
    let page = alone::page(asked.as_deref().unwrap_or_default());
    // the first one shows the page
    let Some(alone) = alone::begin(page) else { return };
    window::run(engine, page, alone);
}
