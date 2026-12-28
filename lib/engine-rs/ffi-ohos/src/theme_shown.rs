//! The theme HarmonyOS's keyboard draws (`themes::theme_shown`): youmo-themes' choice over the data directory's packs,
//! the imported ones and Android's built-in ones the app unpacked.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use youmo_themes as t;
use youmo_themes::guard;

// in the data directory, each a directory under its id
const THEMES: &str = "themes";
const BUILT_IN: &str = "builtin-themes";

/// `name` as the setting names it without its version (`user:<id>`, a built-in's id), `dir` its pack's ('' for one the
/// engine has), `key` that pack as it is now ('' for none).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shown {
    pub name: String,
    pub dark: bool,
    pub dir: String,
    pub key: String,
}

// a pack's versions by its directory, with theme.xml's time they are of (one a directory, so an import replaces it):
// the keyboard asks at each change of the system's dark
type Known = HashMap<PathBuf, (i64, Option<(bool, bool)>)>;
static VERSIONS: Mutex<Option<Known>> = Mutex::new(None);

fn versions_of(dir: &Path) -> Option<(bool, bool)> {
    let stamp = t::stamp(dir);
    if stamp == 0 {
        return None;
    }
    let mut held = VERSIONS.lock().unwrap_or_else(PoisonError::into_inner);
    let known = held.get_or_insert_with(HashMap::new);
    if let Some(&(at, versions)) = known.get(dir)
        && at == stamp
    {
        return versions;
    }
    // a read that failed is tried again at the next showing; a text that does not read stays so till it changes
    let text = std::fs::read_to_string(dir.join("theme.xml")).ok()?;
    let versions = t::versions(&text).map(|(_, light, dark)| (light, dark));
    known.insert(dir.to_path_buf(), (stamp, versions));
    versions
}

fn pack_dir(home: &Path, id: &str, user: bool) -> Option<PathBuf> {
    if !youmo_backup::valid_id(id) {
        return None;
    }
    if user {
        return Some(home.join(THEMES).join(id));
    }
    youmo_scene::built_in::theme(id).is_none().then(|| home.join(BUILT_IN).join(id))
}

/// The theme the settings show in the system's light or dark, in the data directory `home`: not one that is not there,
/// does not read, or ended the keyboard twice in a row.
pub fn shown(home: &Path, slots: &t::Slots, system_dark: bool) -> Shown {
    let stopped = guard::stopped(home, guard::KEYBOARD);
    let name = |id: &str, user: bool| if user { format!("user:{id}") } else { id.to_string() };
    let versions = |id: &str, user: bool| match pack_dir(home, id, user) {
        None if user => None,
        None => t::built_in(id),
        Some(dir) => {
            if !stopped.is_empty() && stopped.contains(&guard::key(&name(id, user), &dir)) {
                return None;
            }
            versions_of(&dir)
        }
    };
    let s = t::shown(slots, system_dark, versions);
    let named = name(&s.id, s.user);
    let dir = pack_dir(home, &s.id, s.user);
    Shown {
        key: dir.as_ref().map(|d| guard::key(&named, d)).unwrap_or_default(),
        dir: dir.map(|d| d.to_string_lossy().into_owned()).unwrap_or_default(),
        name: named,
        dark: s.dark,
    }
}

#[cfg(test)]
mod tests {
    use super::{shown as shown_at, *};
    use std::fs;
    use youmo_themes::guard::Guard;

    fn begun(home: &Path, key: &str, landscape: bool) {
        Guard::new(home, guard::KEYBOARD, guard::KEYBOARD_MOST).begin(key, landscape);
    }

    fn theme(home: &Path, at: &str, name: &str) {
        let dir = home.join(at);
        fs::create_dir_all(&dir).unwrap();
        // the engine's Pixel, renamed
        let pixel = youmo_scene::built_in::theme("pixel").unwrap();
        let xml = pixel.replacen(r#"name="pixel""#, &format!(r#"name="{name}""#), 1);
        assert!(t::versions(&xml).is_some_and(|(n, ..)| n == name), "{name}");
        fs::write(dir.join("theme.xml"), xml).unwrap();
    }

    fn at(home: &Path, slot: &str, system_dark: bool) -> (String, bool, bool, String) {
        let s = Some(slot.to_string());
        let slots = t::Slots { follow: Some(true), light: s.clone(), dark: s.clone(), normal: s, ..Default::default() };
        let t = shown_at(home, &slots, system_dark);
        let dir = t.dir.strip_prefix(&*home.to_string_lossy()).unwrap_or(&t.dir).to_string();
        (t.name, t.dark, t.key.is_empty(), dir)
    }

    fn is(name: &str, dark: bool, keyless: bool, dir: &str) -> (String, bool, bool, String) {
        (name.into(), dark, keyless, dir.into())
    }

    #[test]
    fn a_built_in_pack_is_drawn_once_unpacked_and_not_once_stopped() {
        let d = tempfile::tempdir().unwrap();
        let home = d.path();
        // restored before the app unpacked its packs
        assert_eq!(at(home, "cream", false), is("pixel", false, true, ""));
        theme(home, "builtin-themes/cream", "奶油");
        assert_eq!(at(home, "cream", false), is("cream", false, false, "/builtin-themes/cream"));
        assert_eq!(at(home, "material#dark", false), is("material", true, true, ""));

        let key = guard::key("cream", &home.join("builtin-themes/cream"));
        for _ in 0..2 {
            begun(home, &key, false);
        }
        Guard::new(home, guard::KEYBOARD, guard::KEYBOARD_MOST);
        assert_eq!(guard::stopped(home, guard::KEYBOARD), std::slice::from_ref(&key));
        assert_eq!(guard::name_of(&key), "cream");
        assert_eq!(at(home, "cream", false), is("pixel", false, true, ""));
    }

    #[test]
    fn a_users_cream_is_not_the_built_in_cream() {
        let d = tempfile::tempdir().unwrap();
        let home = d.path();
        theme(home, "builtin-themes/cream", "奶油");
        theme(home, "themes/cream", "Cream");
        let built_in = guard::key("cream", &home.join("builtin-themes/cream"));
        for _ in 0..2 {
            begun(home, &built_in, true);
        }
        Guard::new(home, guard::KEYBOARD, guard::KEYBOARD_MOST);
        assert_eq!(at(home, "cream", false).0, "pixel");
        // the user's pair follows the system
        assert_eq!(at(home, "user:cream#light", true), is("user:cream", true, false, "/themes/cream"));
        assert_eq!(at(home, "user:../cream", true).0, "pixel");
    }

    #[test]
    fn a_packs_versions_are_read_again_once_its_theme_changes_or_did_not_read() {
        let d = tempfile::tempdir().unwrap();
        let dir = d.path().join("one");
        let xml = dir.join("theme.xml");
        let pixel = youmo_scene::built_in::theme("pixel").unwrap().to_string();
        let versions = t::versions(&pixel).map(|(_, l, d)| (l, d));
        assert!(versions.is_some());
        let set = |at| fs::File::options().write(true).open(&xml).unwrap().set_modified(at).unwrap();
        // a theme.xml that does not read (here a directory) is not kept as none, even at the same time
        fs::create_dir_all(&xml).unwrap();
        let then = fs::metadata(&xml).unwrap().modified().unwrap();
        assert_eq!(versions_of(&dir), None);
        fs::remove_dir(&xml).unwrap();
        fs::write(&xml, &pixel).unwrap();
        set(then);
        assert_eq!(versions_of(&dir), versions);
        // a new theme.xml, a new time: read again
        fs::write(&xml, "<x/>").unwrap();
        set(then + std::time::Duration::from_secs(1));
        assert_eq!(versions_of(&dir), None);
    }
}
