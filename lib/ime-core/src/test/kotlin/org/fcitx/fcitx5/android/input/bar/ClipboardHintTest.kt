/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.bar

import org.junit.Assert.assertEquals
import org.junit.Test

class ClipboardHintTest {

    @Test
    fun aClipIsCutAfter42CharactersAndNeverInsideAnEmoji() {
        assertEquals("a".repeat(42), ClipboardHint.preview("a".repeat(50), masked = false))
        // the 42nd is an emoji, two UTF-16 units
        assertEquals("a".repeat(41) + "😀", ClipboardHint.preview("a".repeat(41) + "😀b", masked = false))
        assertEquals("复制", ClipboardHint.preview("复制", masked = false))
    }
}
