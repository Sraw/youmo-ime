/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice

import java.util.Locale

/**
 * The always-on `voice talk:` log line, numbers only, never what was said. uat/scripts/12-voice.py's fun_talk reads
 * it as name=value pairs, a later name over an earlier one: VoiceTalkLineTest holds the two together.
 */
object VoiceTalkLine {

    /** [engine]: [base] or [enhanced]; [capture]: the capture's numbers ([VoiceTalkLine.capture]); [quiet]: [VoiceQuiet.summary]. */
    fun of(end: String, engine: String, capture: String, quiet: String, typed: Boolean) =
        "voice talk: end=$end engine=$engine $capture $quiet typed=${if (typed) 1 else 0}"

    fun base(kept: Int, dropped: Int) = "base kept=$kept dropped=$dropped"

    /** [cpu]: FunAsr's cpu info, null before the model opens. */
    fun enhanced(oddsSpeech: Int, blocks: Int, wholes: Int, partEnds: Int, cpu: String?) =
        "fun oddsSpeech=$oddsSpeech blocks=$blocks wholes=$wholes partEnds=$partEnds cpu=[$cpu]"

    // Locale.ROOT: a decimal comma would not parse
    fun capture(envPeak: Double?, peakGainDb: Double, vadWindows: Int): String = String.format(
        Locale.ROOT, "envPeak=%s peakGainDb=%.1f vadWindows=%d",
        envPeak?.let { String.format(Locale.ROOT, "%.1f", it) }, peakGainDb, vadWindows,
    )
}
