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
    if !learning {
        return if phrase { Offers::of(Offer::DeletePhrase) } else { Offers::NONE };
    }
    let mut out = Offers::NONE;
    if forgets() {
        out.add(Offer::Forget);
    }
    if pins() {
        out.add(if pinned() { Offer::Unpin } else { Offer::Pin });
    }
    if phrase {
        out.add(Offer::DeletePhrase);
    } else if blocks() {
        out.add(Offer::Block);
    }
    out
}
