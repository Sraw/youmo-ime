/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice

import org.fcitx.fcitx5.android.input.UnicodePunctuation

/**
 * The recognizer's n-best reranked with the pinyin model: of 恨佛系 and 很佛系, heard alike, it may prefer the one
 * nobody writes. Score: the recognizer's mean log-probability per token plus [WEIGHT] times the model's log10
 * probability per character. Only hypotheses differing in Chinese characters compete: a text model would rather
 * drop an English word it lacks.
 */
object VoiceRerank {
    /** No punctuation, no spaces, no [VoiceMarks.SEAM]; hypotheses alike in it are one. */
    fun bare(text: String): String = text.filterNot { it.isWhitespace() || it in UnicodePunctuation || it == VoiceMarks.SEAM }

    // a Chinese character as VoiceText and VoiceHotwords have it, 〇 and Extension A too
    private val HAN = Regex("\\p{IsHan}")

    private const val WEIGHT = 0.7f
}
