//! The system looked at for [checks](crate::checks).

use crate::checks::{Facts, Fcitx5, Ibus, Packages};
use crate::fcitx5::{self, program, session};
use crate::ibus;
use std::collections::HashMap;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::Command;
use youmo_linux_common::ibus::running;
use zbus::blocking::{Connection, Proxy};
use zbus::zvariant::OwnedValue;

const FLATPAK: &str = "org.fcitx.Fcitx5";
const ADDON: &str = "fcitx5/addon/youmo.conf";
const COMPONENT: &str = "ibus/component/youmo.xml";
const SHARED: &str = "/usr/local/share:/usr/share";
const LIBRARIES: [&str; 4] = ["usr/lib", "usr/lib64", "usr/lib/x86_64-linux-gnu", "usr/lib/aarch64-linux-gnu"];
// each toolkit by its library, and where fcitx5's module for it may be
const TOOLKITS: [(&str, &str, &[&str]); 4] = [
    ("GTK", "libgtk-3.so.0", &["gtk-3.0/3.0.0/immodules/im-fcitx5.so"]),
    ("GTK", "libgtk-4.so.1", &["gtk-4.0/4.0.0/immodules/libim-fcitx5.so"]),
    (
        "Qt",
        "libQt5Gui.so.5",
        &[
            "qt/plugins/platforminputcontexts/libfcitx5platforminputcontextplugin.so",
            "qt5/plugins/platforminputcontexts/libfcitx5platforminputcontextplugin.so",
        ],
    ),
    ("Qt", "libQt6Gui.so.6", &["qt6/plugins/platforminputcontexts/libfcitx5platforminputcontextplugin.so"]),
];

pub fn now() -> Facts {
    let var = |name| std::env::var(name).unwrap_or_default();
    let is = |desktop: &str| var("XDG_CURRENT_DESKTOP").split(':').any(|d| d.eq_ignore_ascii_case(desktop));
    let wayland = var("XDG_SESSION_TYPE") == "wayland" || !var("WAYLAND_DISPLAY").is_empty();
    let x11 = !wayland && !var("DISPLAY").is_empty();
    let (kde, gnome) = (is("KDE") && wayland, is("GNOME") && wayland);
    let bus = session().ok();
    let process = bus.as_ref().and_then(fcitx5::process);
    let asked = |what: fn(&fcitx5::Fcitx5) -> zbus::Result<bool>| {
        let fcitx5 = fcitx5::Fcitx5::new(bus.as_ref().filter(|_| process.is_some())?).ok()?;
        what(&fcitx5).ok()
    };
    let known = asked(fcitx5::Fcitx5::knows_us);
    let mut facts = Facts {
        packages: std::fs::read_to_string("/etc/os-release").map_or(Packages::Other, |text| packages(&text)),
        kde,
        gnome,
        fcitx5: match process {
            // as the desktop's portals tell a sandbox
            Some(id) if Path::new(&format!("/proc/{id}/root/.flatpak-info")).exists() => Fcitx5::Flatpak,
            Some(_) => Fcitx5::Runs,
            None if program("fcitx5").is_some() => Fcitx5::Stopped,
            None if flatpak() => Fcitx5::Flatpak,
            None => Fcitx5::Absent,
        },
        version: version_of("fcitx5"),
        addon: shared("XDG_DATA_DIRS", SHARED).any(|dir| dir.join(ADDON).is_file()),
        known,
        // one that gave no answer is not waited for twice
        on: known.and_then(|_| asked(fcitx5::Fcitx5::has_us)),
        keyboard: kde && keyboard(),
        plasma: if kde { version_of("plasmashell") } else { None },
        kimpanel: bus.as_ref().filter(|_| gnome).and_then(kimpanel),
        // on X11 nothing else brings what is typed to them
        lacks: if x11 { lacks(Path::new("/")) } else { Vec::new() },
        // the engine, by which this may be opened, has not what only ~/.xprofile sets
        ibus: Ibus {
            component: shared("XDG_DATA_DIRS", SHARED).any(|dir| dir.join(COMPONENT).is_file()),
            runs: running().is_some(),
            ..Ibus::default()
        },
        unset: x11 && !var("XMODIFIERS").contains("fcitx") && !process.is_some_and(is_set_in),
    };
    if facts.by_ibus() && facts.ibus.component {
        (facts.ibus.known, facts.ibus.on) = ibus::asked();
    }
    facts
}

// in the session that process began with
fn is_set_in(process: u32) -> bool {
    std::fs::read(format!("/proc/{process}/environ")).is_ok_and(|all| {
        all.split(|b| *b == 0).any(|v| v.starts_with(b"XMODIFIERS=") && v.windows(5).any(|w| w == b"fcitx"))
    })
}

fn shared(var: &str, without: &str) -> std::vec::IntoIter<PathBuf> {
    let dirs = std::env::var_os(var).filter(|d| !d.is_empty()).unwrap_or_else(|| without.into());
    std::env::split_paths(&dirs).collect::<Vec<_>>().into_iter()
}

fn home(at: &str) -> Option<PathBuf> {
    std::env::var_os("HOME").map(|home| PathBuf::from(home).join(at))
}

fn flatpak() -> bool {
    let all = [Some("/var/lib/flatpak".into()), home(".local/share/flatpak")];
    all.into_iter().flatten().any(|dir| dir.join("app").join(FLATPAK).is_dir())
}

fn packages(os_release: &str) -> Packages {
    let of = |key: &str| {
        let line = os_release.lines().find_map(|l| l.strip_prefix(key)?.strip_prefix('='));
        line.unwrap_or_default().trim_matches(['"', '\'']).to_owned()
    };
    let like = format!("{} {}", of("ID"), of("ID_LIKE"));
    let is = |any: &[&str]| like.split_whitespace().any(|id| any.contains(&id));
    match () {
        () if is(&["debian", "ubuntu", "deepin", "openkylin"]) => Packages::Apt,
        () if is(&["fedora"]) => Packages::Dnf,
        () if is(&["arch"]) => Packages::Pacman,
        () if is(&["suse", "opensuse"]) => Packages::Zypper,
        () => Packages::Other,
    }
}

fn version_of(name: &str) -> Option<[u32; 3]> {
    let said = Command::new(program(name)?).arg("--version").output().ok()?;
    version(&String::from_utf8_lossy(&said.stdout))
}

// "plasmashell 6.7.0", "5.1.19"
fn version(said: &str) -> Option<[u32; 3]> {
    let word = said.split_whitespace().find(|w| w.starts_with(|c: char| c.is_ascii_digit()))?;
    let mut parts = word.split(|c: char| !c.is_ascii_digit()).map(|n| n.parse().unwrap_or(0));
    Some([parts.next()?, parts.next().unwrap_or(0), parts.next().unwrap_or(0)])
}

// The user's file before the system's, each with what the desktop's settings wrote last.
fn keyboard() -> bool {
    let own = std::env::var_os("XDG_CONFIG_HOME").filter(|d| !d.is_empty()).map(PathBuf::from);
    let own = own.or_else(|| home(".config")).into_iter();
    let read = |dir: PathBuf| std::fs::read_to_string(dir.join("kwinrc")).ok();
    let mut all = own.chain(shared("XDG_CONFIG_DIRS", "/etc/xdg")).filter_map(read);
    all.find_map(|text| types(&text)).is_some_and(|file| {
        let name = Path::new(&file).file_name().and_then(OsStr::to_str).unwrap_or_default();
        name.to_ascii_lowercase().contains("fcitx5")
    })
}

// the desktop file of the program that types, of kwinrc's
fn types(kwinrc: &str) -> Option<String> {
    let mut here = false;
    let mut found = None;
    for line in kwinrc.lines().map(str::trim) {
        if line.starts_with('[') {
            here = line == "[Wayland]";
        } else if let Some((key, value)) = line.split_once('=').filter(|_| here)
            // "InputMethod[$e]": what else it says of the value
            && key.split('[').next().is_some_and(|k| k.trim() == "InputMethod")
        {
            found = Some(value.trim().to_owned());
        }
    }
    found
}

fn lacks(root: &Path) -> Vec<&'static str> {
    let any = |files: &[&str]| LIBRARIES.iter().any(|dir| files.iter().any(|f| root.join(dir).join(f).exists()));
    let mut all: Vec<_> = TOOLKITS
        .iter()
        .filter(|(_, library, module)| any(&[library]) && !any(module))
        .map(|(name, ..)| *name)
        .collect();
    all.dedup();
    all
}

fn kimpanel(bus: &Connection) -> Option<bool> {
    let shell = Proxy::new(bus, "org.gnome.Shell", "/org/gnome/Shell", "org.gnome.Shell.Extensions").ok()?;
    let about: HashMap<String, OwnedValue> = shell.call("GetExtensionInfo", &"kimpanel@kde.org").ok()?;
    // 1: on, and no fault in it
    Some(about.get("state").and_then(|s| f64::try_from(s).ok()) == Some(1.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_version_is_read_whatever_stands_round_it() {
        assert_eq!(version("5.1.19\n"), Some([5, 1, 19]));
        assert_eq!(version("plasmashell 6.7.0\n"), Some([6, 7, 0]));
        assert_eq!(version("plasmashell 6.7.80-dev"), Some([6, 7, 80]));
        assert_eq!(version("5.2"), Some([5, 2, 0]));
        assert_eq!(version("no such option"), None);
    }

    #[test]
    fn a_system_is_told_by_its_family() {
        assert_eq!(packages("NAME=\"KDE neon\"\nID=neon\nID_LIKE=\"ubuntu debian\"\n"), Packages::Apt);
        assert_eq!(packages("ID=fedora\n"), Packages::Dnf);
        assert_eq!(packages("ID=\"endeavouros\"\nID_LIKE=arch\n"), Packages::Pacman);
        assert_eq!(packages("ID=\"opensuse-tumbleweed\"\nID_LIKE=\"opensuse suse\"\n"), Packages::Zypper);
        assert_eq!(packages("ID=nixos\n"), Packages::Other);
    }

    #[test]
    fn kdes_choice_is_read_from_its_own_group() {
        let set =
            "[Input]\nInputMethod=no\n[Wayland]\nInputMethod[$e]=/usr/share/applications/org.fcitx.Fcitx5.desktop\n";
        assert_eq!(types(set).as_deref(), Some("/usr/share/applications/org.fcitx.Fcitx5.desktop"));
        assert_eq!(types("[Wayland]\nInputMethod=\n").as_deref(), Some(""));
        assert_eq!(types("[Wayland]\nVirtualKeyboardEnabled=true\n[Xwayland]\nInputMethod=x\n"), None);
    }

    #[test]
    fn a_toolkit_lacks_its_module_only_where_the_toolkit_is() {
        let root = std::env::temp_dir().join(format!("youmo-lacks-{}", std::process::id()));
        let put = |at: &str| {
            let at = root.join(at);
            std::fs::create_dir_all(at.parent().unwrap()).unwrap();
            std::fs::write(at, "").unwrap();
        };
        let mut said = vec![lacks(&root)];
        for at in [
            "usr/lib/x86_64-linux-gnu/libgtk-3.so.0",
            "usr/lib64/libQt6Gui.so.6",
            "usr/lib/x86_64-linux-gnu/gtk-3.0/3.0.0/immodules/im-fcitx5.so",
            "usr/lib64/qt6/plugins/platforminputcontexts/libfcitx5platforminputcontextplugin.so",
            // what one of a toolkit's versions has is nothing to the other
            "usr/lib64/libgtk-4.so.1",
            "usr/lib64/libQt5Gui.so.5",
            "usr/lib/qt/plugins/platforminputcontexts/libfcitx5platforminputcontextplugin.so",
            "usr/lib64/gtk-4.0/4.0.0/immodules/libim-fcitx5.so",
        ] {
            put(at);
            said.push(lacks(&root));
        }
        std::fs::remove_dir_all(&root).unwrap();
        assert_eq!(
            said,
            [
                vec![],
                vec!["GTK"],
                vec!["GTK", "Qt"],
                vec!["Qt"],
                vec![],
                vec!["GTK"],
                vec!["GTK", "Qt"],
                vec!["GTK"],
                vec![]
            ]
        );
    }
}
