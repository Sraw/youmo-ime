// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The number keyboard's and symbol panel's layout (ime-core's `PanelLayouts`): one choice each for every input method;
//! a number board serves the pads its `pads=` names (`full` by default).

use youmo_scene::kt::oget;
use youmo_scene::layout::model::Layout;

use crate::im_keyboards::CustomChoice;
use crate::number_pad::NumberPad;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Panel {
    Number,
    Symbols,
}

impl Panel {
    pub const ALL: [Self; 2] = [Self::Number, Self::Symbols];

    /// None for an input method's (letters, grouped, nine).
    pub fn of(family: Option<&str>) -> Option<Self> {
        Self::ALL.into_iter().find(|p| Some(p.family()) == family)
    }

    pub fn family(self) -> &'static str {
        match self {
            Self::Number => "number",
            Self::Symbols => "symbols",
        }
    }
}

/// `full` where it names none; none for any other family.
pub fn pads(layout: &Layout) -> Vec<String> {
    if layout.family != Panel::Number.family() {
        return Vec::new();
    }
    layout.pads.clone().unwrap_or_else(|| vec![NumberPad::Full.id().into()])
}

/// `choice` where of the panel's family and drawn; None for the app's. A choice not drawn is left as is (读不出，暂用内置的).
pub fn drawn(panel: Panel, choice: Option<&CustomChoice>) -> Option<&CustomChoice> {
    choice.filter(|c| c.family == panel.family() && c.drawn)
}

pub fn draws(numbers: Option<&CustomChoice>, pad: NumberPad) -> bool {
    numbers.is_some_and(|n| n.pads.iter().any(|p| p == pad.id()))
}

/// Chosen but not [drawn]: 读不出，暂用内置的.
pub fn unread(panel: Panel, chosen: &str, choice: Option<&CustomChoice>) -> bool {
    !chosen.is_empty() && drawn(panel, choice).is_none()
}

/// Back on the app's as it is deleted.
pub fn used_by(chosen: &[(Panel, String)], id: &str) -> Vec<Panel> {
    Panel::ALL.into_iter().filter(|p| oget(chosen, p).is_some_and(|c| c == id)).collect()
}

/// Its family's; one that does not read at all (no family), the panel that chose it; none for letters.
pub fn listed_under(family: Option<&str>, id: &str, chosen: &[(Panel, String)]) -> Option<Panel> {
    let choosing = || chosen.iter().find(|(_, c)| family.is_none() && c == id).map(|&(p, _)| p);
    Panel::of(family).or_else(choosing)
}

/// None of the layouts listed under it: its file gone (a backup without it), or another family's now.
pub fn missing(panel: Panel, chosen: &[(Panel, String)], listed: &[(String, Option<Panel>)]) -> bool {
    oget(chosen, &panel).is_some_and(|c| !c.is_empty() && oget(listed, c.as_str()).copied().flatten() != Some(panel))
}
