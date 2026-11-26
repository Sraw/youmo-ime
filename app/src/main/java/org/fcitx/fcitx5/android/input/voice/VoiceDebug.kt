/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice

/** The debug build's switches for the enhanced voice, set from the shell (VoiceClipProvider); read only under BuildConfig.DEBUG. */
object VoiceDebug {
    /** As if the phone were hot: each talk part by part from its start. */
    @Volatile
    var hot = false

    /** Every recognizer call this many times slower (SlowedRecognizer), for a slower phone; 1 is off. */
    @Volatile
    var slow = 1.0
}
