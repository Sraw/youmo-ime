/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.session

/**
 * What a long press on a candidate offers ([Session.offers]), one rule for every session. Nothing without
 * [learning], as forgetting, pinning and blocking each record the word. A custom phrase offers
 * [Offer.DELETE_PHRASE] in place of a block, learning or not. 往后排 goes with pinning, on the first page alone ([firstPage]).
 * Each question is asked only when it decides something.
 */
internal object OfferRules {
    fun offers(
        learning: Boolean,
        forgets: () -> Boolean,
        pins: () -> Boolean = { false },
        pinned: () -> Boolean = { false },
        blocks: () -> Boolean = { false },
        phrase: Boolean = false,
        firstPage: Boolean = false,
        demoted: () -> Boolean = { false },
    ): Set<Offer> {
        if (!learning) return if (phrase) setOf(Offer.DELETE_PHRASE) else emptySet()
        return buildSet {
            if (forgets()) add(Offer.FORGET)
            if (pins()) {
                // a pinned word is never demoted: 取消固定 alone, not two acts to mix up
                if (pinned()) {
                    add(Offer.UNPIN)
                } else {
                    add(Offer.PIN)
                    if (demoted()) add(Offer.UNDEMOTE) else if (firstPage) add(Offer.DEMOTE)
                }
            }
            if (phrase) add(Offer.DELETE_PHRASE) else if (blocks()) add(Offer.BLOCK)
        }
    }
}
