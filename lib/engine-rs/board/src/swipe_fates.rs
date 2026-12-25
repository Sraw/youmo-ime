// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! What 按键字符和快捷键 tells of a swipe the keyboards do not draw as set (Android's `SwipeFates.note`).

use std::collections::HashMap;
use youmo_scene::keys::KeyId;
use youmo_scene::scene::MarkFate;

/// A key's up and down as its scene drew them; None for a way the engine gave no fate.
pub type Fates = [Option<MarkFate>; 2];

/// A keyboard an input method shows, held upright and turned: its keys' fates by shortcut name, empty where no scene
/// was made. `roots`: a table's roots fill its character keys, their ways drawn nowhere.
#[derive(Clone, Debug, Default)]
pub struct Seen {
    pub label: String,
    pub upright: HashMap<String, Fates>,
    pub turned: HashMap<String, Fates>,
    pub roots: bool,
}

/// None for a way drawn as set; `on` where the keyboards with the key differ: the one that has it worst.
#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    pub on: Option<String>,
    pub upright: Option<MarkFate>,
    pub turned: Option<MarkFate>,
    pub roots: bool,
}

fn rank(f: &Option<MarkFate>) -> u8 {
    match f {
        None | Some(MarkFate::AsSet) => 0,
        Some(MarkFate::Shortened(_)) => 1,
        Some(MarkFate::Sign) => 2,
        Some(MarkFate::Dropped) => 3,
    }
}

/// None where every keyboard with the key draws its `up` (or down) as set, or a scene was not made.
pub fn note(seen: &[Seen], name: &str, up: bool) -> Option<Note> {
    if seen.iter().any(|s| s.upright.is_empty() || s.turned.is_empty()) {
        return None;
    }
    let mut worst: Option<Note> = None;
    let mut differ = false;
    let mut first: Option<Note> = None;
    for s in seen {
        let roots = s.roots && !KeyId::of(name).is_function();
        let fate = |keys: &HashMap<String, Fates>| {
            let f = keys.get(name)?[usize::from(!up)].clone();
            f.or(roots.then_some(MarkFate::Dropped))
        };
        let (upright, turned) = (fate(&s.upright), fate(&s.turned));
        if upright.is_none() && turned.is_none() {
            continue;
        }
        let shown = |f: Option<MarkFate>| f.filter(|f| *f != MarkFate::AsSet);
        let n = Note { on: None, upright: shown(upright), turned: shown(turned), roots };
        differ |= *first.get_or_insert_with(|| n.clone()) != n;
        let rank = |n: &Note| rank(&n.upright) * 4 + rank(&n.turned);
        if worst.as_ref().is_none_or(|w| rank(&n) > rank(w)) {
            worst = Some(Note { on: Some(s.label.clone()), ..n });
        }
    }
    let mut out = worst.filter(|w| w.upright.is_some() || w.turned.is_some())?;
    out.on = out.on.filter(|_| differ);
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen(label: &str, upright: Option<MarkFate>, turned: Option<MarkFate>, roots: bool) -> Seen {
        let keys = |f| HashMap::from([("full/q".to_string(), [f, None])]);
        Seen { label: label.into(), upright: keys(upright), turned: keys(turned), roots }
    }

    // @Uat("ST-106")
    #[test]
    fn the_worst_keyboard_is_named_where_they_differ() {
        let short = || Some(MarkFate::Shortened("你好".into()));
        let one = [seen("全键盘", short(), Some(MarkFate::AsSet), false)];
        let said = Note { on: None, upright: short(), turned: None, roots: false };
        assert_eq!(note(&one, "full/q", true), Some(said.clone()));
        assert_eq!(note(&one, "full/q", false), None, "no fate, no claim");
        assert_eq!(note(&one, "full/w", true), None);
        let two = [one[0].clone(), seen("我的", Some(MarkFate::Dropped), Some(MarkFate::Dropped), false)];
        let n = note(&two, "full/q", true).unwrap();
        assert_eq!((n.on.as_deref(), n.upright), (Some("我的"), Some(MarkFate::Dropped)));
        assert_eq!(note(&[one[0].clone(), one[0].clone()], "full/q", true), Some(said));
        assert_eq!(note(&[seen("全键盘", Some(MarkFate::AsSet), None, false)], "full/q", true), None);
        assert_eq!(note(&[two[1].clone(), Seen::default()], "full/q", true), None, "a scene not made");
    }

    #[test]
    fn roots_fill_the_keys() {
        let n = note(&[seen("全键盘", None, None, true)], "full/q", false).unwrap();
        assert!(n.roots && n.upright == Some(MarkFate::Dropped));
    }
}
