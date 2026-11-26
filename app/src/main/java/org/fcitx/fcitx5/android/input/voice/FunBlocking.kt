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
 * user's blocked words ([VoiceBlocking.fix]), each written another way [alike] gives or the block recognized again.
 */
class FunBlocking(
    private val blocked: List<String>,
    private val held: Set<String>,
    private val language: VoiceChoice.Language,
    private val alike: (String) -> List<String>,
) : FunBlocked {
    // asked on the recognizer's own thread, which has nothing else to do until the block is written; each language
    // answer has its own timeout
    override fun fix(text: String): Fix = runBlocking {
        VoiceBlocking.fix(VoiceBlocking.unheld(text, held, language, alike), blocked, language, alike)
    }
}
