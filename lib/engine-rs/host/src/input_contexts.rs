// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! `InputContexts` and `SwitchReason` (ime-core `host/InputContexts.kt`).

use crate::im_group::{ImGroup, KEYBOARD_US};
use crate::input_context::{Capability, InputContext, InputState};

/// `SwitchReason`: fcitx's `InputMethodSwitchedReason`; the app reads it by ordinal, so keep the order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SwitchReason {
    Trigger,
    Deactivate,
    AltTrigger,
    Activate,
    Enumerate,
    GroupChange,
    CapabilityChanged,
    Other,
}

/// `onSwitch`'s arguments: a focused context whose input method changed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Switch {
    pub uid: i32,
    pub reason: SwitchReason,
    pub old_im: String,
    pub new_im: String,
}

/// `InputContextCache`'s size.
pub const DEFAULT_CAPACITY: usize = 80;

/// `InputContexts`: fcitx's `InputContextManager` with `ShareInputState=All` (Android's default), plus `Instance`'s
/// switching: one context's [`InputState`] is copied to all, so every app is on the same input method. A password
/// or disabled field is on `keyboard-us` whatever its state; what is switched to in a password field is that field's
/// alone, the state and the group untouched. Each focused context that changed comes back as a
/// [`Switch`], in the order Kotlin's `onSwitch` gets them; contexts are named by uid.
pub struct InputContexts {
    pub group: ImGroup,
    capacity: usize,
    // least recently used first, as the frontend's LRU evicts
    contexts: Vec<InputContext>,
    active: Option<i32>,
    // (uid, serial): a context pushed out and made again is another one
    last_focused: Option<(i32, u64)>,
    serials: u64,
    pending_capabilities: Option<i64>,
}

impl InputContexts {
    pub fn new(group: ImGroup, capacity: usize) -> Self {
        Self {
            group,
            capacity,
            contexts: Vec::new(),
            active: None,
            last_focused: None,
            serials: 0,
            pending_capabilities: None,
        }
    }

    pub fn size(&self) -> usize {
        self.contexts.len()
    }

    fn at(&self, uid: i32) -> Option<usize> {
        self.contexts.iter().position(|c| c.uid == uid)
    }

    /// The context, the cache's order left as it is.
    pub fn get(&self, uid: i32) -> Option<&InputContext> {
        self.contexts.iter().find(|c| c.uid == uid)
    }

    pub fn get_mut(&mut self, uid: i32) -> Option<&mut InputContext> {
        self.contexts.iter_mut().find(|c| c.uid == uid)
    }

    pub fn contains(&self, uid: i32) -> bool {
        self.at(uid).is_some()
    }

    /// `AndroidFrontend::activeIC_`.
    pub fn active(&self) -> Option<i32> {
        self.active
    }

    /// The access-ordered map's get: the most recently used now.
    fn touch(&mut self, i: usize) {
        let ic = self.contexts.remove(i);
        self.contexts.push(ic);
    }

    /// `AndroidFrontend::activateInputContext`: a new one copies an existing state and evicts past the capacity.
    pub fn activate(&mut self, uid: i32) -> &mut InputContext {
        match self.at(uid) {
            Some(i) => self.touch(i),
            None => {
                let state = self.contexts.first().map_or_else(InputState::default, |c| c.state.clone());
                let mut ic = InputContext::new(uid, state);
                self.serials += 1;
                ic.serial = self.serials;
                if self.contexts.len() >= self.capacity {
                    self.contexts.remove(0);
                }
                self.contexts.push(ic);
            }
        }
        self.active = Some(uid);
        self.contexts.last_mut().expect("just placed")
    }

    /// Unlike fcitx, only `uid`'s: an unbind after the next bind would leave that app's context unfocused.
    pub fn deactivate(&mut self, uid: i32) {
        let Some(i) = self.at(uid) else { return };
        self.touch(i);
        self.contexts.last_mut().expect("just placed").has_focus = false;
        if self.active == Some(uid) {
            self.active = None;
        }
    }

    /// One focus group: focusing one context unfocuses the rest.
    pub fn focus(&mut self, uid: i32, focus: bool) {
        if focus {
            for c in &mut self.contexts {
                c.has_focus = c.uid == uid;
            }
            self.last_focused = self.get(uid).map(|c| (uid, c.serial));
        } else if let Some(c) = self.get_mut(uid) {
            c.has_focus = false;
        }
    }

    /// `Instance::inputMethod`: `keyboard-us` in a password (unless another was chosen in it) or disabled field; else
    /// local, or the group's default/first.
    pub fn input_method(&self, ic: &InputContext) -> String {
        if ic.disables_input_method() {
            if let Some(im) =
                ic.password_im.as_ref().filter(|im| ic.chooses_in_password() && self.group.input_methods.contains(im))
            {
                return im.clone();
            }
            // `keyboard-<group layout>`, always `us` here, whether or not the group lists it
            return KEYBOARD_US.into();
        }
        self.method_of_state(&ic.state)
    }

    fn method_of_state(&self, state: &InputState) -> String {
        let ims = &self.group.input_methods;
        if ims.is_empty() {
            return String::new();
        }
        if state.active {
            return if !state.local_im.is_empty() && ims.contains(&state.local_im) {
                state.local_im.clone()
            } else {
                self.group.default_input_method.clone()
            };
        }
        ims[0].clone()
    }

    /// [`input_method`](Self::input_method) of `uid`'s context; "" for none.
    pub fn input_method_of(&self, uid: i32) -> String {
        self.get(uid).map_or_else(String::new, |c| self.input_method(c))
    }

    /// Focused and crossing the password/disabled line (`shouldSwitchIM`), or leaving the input method chosen in a
    /// password for another field's English: switched out and in. The switch is
    /// pushed with the old flags still on the context (the old input method leaves under them, a password's text
    /// never learnt); the caller calls [`apply_capabilities`](Self::apply_capabilities) once it has handled it,
    /// failed or not.
    pub fn set_capabilities(&mut self, uid: i32, flags: i64, out: &mut Vec<Switch>) {
        let Some(i) = self.at(uid) else { return };
        let old = self.input_method(&self.contexts[i]);
        let ic = &mut self.contexts[i];
        let chosen = if flags & Capability::SAME_FIELD == 0 { ic.password_im.take() } else { None };
        let switches = ic.has_focus
            && (chosen.is_some()
                || InputContext::is_input_method_disabled(ic.capabilities)
                    != InputContext::is_input_method_disabled(flags));
        let before = std::mem::replace(&mut ic.capabilities, flags);
        if !switches {
            return;
        }
        let new = self.input_method(&self.contexts[i]);
        self.contexts[i].capabilities = before;
        self.pending_capabilities = Some(flags);
        out.push(Switch { uid, reason: SwitchReason::CapabilityChanged, old_im: old, new_im: new });
    }

    pub fn apply_capabilities(&mut self, uid: i32) {
        if let Some(flags) = self.pending_capabilities.take()
            && let Some(ic) = self.get_mut(uid)
        {
            ic.capabilities = flags;
        }
    }

    /// `Instance::canTrigger`.
    fn can_trigger(&self) -> bool {
        self.group.input_methods.len() > 1
    }

    /// What can be switched to in `uid`'s password field: the group's, and English, which it opens in. None elsewhere.
    fn password_methods(&self, uid: i32) -> Option<Vec<String>> {
        self.get(uid).filter(|c| c.chooses_in_password())?;
        let mut list = self.group.input_methods.clone();
        if !list.iter().any(|im| im == KEYBOARD_US) {
            list.push(KEYBOARD_US.into());
        }
        Some(list)
    }

    fn choose_in_password(&mut self, uid: i32, name: &str, reason: SwitchReason, out: &mut Vec<Switch>) {
        let before = self.focused_ims();
        if let Some(ic) = self.get_mut(uid) {
            ic.password_im = Some(name).filter(|n| *n != KEYBOARD_US).map(Into::into);
        }
        self.switched(Some(uid), reason, before, out);
    }

    /// `Instance::toggle`: first ↔ default. In a password: English ↔ the input method other fields are on, the group's
    /// first Chinese one where they are on English too.
    pub fn toggle(&mut self, uid: i32, reason: SwitchReason, out: &mut Vec<Switch>) -> bool {
        if let Some(list) = self.password_methods(uid) {
            let to = if self.input_method_of(uid) != KEYBOARD_US {
                Some(KEYBOARD_US.to_string())
            } else {
                let elsewhere = self.get(uid).map(|c| self.method_of_state(&c.state)).unwrap_or_default();
                Some(elsewhere).filter(|im| im != KEYBOARD_US).or_else(|| list.into_iter().find(|im| im != KEYBOARD_US))
            };
            let Some(to) = to else { return false };
            self.choose_in_password(uid, &to, reason, out);
            return true;
        }
        if !self.can_trigger() {
            return false;
        }
        let Some(state) = self.get(uid).map(|c| c.state.clone()) else { return false };
        let before = self.focused_ims();
        self.set_state(InputState { active: !state.active, ..state });
        self.switched(Some(uid), reason, before, out);
        true
    }

    /// `Instance::enumerate` (`EnumerateSkipFirst` false): next, wrapping; any but the first becomes the default.
    pub fn enumerate(&mut self, uid: i32, forward: bool, out: &mut Vec<Switch>) -> bool {
        let in_password = self.password_methods(uid);
        if !self.can_trigger() && in_password.as_ref().is_none_or(|l| l.len() < 2) {
            return false;
        }
        let password = in_password.is_some();
        let list = in_password.unwrap_or_else(|| self.group.input_methods.clone());
        let current = self.input_method_of(uid);
        let Some(idx) = list.iter().position(|im| *im == current) else { return false };
        let next = (idx + if forward { 1 } else { list.len() - 1 }) % list.len();
        if password {
            self.choose_in_password(uid, &list[next], SwitchReason::Enumerate, out);
            return true;
        }
        let before = self.focused_ims();
        if next != 0 {
            self.group = self.group.with_default(&list[next]);
            self.set_state(InputState { active: true, local_im: String::new() });
        } else {
            let state = self.get(uid).map(|c| c.state.clone()).unwrap_or_default();
            self.set_state(InputState { active: false, ..state });
        }
        self.switched(Some(uid), SwitchReason::Enumerate, before, out);
        true
    }

    /// `Instance::setCurrentInputMethod`: `local` keeps it to the context's state, else it becomes the default; the
    /// first means inactive. `uid` None: no context, only the default. In a password, for that field alone either way.
    pub fn set_current_input_method(&mut self, uid: Option<i32>, name: &str, local: bool, out: &mut Vec<Switch>) {
        if let Some((uid, list)) = uid.and_then(|u| Some((u, self.password_methods(u)?))) {
            if list.iter().any(|im| im == name) && self.input_method_of(uid) != name {
                self.choose_in_password(uid, name, SwitchReason::Other, out);
            }
            return;
        }
        if !self.can_trigger() {
            return;
        }
        let Some(idx) = self.group.input_methods.iter().position(|im| im == name) else { return };
        let Some(uid) = uid.filter(|&u| self.contains(u)) else {
            if !local && idx != 0 {
                let before = self.focused_ims();
                self.group = self.group.with_default(name);
                self.switched(None, SwitchReason::Other, before, out);
            }
            return;
        };
        if self.input_method_of(uid) == name {
            return;
        }
        let before = self.focused_ims();
        if idx != 0 {
            if !local {
                self.group = self.group.with_default(name);
            }
            self.set_state(InputState { active: true, local_im: if local { name.into() } else { String::new() } });
        } else {
            let state = self.get(uid).map(|c| c.state.clone()).unwrap_or_default();
            self.set_state(InputState { active: false, ..state });
        }
        self.switched(Some(uid), SwitchReason::Other, before, out);
    }

    /// `setGroup` semantics; every focused context is deactivated and activated again, as on fcitx's group change.
    pub fn set_input_methods(&mut self, list: &[String], available: &[String], out: &mut Vec<Switch>) {
        let before = self.focused_ims();
        self.group = self.group.with_input_methods(list, available);
        for (uid, old) in before {
            let new = self.input_method_of(uid);
            out.push(Switch { uid, reason: SwitchReason::GroupChange, old_im: old, new_im: new });
        }
    }

    pub fn focused(&self) -> Option<i32> {
        self.contexts.iter().find(|c| c.has_focus).map(|c| c.uid)
    }

    /// `InputContextManager::mostRecentInputContext`: the focused one, else the last focused still there.
    pub fn most_recent(&self) -> Option<i32> {
        self.focused().or_else(|| {
            let (uid, serial) = self.last_focused?;
            self.get(uid).filter(|c| c.serial == serial).map(|c| c.uid)
        })
    }

    /// All: one context's new state is every context's (`InputContextManager::propagateProperty`).
    fn set_state(&mut self, state: InputState) {
        for c in &mut self.contexts {
            c.state = state.clone();
        }
    }

    fn focused_ims(&self) -> Vec<(i32, String)> {
        self.contexts.iter().filter(|c| c.has_focus).map(|c| (c.uid, self.input_method(c))).collect()
    }

    /// `CheckInputMethodChanged` after a change: each focused context that changed is switched, `uid` with
    /// `reason`, others with Other.
    fn switched(&self, uid: Option<i32>, reason: SwitchReason, before: Vec<(i32, String)>, out: &mut Vec<Switch>) {
        for (context, old) in before {
            let new = self.input_method_of(context);
            if new != old {
                let reason = if uid.is_none() || uid == Some(context) { reason } else { SwitchReason::Other };
                out.push(Switch { uid: context, reason, old_im: old, new_im: new });
            }
        }
    }
}
