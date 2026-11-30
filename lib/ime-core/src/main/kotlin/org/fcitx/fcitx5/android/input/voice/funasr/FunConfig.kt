/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice.funasr

import org.fcitx.fcitx5.android.input.voice.VoiceQuiet

/**
 * [FunTalk]'s numbers, each measured on the evaluation set or decided by the owner.
 *
 * A **segment** runs from speech to a [pauseMs] pause (silero at [threshold], [minSpeechMs] at least, [leadMs] before it
 * and [padMs] into the pause kept); a **part** is a segment cut at [partMs], at the quietest window of the [softCutMs] before;
 * a **block** is the segments whose speech is [blockPauseMs] apart at most, [blockMs] at most, recognized whole when it
 * ends.
 */
data class FunConfig(
    val sampleRate: Int = 16_000,
    /** On silero v6.3, as the base voice's VAD: v4 at 0.5 cut speech in loud noise. */
    val threshold: Float = VoiceQuiet.THRESHOLD,
    /**
     * Once speech began (a segment open, or while it waits for [minSpeechMs]), odds down to this still count as speech:
     * sherpa's detector holds an open segment so, and the wait too kept soft speech in a room that wavered under [threshold].
     */
    val holdThreshold: Float = threshold - 0.15f,
    val pauseMs: Long = 600,
    val minSpeechMs: Long = 250,
    val padMs: Long = 300,
    /** A soft first syllable is under the threshold: begun 0.3 s early, a block late in it read 「我们」 as 「你们」. */
    val leadMs: Long = 500,
    val partMs: Long = 8_000,
    val softCutMs: Long = 3_000,
    val blockPauseMs: Long = 1_200,
    val blockMs: Long = 20_000,
    /** The shortest time between ticks; longer when ticks and part ends would take more than [duty] of the time. */
    val tickMs: Long = 2_000,
    val duty: Double = 0.45,
    /**
     * Of the tick's interval, what a tick may take where the phone can be told (ADPF), less part ends' share
     * ([FunInterval.tickTargetMs]): under [duty], so slower clocks never take more than it, the rest left to whole blocks.
     */
    val tickTargetShare: Double = 0.4,
    /** After the release, what may be spent on whole blocks before the parts' text is taken instead. */
    val releaseBudgetMs: Long = 2_000,
    /** Audio not yet recognized: told once past [behindMs]; past [stopMs] the microphone stops. */
    val behindMs: Long = 30_000,
    val stopMs: Long = 60_000,
    /** Since the last final text, not since the release: a long talk is not given up while it keeps coming. */
    val giveUpMs: Long = 15_000,
    /** Slower than calibrated by this much is heat, whatever the thermal status says. */
    val slowed: Double = 1.5,
    /**
     * A block after a pause shorter than this is recognized with the end of the one before that is not typed yet (its
     * last clause), so a pause inside a sentence gets no 。 of its own (fun-test1-issues.md §2.3: 99% of the seams).
     */
    val seamPauseMs: Long = 3_000,
    /** Not past this from the audio's start to the block's end: 40 s was the longest measured. */
    val seamMaxMs: Long = 40_000,
    /**
     * Before the release, the end of a part alone in its block (no seam ahead) is recognized as the whole block would be
     * and is its whole if the block ends so: one call where there were two, 1.2 s apart.
     */
    val wholeAtPartEnd: Boolean = true,
)
