//! What kind of field the keys go into. macOS says of none that it is a password's: what there is is the program, and
//! that some program has secure input on.

/// `youmo-wire`'s `Field`, and the program's kind.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, uniffi::Record)]
pub struct MacField {
    /// A password: its keys are the program's.
    pub secret: bool,
    /// Typed in as any, nothing learned.
    pub private: bool,
    pub program: Program,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, uniffi::Enum)]
pub enum Program {
    Ordinary,
    Terminal,
    /// Nothing is learned in one that says no name.
    #[default]
    Unknown,
}

/// Who has secure input on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum Secure {
    Off,
    /// The program typed in.
    Front,
    /// Another, as a browser behind left on a password.
    Behind,
    /// The system names none.
    Someone,
}

// they ask for passwords and nothing else
const ASKING: [&str; 4] = [
    "com.apple.securityagent",
    "com.apple.loginwindow",
    "com.apple.localauthentication.uiagent",
    "com.apple.coreautha",
];

const TERMINALS: [&str; 10] = [
    "com.apple.terminal",
    "com.googlecode.iterm2",
    "com.mitchellh.ghostty",
    "net.kovidgoyal.kitty",
    "org.alacritty",
    "io.alacritty",
    "com.github.wez.wezterm",
    "dev.warp.warp-stable",
    "co.zeit.hyper",
    "org.tabby",
];

#[uniffi::export]
pub fn mac_field(bundle: Option<String>, secure: Secure) -> MacField {
    let name = bundle.unwrap_or_default().to_ascii_lowercase();
    let program = match name.as_str() {
        "" => Program::Unknown,
        n if TERMINALS.contains(&n) => Program::Terminal,
        _ => Program::Ordinary,
    };
    // a terminal keeps it on for hours, for every key typed there
    let secret = ASKING.contains(&name.as_str())
        || program != Program::Terminal && matches!(secure, Secure::Front | Secure::Someone);
    MacField { secret, private: secure != Secure::Off, program }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Secure::{Behind, Front, Off, Someone};

    #[test]
    fn a_password_is_known_by_who_has_secure_input_on() {
        for (bundle, secure, secret, private, program) in [
            ("com.apple.TextEdit", Off, false, false, Program::Ordinary),
            ("com.apple.TextEdit", Front, true, true, Program::Ordinary),
            ("com.apple.TextEdit", Behind, false, true, Program::Ordinary),
            ("com.apple.TextEdit", Someone, true, true, Program::Ordinary),
            ("com.apple.Terminal", Off, false, false, Program::Terminal),
            ("com.apple.Terminal", Front, false, true, Program::Terminal),
            ("com.googlecode.iterm2", Someone, false, true, Program::Terminal),
            ("com.apple.SecurityAgent", Off, true, false, Program::Ordinary),
            ("com.apple.loginwindow", Behind, true, true, Program::Ordinary),
            ("", Off, false, false, Program::Unknown),
            ("", Front, true, true, Program::Unknown),
        ] {
            assert_eq!(
                mac_field(Some(bundle.into()), secure),
                MacField { secret, private, program },
                "{bundle} {secure:?}"
            );
        }
        assert_eq!(mac_field(None, Off).program, Program::Unknown);
    }
}
