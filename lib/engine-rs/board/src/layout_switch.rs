// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Where a switch key goes (ime-core's `LayoutSwitchPolicy` and `LettersLayout`).

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    Keyboard(String),
    Unchanged,
    SymbolPicker,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Outcome {
    pub target: Target,
    /// None keeps the old one.
    pub remember: Option<String>,
}

/// A named layout, or with none the last symbol destination (number keyboard or symbol picker); `text_keyboard` is
/// never remembered so.
pub struct LayoutSwitch {
    pub keyboards: Vec<String>,
    pub text_keyboard: String,
    pub symbol_picker: String,
}

impl LayoutSwitch {
    /// `requested` empty: the last symbol destination; `remember` false for switches the user did not ask for (a number
    /// field starting).
    pub fn switch_to(&self, requested: &str, last_symbol: &str, current: &str, remember: bool) -> Outcome {
        let target = if requested.is_empty() { last_symbol } else { requested };
        if !self.keyboards.iter().any(|k| k == target) {
            return Outcome { target: Target::SymbolPicker, remember: remember.then(|| self.symbol_picker.clone()) };
        }
        Outcome {
            target: if target == current { Target::Unchanged } else { Target::Keyboard(target.into()) },
            remember: (remember && target != self.text_keyboard).then(|| target.into()),
        }
    }
}

/// The letters' layout is the input method's (九键 or the text keyboard); [LayoutSwitch] knows only the text keyboard, so
/// this switches through it.
pub struct LettersLayout {
    switch: LayoutSwitch,
    letters: String,
}

impl LettersLayout {
    pub fn new(switch: LayoutSwitch) -> Self {
        let letters = switch.text_keyboard.clone();
        Self { switch, letters }
    }

    pub fn letters(&self) -> &str {
        &self.letters
    }

    /// `current` and the target being the letters as they are.
    pub fn switch_to(&self, requested: &str, last_symbol: &str, current: &str, remember: bool) -> Outcome {
        let text = &self.switch.text_keyboard;
        let current = if current == self.letters { text } else { current };
        let mut outcome = self.switch.switch_to(requested, last_symbol, current, remember);
        if let Target::Keyboard(name) = &mut outcome.target
            && name == text
        {
            name.clone_from(&self.letters);
        }
        outcome
    }

    /// None leaves `current`; under another layout the new letters wait for the switch back.
    pub fn input_method_changed(&mut self, layout: &str, current: &str) -> Option<String> {
        if layout == self.letters {
            return None;
        }
        let showing = current == self.letters;
        self.letters = layout.into();
        showing.then(|| layout.into())
    }
}
