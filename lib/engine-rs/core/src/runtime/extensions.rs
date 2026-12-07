// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The look-ahead every pinyin decoder over one user model shares (`EngineAssets.decoderExtensions`): made by the
//! first decoder to look ahead, with the scores of that moment, and kept for the sessions made later, so a session
//! made after a pick looks ahead as the ones before it did.

use super::lexicon::Home;
use crate::lattice::Extensions;
use crate::session::SharedExtensions;
use std::cell::{OnceCell, RefCell};
use std::rc::Rc;

struct Held<'d> {
    extensions: Rc<RefCell<Extensions>>,
    // the model's home it was made for, and its counts then; mixed once another model asked
    user: Home<'d>,
    mixed: bool,
    counts: i32,
}

/// `decoderExtensions` and its drops.
pub struct DecoderExtensions<'d> {
    node_count: usize,
    held: RefCell<Option<Held<'d>>>,
}

impl<'d> DecoderExtensions<'d> {
    pub fn new(node_count: usize) -> Self {
        DecoderExtensions { node_count, held: RefCell::new(None) }
    }

    /// `decoderExtensions(user)`: [counts] the model's counts version as its decoder asks.
    fn of(&self, user: &Home<'d>, counts: i32) -> Rc<RefCell<Extensions>> {
        let mut held = self.held.borrow_mut();
        if let Some(h) = held.as_mut() {
            if !Rc::ptr_eq(&h.user, user) {
                h.mixed = true;
            }
            return h.extensions.clone();
        }
        let extensions = Rc::new(RefCell::new(Extensions::new(self.node_count)));
        *held = Some(Held { extensions: extensions.clone(), user: user.clone(), mixed: false, counts });
        extensions
    }

    /// A session's: asked once, at its decoder's first look-ahead, as Kotlin's lazy array.
    pub fn for_session(self: &Rc<Self>, user: Home<'d>) -> SharedExtensions<'d> {
        let this = self.clone();
        let got: OnceCell<Rc<RefCell<Extensions>>> = OnceCell::new();
        Box::new(move |counts| got.get_or_init(|| this.of(&user, counts)).clone())
    }

    /// `dropDecoderExtensions`: the user's words may since have been cleared, imported or forgotten.
    pub fn drop_all(&self) {
        *self.held.borrow_mut() = None;
    }

    /// `dropDecoderExtensionsIfLearned`: kept while the one model asking has not learned since.
    pub fn drop_if_learned(&self) {
        let learned = match self.held.borrow().as_ref() {
            None => return,
            Some(h) if h.mixed => true,
            // a model let go keeps the counts it had (Kotlin's still holds it); the record's changes reach it first
            Some(h) => h.user.borrow_mut().as_mut().is_some_and(|s| {
                s.sync();
                s.model.counts_version != h.counts
            }),
        };
        if learned {
            self.drop_all();
        }
    }
}
