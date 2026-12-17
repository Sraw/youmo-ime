/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.host

import org.fcitx.fcitx5.android.core.UNICODE
import org.junit.Assert.assertEquals
import org.junit.Test

/** `Key::normalize`, one case per branch. */
class KeyNormalizeTest {

    @Test
    fun `keysym to unicode`() {
        // keySymToUnicode, in the order of its checks
        assertEquals('a'.code, KeySyms.toUnicode('a'.code))
        assertEquals(0xe9, KeySyms.toUnicode(0xe9))
        assertEquals(' '.code, KeySyms.toUnicode(KeySyms.KP_SPACE))
        assertEquals(8, KeySyms.toUnicode(KeySyms.BACKSPACE))
        assertEquals(13, KeySyms.toUnicode(KeySyms.KP_ENTER))
        assertEquals('5'.code, KeySyms.toUnicode(KeySyms.KP_0 + 5))
        assertEquals(0x7f, KeySyms.toUnicode(KeySyms.DELETE))
        assertEquals(0, KeySyms.toUnicode(0x0100d800))
        assertEquals(0x4e2d, KeySyms.toUnicode(UNICODE + 0x4e2d))
        assertEquals(0x1f600, KeySyms.toUnicode(UNICODE + 0x1f600))
        // keydata.h: first, last and a middle entry of keysym_to_unicode_tab
        assertEquals(0x0104, KeySyms.toUnicode(0x01a1))
        assertEquals(0x20ac, KeySyms.toUnicode(0x20ac))
        assertEquals(0x3002, KeySyms.toUnicode(0x04a1))
        assertEquals(0, KeySyms.toUnicode(0xff51))
        assertEquals(0, KeySyms.toUnicode(0x0019))
    }
}
