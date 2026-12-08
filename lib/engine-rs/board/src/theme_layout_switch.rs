// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Which layouts made of theme packs' boards take the place of the boards they stood for (ime-core's
//! `ThemeLayoutSwitch`): only at an upgrade from 0.6.0 or a restore of an older backup.

use youmo_scene::kt::{OMap, oget};

use crate::im_keyboards::{self, Chosen, CustomChoice, ImKeyboard, Layout, SLOTS, im_of};
use crate::panel_layouts::Panel;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Made {
    pub pack: String,
    pub board: String,
    /// As the keyboard reads it.
    pub choice: CustomChoice,
}

#[derive(Debug, Default)]
pub struct Plan<'a> {
    /// Each slot's layout, then each panel's (by family: one choice each for every input method).
    pub slots: Vec<(&'static str, &'a str)>,
    pub panels: Vec<(&'static str, &'a str)>,
    /// The slots and panels each one made is for.
    pub uses: Vec<(&'a Made, Vec<&'static str>)>,
    /// Those of the other slot's pack that one of the shown pack's took the place of (listed, not chosen).
    pub aside: Vec<&'a Made>,
}

/// None for a board no pack's file ever stood for (注音's, 乱序17's, the user's own).
pub fn board_of(im: &str, chosen: &Chosen, scheme: &str) -> Option<&'static str> {
    let choice = chosen.of(im);
    let own_17 = im_keyboards::shown(im, chosen, scheme, false).layout == Layout::Shuangpin17;
    if choice == ImKeyboard::Custom || own_17 {
        return None;
    }
    match im_keyboards::effective(im, choice, scheme, None) {
        ImKeyboard::Full => Some("qwerty"),
        ImKeyboard::Keys18 => Some("k18"),
        ImKeyboard::Keys14 => Some("k14"),
        ImKeyboard::NineKeys => Some("nine"),
        _ => None,
    }
}

/// The shown pack's board where it has one, else the other slot's; switched only where [im_keyboards::usable]. A pack in
/// neither slot changes nothing. `panels`: what each panel (by family) chose.
pub fn plan<'a>(
    chosen: &Chosen,
    scheme: &str,
    panels: &OMap<String, String>,
    shown: Option<&str>,
    other: Option<&str>,
    made: &'a [Made],
) -> Plan<'a> {
    let of = |pack: Option<&str>, board: &str| made.iter().find(|m| Some(m.pack.as_str()) == pack && m.board == board);
    let mine = |board: &str| of(shown, board);
    let theirs = |board: &str| of(other.filter(|o| Some(*o) != shown), board);
    let by_board = |board: &str| mine(board).or_else(|| theirs(board));
    let mut plan = Plan::default();
    let mut boards: Vec<&str> = Vec::new();
    for m in made {
        if !boards.contains(&m.board.as_str()) {
            boards.push(&m.board);
        }
    }
    plan.aside = boards.into_iter().filter(|b| mine(b).is_some()).filter_map(theirs).collect();
    let mut uses: Vec<(&Made, &'static str)> = Vec::new();
    for slot in SLOTS {
        let im = im_of(slot);
        let m = board_of(im, chosen, scheme).and_then(by_board);
        if let Some(m) = m.filter(|m| im_keyboards::usable(im, &m.choice, scheme)) {
            plan.slots.push((slot, &m.choice.id));
            uses.push((m, slot));
        }
    }
    for panel in Panel::ALL.map(Panel::family) {
        let unset = oget(panels, panel).is_none_or(String::is_empty);
        if let Some(m) = by_board(panel).filter(|m| unset && m.choice.family == panel && m.choice.drawn) {
            plan.panels.push((panel, &m.choice.id));
            uses.push((m, panel));
        }
    }
    for m in made {
        let at: Vec<&str> = uses.iter().filter(|(used, _)| *used == m).map(|&(_, at)| at).collect();
        if !at.is_empty() && plan.uses.iter().all(|(used, _)| *used != m) {
            plan.uses.push((m, at));
        }
    }
    plan
}
