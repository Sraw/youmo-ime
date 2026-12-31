//! What keeps fcitx5, or IBus in its place, from typing with the input method, and the way out of each. `is` is the page's name for it.

use serde_json::{Value as Json, json};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Packages {
    Apt,
    Dnf,
    Pacman,
    Zypper,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fcitx5 {
    Absent,
    /// Runs or not: it loads nothing from outside of itself.
    Flatpak,
    Stopped,
    Runs,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Ibus {
    /// Our file for it is there.
    pub component: bool,
    pub runs: bool,
    /// The one that runs has read it; None: it did not answer.
    pub known: Option<bool>,
    /// The user has the input method on; None as before.
    pub on: Option<bool>,
}

/// As the system is now.
#[derive(Clone, Debug)]
pub struct Facts {
    pub packages: Packages,
    /// The desktops that let one program type, chosen in their own way; both on Wayland.
    pub kde: bool,
    pub gnome: bool,
    pub fcitx5: Fcitx5,
    pub version: Option<[u32; 3]>,
    /// Our addon's files are there.
    pub addon: bool,
    /// The fcitx5 that runs has read them; None: it did not answer.
    pub known: Option<bool>,
    /// The user has the input method on; None as before.
    pub on: Option<bool>,
    /// KDE has fcitx5 type.
    pub keyboard: bool,
    pub plasma: Option<[u32; 3]>,
    /// GNOME's extension that draws the candidates; None: GNOME does not say.
    pub kimpanel: Option<bool>,
    /// The toolkits whose programs fcitx5 has no module for, where they need one.
    pub lacks: Vec<&'static str>,
    /// The session has not the variables by which programs find it, where they need them.
    pub unset: bool,
    pub ibus: Ibus,
}

impl Facts {
    /// The user types through IBus: it runs and fcitx5 does not, or it is the only one we are installed for.
    pub fn by_ibus(&self) -> bool {
        self.fcitx5 != Fcitx5::Runs
            && if self.addon { self.ibus.component && self.ibus.runs } else { self.ibus.component || self.ibus.runs }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Trouble {
    pub is: &'static str,
    pub args: Vec<String>,
    pub command: Option<String>,
}

// what the addon is compiled with
const OLDEST: [u32; 3] = [5, 0, 21];
// reported to lose Shift and Ctrl together
const PLASMA: ([u32; 3], [u32; 3]) = ([5, 1, 7], [6, 7, 0]);

// typing goes on with these
const NOTES: [&str; 6] = ["old", "plasma", "kimpanel", "modules", "variables", "variables_bare"];

fn said(is: &'static str) -> Trouble {
    Trouble { is, args: Vec::new(), command: None }
}

fn by(is: &'static str, command: Option<impl Into<String>>) -> Trouble {
    Trouble { command: command.map(Into::into), ..said(is) }
}

fn ibus(f: &Ibus) -> Option<Trouble> {
    match f {
        Ibus { component: false, .. } => Some(said("addon")),
        Ibus { runs: false, .. } => Some(said("stopped")),
        Ibus { known: Some(false), .. } => Some(by("restart", Some("ibus restart"))),
        Ibus { known: None, .. } | Ibus { on: None, .. } => Some(said("silent")),
        Ibus { on: Some(false), .. } => Some(said("off")),
        _ => None,
    }
}

/// The most hindering first; what cannot be known until it is gone is not told.
pub fn troubles(f: &Facts) -> Vec<Trouble> {
    if f.by_ibus() {
        return ibus(&f.ibus).into_iter().collect();
    }
    match f.fcitx5 {
        Fcitx5::Absent => return vec![by("none", install(f))],
        Fcitx5::Flatpak => return vec![by("flatpak", replace(f))],
        _ if !f.addon => return vec![said("addon")],
        _ => {}
    }
    let mut all = Vec::new();
    if f.kde && !f.keyboard {
        all.push(said("keyboard"));
    }
    if f.fcitx5 == Fcitx5::Stopped {
        // KDE starts the one that is chosen
        if all.is_empty() {
            let command = autostart(f);
            all.push(by(if command.is_some() { "stopped" } else { "stopped_bare" }, command));
        }
        return all;
    }
    let told = |v: [u32; 3]| v.map(|n| n.to_string()).join(".");
    if let Some(version) = f.version {
        let plasma = f.plasma.filter(|p| version <= PLASMA.0 && *p >= PLASMA.1);
        if version < OLDEST {
            all.push(Trouble { args: vec![told(version)], ..said("old") });
        } else if let Some(plasma) = plasma {
            all.push(Trouble { args: vec![told(version), told(plasma)], ..said("plasma") });
        }
    }
    if f.gnome && f.kimpanel == Some(false) {
        all.push(said("kimpanel"));
    }
    if !f.lacks.is_empty()
        && let Some(command) = modules(f)
    {
        all.push(Trouble { args: vec![f.lacks.join("/")], ..by("modules", Some(command)) });
    }
    if f.unset {
        // what starts fcitx5 with the session sets them too
        let command = autostart(f);
        all.push(by(if command.is_some() { "variables" } else { "variables_bare" }, command));
    }
    match (f.known, f.on) {
        // restarted by itself it is no more the one that KWin lets type
        (Some(false), _) if f.kde => all.push(said("relogin")),
        (Some(false), _) => all.push(by("restart", Some("fcitx5 -rd"))),
        (None, _) | (_, None) => all.push(said("silent")),
        (_, Some(false)) => all.push(said("off")),
        (_, Some(true)) => {}
    }
    all
}

/// For the page, `enabled` where nothing keeps the user from typing.
pub fn told(f: &Facts) -> Json {
    let all = troubles(f);
    let each = |t: &Trouble| json!({"is": t.is, "args": t.args, "command": t.command});
    json!({
        "enabled": all.iter().all(|t| NOTES.contains(&t.is)), "installed": f.addon || f.ibus.component, "ibus": f.by_ibus(),
        "troubles": all.iter().map(each).collect::<Vec<_>>(),
    })
}

/// `before`, and fcitx5 chosen. im-config starts nothing on Wayland since 0.59, and GNOME nothing that is not told it.
fn chosen(f: &Facts, before: &str) -> String {
    const AT_LOGIN: &str = "mkdir -p ~/.config/autostart && \
                            cp /usr/share/applications/org.fcitx.Fcitx5.desktop ~/.config/autostart/";
    let then = if f.gnome { format!(" && {AT_LOGIN}") } else { String::new() };
    format!("{before}im-config -n fcitx5{then}")
}

fn install(f: &Facts) -> Option<String> {
    let command = match f.packages {
        Packages::Apt => return Some(chosen(f, "sudo apt install fcitx5 im-config && ")),
        Packages::Dnf => "sudo dnf install fcitx5 fcitx5-autostart",
        Packages::Pacman => "sudo pacman -S fcitx5 fcitx5-gtk fcitx5-qt fcitx5-configtool",
        Packages::Zypper => {
            "sudo zypper install fcitx5 fcitx5-gtk3 fcitx5-gtk4 fcitx5-qt5 fcitx5-qt6 fcitx5-configtool"
        }
        Packages::Other => return None,
    };
    Some(command.into())
}

fn replace(f: &Facts) -> Option<String> {
    const AWAY: &str = "flatpak uninstall org.fcitx.Fcitx5";
    Some(install(f).map_or_else(|| AWAY.into(), |command| format!("{AWAY}; {command}")))
}

fn modules(f: &Facts) -> Option<String> {
    let command = match f.packages {
        Packages::Apt => {
            let all = "sudo apt install fcitx5-frontend-gtk3 fcitx5-frontend-gtk4 fcitx5-frontend-qt5 \
                       fcitx5-frontend-qt6 im-config && ";
            return Some(chosen(f, all));
        }
        Packages::Dnf => "sudo dnf install fcitx5-gtk fcitx5-qt",
        Packages::Pacman => "sudo pacman -S fcitx5-gtk fcitx5-qt",
        Packages::Zypper => "sudo zypper install fcitx5-gtk3 fcitx5-gtk4 fcitx5-qt5 fcitx5-qt6",
        Packages::Other => return None,
    };
    Some(command.into())
}

fn autostart(f: &Facts) -> Option<String> {
    match f.packages {
        Packages::Apt => Some(chosen(f, "")),
        Packages::Dnf => Some("sudo dnf install fcitx5-autostart".into()),
        Packages::Pacman | Packages::Zypper | Packages::Other => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WELL: Facts = Facts {
        packages: Packages::Apt,
        kde: false,
        gnome: false,
        fcitx5: Fcitx5::Runs,
        version: Some([5, 1, 12]),
        addon: true,
        known: Some(true),
        on: Some(true),
        keyboard: false,
        plasma: None,
        kimpanel: None,
        lacks: Vec::new(),
        unset: false,
        ibus: Ibus { component: false, runs: false, known: None, on: None },
    };

    fn names(f: &Facts) -> Vec<&'static str> {
        troubles(f).iter().map(|t| t.is).collect()
    }

    #[test]
    fn nothing_is_said_where_all_is_well() {
        let kde = Facts { kde: true, keyboard: true, plasma: Some([6, 7, 2]), ..WELL };
        let gnome = Facts { gnome: true, kimpanel: Some(true), ..WELL };
        for f in [WELL, kde, gnome, Facts { version: None, ..WELL }, Facts { gnome: true, ..WELL }] {
            assert_eq!(names(&f), [""; 0], "{f:?}");
            assert_eq!(told(&f)["enabled"], true);
        }
    }

    #[test]
    fn ibus_is_spoken_of_where_the_user_types_through_it() {
        let well = Ibus { component: true, runs: true, known: Some(true), on: Some(true) };
        let absent = Facts { fcitx5: Fcitx5::Absent, addon: false, ibus: well, ..WELL };
        for (f, by, is) in [
            (absent.clone(), true, None),
            (Facts { ibus: Ibus { on: Some(false), ..well }, ..absent.clone() }, true, Some("off")),
            (Facts { ibus: Ibus { on: None, ..well }, ..absent.clone() }, true, Some("silent")),
            (Facts { ibus: Ibus { known: None, on: None, ..well }, ..absent.clone() }, true, Some("silent")),
            (Facts { ibus: Ibus { known: Some(false), ..well }, ..absent.clone() }, true, Some("restart")),
            (Facts { ibus: Ibus { runs: false, ..well }, ..absent.clone() }, true, Some("stopped")),
            // the engine and the settings alone
            (Facts { ibus: Ibus { component: false, ..well }, ..absent.clone() }, true, Some("addon")),
            (Facts { ibus: Ibus::default(), ..absent.clone() }, false, Some("none")),
            // both are there: the one that runs
            (Facts { ibus: well, ..WELL }, false, None),
            (Facts { ibus: well, fcitx5: Fcitx5::Stopped, ..WELL }, true, None),
            (Facts { ibus: Ibus { runs: false, ..well }, fcitx5: Fcitx5::Stopped, ..WELL }, false, Some("stopped")),
            // it runs in the desktop, and fcitx5 in its place has not us
            (Facts { ibus: well, addon: false, ..WELL }, false, Some("addon")),
            (
                Facts { ibus: Ibus { component: false, ..well }, fcitx5: Fcitx5::Stopped, ..WELL },
                false,
                Some("stopped"),
            ),
        ] {
            assert_eq!((f.by_ibus(), names(&f)), (by, is.into_iter().collect()), "{f:?}");
            assert_eq!(told(&f)["enabled"], is.is_none());
        }
    }

    #[test]
    fn each_thing_that_is_wrong_is_said_by_itself() {
        let kde = Facts { kde: true, keyboard: true, ..WELL };
        for (f, is) in [
            // what is behind it is not known yet, and not told
            (Facts { fcitx5: Fcitx5::Absent, addon: false, known: Some(false), on: Some(false), ..WELL }, "none"),
            (Facts { fcitx5: Fcitx5::Flatpak, known: Some(false), on: Some(false), ..WELL }, "flatpak"),
            (Facts { addon: false, known: Some(false), on: Some(false), ..WELL }, "addon"),
            (Facts { fcitx5: Fcitx5::Stopped, known: Some(false), on: Some(false), ..WELL }, "stopped"),
            (Facts { fcitx5: Fcitx5::Stopped, packages: Packages::Pacman, ..WELL }, "stopped_bare"),
            (Facts { fcitx5: Fcitx5::Stopped, keyboard: false, ..kde.clone() }, "keyboard"),
            (Facts { keyboard: false, ..kde.clone() }, "keyboard"),
            (Facts { known: Some(false), on: Some(false), ..WELL }, "restart"),
            (Facts { known: Some(false), on: Some(false), ..kde }, "relogin"),
            (Facts { on: Some(false), ..WELL }, "off"),
            (Facts { known: None, on: None, ..WELL }, "silent"),
            (Facts { on: None, ..WELL }, "silent"),
        ] {
            assert_eq!(names(&f), [is], "{f:?}");
            assert_eq!(told(&f)["enabled"], false, "{is}");
        }
    }

    #[test]
    fn versions_that_do_not_go_together_are_told_of_and_the_rest_goes_on() {
        let neon = Facts { kde: true, keyboard: true, version: Some([5, 1, 7]), plasma: Some([6, 7, 0]), ..WELL };
        assert_eq!(troubles(&neon)[0].args, ["5.1.7", "6.7.0"]);
        assert_eq!((names(&neon), told(&neon)["enabled"].as_bool()), (vec!["plasma"], Some(true)));
        assert_eq!(names(&Facts { plasma: Some([6, 6, 5]), ..neon.clone() }), [""; 0]);
        assert_eq!(names(&Facts { version: Some([5, 1, 8]), ..neon }), [""; 0]);
        assert_eq!(names(&Facts { version: Some([5, 0, 20]), ..WELL }), ["old"]);
        assert_eq!(names(&Facts { version: Some(OLDEST), ..WELL }), [""; 0]);
        let gnome = Facts { gnome: true, kimpanel: Some(false), on: Some(false), ..WELL };
        assert_eq!((names(&gnome), told(&gnome)["enabled"].as_bool()), (vec!["kimpanel", "off"], Some(false)));
        let arch = Facts { packages: Packages::Pacman, lacks: vec!["GTK", "Qt"], ..WELL };
        assert_eq!((names(&arch), told(&arch)["enabled"].as_bool()), (vec!["modules"], Some(true)));
        assert_eq!(told(&arch)["troubles"][0]["args"], json!(["GTK/Qt"]));
        // where they are kept is not known there
        assert_eq!(
            troubles(&Facts { packages: Packages::Zypper, ..arch.clone() })[0].command.as_deref(),
            Some("sudo zypper install fcitx5-gtk3 fcitx5-gtk4 fcitx5-qt5 fcitx5-qt6")
        );
        assert_eq!(names(&Facts { packages: Packages::Other, ..arch.clone() }), [""; 0]);
        assert_eq!(names(&Facts { unset: true, ..arch }), ["modules", "variables_bare"]);
        let unset = Facts { unset: true, ..WELL };
        assert_eq!((names(&unset), told(&unset)["enabled"].as_bool()), (vec!["variables"], Some(true)));
        assert_eq!(troubles(&unset)[0].command.as_deref(), Some("im-config -n fcitx5"));
    }

    #[test]
    fn on_gnome_debians_commands_have_fcitx5_started_with_the_session_as_well() {
        let command = |f: &Facts| troubles(f)[0].command.clone().unwrap();
        let ends = " && im-config -n fcitx5 && mkdir -p ~/.config/autostart && \
                    cp /usr/share/applications/org.fcitx.Fcitx5.desktop ~/.config/autostart/";
        for fcitx5 in [Fcitx5::Absent, Fcitx5::Flatpak, Fcitx5::Stopped] {
            let gnome = Facts { fcitx5, gnome: true, ..WELL };
            assert!(format!(" && {}", command(&gnome)).ends_with(ends), "{}", command(&gnome));
            assert!(command(&Facts { gnome: false, ..gnome }).ends_with("im-config -n fcitx5"));
        }
        let fedora = Facts { packages: Packages::Dnf, fcitx5: Fcitx5::Stopped, gnome: true, ..WELL };
        assert_eq!(command(&fedora), "sudo dnf install fcitx5-autostart");
    }
}
