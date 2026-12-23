//! A theme's images as a keyboard short of memory draws them: copies the app made of them, small enough, with what
//! they were (`.drawn/`, beside the theme's own files, which an export and a backup take instead). A theme without
//! them is not drawn: nothing the keyboard decodes is a stranger's file, or larger than the app found it may be.

use std::collections::{BTreeSet, HashSet};
use std::fs;
use std::hash::Hash;
use std::io;
use std::path::Path;
use youmo_backup::THEME_XML;
use youmo_scene::theme::values::{Fill, Value};
use youmo_scene::theme::{Theme, pack_check, raster_icon};

pub const DRAWN: &str = ".drawn";
const READY: &str = "ready";
const TRIED: &str = ".tried";
/// Another where the app makes them anew (3: the key effects' images too).
const RULE: &str = "3";
/// The times in a row the app may end making them before it gives up on a theme.
const TRIES: u32 = 2;

/// What the keyboard draws of a theme, by their names in it: nine-slice key images, stickers, icons not SVG, key effects'
/// images, fonts.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ToDraw {
    pub light: bool,
    pub dark: bool,
    pub images: Vec<String>,
    /// of `images`, those the light and the dark version draw: only one's are in memory at a time
    pub light_images: Vec<String>,
    pub dark_images: Vec<String>,
    pub stickers: Vec<String>,
    pub icons: Vec<String>,
    /// a press plays nothing for one the theme lacks
    pub effects: Vec<String>,
    pub fonts: Vec<String>,
}

/// The copy of `file`, whose own size is `width` by `height`; its name by its place ([copy_name]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Copy {
    pub file: String,
    pub width: u32,
    pub height: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Drawn {
    pub light: bool,
    pub dark: bool,
    pub copies: Vec<Copy>,
}

pub fn copy_name(i: usize) -> String {
    format!("{DRAWN}/{i}.png")
}

/// None for a theme that does not read.
pub fn to_draw(dir: &Path) -> io::Result<Option<ToDraw>> {
    let source = fs::read_to_string(dir.join(THEME_XML))?;
    let Some(theme) = crate::store::parsed(&source) else { return Ok(None) };
    let f = pack_check::files(&theme);
    let (light, dark) = by_version(&theme);
    Ok(Some(ToDraw {
        light: theme.variants.0,
        dark: theme.variants.1,
        images: f.images.into_iter().collect(),
        light_images: light.into_iter().collect(),
        dark_images: dark.into_iter().collect(),
        // one the theme lacks is drawn as what it hides
        stickers: f.stickers.into_iter().filter(|s| dir.join(s).is_file()).collect(),
        icons: f.icons.into_iter().filter(|i| raster_icon::named(i)).collect(),
        effects: f.effects.into_iter().filter(|e| dir.join(e).is_file()).collect(),
        fonts: f.fonts.into_iter().collect(),
    }))
}

// a style for `@dark …` is the dark version's alone, and takes the place of the same one without it
fn by_version(theme: &Theme) -> (BTreeSet<String>, BTreeSet<String>) {
    const DARK: &str = "dark";
    fn image(v: &Value) -> Option<&String> {
        if let Value::OfFill(Fill::Image { file, .. }) = v { Some(file) } else { None }
    }
    // only what some style gives an image: a selector is copied for each value looked at
    let drawn: HashSet<&String> =
        theme.styles.iter().flat_map(|s| &s.values).filter(|(_, v)| image(v).is_some()).map(|(p, _)| p).collect();
    let all = || {
        theme.styles.iter().flat_map(|s| {
            s.values.iter().filter(|(p, _)| drawn.contains(p)).flat_map(move |(p, v)| {
                let file = image(v);
                s.selectors.iter().map(move |x| {
                    let mut day = x.clone();
                    let night = day.scenes.remove(DARK);
                    ((day, p), night, file)
                })
            })
        })
    };
    let (light, dark) = sorted(all);
    if theme.variants.0 {
        (light, if theme.variants.1 { dark } else { BTreeSet::new() })
    } else {
        (BTreeSet::new(), dark)
    }
}

// the images of the light version and of the dark one: of [all] that sets something, what it sets as the light version
// reads it, whether the dark one alone has it, its image
fn sorted<'a, K: Eq + Hash, I: Iterator<Item = (K, bool, Option<&'a String>)>>(
    all: impl Fn() -> I,
) -> (BTreeSet<String>, BTreeSet<String>) {
    let replaced: HashSet<K> = all().filter(|(_, night, _)| *night).map(|(k, ..)| k).collect();
    let (mut light, mut dark) = (BTreeSet::new(), BTreeSet::new());
    for (k, night, file) in all() {
        let Some(file) = file else { continue };
        if !night {
            light.insert(file.clone());
        }
        if night || !replaced.contains(&k) {
            dark.insert(file.clone());
        }
    }
    (light, dark)
}

/// Whether the app may make the copies of a theme it did not import (a restored one's, or another rule's): no, once it
/// ended doing so [TRIES] times in a row, as a crafted file would end it at every start. Then [tried], well or not.
pub fn may_try(dir: &Path) -> io::Result<bool> {
    if refusal(dir).is_some() {
        return Ok(false);
    }
    let file = dir.join(TRIED);
    let text = fs::read_to_string(&file).unwrap_or_default();
    let ended = text.split_once(' ').filter(|(r, _)| *r == RULE).and_then(|(_, n)| n.parse().ok()).unwrap_or(0);
    if ended >= TRIES {
        return Ok(false);
    }
    fs::write(file, format!("{RULE} {}", ended + 1))?;
    Ok(true)
}

pub fn tried(dir: &Path) -> io::Result<()> {
    fs::remove_file(dir.join(TRIED))
}

// [TRIED] saying a refusal: `<RULE> - <why>`
const REFUSED: &str = " - ";

/// The copies cannot be made, for [why] (too many images, one that does not read): [may_try] says no and [refusal]
/// why, until a new [RULE] may take it.
pub fn refuse(dir: &Path, why: &str) -> io::Result<()> {
    fs::write(dir.join(TRIED), format!("{RULE}{REFUSED}{why}"))
}

pub fn refusal(dir: &Path) -> Option<String> {
    let text = fs::read_to_string(dir.join(TRIED)).ok()?;
    text.strip_prefix(RULE)?.strip_prefix(REFUSED).map(String::from)
}

/// The copies are all there: said last, so that a theme half done is not drawn.
pub fn ready(dir: &Path, d: &Drawn) -> io::Result<()> {
    let mut out = format!("{RULE} {} {}\n", u8::from(d.light), u8::from(d.dark));
    for c in &d.copies {
        out += &format!("{} {} {}\n", c.width, c.height, c.file);
    }
    let dir = dir.join(DRAWN);
    fs::create_dir_all(&dir)?;
    fs::write(dir.join("ready.new"), out)?;
    youmo_os_file::rename(dir.join("ready.new"), dir.join(READY))
}

/// None: no copies, or ones to be made anew.
pub fn drawn(dir: &Path) -> Option<Drawn> {
    let text = fs::read_to_string(dir.join(DRAWN).join(READY)).ok()?;
    let mut lines = text.lines();
    let mut head = lines.next()?.split(' ');
    if head.next() != Some(RULE) {
        return None;
    }
    let (light, dark) = (head.next()? == "1", head.next()? == "1");
    let copy = |l: &str| {
        let mut p = l.splitn(3, ' ');
        Some(Copy { width: p.next()?.parse().ok()?, height: p.next()?.parse().ok()?, file: p.next()?.to_string() })
    };
    Some(Drawn { light, dark, copies: lines.map(copy).collect::<Option<_>>()? })
}

#[cfg(test)]
mod tests {
    use super::sorted;
    use std::cell::Cell;
    use std::hash::{Hash, Hasher};

    struct Counted<'a>(u32, &'a Cell<u32>);

    impl PartialEq for Counted<'_> {
        fn eq(&self, o: &Self) -> bool {
            self.1.set(self.1.get() + 1);
            self.0 == o.0
        }
    }
    impl Eq for Counted<'_> {}
    impl Hash for Counted<'_> {
        fn hash<H: Hasher>(&self, h: &mut H) {
            self.0.hash(h);
        }
    }

    #[test]
    fn thousands_of_day_and_night_pictures_are_each_compared_a_few_times() {
        let compared = Cell::new(0);
        let (day, night, both) = ("day".to_string(), "night".to_string(), "both".to_string());
        let all = || {
            let days = (0..10_000).map(|i| (Counted(i, &compared), false, Some(&day)));
            let nights = (0..10_000).map(|i| (Counted(i, &compared), true, Some(&night)));
            days.chain(nights).chain([(Counted(10_000, &compared), false, Some(&both))])
        };
        let (light, dark) = sorted(all);
        assert_eq!((light, dark), ([both.clone(), day.clone()].into(), [both.clone(), night.clone()].into()));
        assert!(compared.get() < 50_000, "{}", compared.get());
    }
}
