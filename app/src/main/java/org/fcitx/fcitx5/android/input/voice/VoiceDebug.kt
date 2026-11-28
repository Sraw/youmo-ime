/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice

import org.fcitx.fcitx5.android.input.voice.funasr.FunMarks

/** The debug build's switches for the enhanced voice, set from the shell (VoiceClipProvider); read only under BuildConfig.DEBUG. */
object VoiceDebug {
    /** As if the phone were hot: each talk part by part from its start. */
    @Volatile
    var hot = false

    /** Every recognizer call this many times slower (SlowedRecognizer), for a slower phone; 1 is off. */
    @Volatile
    var slow = 1.0

    /** The enhanced voice's calls told to ADPF where the phone has it (FunHints); off to compare without. */
    @Volatile
    var adpf = true

    /** Fun-ASR's own marks kept (the release's), or dropped for the polish's, to compare them on a phone. */
    @Volatile
    var marks = FunMarks.KEEP
}
