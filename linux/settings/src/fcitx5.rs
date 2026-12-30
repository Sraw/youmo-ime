//! fcitx5 asked and told over the session's bus: never started by asking, as a desktop with another framework has its
//! reasons. What is changed there is changed as the user presses a button.

use serde_json::{Value as Json, json};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;
use zbus::blocking::{Connection, Proxy, connection::Builder};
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

// the bus's own word on who has fcitx5's name
fn who<R>(bus: &Connection, what: &'static str) -> zbus::Result<R>
where
    R: for<'d> zbus::zvariant::DynamicDeserialize<'d>,
{
    Proxy::new(bus, "org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus")?.call(what, &NAME)
}

/// The number of the process that has fcitx5's name; None: none runs.
pub fn process(bus: &Connection) -> Option<u32> {
    who(bus, "GetConnectionUnixProcessID").ok()
}

pub struct Fcitx5(Proxy<'static>);

impl Fcitx5 {
    pub fn new(bus: &Connection) -> zbus::Result<Fcitx5> {
        // By its number, which starts none: zbus's flag against that has no timeout, and one that hangs would hang us.
        let owner: String = who(bus, "GetNameOwner")?;
        Proxy::new(bus, owner, "/controller", "org.fcitx.Fcitx.Controller1").map(Fcitx5)
    }

    fn call<B, R>(&self, what: &'static str, body: &B) -> zbus::Result<R>
    where
        B: serde::ser::Serialize + DynamicType,
        R: for<'d> zbus::zvariant::DynamicDeserialize<'d>,
    {
        self.0.call(what, body)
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

    // the keys that turn it to the plain keyboard and back
    fn keys(&self) -> zbus::Result<Keys> {
        let (all, _): (OwnedValue, Described) = self.call("GetConfig", &GLOBAL)?;
        let mut hotkey = tree(all).and_then(|mut t| tree(t.remove("Hotkey")?)).unwrap_or_default();
        Ok(TURNING.map(|name| {
            let keys = hotkey.remove(name).and_then(tree).unwrap_or_default().into_iter();
            let mut keys: Vec<(u32, String)> =
                keys.filter_map(|(at, key)| Some((at.parse().ok()?, key.try_into().ok()?))).collect();
            keys.sort();
            keys.into_iter().map(|k| k.1).collect()
        }))
    }

    fn set_keys(&self, keys: Keys) -> zbus::Result<()> {
        let list = |keys: Vec<String>| -> HashMap<String, Value> {
            keys.into_iter().enumerate().map(|(at, key)| (at.to_string(), Value::from(key))).collect()
        };
        let hotkey: HashMap<&str, Value> =
            TURNING.into_iter().zip(keys).map(|(name, keys)| (name, Value::from(list(keys)))).collect();
        let all = HashMap::from([("Hotkey", Value::from(hotkey))]);
        self.call("SetConfig", &(GLOBAL, Value::from(all)))
    }

    /// Whether a Shift tapped alone is left to the input method.
    pub fn shift_is_ours(&self) -> zbus::Result<bool> {
        Ok(!self.keys()?.iter().flatten().any(|k| is_shift(k)))
    }

    /// `before`: the file that has what was taken, while it is.
    pub fn give_shift(&self, ours: bool, before: Option<&Path>) -> zbus::Result<()> {
        let keys = self.keys()?;
        if ours {
            let (keys, mut taken) = without_shift(keys);
            if taken.0.iter().flatten().next().is_none() {
                return Ok(());
            }
            // taken once already, and given to fcitx5 again in its own settings
            taken.1 |= had(before).1;
            // one that cannot be written gives back fcitx5's own choice, and no more
            if let Some(at) = before {
                let _ = std::fs::write(at, json!(taken).to_string());
            }
            return self.set_keys(keys);
        }
        self.set_keys(with_shift(keys, had(before)))?;
        if let Some(at) = before {
            let _ = std::fs::remove_file(at);
        }
        Ok(())
    }
}

// as in TURNING
type Keys = [Vec<String>; 2];
// the Shifts taken, and whether TRIGGER came in their place
type Taken = (Keys, bool);
const TURNING: [&str; 2] = ["TriggerKeys", "AltTriggerKeys"];
const TRIGGER: &str = "Control+space";
// in the user's folder; there only while the Shift is ours
const BEFORE: &str = "fcitx5-shift.json";

fn tree(value: OwnedValue) -> Option<Tree> {
    value.try_into().ok()
}

// "Shift_L", or "Shift+Shift_L" as an older one writes it; tapped with another key held it is no tap of ours
fn is_shift(key: &str) -> bool {
    SHIFTS.contains(&key.strip_prefix("Shift+").unwrap_or(key))
}

fn had(before: Option<&Path>) -> Taken {
    before.and_then(|at| serde_json::from_slice(&std::fs::read(at).ok()?).ok()).unwrap_or_default()
}

fn without_shift(keys: Keys) -> (Keys, Taken) {
    type Parted = (Vec<String>, Vec<String>);
    let parted = keys.map(|k| -> Parted { k.into_iter().partition(|k| is_shift(k)) });
    let [(taken, mut turns), (taken_alone, alone)] = parted;
    // no key would be left to turn it on with
    let none = turns.is_empty() && !taken.is_empty();
    if none {
        turns.push(TRIGGER.into());
    }
    ([turns, alone], ([taken, taken_alone], none))
}

fn with_shift(mut keys: Keys, (mut taken, added): Taken) -> Keys {
    if added {
        keys[0].retain(|k| k != TRIGGER);
    }
    if keys.iter().chain(&taken).flatten().all(|k| !is_shift(k)) {
        // what fcitx5 has where nobody chose
        taken[1].push(SHIFTS[0].into());
    }
    let mut taken = taken.into_iter();
    keys.map(|keys| {
        let mut all = taken.next().unwrap_or_default();
        let more = keys.into_iter().filter(|k| !all.contains(k)).collect::<Vec<_>>();
        all.extend(more);
        all
    })
}

/// What the page asks of fcitx5 by itself, `ours` null where it only asks.
pub fn shift(ours: Option<bool>) -> Json {
    asked(|fcitx5| {
        if let Some(ours) = ours {
            fcitx5.give_shift(ours, youmo_linux_common::data().map(|d| d.join(BEFORE)).as_deref())?;
        }
        Ok(json!({"ours": fcitx5.shift_is_ours()?}))
    })
}

pub fn asked(what: impl FnOnce(&Fcitx5) -> zbus::Result<Json>) -> Json {
    session()
        .and_then(|bus| what(&Fcitx5::new(&bus)?))
        .unwrap_or_else(|e| json!({"error": "fcitx5", "why": e.to_string()}))
}

/// fcitx5's own settings, opened; false where no program for them is installed, which fcitx5 does not tell.
pub fn configure() -> Json {
    let of_kde = |name: &str| {
        let list = program(name).and_then(|at| Command::new(at).arg("--list").output().ok());
        list.is_some_and(|said| String::from_utf8_lossy(&said.stdout).contains("kcm_fcitx5"))
    };
    if program("fcitx5-config-qt").is_none() && !["systemsettings", "systemsettings5"].into_iter().any(of_kde) {
        return Json::Bool(false);
    }
    asked(|fcitx5| fcitx5.call::<_, ()>("Configure", &()).map(|()| Json::Bool(true)))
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
        let own = |all: &[&str]| all.iter().map(|k| (*k).to_owned()).collect::<Vec<_>>();
        let keys = |turns: &[&str], alone: &[&str]| [own(turns), own(alone)];
        for (before, ours) in [
            (keys(&["Control+space"], &["Shift_L", "Control+grave"]), keys(&["Control+space"], &["Control+grave"])),
            (keys(&["Control+space"], &["Shift+Shift_L", "Shift+Shift_R"]), keys(&["Control+space"], &[])),
            (keys(&["Shift_R", "Zenkaku_Hankaku"], &["Shift_L"]), keys(&["Zenkaku_Hankaku"], &[])),
        ] {
            let (left, taken) = without_shift(before.clone());
            assert_eq!(left, ours);
            assert_eq!(with_shift(left, taken), before);
        }
        let (left, taken) = without_shift(keys(&["Shift_L"], &[]));
        assert_eq!(left, keys(&["Control+space"], &[]), "one is left to turn it on");
        assert_eq!(with_shift(left, taken.clone()), keys(&["Shift_L"], &[]), "and goes again");
        assert_eq!(
            with_shift(keys(&["Control+space", "Hangul"], &[]), taken),
            keys(&["Shift_L", "Hangul"], &[]),
            "but for what the user put there since"
        );
        // what was there before is not known
        assert_eq!(
            with_shift(keys(&[], &["Control+grave"]), Taken::default()),
            keys(&[], &["Shift_L", "Control+grave"])
        );
        assert_eq!(with_shift(keys(&[], &["Shift_R"]), Taken::default()), keys(&[], &["Shift_R"]));
        let held = keys(&["Control+Shift_L"], &["Shift+space"]);
        assert_eq!(without_shift(held.clone()), (held, Taken::default()), "none is a Shift alone");
    }
}
