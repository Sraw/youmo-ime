// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::{Offer, Offers};

/// `OfferRules.offers`: nothing without [learning] but a phrase's delete; each question asked only when it decides.
pub fn offers(
    learning: bool,
    forgets: impl FnOnce() -> bool,
    pins: impl FnOnce() -> bool,
    pinned: impl FnOnce() -> bool,
    blocks: impl FnOnce() -> bool,
    phrase: bool,
) -> Offers {
    offers_demoting(learning, forgets, pins, pinned, blocks, phrase, false, || false)
}

/// `offers` with 往后排, which goes with pinning, on the first page alone ([first_page]).
#[allow(clippy::too_many_arguments)]
pub fn offers_demoting(
    learning: bool,
    forgets: impl FnOnce() -> bool,
    pins: impl FnOnce() -> bool,
    pinned: impl FnOnce() -> bool,
    blocks: impl FnOnce() -> bool,
    phrase: bool,
    first_page: bool,
    demoted: impl FnOnce() -> bool,
) -> Offers {
    if !learning {
        return if phrase { Offers::of(Offer::DeletePhrase) } else { Offers::NONE };
    }
    let mut out = Offers::NONE;
    if forgets() {
        out.add(Offer::Forget);
    }
    if pins() {
        // a pinned word is never demoted: 取消固定 alone, not two acts to mix up
        if pinned() {
            out.add(Offer::Unpin);
        } else {
            out.add(Offer::Pin);
            if demoted() {
                out.add(Offer::Undemote);
            } else if first_page {
                out.add(Offer::Demote);
            }
        }
    }
    if phrase {
        out.add(Offer::DeletePhrase);
    } else if blocks() {
        out.add(Offer::Block);
    }
    out
}
