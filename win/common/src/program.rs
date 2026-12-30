//! What kind of program a field is in, which its file's name tells.

use std::path::Path;

// a console program's window is its console host's
const TERMINALS: [&str; 19] = [
    "windowsterminal.exe",
    "openconsole.exe",
    "conhost.exe",
    "mintty.exe",
    "alacritty.exe",
    "wezterm-gui.exe",
    "tabby.exe",
    "putty.exe",
    "kitty.exe",
    "mobaxterm.exe",
    "conemu.exe",
    "conemu64.exe",
    "hyper.exe",
    "warp.exe",
    "xshell.exe",
    "securecrt.exe",
    "windterm.exe",
    "ghostty.exe",
    "rio.exe",
];

pub fn is_terminal(file: &Path) -> bool {
    file.file_name().is_some_and(|name| TERMINALS.iter().any(|t| name.eq_ignore_ascii_case(t)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_terminal_is_told_by_its_file_whatever_its_folder_and_case() {
        for (file, is) in [
            ("conhost.exe", true),
            (r"C:\x\OpenConsole.EXE", true),
            (r"C:\Program Files\WindowsApps\Microsoft.WindowsTerminal_1.21\WindowsTerminal.exe", true),
            (r"C:\x\notepad.exe", false),
            (r"C:\conhost.exe\notepad.exe", false),
        ] {
            assert_eq!(is_terminal(Path::new(file)), is, "{file}");
        }
    }
}
