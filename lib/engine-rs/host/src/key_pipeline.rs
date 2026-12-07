// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! `KeyPipeline`: fcitx's key phases and the event's batching of panels.
//!
//! The Kotlin pipeline holds lists of hooks; here one [`KeyStages`] implementation is one wiring (the host core's, or a
//! test's), each phase a method that runs that phase's handlers in fcitx's registration order and stops at the first
//! that filters (`specs/host.md`). The provided methods are the pipeline's entry points.

use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use youmo_engine::text::Text;

use crate::key::{ForwardKeyEvent, InvokeActionEvent, Key, KeyEvent};

/// The pipeline's own state: the panels marked in the current event and how deep it is.
#[derive(Debug)]
pub struct KeyPipeline<C> {
    dirty: Vec<C>,
    depth: u32,
}

impl<C> Default for KeyPipeline<C> {
    fn default() -> Self {
        Self { dirty: Vec::new(), depth: 0 }
    }
}

/// One wiring of the phases. `Ic` names a context; the methods without a default are `HostOutput`'s and the engine's.
impl<C: PartialEq> KeyPipeline<C> {
    /// The panel marked to go at the event's end, not flushed here: for a host called back inside an event.
    pub fn mark(&mut self, ic: C) {
        if !self.dirty.contains(&ic) {
            self.dirty.push(ic);
        }
    }
}

pub trait KeyStages: Sized {
    type Ic: Copy + Eq;

    fn pipeline(&mut self) -> &mut KeyPipeline<Self::Ic>;

    /// ReservedFirst: every key, releases too.
    fn pre_key(&mut self, _ic: Self::Ic, _e: &mut KeyEvent) {}
    /// PreInputMethod: the temp mode.
    fn temp_key_event(&mut self, _ic: Self::Ic, _e: &mut KeyEvent) {}
    /// InputMethod: `KeyEngine.keyEvent`.
    fn engine_key_event(&mut self, ic: Self::Ic, e: &mut KeyEvent);
    /// PostInputMethod, first: the temp modes' triggers.
    fn temp_trigger(&mut self, _ic: Self::Ic, _e: &mut KeyEvent) {}
    /// PostInputMethod, then: the post hooks (they see releases and ignore them themselves).
    fn post_key(&mut self, _ic: Self::Ic, _e: &mut KeyEvent) {}
    /// ReservedLast: `KeyEngine.filterKey`.
    fn engine_filter_key(&mut self, _ic: Self::Ic, _e: &mut KeyEvent) {}
    /// `Instance::KeyEventResult`: unfiltered keys only.
    fn key_result(&mut self, _ic: Self::Ic, _e: &KeyEvent) {}
    /// `InputContextForwardKey`.
    fn forwarded(&mut self, _ic: Self::Ic, _e: &ForwardKeyEvent) {}
    fn temp_invoke_action(&mut self, _ic: Self::Ic, _e: &mut InvokeActionEvent) {}
    fn engine_invoke_action(&mut self, _ic: Self::Ic, _e: &mut InvokeActionEvent) {}
    /// Every active temp mode resets.
    fn temp_reset(&mut self, _ic: Self::Ic) {}
    fn on_reset(&mut self, _ic: Self::Ic) {}
    fn on_focus_in(&mut self, _ic: Self::Ic) {}
    fn on_focus_out(&mut self, _ic: Self::Ic) {}
    /// The commit filters, in order.
    fn filter_commit(&mut self, _ic: Self::Ic, text: Text) -> Text {
        text
    }

    fn out_commit(&mut self, ic: Self::Ic, text: Text, cursor: i32);
    fn out_delete_surrounding(&mut self, _ic: Self::Ic, _before: i32, _after: i32) {}
    /// As the key came in (not normalized); `timestamp` -1 for a forwarded key.
    fn out_hand_back(&mut self, ic: Self::Ic, key: Key, release: bool, timestamp: i32);
    /// `InputContextFlushUI`.
    fn out_panel(&mut self, ic: Self::Ic);
    fn out_flushed(&mut self) {}

    /// An unaccepted key goes back to the application.
    fn dispatch(&mut self, ic: Self::Ic, e: &mut KeyEvent) {
        self.event(|s| {
            run(s, ic, e);
            if !e.accepted() {
                s.out_hand_back(ic, e.orig_key(), e.release, e.timestamp);
            }
        })
    }

    fn forward_key(&mut self, ic: Self::Ic, key: Key, release: bool) {
        self.forwarded(ic, &ForwardKeyEvent { key, release });
        self.out_hand_back(ic, key, release, -1);
    }

    fn invoke_action(&mut self, ic: Self::Ic, e: &mut InvokeActionEvent) {
        self.event(|s| {
            s.temp_invoke_action(ic, e);
            if !e.filtered() {
                s.engine_invoke_action(ic, e);
            }
        })
    }

    /// Through the commit filters, at once.
    fn commit(&mut self, ic: Self::Ic, text: Text, cursor: i32) {
        let text = self.filter_commit(ic, text);
        self.out_commit(ic, text, cursor);
    }

    fn commit_as_is(&mut self, ic: Self::Ic, text: Text) {
        self.out_commit(ic, text, -1);
    }

    fn delete_surrounding(&mut self, ic: Self::Ic, before: i32, after: i32) {
        self.out_delete_surrounding(ic, before, after);
    }

    /// At the event's end, so a commit shows before a cleared preedit; at once outside an event.
    fn update_panel(&mut self, ic: Self::Ic) {
        let p = self.pipeline();
        if !p.dirty.contains(&ic) {
            p.dirty.push(ic);
        }
        if p.depth == 0 {
            flush(self);
        }
    }

    fn reset(&mut self, ic: Self::Ic) {
        self.event(|s| {
            s.temp_reset(ic);
            s.on_reset(ic);
        })
    }

    fn focus_in(&mut self, ic: Self::Ic) {
        self.event(|s| s.on_focus_in(ic))
    }

    fn focus_out(&mut self, ic: Self::Ic) {
        self.event(|s| {
            s.temp_reset(ic);
            s.on_focus_out(ic);
        })
    }

    fn switched_input_method(&mut self, ic: Self::Ic) {
        self.event(|s| s.temp_reset(ic))
    }

    /// The panels `block` marks go out once, when the outermost event ends.
    fn event<T>(&mut self, block: impl FnOnce(&mut Self) -> T) -> T {
        self.pipeline().depth += 1;
        // Kotlin's finally: a panic left the depth up, and no panel would go out again
        let r = catch_unwind(AssertUnwindSafe(|| block(self)));
        let p = self.pipeline();
        p.depth -= 1;
        if p.depth == 0 {
            flush(self);
        }
        r.unwrap_or_else(|e| resume_unwind(e))
    }
}

fn run<S: KeyStages>(s: &mut S, ic: S::Ic, e: &mut KeyEvent) {
    let phases: [fn(&mut S, S::Ic, &mut KeyEvent); 5] =
        [S::pre_key, S::temp_key_event, S::engine_key_event, S::temp_trigger, S::post_key];
    for phase in phases {
        phase(s, ic, e);
        if e.filtered() {
            return;
        }
    }
    s.engine_filter_key(ic, e);
    s.key_result(ic, e);
}

fn flush<S: KeyStages>(s: &mut S) {
    while !s.pipeline().dirty.is_empty() {
        let ic = s.pipeline().dirty.remove(0);
        s.out_panel(ic);
    }
    s.out_flushed();
}
