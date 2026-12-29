/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice

import org.fcitx.fcitx5.android.engine.rs.RustEditing
import org.fcitx.fcitx5.android.engine.rs.RustVoiceRun

/** What a talk had composing ([shown]) as its last text was on its way in, and [how] the app took it from under that text. */
internal class VoiceTaken(val shown: String, val sensitive: Boolean, var how: RustEditing.Taken = RustEditing.Taken.AWAY) {
    /** [text] without what was sent or stayed in the field, to type [inField] or else to offer; null: nothing is left of it. */
    fun rest(text: String, inField: Boolean): String? {
        if (how == RustEditing.Taken.AWAY) return text
        val left = inField && how == RustEditing.Taken.LEFT
        return RustVoiceRun.restAfter(text, shown, left).takeIf { left || it.isNotEmpty() }
    }
}
