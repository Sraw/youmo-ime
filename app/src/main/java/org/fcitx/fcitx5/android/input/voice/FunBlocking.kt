/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice

import kotlinx.coroutines.runBlocking
import org.fcitx.fcitx5.android.input.voice.funasr.Fix
import org.fcitx.fcitx5.android.input.voice.funasr.FunBlocked

/**
 * A Fun-ASR block's text as typing would write it: held-back characters first ([VoiceBlocking.unheld]), then the
 * user's blocked words ([VoiceBlocking.fix]), each written another way [VoiceChoice.Language.alike] gives or the block
 * recognized again.
 */
class FunBlocking(
    private val blocked: List<String>,
    private val held: Set<String>,
    private val language: VoiceChoice.Language,
) : FunBlocked {
    // every shown text is fixed again as it grows: the same word asked once a talk. On the recognizer thread only
    private val asked = HashMap<String, List<String>>()

    // an answer timed out is empty too: kept only once said twice, so one slow answer does not hold for the talk
    private val emptyOnce = HashSet<String>()

    private suspend fun alike(text: String): List<String> = asked[text] ?: language.alike(text).also {
        if (it.isNotEmpty() || !emptyOnce.add(text)) asked[text] = it
    }

    // the same text is fixed again (a tick's, then its part's end): its held characters' scores not asked again
    private val unheldOf = object : LinkedHashMap<String, String>(16, 0.75f, true) {
        override fun removeEldestEntry(eldest: MutableMap.MutableEntry<String, String>?) = size > UNHELD_KEPT
    }

    private suspend fun unheld(text: String): String =
        unheldOf[text] ?: VoiceBlocking.unheld(text, held, language, ::alike).also { unheldOf[text] = it }

    // asked on the recognizer's own thread, which has nothing else to do until the block is written; each language
    // answer has its own timeout
    override fun fix(text: String): Fix = runBlocking {
        VoiceBlocking.fix(unheld(text), blocked, language, ::alike)
    }

    private companion object {
        const val UNHELD_KEPT = 64
    }
}
