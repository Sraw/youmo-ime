/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.popup

object CardNav {
    /** A held candidate's menu head: a title, a compact line, a char or word card, a word's char card or a plain line. */
    enum class Head { TITLE, LOOKED, COMPACT, LINE, CHAR, WORD, WORD_CHAR }

    /** TalkBack's focus after a change: the new content's first node. */
    enum class Focus { NONE, CARD, WORD, BACK }
}
