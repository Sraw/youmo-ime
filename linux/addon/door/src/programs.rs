//! What a program is by the name fcitx5 has for it: its program file's, or the one it goes by on Wayland. GNOME has
//! `gnome-shell` for them all, where only the field itself says that it is a terminal's.

use youmo_wire::message::Program;

// without what is before the last dot, as `org.kde.konsole` has
const TERMINALS: [&str; 39] = [
    "alacritty",
    "blackbox",
    "console",
    "contour",
    "cool-retro-term",
    "deepin-terminal",
    "foot",
    "footclient",
    "ghostty",
    "gnome-terminal",
    "gnome-terminal-server",
    "guake",
    "hyper",
    "kgx",
    "kitty",
    "konsole",
    "lxterminal",
    "mate-terminal",
    "mlterm",
    "ptyxis",
    "qterminal",
    "rio",
    "rxvt",
    "sakura",
    "st",
    "st-256color",
    "tabby",
    "terminal",
    "terminator",
    "terminology",
    "tilda",
    "tilix",
    "urxvt",
    "warp",
    "wezterm",
    "wezterm-gui",
    "xfce4-terminal",
    "xterm",
    "yakuake",
];

fn file(name: &str) -> String {
    name.trim().rsplit('/').next().unwrap_or_default().to_ascii_lowercase()
}

/// Our own settings program, by its file or its window's name.
pub fn is_ours(name: &str) -> bool {
    ["youmo-settings", "io.github.sraw.youmo.settings"].contains(&&*file(name))
}

/// `terminal`: the field says it is one's.
pub fn kind(name: &str, terminal: bool) -> Program {
    let last = file(name);
    let plain = last.rsplit('.').next().unwrap_or_default();
    match () {
        () if terminal || TERMINALS.contains(&plain) => Program::Terminal,
        () if last.is_empty() => Program::Unknown,
        () => Program::Ordinary,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn our_settings_are_told_by_either_name() {
        let all = ["youmo-settings", "/usr/bin/youmo-settings", "io.github.sraw.youmo.Settings", "gnome-settings", ""];
        assert_eq!(all.map(is_ours), [true, true, true, false, false]);
    }

    #[test]
    fn a_terminal_is_told_by_the_field_or_by_its_name() {
        for (name, says, is) in [
            ("gedit", false, Program::Ordinary),
            ("gnome-shell", true, Program::Terminal),
            ("gnome-shell", false, Program::Ordinary),
            ("org.kde.konsole", false, Program::Terminal),
            ("org.gnome.Console", false, Program::Terminal),
            ("com.mitchellh.ghostty", false, Program::Terminal),
            ("/usr/bin/xterm", false, Program::Terminal),
            ("XTerm", false, Program::Terminal),
            ("org.gnome.TextEditor", false, Program::Ordinary),
            ("", false, Program::Unknown),
            (" ", false, Program::Unknown),
            ("", true, Program::Terminal),
        ] {
            assert_eq!(kind(name, says), is, "{name}");
        }
    }
}
