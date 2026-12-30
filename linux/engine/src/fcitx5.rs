//! fcitx5's own candidate window in the theme the user has here. Its theme and font are one setting for every input
//! method, so they change where the user asked for that, and go back to what they were. On a thread of its own: fcitx5
//! may be waiting for the engine while it is asked.

use crate::theme;
use serde_json::{Value as Json, json};
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::Duration;
use youmo_desk::manage::Answered;
use youmo_wire::message::Look;
use zbus::blocking::{Proxy, connection::Builder};
use zbus::zvariant::{OwnedValue, Value};

/// What the settings program asks: whether the candidate window has the theme, or with `on` that it has it from now on.
const ASK: &str = "fcitx5.theme";

// light and dark
const NAMES: [&str; 2] = ["youmo", "youmo-dark"];
const TITLES: [&str; 2] = ["幽默输入法", "幽默输入法（深色）"];
// what fcitx5 had before, in the user's folder; there only while the theme is in use
const BEFORE: &str = "fcitx5-theme.json";
const FONT: &str = "Font";
// in that file: the font fcitx5 has of us, and the one it is being told
const FONT_SET: &str = "Font.set";
const FONT_NEXT: &str = "Font.next";
const THEME: &str = "Theme";
const DARK_THEME: &str = "DarkTheme";
const USE_DARK: &str = "UseDarkTheme";
const WAIT: Duration = Duration::from_secs(5);
// until one that was away, as it starts again, is told anew
const AGAIN: Duration = Duration::from_secs(10);

type Config = BTreeMap<String, String>;

/// fcitx5's settings of its window.
trait Window {
    fn get(&self) -> Result<Config, String>;
    /// Those told alone, the others as they are; the theme is read again.
    fn set(&self, some: &Config) -> Result<(), String>;
}

enum Said {
    Looks([Look; 2]),
    Asked(Option<bool>, Sender<Json>),
}

pub struct Skin(Sender<Said>);

impl Skin {
    /// `data`: the user's folder.
    pub fn new(data: &Path) -> Skin {
        let (to, from) = channel();
        let mut work =
            Work { window: Bus, data: data.to_owned(), looks: Default::default(), untold: false, again: AGAIN };
        std::thread::spawn(move || work.serve(&from));
        Skin(to)
    }

    pub fn looks(&self, looks: [Look; 2]) {
        let _ = self.0.send(Said::Looks(looks));
    }

    pub fn asked(&self, ask: &Json) -> Option<Answered> {
        (ask["do"] == ASK).then(|| {
            let (reply, answer) = channel();
            let _ = self.0.send(Said::Asked(ask["on"].as_bool(), reply));
            Answered::Later(Box::new(move || answer.recv().unwrap_or_else(|_| failed("it ended"))))
        })
    }
}

fn failed(why: impl ToString) -> Json {
    json!({"error": "fcitx5", "why": why.to_string()})
}

struct Work<W> {
    window: W,
    data: PathBuf,
    looks: [Look; 2],
    // fcitx5 has the theme and not these looks yet
    untold: bool,
    again: Duration,
}

impl<W: Window> Work<W> {
    fn serve(&mut self, from: &Receiver<Said>) {
        loop {
            let said = if self.untold {
                from.recv_timeout(self.again)
            } else {
                from.recv().map_err(|_| RecvTimeoutError::Disconnected)
            };
            let said = match said {
                Ok(said) => said,
                Err(RecvTimeoutError::Timeout) => {
                    let _ = self.dressed(self.looks.clone());
                    continue;
                }
                Err(RecvTimeoutError::Disconnected) => return,
            };
            match said {
                Said::Looks(looks) => {
                    if let Err(e) = self.dressed(looks) {
                        eprintln!("youmo-engine: fcitx5's theme is as it was: {e}");
                    }
                }
                Said::Asked(on, reply) => {
                    let done = match on {
                        None => Ok(()),
                        Some(true) => self.on(),
                        Some(false) => self.off(),
                    };
                    let is = done.and_then(|()| Ok(ours(&self.window.get()?)));
                    let _ = reply.send(is.map_or_else(failed, |on| json!({"on": on})));
                }
            }
        }
    }

    fn themes(&self) -> PathBuf {
        self.data.with_file_name("fcitx5").join("themes")
    }

    fn dressed(&mut self, looks: [Look; 2]) -> Result<(), String> {
        if self.looks == looks && !self.untold {
            return Ok(());
        }
        self.looks = looks;
        let told = self.dress();
        self.untold = told.is_err();
        told
    }

    fn dress(&self) -> Result<(), String> {
        let before = match self.before()? {
            Some(before) => before,
            None if self.themes().join(NAMES[0]).exists() => Config::new(),
            None => return Ok(()),
        };
        let files = self.new_files();
        // as an engine starts nothing is new, and fcitx5 is not asked
        if files.is_empty() && !before.contains_key(FONT_NEXT) {
            return Ok(());
        }
        // before they are written, which are new to the next engine too while fcitx5 is away
        let now = self.window.get()?;
        if !ours(&now) {
            return Ok(());
        }
        write(files)?;
        // the user may have put one of the two away
        let both = [THEME, DARK_THEME].into_iter().filter(|key| has_ours(&now, key));
        let mut new: Config = both.map(|key| (key.into(), now[key].clone())).collect();
        // a font the user set there since is theirs
        if has_our_font(&now, &before) {
            new.insert(FONT.into(), self.font(&now));
        }
        self.tell(new, &now, &before)
    }

    // What of `new` is ours is so before fcitx5 is told and after: the telling may fail, or take effect with its answer late.
    fn tell(&self, new: Config, now: &Config, before: &Config) -> Result<(), String> {
        let mut keep = theirs(now, before);
        if has_our_font(now, before) {
            keep.insert(FONT_SET.into(), now[FONT].clone());
        }
        if let Some(font) = new.get(FONT) {
            keep.insert(FONT_NEXT.into(), font.clone());
        }
        self.keep(&keep)?;
        self.window.set(&new)?;
        if let Some(font) = keep.remove(FONT_NEXT) {
            keep.insert(FONT_SET.into(), font);
            self.keep(&keep)?;
        }
        Ok(())
    }

    fn on(&self) -> Result<(), String> {
        let now = self.window.get()?;
        let before = self.before_of(&now)?;
        self.put_on(&now, &before).inspect_err(|_| {
            if !ours(&now) {
                let _ = self.off();
            }
        })
    }

    fn put_on(&self, now: &Config, before: &Config) -> Result<(), String> {
        write(self.new_files())?;
        let mut new = Config::from([(THEME.into(), NAMES[0].into())]);
        // 5.0.21 has one theme
        if now.contains_key(DARK_THEME) {
            new.extend([(DARK_THEME.into(), NAMES[1].into()), (USE_DARK.into(), "True".into())]);
        }
        new.insert(FONT.into(), self.font(now));
        self.tell(new, now, before)
    }

    fn off(&self) -> Result<(), String> {
        let now = self.window.get()?;
        let mut back = theirs(&now, &self.before_of(&now)?);
        back.retain(|key, was| now.get(key) != Some(was));
        if !back.is_empty() {
            self.window.set(&back)?;
        }
        for name in NAMES {
            gone(fs::remove_dir_all(self.themes().join(name)))?;
        }
        gone(fs::remove_file(self.data.join(BEFORE)))
    }

    fn font(&self, now: &Config) -> String {
        theme::font(now.get(FONT).map_or("Sans", |f| f), self.looks[0].size)
    }

    fn before(&self) -> Result<Option<Config>, String> {
        match fs::read(self.data.join(BEFORE)) {
            Ok(kept) => serde_json::from_slice(&kept).map(Some).map_err(|e| format!("{BEFORE}: {e}")),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(why(e)),
        }
    }

    // what is kept and cannot be read is not guessed at, until the user has another theme there
    fn before_of(&self, now: &Config) -> Result<Config, String> {
        match self.before() {
            Err(_) if !ours(now) => Ok(Config::new()),
            before => Ok(before?.unwrap_or_default()),
        }
    }

    fn keep(&self, before: &Config) -> Result<(), String> {
        let file = self.data.join(BEFORE);
        put(&file, json!(before).to_string().as_bytes(), true).map_err(why)
    }

    // those of the themes that are not there as they are to be
    fn new_files(&self) -> Vec<(PathBuf, Vec<u8>)> {
        let mut new = Vec::new();
        for (i, look) in self.looks.iter().enumerate() {
            let dir = self.themes().join(NAMES[i]);
            let all = theme::files(look, TITLES[i]).into_iter().map(|(name, bytes)| (dir.join(name), bytes));
            new.extend(all.filter(|(file, bytes)| !fs::read(file).is_ok_and(|there| there == *bytes)));
        }
        new
    }
}

fn write(files: Vec<(PathBuf, Vec<u8>)>) -> Result<(), String> {
    for (file, bytes) in files {
        file.parent().map_or(Ok(()), fs::create_dir_all).and_then(|()| put(&file, &bytes, false)).map_err(why)?;
    }
    Ok(())
}

// whether the window has our theme, on a light desktop or a dark one
fn ours(now: &Config) -> bool {
    has_ours(now, THEME) || has_ours(now, DARK_THEME)
}

fn has_ours(now: &Config, key: &str) -> bool {
    now.get(key).is_some_and(|t| NAMES.contains(&&**t))
}

// the user's own, of what is changed here: what `now` has, but where that is ours
fn theirs(now: &Config, before: &Config) -> Config {
    let dark = has_ours(now, DARK_THEME);
    let is_ours = [
        (THEME, "default", has_ours(now, THEME)),
        (DARK_THEME, "default-dark", dark),
        // turned off since, by the user
        (USE_DARK, "False", dark && now.get(USE_DARK).is_some_and(|on| on == "True")),
        (FONT, "Sans 10", has_our_font(now, before)),
    ];
    let was = |(key, first, ours): (&str, &str, bool)| {
        let now = now.get(key)?;
        let was = if ours { before.get(key).map_or(first, |v| v) } else { now };
        Some((key.to_owned(), was.to_owned()))
    };
    is_ours.into_iter().filter_map(was).collect()
}

fn has_our_font(now: &Config, before: &Config) -> bool {
    let is = |key| before.get(key).is_some_and(|ours| now.get(FONT) == Some(ours));
    is(FONT_SET) || is(FONT_NEXT)
}

fn why(e: io::Error) -> String {
    e.kind().to_string()
}

fn gone(done: io::Result<()>) -> Result<(), String> {
    done.or_else(|e| if e.kind() == io::ErrorKind::NotFound { Ok(()) } else { Err(why(e)) })
}

// `safe`: on the disk before it takes the old one's place, and its name after
fn put(file: &Path, bytes: &[u8], safe: bool) -> io::Result<()> {
    let new = file.with_extension("new");
    fs::write(&new, bytes)?;
    if safe {
        fs::File::open(&new)?.sync_all()?;
    }
    fs::rename(new, file)?;
    match file.parent() {
        Some(dir) if safe => fs::File::open(dir)?.sync_all(),
        _ => Ok(()),
    }
}

/// The fcitx5 there is, never one started by asking: on a desktop with IBus there may be none.
struct Bus;

const CLASSIC_UI: &str = "fcitx://config/addon/classicui";

// what a setting is, told with them and not read here
type Described = Vec<(String, Vec<(String, String, String, OwnedValue, HashMap<String, OwnedValue>)>)>;

impl Bus {
    fn ask<R>(&self, asked: impl FnOnce(&Proxy<'_>) -> zbus::Result<R>) -> Result<R, String> {
        let asked = || {
            let bus = Builder::session()?.method_timeout(WAIT).build()?;
            // by its number, which starts none: zbus's flag against that has no timeout
            let all = Proxy::new(&bus, "org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus")?;
            let owner: String = all.call("GetNameOwner", &"org.fcitx.Fcitx5")?;
            asked(&Proxy::new(&bus, owner, "/controller", "org.fcitx.Fcitx.Controller1")?)
        };
        asked().map_err(|e| e.to_string())
    }
}

impl Window for Bus {
    fn get(&self) -> Result<Config, String> {
        let (all, _): (OwnedValue, Described) = self.ask(|c| c.call("GetConfig", &CLASSIC_UI))?;
        let all: HashMap<String, OwnedValue> = all.try_into().map_err(|e: zbus::zvariant::Error| e.to_string())?;
        Ok(all.into_iter().filter_map(|(k, v)| Some((k, String::try_from(v).ok()?))).collect())
    }

    fn set(&self, some: &Config) -> Result<(), String> {
        let some: HashMap<&str, Value> = some.iter().map(|(k, v)| (&**k, Value::from(&**v))).collect();
        self.ask(|c| c.call("SetConfig", &(CLASSIC_UI, Value::from(some))))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[derive(Default)]
    enum Does {
        #[default]
        All,
        // told, it does nothing
        Nothing,
        // told, it does it, and its answer comes too late
        Late,
        // not there when it is asked this many times
        Away(u32),
    }

    #[derive(Default)]
    struct Fake(RefCell<Config>, RefCell<u32>, RefCell<Does>);

    impl Window for Fake {
        fn get(&self) -> Result<Config, String> {
            match &mut *self.2.borrow_mut() {
                Does::Away(left @ 1..) => {
                    *left -= 1;
                    Err("no such name".to_owned())
                }
                _ => Ok(self.0.borrow().clone()),
            }
        }
        fn set(&self, some: &Config) -> Result<(), String> {
            *self.1.borrow_mut() += 1;
            let late = || Err("it took too long".to_owned());
            match *self.2.borrow() {
                Does::Nothing => return late(),
                Does::All | Does::Late | Does::Away(_) => self.0.borrow_mut().extend(some.clone()),
            }
            if let Does::Late = *self.2.borrow() { late() } else { Ok(()) }
        }
    }

    fn config(all: &[(&str, &str)]) -> Config {
        all.iter().map(|(k, v)| ((*k).to_owned(), (*v).to_owned())).collect()
    }

    const NEW: [(&str, &str); 5] = [
        ("Theme", "Nord"),
        ("DarkTheme", "Nord-dark"),
        ("UseDarkTheme", "False"),
        ("Font", "Noto Sans 11"),
        ("MenuFont", "Sans 9"),
    ];

    fn work(name: &str, all: &[(&str, &str)]) -> Work<Fake> {
        let top = std::env::temp_dir().join(format!("youmo-fcitx5-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&top);
        fs::create_dir_all(top.join("youmo")).unwrap();
        let looks = [look(14, 0xffff_ffff), look(14, 0xff00_0000)];
        let window = Fake(RefCell::new(config(all)), RefCell::default(), RefCell::default());
        Work { window, data: top.join("youmo"), looks, untold: false, again: Duration::from_millis(1) }
    }

    fn look(size: u16, paper: u32) -> Look {
        Look { size, paper, radius: 8, shadow_blur: 6, ..Look::default() }
    }

    fn there(w: &Work<Fake>) -> bool {
        w.themes().join("youmo/theme.conf").exists()
    }

    #[test]
    fn nothing_changes_until_it_is_asked_for() {
        let mut w = work("still", &NEW);
        w.dressed([look(20, 0xffff_0000), look(20, 0xff00_ff00)]).unwrap();
        assert_eq!((w.window.get().unwrap(), there(&w)), (config(&NEW), false));
        assert_eq!(*w.window.1.borrow(), 0);
    }

    #[test]
    fn on_and_off_again_leaves_it_as_it_was() {
        let w = work("on", &NEW);
        w.on().unwrap();
        // asked for twice, what was before is still the user's
        w.on().unwrap();
        let on = w.window.get().unwrap();
        let has = |key: &str| on[key].as_str();
        assert_eq!([has("Theme"), has("DarkTheme"), has("UseDarkTheme")], ["youmo", "youmo-dark", "True"]);
        assert_eq!((has("Font"), has("MenuFont"), there(&w)), ("Noto Sans 10.5", "Sans 9", true));
        w.off().unwrap();
        assert_eq!((w.window.get().unwrap(), there(&w), w.before()), (config(&NEW), false, Ok(None)));
        w.off().unwrap();
        assert_eq!(w.window.get().unwrap(), config(&NEW));
    }

    #[test]
    fn a_dark_desktop_still_has_it_where_only_the_light_theme_was_put_away() {
        let mut w = work("dark", &NEW);
        w.on().unwrap();
        w.window.set(&config(&[("Theme", "Gruvbox")])).unwrap();
        assert!(ours(&w.window.get().unwrap()));
        let sets = *w.window.1.borrow();
        w.dressed([look(20, 0xffff_0000), look(20, 0xff00_ff00)]).unwrap();
        let on = w.window.get().unwrap();
        assert_eq!((&*on["Theme"], &*on["Font"], *w.window.1.borrow()), ("Gruvbox", "Noto Sans 15", sets + 1));
        w.off().unwrap();
        let mut left = config(&NEW);
        left.insert("Theme".into(), "Gruvbox".into());
        assert_eq!(w.window.get().unwrap(), left);
        assert!(!ours(&left));
    }

    #[test]
    fn a_dark_theme_the_user_turned_off_meanwhile_stays_off() {
        let w = work("light", &NEW);
        w.window.set(&config(&[("UseDarkTheme", "True")])).unwrap();
        w.on().unwrap();
        w.window.set(&config(&[("UseDarkTheme", "False")])).unwrap();
        w.off().unwrap();
        assert_eq!(w.window.get().unwrap(), config(&NEW));
    }

    #[test]
    fn the_users_font_comes_back_though_the_telling_of_another_size_failed() {
        for does in [Does::Nothing, Does::Late] {
            let mut w = work("font", &NEW);
            w.on().unwrap();
            w.window.2.replace(does);
            assert!(w.dressed([look(20, 0xffff_0000), look(20, 0xff00_ff00)]).is_err());
            // and once more, with either of the two there
            assert!(w.dressed([look(24, 0xffff_0000), look(24, 0xff00_ff00)]).is_err());
            w.window.2.replace(Does::All);
            w.off().unwrap();
            assert_eq!((w.window.get().unwrap(), w.before()), (config(&NEW), Ok(None)));
        }
    }

    #[test]
    fn a_look_that_changed_while_fcitx5_was_away_is_told_when_it_is_there_again() {
        let bigger = [look(20, 0xffff_0000), look(20, 0xff00_ff00)];
        let mut w = work("away", &NEW);
        w.on().unwrap();
        w.window.2.replace(Does::Away(3));
        let (to, from) = channel();
        to.send(Said::Looks(bigger.clone())).unwrap();
        let wait = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(500));
            drop(to);
        });
        w.serve(&from);
        wait.join().unwrap();
        assert_eq!((w.window.get().unwrap()["Font"].as_str(), *w.window.1.borrow()), ("Noto Sans 15", 2));
        // by the next engine, whether fcitx5 was away or did not answer
        for (size, does) in [(24, Does::Away(1)), (28, Does::Nothing)] {
            let bigger = [look(size, 0xffff_0000), look(size, 0xff00_ff00)];
            w.window.2.replace(does);
            assert!(w.dressed(bigger.clone()).is_err());
            w.window.2.replace(Does::All);
            (w.looks, w.untold) = Default::default();
            w.dressed(bigger).unwrap();
            assert_eq!(w.window.get().unwrap()["Font"], theme::font("Noto Sans", size));
        }
    }

    #[test]
    fn the_look_is_followed_though_what_was_before_is_no_longer_known() {
        let mut w = work("gone", &NEW);
        w.on().unwrap();
        fs::remove_file(w.data.join(BEFORE)).unwrap();
        w.dressed([look(14, 0xffff_0000), look(14, 0xff00_ff00)]).unwrap();
        assert_eq!(*w.window.1.borrow(), 2);
        w.off().unwrap();
        let off = w.window.get().unwrap();
        assert_eq!((&*off["Theme"], &*off["DarkTheme"], there(&w)), ("default", "default-dark", false));
    }

    #[test]
    fn one_that_could_not_be_had_leaves_nothing_behind() {
        for does in [Does::Nothing, Does::Late] {
            let late = matches!(does, Does::Late);
            let w = work("undone", &NEW);
            w.window.2.replace(does);
            assert!(w.on().is_err());
            if late {
                // nor could it be undone: all is there to do it later
                w.window.2.replace(Does::All);
                w.off().unwrap();
            }
            assert_eq!((w.window.get().unwrap(), there(&w), w.before()), (config(&NEW), false, Ok(None)));
        }
    }

    #[test]
    fn what_was_there_is_not_guessed_at_where_it_cannot_be_read() {
        let w = work("broken", &NEW);
        w.on().unwrap();
        fs::write(w.data.join(BEFORE), "").unwrap();
        let on = w.window.get().unwrap();
        assert!(w.off().is_err() && w.on().is_err());
        assert_eq!((w.window.get().unwrap(), there(&w), w.before().is_err()), (on, true, true));
        // the user chose anew there, and nothing is ours to give back
        w.window.set(&config(&NEW)).unwrap();
        w.on().unwrap();
        w.off().unwrap();
        assert_eq!((w.window.get().unwrap(), there(&w), w.before()), (config(&NEW), false, Ok(None)));
    }

    #[test]
    fn the_old_fcitx5_is_told_no_setting_it_has_not() {
        let old = [("Theme", "default"), ("Font", "Sans 10")];
        let w = work("old", &old);
        w.on().unwrap();
        assert_eq!(w.window.get().unwrap(), config(&[("Theme", "youmo"), ("Font", "Sans 10.5")]));
        w.off().unwrap();
        assert_eq!(w.window.get().unwrap(), config(&old));
    }

    #[test]
    fn a_change_of_the_look_is_told_once_and_what_the_user_chose_there_since_stays() {
        let mut w = work("change", &NEW);
        w.on().unwrap();
        let sets = |w: &Work<Fake>| *w.window.1.borrow();
        let bigger = [look(20, 0xffff_0000), look(20, 0xff00_ff00)];
        w.dressed(bigger.clone()).unwrap();
        w.dressed(bigger.clone()).unwrap();
        assert_eq!((w.window.get().unwrap()["Font"].as_str(), sets(&w)), ("Noto Sans 15", 2));
        // an engine started anew
        w.looks = Default::default();
        w.dressed(bigger).unwrap();
        assert_eq!(sets(&w), 2);
        w.window.set(&config(&[("Font", "Kai 18")])).unwrap();
        w.dressed([look(16, 0xffff_0000), look(16, 0xff00_ff00)]).unwrap();
        assert_eq!(w.window.get().unwrap()["Font"], "Kai 18");
        w.window.set(&config(&[("Theme", "Gruvbox")])).unwrap();
        // asked for again after another theme was chosen there
        w.on().unwrap();
        assert_eq!(w.window.get().unwrap()["Theme"], "youmo");
        w.off().unwrap();
        let after = w.window.get().unwrap();
        let has = |key: &str| after[key].as_str();
        assert_eq!([has("Theme"), has("Font"), has("DarkTheme")], ["Gruvbox", "Kai 18", "Nord-dark"]);
        assert_eq!(has("UseDarkTheme"), "False");
    }
}
