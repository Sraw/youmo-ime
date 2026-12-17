/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.host

import org.fcitx.fcitx5.android.engine.session.Offer

/** The texts fcitx took from gettext, passed in from the app's string resources. */
interface HostStrings {
    /** fcitx's `_("Default")`, the first group's name on a new install. */
    val defaultGroup: String

    /** chinese-addons' `(Half)`, beside a punctuation key's own mark. */
    val half: String

    fun offer(offer: Offer): String

    /** "summary: body", in the app's language. */
    fun tip(tip: Tip): String = when (tip) {
        Tip.PunctuationEnabled -> "Punctuation: Full width punctuation is enabled."
        Tip.PunctuationDisabled -> "Punctuation: Full width punctuation is disabled."
        Tip.TraditionalEnabled -> "Switch to Traditional Chinese: Traditional Chinese is enabled."
        Tip.SimplifiedEnabled -> "Switch to Simplified Chinese: Simplified Chinese is enabled."
    }

    /** quickphrase's `_("Quick Phrase: ")`. */
    val quickPhrase: String get() = "Quick Phrase: "

    /** Quick input's last candidate with nothing typed: a new entry of the user's. */
    val quickPhraseAdd: String get() = "+ Add"

    /** With nothing typed and none of the user's entries yet. */
    val quickPhraseHint: String get() = "type a key, or tap + Add for your own"

    val unicode: UnicodeStrings get() = UnicodeStrings()

    companion object {
        /** fcitx's own English, for tests and replays. */
        val ENGLISH = object : HostStrings {
            override val defaultGroup = "Default"
            override val half = "(Half)"
            override fun offer(offer: Offer) = when (offer) {
                Offer.FORGET -> "Forget word"
                Offer.PIN -> "Pin to top as custom phrase"
                Offer.UNPIN, Offer.DELETE_PHRASE -> "Delete from custom phrase"
                Offer.DELETE_COMMON_WORD -> "Delete from common words"
                Offer.BLOCK -> "Never show this word"
                Offer.DEMOTE -> "Move past the first page"
                Offer.UNDEMOTE -> "Stop moving past the first page"
            }
        }
    }
}
