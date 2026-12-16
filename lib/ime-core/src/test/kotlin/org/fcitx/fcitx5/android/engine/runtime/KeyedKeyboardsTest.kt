/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.runtime

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** A grouped keyboard is named in several tables side by side; one left out swallows its codes silently. */
class KeyedKeyboardsTest {

    @Test
    fun theKeyedBlocksAndStrokesZeroDoNotOverlap() {
        // a block grown into the next (a ninth 笔画 key onto its 0) would read the other's codes as its own
        val blocks = with(Keyboard) {
            listOf(PINYIN_NINE, PINYIN_18, SHUANGPIN_14, ZHUYIN_NINE, ZHUYIN_FULL, STROKE_KEYS, STROKE_ZERO..STROKE_ZERO, CHAIZI_U)
        }
        for ((i, a) in blocks.withIndex()) for (b in blocks.drop(i + 1)) {
            assertTrue("$a $b", a.last < b.first || b.last < a.first)
        }
        assertEquals('0', Keyboard.keyedChar(Keyboard.STROKE_ZERO))
    }

}
