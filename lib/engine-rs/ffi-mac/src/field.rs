//! What kind of field the keys go into. macOS says of none that it is a password's: what there is is the program, and
//! that some program has secure input on.

use crate::border::caught;
use youmo_wire::message::number;

/// `youmo-wire`'s `Field`, and the program's kind.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, uniffi::Record)]
pub struct MacField {
    /// A password: its keys are the program's.
    pub secret: bool,
    /// Typed in as any, nothing learned.
    pub private: bool,
    pub program: Program,
    /// Which program, by a number; 0: not known.
    #[uniffi(default = 0)]
    pub of: u64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, uniffi::Enum)]
pub enum Program {
    Ordinary,
    Terminal,
    /// Nothing is learned in one that says no name.
    #[default]
    Unknown,
}

/// Who has secure input on, as far as the system says.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum Holder {
    Nobody,
    /// Some process that is no program known, or none is named.
    Unnamed,
    Program {
        bundle: Option<String>,
        /// In the Dock, with windows of its own: no helper and no agent of another's.
        regular: bool,
        front: bool,
    },
}

#[derive(Clone, Copy, PartialEq)]
enum Secure {
    Off,
    /// Maybe for what is typed in here.
    Here,
    /// For another program surely, as a browser behind left on a password.
    Elsewhere,
}

// A panel that takes keys leaves another program the front one, and a helper may ask in its program's name: only a
// program of its own, behind and by another name, is not the one typed in.
fn secure(client: &str, holder: &Holder) -> Secure {
    let within = |a: &str, b: &str| a.strip_prefix(b).is_some_and(|rest| rest.is_empty() || rest.starts_with('.'));
    match holder {
        Holder::Nobody => Secure::Off,
        Holder::Program { bundle: Some(bundle), regular: true, front: false } if !bundle.is_empty() => {
            let bundle = bundle.to_ascii_lowercase();
            let same = client.is_empty() || within(client, &bundle) || within(&bundle, client);
            if same { Secure::Here } else { Secure::Elsewhere }
        }
        _ => Secure::Here,
    }
}

// they ask for passwords and nothing else
const ASKING: [&str; 4] = [
    "com.apple.securityagent",
    "com.apple.loginwindow",
    "com.apple.localauthentication.uiagent",
    "com.apple.coreautha",
];

// nothing typed in it is learned; its web view does not tell that its fields are private
const SETTINGS: &str = "io.github.sraw.youmo.settings";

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
pub fn mac_field(bundle: Option<String>, holder: Holder) -> MacField {
    // unknown, it is a password
    caught(|| field(bundle, &holder)).unwrap_or(MacField {
        secret: true,
        private: true,
        program: Program::Unknown,
        of: 0,
    })
}

fn field(bundle: Option<String>, holder: &Holder) -> MacField {
    let name = bundle.unwrap_or_default().to_ascii_lowercase();
    let program = match name.as_str() {
        "" => Program::Unknown,
        n if TERMINALS.contains(&n) => Program::Terminal,
        _ => Program::Ordinary,
    };
    let secure = secure(&name, holder);
    // a terminal keeps it on for hours, for every key typed there
    let secret = ASKING.contains(&name.as_str()) || program != Program::Terminal && secure == Secure::Here;
    MacField { secret, private: secure != Secure::Off || name == SETTINGS, program, of: number(&name) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Holder::{Nobody, Unnamed};

    fn program(bundle: &str, regular: bool, front: bool) -> Holder {
        Holder::Program { bundle: Some(bundle.into()), regular, front }
    }

    #[test]
    fn a_password_is_known_by_who_has_secure_input_on() {
        let front = |bundle| program(bundle, true, true);
        let behind = |bundle| program(bundle, true, false);
        for (bundle, holder, secret, private, kind) in [
            ("com.apple.TextEdit", Nobody, false, false, Program::Ordinary),
            ("com.apple.TextEdit", front("com.apple.TextEdit"), true, true, Program::Ordinary),
            ("com.apple.TextEdit", behind("com.apple.Safari"), false, true, Program::Ordinary),
            ("com.apple.TextEdit", Unnamed, true, true, Program::Ordinary),
            (SETTINGS, Nobody, false, true, Program::Ordinary),
            ("com.apple.Terminal", Nobody, false, false, Program::Terminal),
            ("com.apple.Terminal", front("com.apple.Terminal"), false, true, Program::Terminal),
            ("com.googlecode.iterm2", Unnamed, false, true, Program::Terminal),
            ("com.apple.SecurityAgent", Nobody, true, false, Program::Ordinary),
            ("com.apple.loginwindow", behind("com.apple.Safari"), true, true, Program::Ordinary),
            ("", Nobody, false, false, Program::Unknown),
            ("", front("com.apple.Safari"), true, true, Program::Unknown),
        ] {
            assert_eq!(
                mac_field(Some(bundle.into()), holder.clone()),
                MacField { secret, private, program: kind, of: number(&bundle.to_ascii_lowercase()) },
                "{bundle} {holder:?}"
            );
        }
        assert_eq!(mac_field(None, Nobody).program, super::Program::Unknown);
    }

    #[test]
    fn secure_input_is_anothers_only_where_nothing_ties_it_to_the_field() {
        for (client, holder, why) in [
            ("com.1password.1password", program("com.1password.1password", true, false), "its own panel over another"),
            ("com.google.Chrome", program("com.google.Chrome.helper", true, false), "its helper"),
            ("com.google.Chrome.app.x", program("com.google.chrome", true, false), "whose helper it is"),
            ("com.apple.Notes", program("com.apple.WebKit.WebContent", false, false), "a helper of who knows whom"),
            ("com.apple.Notes", program("com.bitwarden.desktop", true, true), "the front one"),
            ("com.apple.Notes", Holder::Program { bundle: None, regular: true, front: false }, "no name"),
            ("com.apple.Notes", program("", true, false), "no name either"),
            ("", program("com.apple.Safari", true, false), "a field of no name"),
        ] {
            assert!(mac_field(Some(client.into()), holder).secret, "{why}");
        }
        let other = mac_field(Some("com.apple.Notes".into()), program("com.apple.NotesPlus", true, false));
        assert!(!other.secret && other.private);
    }
}
