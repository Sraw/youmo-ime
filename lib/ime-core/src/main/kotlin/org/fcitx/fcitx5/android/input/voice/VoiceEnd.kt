/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice

/** The end by field: a chat drops 「。」 (keeps ? and !), a one-line field takes no end mark, elsewhere as said; traits unset make every field one line. */
object VoiceEnd {
    /** 语音输入 → 句末句号; a one-line field ends as [AUTO] has it whichever. */
    enum class Mode {
        /** By the field, and a short reply or a number alone ends with no 「。」. */
        AUTO,

        /** As said, in a chat too. */
        KEEP,

        /** No closing mark at the end of any field, "etc." too. */
        DROP,
    }

    // a full stop and a comma left at a stretch's end, not a colon, a question's or an exclamation's
    private const val CLOSING = VoiceMarks.CLOSING
}
