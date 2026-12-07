// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! `StatusArea`, `StatusEntry` and `Tip`. The Kotlin `StatusAction` subclasses are the modules' `look` and
//! `activate`: [StatusArea::activate] names the action and the caller asks its module.

use crate::ModuleEvent;
use std::collections::HashMap;
use std::hash::Hash;

/// What a `StatusAction` shows (`icon`, `shortText`, `active`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ActionLook {
    pub icon: &'static str,
    pub short_text: &'static str,
    pub active: bool,
}

/// `StatusEntry`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StatusEntry {
    pub id: i32,
    pub name: String,
    pub icon: String,
    pub short_text: String,
    pub active: bool,
}

/// `StatusArea`: the registered actions, and each context's list (`IcProperty`) kept by its key until [forget].
#[derive(Debug)]
pub struct StatusArea<C> {
    registered: Vec<String>,
    actions: HashMap<C, Vec<i32>>,
}

impl<C: Copy + Eq + Hash> Default for StatusArea<C> {
    fn default() -> Self {
        Self { registered: Vec::new(), actions: HashMap::new() }
    }
}

impl<C: Copy + Eq + Hash> StatusArea<C> {
    pub fn new() -> Self {
        Self::default()
    }

    /// `register`: ids from 1, as `UserInterfaceManager::registerAction` numbers them.
    pub fn register(&mut self, name: &str) -> i32 {
        assert!(!self.registered.iter().any(|n| n == name), "{name} registered twice");
        self.registered.push(name.to_owned());
        self.registered.len() as i32
    }

    /// `setInputMethodActions`: unknown names left out.
    pub fn set_input_method_actions(&mut self, ic: C, names: &[&str], out: &mut Vec<ModuleEvent<C>>) {
        let list: Vec<i32> = names.iter().filter_map(|n| self.id(n)).collect();
        self.actions.insert(ic, list);
        out.push(ModuleEvent::StatusChanged(ic));
    }

    pub fn contains(&self, ic: C, id: i32) -> bool {
        self.actions.get(&ic).is_some_and(|l| l.contains(&id))
    }

    /// `entries`, each action's look from [look] (id, name).
    pub fn entries(&self, ic: C, look: impl Fn(i32, &str) -> ActionLook) -> Vec<StatusEntry> {
        let Some(list) = self.actions.get(&ic) else { return Vec::new() };
        list.iter()
            .map(|&id| {
                let name = self.name(id).unwrap_or_default();
                let l = look(id, name);
                StatusEntry {
                    id,
                    name: name.to_owned(),
                    icon: l.icon.to_owned(),
                    short_text: l.short_text.to_owned(),
                    active: l.active,
                }
            })
            .collect()
    }

    /// `activate`: any registered action, as fcitx looks it up by id; the caller activates the one named.
    pub fn activate(&self, id: i32) -> Option<&str> {
        self.name(id)
    }

    pub fn name(&self, id: i32) -> Option<&str> {
        id.checked_sub(1).and_then(|i| usize::try_from(i).ok()).and_then(|i| self.registered.get(i)).map(String::as_str)
    }

    fn id(&self, name: &str) -> Option<i32> {
        self.registered.iter().position(|n| n == name).map(|i| i as i32 + 1)
    }

    /// The context is gone: its list with it.
    pub fn forget(&mut self, ic: C) {
        self.actions.remove(&ic);
    }
}

/// `Tip`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tip {
    PunctuationEnabled,
    PunctuationDisabled,
    TraditionalEnabled,
    SimplifiedEnabled,
}

impl Tip {
    pub fn id(self) -> &'static str {
        match self {
            Tip::PunctuationEnabled | Tip::PunctuationDisabled => "fcitx-punc-toggle",
            Tip::TraditionalEnabled | Tip::SimplifiedEnabled => "fcitx-chttrans-toggle",
        }
    }
}
