/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice

import org.fcitx.fcitx5.android.engine.rs.RustEditing

/** What a talk had composing ([shown]) as its last text was on its way in, and [how] the app took it from under that text. */
internal class VoiceTaken(val shown: String, val sensitive: Boolean, var how: RustEditing.Taken = RustEditing.Taken.AWAY) {
    /**
     * [text] without what was sent or stayed in the field, to type [inField] or else to offer; null: nothing is left of
     * it, or (in the field) it no longer starts as it showed, and typed it might stand there twice.
     */
    fun rest(text: String, inField: Boolean): String? {
        if (how == RustEditing.Taken.AWAY) return text
        // typed, it may end another way than it showed: 「你好。」 is 「你好」 in a chat
        val said = shown.trimEnd(::ends)
        if (!text.startsWith(said)) return text.takeUnless { inField }
        val left = inField && how == RustEditing.Taken.LEFT
        val rest = if (text.startsWith(shown)) text.substring(shown.length) else behindMarks(text.substring(said.length), spaced = left && !shown.last().isWhitespace())
        // its end mark alone goes only behind the text it ends
        val worth = left || rest.codePoints().anyMatch(Character::isLetterOrDigit)
        return rest.takeIf { worth }
    }

    // [spaced]: with the space that parted it from the marks, as English is written
    private fun behindMarks(text: String, spaced: Boolean): String {
        val rest = text.trimStart(::ends)
        val space = text.dropLast(rest.length).takeLast(1).takeIf { spaced && rest.isNotEmpty() && it.isBlank() }
        return space.orEmpty() + rest
    }

    private fun ends(c: Char) = c in ENDS || c.isWhitespace()

    private companion object {
        // youmo-voice's marks::ENDING
        const val ENDS = "。.，,、；;：:？?！!…"
    }
}
