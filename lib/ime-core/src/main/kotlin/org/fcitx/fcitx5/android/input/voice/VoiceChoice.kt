/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice

/** What a talk asks of the pinyin engine to choose among what was heard alike. */
object VoiceChoice {
    /** Asked of the pinyin engine on its thread (VoiceEngine.language). */
    interface Language {
        /** Engines.wordBoundaries; none for some if it cannot say. */
        suspend fun boundaries(texts: List<String>): Map<String, IntArray>

        /** Engines.logProbs; null if it cannot say. */
        suspend fun logProbs(texts: List<String>): FloatArray?

        /** Engines.voicePick; null if it cannot say. */
        suspend fun pick(homophones: VoiceHomophones, text: String, before: String, blocked: List<String>): String? = null

        /** Engines.voiceStretches: a talk's stretches as kept, for 记住 to judge a word where voice did. */
        suspend fun stretches(texts: List<String>) {}

        /** Engines.voiceAlike: other writings that sound as [text] does; none if it cannot say. */
        suspend fun alike(text: String): List<String> = emptyList()
    }
}
