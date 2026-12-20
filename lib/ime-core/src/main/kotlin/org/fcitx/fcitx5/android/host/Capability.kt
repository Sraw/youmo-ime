/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.host

/** fcitx's `CapabilityFlag` bits the host reads. */
object Capability {
    /** Client preedit. */
    const val PREEDIT = 1L shl 1
    const val FORMATTED_PREEDIT = 1L shl 4
    const val CLIENT_UNFOCUS_COMMIT = 1L shl 5
    const val PASSWORD = 1L shl 3
    const val EMAIL = 1L shl 7
    const val URL = 1L shl 12
    const val NUMBER = 1L shl 14
    const val NO_SPELL_CHECK = 1L shl 17
    const val SENSITIVE = 1L shl 36
    const val DISABLE = 1L shl 40
    const val COMMIT_STRING_WITH_CURSOR = 1L shl 41

    /** A terminal (a field of no input class): its punctuation half width till toggled there. */
    const val TERMINAL = 1L shl 42

    /** The password field goes on (restarted, the screen turned): the input method chosen in it stays. */
    const val SAME_FIELD = 1L shl 43
    const val PASSWORD_OR_SENSITIVE = PASSWORD or SENSITIVE

    /** Where English never suggests words, its 单词提示 on or off. */
    const val NO_WORD_HINTS = PASSWORD or NO_SPELL_CHECK or URL or EMAIL or TERMINAL
}
