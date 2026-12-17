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

    // whether the record is kept, then each question's answer, None for one that must not be asked
    struct Asked {
        learning: bool,
        forgets: Option<bool>,
        pins: Option<bool>,
        pinned: Option<bool>,
        blocks: Option<bool>,
        phrase: bool,
        first_page: bool,
        demoted: Option<bool>,
    }

    #[test]
    fn each_offer_is_as_its_question_is_answered_each_asked_only_when_it_decides() {
        use Offer::*;
        let (yes, no) = (Some(true), Some(false));
        let nothing_kept = Asked {
            learning: false,
            forgets: None,
            pins: None,
            pinned: None,
            blocks: None,
            phrase: false,
            first_page: false,
            demoted: None,
        };
        let no_offer = || Asked { learning: true, forgets: no, pins: no, blocks: no, ..nothing_kept };
        let pins = || Asked { pins: yes, pinned: no, demoted: no, ..no_offer() };
        let rows: [(&str, Asked, &[Offer]); 12] = [
            ("nothing kept: nothing asked", Asked { ..nothing_kept }, &[]),
            ("nothing kept: a phrase still deleted", Asked { phrase: true, ..nothing_kept }, &[DeletePhrase]),
            ("nothing to offer", no_offer(), &[]),
            ("every answer yes, not pinned", Asked { forgets: yes, blocks: yes, ..pins() }, &[Forget, Pin, Block]),
            ("pinned already: unpin", Asked { pins: yes, pinned: yes, ..no_offer() }, &[Unpin]),
            ("pinned asked only of what may be pinned", Asked { forgets: yes, ..no_offer() }, &[Forget]),
            ("a phrase is deleted, not blocked", Asked { blocks: None, phrase: true, ..no_offer() }, &[DeletePhrase]),
            ("first page: demoted too", Asked { first_page: true, ..pins() }, &[Pin, Demote]),
            ("past it: not demoted", pins(), &[Pin]),
            ("demoted already: undemoted, on any page", Asked { demoted: yes, ..pins() }, &[Pin, Undemote]),
            ("pinned: never demoted", Asked { pins: yes, pinned: yes, first_page: true, ..no_offer() }, &[Unpin]),
            ("demoted only what may be pinned", Asked { first_page: true, ..no_offer() }, &[]),
        ];
        for (why, a, want) in rows {
            let answer =
                |question: &str, of: Option<bool>| of.unwrap_or_else(|| panic!("{why}: asked whether {question}"));
            let got = offers_demoting(
                a.learning,
                || answer("forgets", a.forgets),
                || answer("pins", a.pins),
                || answer("pinned", a.pinned),
                || answer("blocks", a.blocks),
                a.phrase,
                a.first_page,
                || answer("demoted", a.demoted),
            );
            assert_eq!(got.iter().collect::<Vec<_>>(), want, "{why}");
        }
    }
}
