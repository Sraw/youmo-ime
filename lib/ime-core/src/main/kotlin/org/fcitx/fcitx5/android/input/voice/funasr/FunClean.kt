/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice.funasr

import org.fcitx.fcitx5.android.input.voice.VoiceBlocking
import org.fcitx.fcitx5.android.input.voice.VoiceLive
import org.fcitx.fcitx5.android.input.voice.VoiceMarks
import org.fcitx.fcitx5.android.input.voice.unseamed

/** What of a talk's text is typed: blocked phrases written another way or taken out, also across a seam's mark. */
internal class FunClean(private val blocked: FunBlocked) {
    // a downgrade: the polish marks the pause as it reads it, Fun-ASR took the block's end for a sentence's. Not between
    // two English words or numbers, which the 。 alone keeps apart (100。200); a blocked phrase the two make is cleaned
    fun joinedAtSeam(tail: String, own: String): String {
        val cut = tail.removeSuffix("。")
        val apart = cut.lastOrNull()?.let(::asciiWord) == true && own.firstOrNull()?.let(::asciiWord) == true
        val text = VoiceLive.join(if (cut == tail || apart) tail else cut + VoiceMarks.SEAM, own)
        return acrossSeam(text)
    }

    private fun asciiWord(c: Char) = c < ASCII && c.isLetterOrDigit()

    // [clean], with what a blocked phrase may span a seam's mark in read without it
    fun acrossSeam(text: String): String {
        // each side first: a phrase on one side alone (a tick's, not cleaned yet) keeps the mark
        val each = clean(text)
        if (VoiceMarks.SEAM !in each) return each
        val plain = each.unseamed()
        val cleaned = clean(plain)
        // a phrase across the pause makes the two one stretch: no seam left, so no 。 put back between them
        return if (cleaned != plain) cleaned else each
    }

    // what is never typed: a blocked phrase written another way, else taken out
    fun clean(text: String): String {
        var t = text
        repeat(CLEAN_TRIES) {
            when (val fix = blocked.fix(t)) {
                is Fix.Clean -> return fix.text
                is Fix.Redecode -> t = VoiceBlocking.deleted(fix.text, fix.phrases)
            }
        }
        // what is left with the phrases found taken out, rather than the block lost
        return t
    }

    private companion object {
        const val CLEAN_TRIES = 3
        const val ASCII = '\u0080'
    }
}
