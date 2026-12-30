//! fcitx5 asked and told over the session's bus: never started by asking, as a desktop with another framework has its
//! reasons. What is changed there is changed as the user presses a button.

use serde_json::{Value as Json, json};
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;
use zbus::blocking::{Connection, Proxy, connection::Builder};
use zbus::proxy::MethodFlags;
use zbus::zvariant::{DynamicType, OwnedValue, Value};

/// Our input method's name there, its file's in `addon/data`.
const OURS: &str = "youmo";
const NAME: &str = "org.fcitx.Fcitx5";
const GLOBAL: &str = "fcitx://config/global";
const SHIFTS: [&str; 2] = ["Shift_L", "Shift_R"];
const WAIT: Duration = Duration::from_secs(5);

type Group = (String, String, Vec<(String, String)>);
type Tree = HashMap<String, OwnedValue>;
// what a setting is, told with them and not read here
type Described = Vec<(String, Vec<(String, String, String, OwnedValue, Tree)>)>;

pub fn session() -> zbus::Result<Connection> {
    Builder::session()?.method_timeout(WAIT).build()
}

/// The number of the process that has fcitx5's name; None: none runs.
pub fn process(bus: &Connection) -> Option<u32> {
    let all = Proxy::new(bus, "org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus").ok()?;
    all.call("GetConnectionUnixProcessID", &NAME).ok()
}

pub struct Fcitx5(Proxy<'static>);

impl Fcitx5 {
    pub fn new(bus: &Connection) -> zbus::Result<Fcitx5> {
        Proxy::new(bus, NAME, "/controller", "org.fcitx.Fcitx.Controller1").map(Fcitx5)
    }

    fn call<B, R>(&self, what: &'static str, body: &B) -> zbus::Result<R>
    where
        B: serde::ser::Serialize + DynamicType,
        R: for<'d> zbus::zvariant::DynamicDeserialize<'d>,
    {
        self.0.call_with_flags(what, MethodFlags::NoAutoStart.into(), body)?.ok_or(zbus::Error::InvalidReply)
    }

    /// Whether it has read our addon.
    pub fn knows_us(&self) -> zbus::Result<bool> {
        type All = Vec<(String, String, String, String, String, String, bool)>;
        let all: All = self.call("AvailableInputMethods", &())?;
        Ok(all.iter().any(|m| m.0 == OURS))
    }

    /// The user's input methods in use now: the group's name, its keyboard layout, and each with its own.
    fn group(&self) -> zbus::Result<Group> {
        let name: String = self.call("CurrentInputMethodGroup", &())?;
        let (layout, all) = self.call("InputMethodGroupInfo", &name)?;
        Ok((name, layout, all))
    }

    pub fn has_us(&self) -> zbus::Result<bool> {
        Ok(self.group()?.2.iter().any(|m| m.0 == OURS))
    }

    /// Ours after those the user has, whose first stays what it is.
    pub fn add_us(&self) -> zbus::Result<bool> {
        let (name, layout, mut all) = self.group()?;
        if !all.iter().any(|m| m.0 == OURS) {
            all.push((OURS.into(), String::new()));
            self.call::<_, ()>("SetInputMethodGroupInfo", &(name, layout, all))?;
        }
        self.has_us()
    }

    /// Its own settings program.
    pub fn configure(&self) -> zbus::Result<()> {
        self.call("Configure", &())
    }

    // the keys that turn it to the plain keyboard and back
    fn turning(&self) -> zbus::Result<Vec<String>> {
        let (all, _): (OwnedValue, Described) = self.call("GetConfig", &GLOBAL)?;
        let keys = tree(all).and_then(|mut t| tree(t.remove("Hotkey")?)).and_then(|mut t| tree(t.remove(ALT)?));
        let mut keys: Vec<(u32, String)> = keys
            .unwrap_or_default()
            .into_iter()
            .filter_map(|(at, key)| Some((at.parse().ok()?, key.try_into().ok()?)))
            .collect();
        keys.sort();
        Ok(keys.into_iter().map(|k| k.1).collect())
    }

    /// Whether a Shift tapped alone is left to the input method.
    pub fn shift_is_ours(&self) -> zbus::Result<bool> {
        Ok(!self.turning()?.iter().any(|k| is_shift(k)))
    }

    pub fn give_shift(&self, ours: bool) -> zbus::Result<()> {
        let keys = with_shift(self.turning()?, !ours);
        let keys: HashMap<String, Value> =
            keys.into_iter().enumerate().map(|(at, key)| (at.to_string(), Value::from(key))).collect();
        let hotkey = HashMap::from([(ALT, Value::from(keys))]);
        let all = HashMap::from([("Hotkey", Value::from(hotkey))]);
        self.call("SetConfig", &(GLOBAL, Value::from(all)))
    }
}

const ALT: &str = "AltTriggerKeys";

fn tree(value: OwnedValue) -> Option<Tree> {
    value.try_into().ok()
}

// "Shift_L", or "Shift+Shift_L" as an older one writes it
fn is_shift(key: &str) -> bool {
    key.rsplit('+').next().is_some_and(|last| SHIFTS.contains(&last))
}

// the left one is what fcitx5 has where nobody chose
fn with_shift(mut keys: Vec<String>, theirs: bool) -> Vec<String> {
    if !theirs {
        keys.retain(|k| !is_shift(k));
    } else if !keys.iter().any(|k| is_shift(k)) {
        keys.insert(0, SHIFTS[0].into());
    }
    keys
}

/// What the page asks of fcitx5 by itself, `ours` null where it only asks.
pub fn shift(ours: Option<bool>) -> Json {
    asked(|fcitx5| {
        if let Some(ours) = ours {
            fcitx5.give_shift(ours)?;
        }
        Ok(json!({"ours": fcitx5.shift_is_ours()?}))
    })
}

pub fn asked(what: impl FnOnce(&Fcitx5) -> zbus::Result<Json>) -> Json {
    session()
        .and_then(|bus| what(&Fcitx5::new(&bus)?))
        .unwrap_or_else(|e| json!({"error": "fcitx5", "why": e.to_string()}))
}

/// Where `name` is among the user's programs.
pub fn program(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path).map(|dir| dir.join(name)).find(|at| at.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shift_goes_and_comes_back_and_other_keys_stay() {
        let keys = |all: &[&str]| all.iter().map(|k| (*k).to_owned()).collect::<Vec<_>>();
        assert_eq!(with_shift(keys(&["Shift_L", "Control+grave"]), false), ["Control+grave"]);
        assert_eq!(with_shift(keys(&["Shift+Shift_L", "Shift+Shift_R"]), false), [""; 0]);
        assert_eq!(with_shift(keys(&["Control+grave"]), true), ["Shift_L", "Control+grave"]);
        assert_eq!(with_shift(keys(&["Shift_R"]), true), ["Shift_R"]);
        assert_eq!(with_shift(keys(&["Control+Shift_L", "Shift+space"]), false), ["Shift+space"]);
    }
}
