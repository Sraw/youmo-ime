// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! `FullWidth`: fcitx's fullwidth addon.

use crate::ModuleEvent;
use crate::key::Key;
use crate::status_area::{ActionLook, StatusArea};
use std::hash::Hash;
use std::sync::LazyLock;
use youmo_engine::text::{Text, code_points};

const SPACE: u32 = 0x20;

/// `TABLE` (`sCornerTrans`): U+0020–U+007E's full-width forms, all in the BMP.
pub const TABLE: &str = "　！＂＃￥％＆＇（）＊＋，－．／０１２３４５６７８９：；＜＝＞？＠\
    ＡＢＣＤＥＦＧＨＩＪＫＬＭＮＯＰＱＲＳＴＵＶＷＸＹＺ［＼］＾＿｀\
    ａｂｃｄｅｆｇｈｉｊｋｌｍｎｏｐｑｒｓｔｕｖｗｘｙｚ｛｜｝～";

static UNITS: LazyLock<Vec<u16>> = LazyLock::new(|| TABLE.encode_utf16().collect());

fn table(i: u32) -> Option<u16> {
    UNITS.get(i as usize).copied()
}

pub struct FullWidth {
    enabled: bool,
    action: i32,
}

impl FullWidth {
    pub const ACTION: &'static str = "fullwidth";

    pub fn new<C: Copy + Eq + Hash>(area: &mut StatusArea<C>) -> Self {
        Self { enabled: false, action: area.register(Self::ACTION) }
    }

    pub fn enabled(&self) -> bool {
        self.enabled
    }

    pub fn action_id(&self) -> i32 {
        self.action
    }

    pub fn look(&self) -> ActionLook {
        if self.enabled {
            ActionLook { icon: "fcitx-fullwidth-active", short_text: "Full width Character", active: true }
        } else {
            ActionLook { icon: "fcitx-fullwidth-inactive", short_text: "Half width Character", active: false }
        }
    }

    /// The status area's tap.
    pub fn activate<C>(&mut self, ic: C, out: &mut Vec<ModuleEvent<C>>) {
        self.set_enabled(!self.enabled, ic, out);
    }

    pub fn set_enabled<C>(&mut self, enabled: bool, ic: C, out: &mut Vec<ModuleEvent<C>>) {
        if enabled == self.enabled {
            return;
        }
        self.enabled = enabled;
        out.push(ModuleEvent::StatusChanged(ic));
    }

    pub fn in_white_list<C: Copy + Eq + Hash>(&self, area: &StatusArea<C>, ic: C) -> bool {
        area.contains(ic, self.action)
    }

    /// `keyHook`: a printable ASCII press with no modifier, the full-width form to commit; the caller accepts the
    /// key, then commits it through the commit filters. The engine's acceptance is not asked: fcitx's is not.
    pub fn key_hook<C: Copy + Eq + Hash>(&self, area: &StatusArea<C>, ic: C, key: Key, release: bool) -> Option<Text> {
        if !self.enabled || !self.in_white_list(area, ic) || key.states != 0 || release || key.sym < SPACE as i32 {
            return None;
        }
        table(key.sym as u32 - SPACE).map(|c| vec![c])
    }

    /// `commitFilter`.
    pub fn commit_filter<C: Copy + Eq + Hash>(&self, area: &StatusArea<C>, ic: C, text: &[u16]) -> Text {
        if !self.enabled || !self.in_white_list(area, ic) { text.to_vec() } else { convert(text) }
    }
}

/// `convert`: characters above space within the table.
pub fn convert(text: &[u16]) -> Text {
    let mut out = Text::with_capacity(text.len());
    for c in code_points(text) {
        match table(c.wrapping_sub(SPACE)).filter(|_| c > SPACE) {
            Some(w) => out.push(w),
            None => match char::from_u32(c) {
                Some(ch) => out.extend_from_slice(ch.encode_utf16(&mut [0; 2])),
                None => out.push(c as u16),
            },
        }
    }
    out
}
