/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice

/** The user's words voice may put in for what it heard alike, as the engine gives them: which and where are its to pick. */
class VoiceHomophones(
    val words: List<Word>,
    /** Every word of the user's: never replaced, nor what is inside one. */
    val own: Set<String>,
    /** How many of [words], first, the user added. */
    val added: Int = 0,
) {
    /** [readings] one list a character; [bonus]: what the word model's log10 odds against it are outweighed by; [ALWAYS] goes in unasked. */
    class Word(val text: String, val readings: List<IntArray>, val bonus: Float)

    val isEmpty: Boolean get() = words.isEmpty()

    /** Only the [ALWAYS] words, for a recognizer that is given the others to listen for. */
    fun alwaysOnly(): VoiceHomophones {
        val kept = words.filter { it.bonus == ALWAYS }
        return if (kept.size == words.size) this else VoiceHomophones(kept, own, words.take(added).count { it.bonus == ALWAYS })
    }

    companion object {
        val NONE = VoiceHomophones(emptyList(), emptySet())

        /** 「总是换」: the model is not asked. */
        const val ALWAYS = Float.POSITIVE_INFINITY
    }
}
