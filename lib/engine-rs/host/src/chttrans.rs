// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! `Chttrans`: fcitx's chttrans addon, simplified to traditional per input method.

use crate::ModuleEvent;
use crate::chinese_converter::ChineseConverter;
use crate::formatted_text::{FormattedText, filter_whole_text};
use crate::key::{Key, KeyStates};
use crate::status_area::{ActionLook, StatusArea, Tip};
use std::collections::HashMap;
use std::hash::Hash;
use youmo_engine::text::Text;

/// `HOTKEY`: Ctrl+Shift+f as `Key::normalize` leaves it.
pub const HOTKEY: Key = Key::new(b'F' as i32, KeyStates::CTRL | KeyStates::SHIFT);

/// The context's input method and its language (`inputMethodOf`, `languageOf`).
#[derive(Clone, Copy, Debug, Default)]
pub struct CurrentIm<'a> {
    pub name: Option<&'a str>,
    pub language: Option<&'a str>,
}

/// The converter, none when its data did not load (text left as it is), and the forms the user holds back: a
/// character the user blocked or 生僻字屏蔽 holds back keeps its source. The caller loads the converter only once
/// [Chttrans::converts] first says yes, as the Kotlin one is lazy.
pub struct Conversion<'c> {
    pub converter: Option<&'c ChineseConverter>,
    pub withheld: &'c mut dyn FnMut(&[u16]) -> bool,
}

#[derive(Debug)]
pub struct Chttrans {
    enabled_im: Vec<String>,
    action: i32,
    // a page's forms answered at once ([ahead_begin]); one past them (a held form changing what the next step
    // converts) is asked alone
    asked: Option<HashMap<Text, bool>>,
    // the page's texts with no form held, converted as the forms were found
    converted: Option<HashMap<Text, Text>>,
}

impl Chttrans {
    pub const ACTION: &'static str = "chttrans";

    /// [enabled_im]: the input methods converted, in the order saved.
    pub fn new<C: Copy + Eq + Hash>(enabled_im: Vec<String>, area: &mut StatusArea<C>) -> Self {
        Self { enabled_im, action: area.register(Self::ACTION), asked: None, converted: None }
    }

    pub fn enabled_im(&self) -> &[String] {
        &self.enabled_im
    }

    pub fn action_id(&self) -> i32 {
        self.action
    }

    /// `reload` (`Chttrans::reloadConfig`): nothing saved.
    pub fn reload(&mut self, enabled: Vec<String>) {
        self.enabled_im = enabled;
    }

    pub fn look(&self, im: CurrentIm) -> ActionLook {
        if self.is_traditional(im) {
            ActionLook { icon: "fcitx-chttrans-active", short_text: "Traditional Chinese", active: true }
        } else {
            ActionLook { icon: "fcitx-chttrans-inactive", short_text: "Simplified Chinese", active: false }
        }
    }

    // `inputMethodType` for this app: zh_CN or nothing
    fn is_simplified_im(im: CurrentIm) -> bool {
        im.name.is_some() && im.language == Some("zh_CN")
    }

    /// `isTraditional` (`currentType` == Trad).
    pub fn is_traditional(&self, im: CurrentIm) -> bool {
        Self::is_simplified_im(im) && im.name.is_some_and(|n| self.enabled_im.iter().any(|e| e == n))
    }

    /// Whether commits and output convert in that context.
    pub fn converts<C: Copy + Eq + Hash>(&self, area: &StatusArea<C>, ic: C, im: CurrentIm) -> bool {
        area.contains(ic, self.action) && self.is_traditional(im)
    }

    /// `toggle`, also the status area's tap: saved, the action and the panel (converted the new way) sent anew.
    pub fn toggle<C: Copy + Eq + Hash>(
        &mut self,
        area: &StatusArea<C>,
        ic: C,
        im: CurrentIm,
        out: &mut Vec<ModuleEvent<C>>,
    ) {
        if !area.contains(ic, self.action) || !Self::is_simplified_im(im) {
            return;
        }
        let Some(name) = im.name else { return };
        match self.enabled_im.iter().position(|e| e == name) {
            Some(i) => {
                self.enabled_im.remove(i);
            }
            None => self.enabled_im.push(name.to_owned()),
        }
        out.push(ModuleEvent::SaveChttrans(self.enabled_im.clone()));
        out.push(ModuleEvent::StatusChanged(ic));
        out.push(ModuleEvent::PanelChanged(ic));
    }

    /// `convert`.
    pub fn convert(&self, text: &[u16], conversion: &mut Conversion) -> Text {
        let Some(c) = conversion.converter else { return text.to_vec() };
        if let Some(made) = self.converted.as_ref().and_then(|m| m.get(text)) {
            return made.clone();
        }
        let asked = self.asked.as_ref();
        let withheld = &mut *conversion.withheld;
        c.convert(text, &mut |form| asked.and_then(|a| a.get(form).copied()).unwrap_or_else(|| withheld(form)))
    }

    /// `ahead`, opened: the page's [texts] have their forms asked of the engine in one call ([withheld_of]), not one
    /// call each. True when it opened, then [ahead_end] after the page is made; false within another, or where
    /// nothing converts.
    pub fn ahead_begin<C: Copy + Eq + Hash>(
        &mut self,
        area: &StatusArea<C>,
        ic: C,
        im: CurrentIm,
        converter: Option<&ChineseConverter>,
        texts: &[Text],
        withheld_of: &mut dyn FnMut(&[Text]) -> Vec<bool>,
    ) -> bool {
        let Some(c) = converter else { return false };
        if self.asked.is_some() || !self.converts(area, ic, im) {
            return false;
        }
        let page = c.page(texts, withheld_of);
        self.asked = Some(page.forms);
        self.converted = Some(page.converted);
        true
    }

    pub fn ahead_end(&mut self) {
        self.asked = None;
        self.converted = None;
    }

    /// `ahead { }`: [f] makes the page with its forms asked at once; the answers go when it returns, however it
    /// returns, unless another page was already open.
    #[allow(clippy::too_many_arguments)]
    pub fn ahead<C: Copy + Eq + Hash, R>(
        &mut self,
        area: &StatusArea<C>,
        ic: C,
        im: CurrentIm,
        converter: Option<&ChineseConverter>,
        texts: &[Text],
        withheld_of: &mut dyn FnMut(&[Text]) -> Vec<bool>,
        f: impl FnOnce(&mut Self) -> R,
    ) -> R {
        let opened = self.ahead_begin(area, ic, im, converter, texts, withheld_of);
        let r = f(self);
        if opened {
            self.ahead_end();
        }
        r
    }

    /// Whether a press of `key` is [`hotkey`](Self::hotkey)'s.
    pub fn toggled_by<C: Copy + Eq + Hash>(&self, area: &StatusArea<C>, ic: C, im: CurrentIm, key: Key) -> bool {
        key == HOTKEY && area.contains(ic, self.action) && Self::is_simplified_im(im)
    }

    /// `hotkey`: Ctrl+Shift+F on a zh_CN input method in the white list toggles it and says so; true when it takes
    /// the key (filter and accept).
    pub fn hotkey<C: Copy + Eq + Hash>(
        &mut self,
        area: &StatusArea<C>,
        ic: C,
        im: CurrentIm,
        key: Key,
        release: bool,
        out: &mut Vec<ModuleEvent<C>>,
    ) -> bool {
        if release || !self.toggled_by(area, ic, im, key) {
            return false;
        }
        // what it was before the toggle decides the tip
        let to_traditional = !self.is_traditional(im);
        self.toggle(area, ic, im, out);
        out.push(ModuleEvent::Tip(if to_traditional { Tip::TraditionalEnabled } else { Tip::SimplifiedEnabled }));
        true
    }

    /// `commitFilter`.
    pub fn commit_filter<C: Copy + Eq + Hash>(
        &self,
        area: &StatusArea<C>,
        ic: C,
        im: CurrentIm,
        text: &[u16],
        conversion: &mut Conversion,
    ) -> Text {
        if self.converts(area, ic, im) { self.convert(text, conversion) } else { text.to_vec() }
    }

    /// `outputFilter`: the whole text converted, cut back into its pieces.
    pub fn output_filter<C: Copy + Eq + Hash>(
        &self,
        area: &StatusArea<C>,
        ic: C,
        im: CurrentIm,
        text: &FormattedText,
        conversion: &mut Conversion,
    ) -> FormattedText {
        filter_whole_text(text, self.converts(area, ic, im), |t| self.convert(t, conversion))
    }
}
