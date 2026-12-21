// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The pet's two app settings, kept across themes: what its gestures run (`pet_actions`) and where the user dragged it
//! (`pet_spots`), ime-core's `PetActionStore` and `PetSpotStore`. `@1` then tab-split lines. A line this version cannot
//! read is written back as it was, so a backup restored to an older version loses nothing; a later version's text is read
//! as none and never written over.

use youmo_engine::user::source_text::{java_double, java_double_string};
use youmo_scene::kt::{OMap, oget, oput, round_long};
use youmo_scene::skin::text::lines;

use crate::key_lists::{trim_end, trimmed, version_of};
use crate::pet_place::Spot;
use crate::shortcut::{Group, KeyCommand};

pub const HEADER: &str = "@1";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gesture {
    Tap,
    Double,
    Swipe,
}

impl Gesture {
    pub const ALL: [Gesture; 3] = [Gesture::Tap, Gesture::Double, Gesture::Swipe];

    pub fn id(self) -> &'static str {
        match self {
            Self::Tap => "tap",
            Self::Double => "double",
            Self::Swipe => "swipe",
        }
    }
}

/// What a pet can run, in the picker's order: the panels first (a wrong one is closed again), 清除 last. Not 划动选择
/// (only a swipe across a key selects) nor the strokes and tones (one off the keys means nothing), though 筛选方式, which
/// needs nothing typed.
pub fn offered() -> Vec<KeyCommand> {
    let of = |groups: &'static [Group]| KeyCommand::ALL.into_iter().filter(move |c| groups.contains(&c.2)).map(|c| c.0);
    let edits = of(&[Group::Edit, Group::Cursor]).filter(|c| !matches!(c, KeyCommand::SwipeSelect | KeyCommand::Clear));
    let switches = of(&[Group::Switch]).chain([KeyCommand::FilterKind]).chain(of(&[Group::Keyboard]));
    of(&[Group::Panel]).chain(switches).chain(edits).chain([KeyCommand::Clear]).collect()
}

/// What tapping, double-tapping and swiping the pet run: `gesture<TAB>command key` lines, none for nothing.
#[derive(Clone, Debug, Default)]
pub struct PetActions {
    lines: OMap<String, String>,
    newer: Option<String>,
}

impl PetActions {
    pub fn newer(&self) -> bool {
        self.newer.is_some()
    }

    /// None for none or one this version does not offer the pet.
    pub fn get(&self, gesture: Gesture) -> Option<KeyCommand> {
        let command = KeyCommand::of_key(oget(&self.lines, gesture.id())?)?;
        offered().contains(&command).then_some(command)
    }

    pub fn is_empty(&self) -> bool {
        Gesture::ALL.into_iter().all(|g| self.get(g).is_none())
    }

    pub fn set(&mut self, gesture: Gesture, command: Option<KeyCommand>) {
        put(&mut self.lines, self.newer.is_some(), gesture.id(), command.map(|c| c.key().into()));
    }

    pub fn serialize(&self) -> String {
        serialize(&self.lines, self.newer.as_deref())
    }

    pub fn parse(text: &str) -> Self {
        let (lines, newer) = read(text, |value| !value.is_empty() && !value.contains('\t'));
        Self { lines, newer }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Where {
    pub landscape: bool,
    /// One-handed is docked's.
    pub floating: bool,
}

impl Where {
    pub fn id(self) -> &'static str {
        match (self.landscape, self.floating) {
            (false, false) => "port-docked",
            (false, true) => "port-floating",
            (true, false) => "land-docked",
            (true, true) => "land-floating",
        }
    }
}

/// Where the user dragged the pet: `<port|land>-<docked|floating><TAB>x<TAB>y` lines ([Spot]). None stored is the
/// theme's place.
#[derive(Clone, Debug, Default)]
pub struct PetSpots {
    lines: OMap<String, String>,
    newer: Option<String>,
}

impl PetSpots {
    pub fn newer(&self) -> bool {
        self.newer.is_some()
    }

    pub fn get(&self, at: Where) -> Option<Spot> {
        let mut parts = oget(&self.lines, at.id())?.split('\t').map(|p| java_double(p).filter(|v| v.is_finite()));
        let (x, y) = (parts.next()??, parts.next()??);
        Some(Spot { x: x.clamp(0.0, 1.0), y: y.clamp(-1.0, 1.0) })
    }

    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }

    pub fn set(&mut self, at: Where, spot: Option<Spot>) {
        let value = spot.map(|s| format!("{}\t{}", rounded(s.x), rounded(s.y)));
        put(&mut self.lines, self.newer.is_some(), at.id(), value);
    }

    /// 宠物位置恢复默认.
    pub fn clear(&mut self) {
        self.lines.clear();
    }

    pub fn serialize(&self) -> String {
        serialize(&self.lines, self.newer.as_deref())
    }

    pub fn parse(text: &str) -> Self {
        let (lines, newer) = read(text, |_| true);
        Self { lines, newer }
    }
}

// a ten-thousandth of the range is under a pixel on any screen
const SCALE: f64 = 10_000.0;

fn rounded(v: f64) -> String {
    java_double_string(round_long(v * SCALE) as f64 / SCALE)
}

/// Each line's name and the rest of it (`kept` says which are), and the text where a later version wrote it.
fn read(text: &str, kept: impl Fn(&str) -> bool) -> (OMap<String, String>, Option<String>) {
    let mut all = lines(trimmed(text));
    let mut out = Vec::new();
    match all.next().and_then(|l| version_of(trim_end(l))) {
        None => (out, None),
        Some(2..) => (out, Some(text.into())),
        Some(_) => {
            for (name, value) in all.filter_map(|l| l.split_once('\t')) {
                if !name.is_empty() && kept(value) {
                    oput(&mut out, name.into(), value.into());
                }
            }
            (out, None)
        }
    }
}

fn put(lines: &mut OMap<String, String>, newer: bool, name: &str, value: Option<String>) {
    match value {
        _ if newer => {}
        Some(value) => oput(lines, name.into(), value),
        None => lines.retain(|l| l.0 != name),
    }
}

fn serialize(lines: &OMap<String, String>, newer: Option<&str>) -> String {
    newer.map_or_else(|| lines.iter().fold(HEADER.into(), |out, (k, v)| format!("{out}\n{k}\t{v}")), String::from)
}
