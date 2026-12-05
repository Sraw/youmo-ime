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

#[cfg(test)]
mod tests {
    use super::*;

    fn offered(pinned: bool, first_page: bool, demoted: bool) -> Offers {
        offers_demoting(true, || false, || true, || pinned, || false, false, first_page, || demoted)
    }

    // `OfferRulesTest`: 往后排 on the first page alone, 取消往后排 wherever it is, neither for a pinned word
    #[test]
    fn demoting_goes_with_pinning_on_the_first_page() {
        let o = offered(false, true, false);
        assert!(o.has(Offer::Pin) && o.has(Offer::Demote) && !o.has(Offer::Undemote));
        let o = offered(false, false, false);
        assert!(o.has(Offer::Pin) && !o.has(Offer::Demote) && !o.has(Offer::Undemote));
        for first_page in [true, false] {
            let o = offered(false, first_page, true);
            assert!(o.has(Offer::Undemote) && !o.has(Offer::Demote));
            let o = offers_demoting(true, || false, || true, || true, || false, false, first_page, || panic!("asked"));
            assert!(o.has(Offer::Unpin) && !o.has(Offer::Demote) && !o.has(Offer::Undemote));
        }
        // not learning: nothing to demote
        let o = offers_demoting(false, || false, || true, || false, || false, false, true, || false);
        assert_eq!(o, Offers::NONE);
    }
}
