/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.picker

/** What a key typed in the emoji search came to. */
object EmojiSearchQuery {
    enum class Outcome {
        /** Search again. */
        CHANGED,

        SWALLOWED,

        /** As with the keyboard. */
        PASSED,
    }
}
