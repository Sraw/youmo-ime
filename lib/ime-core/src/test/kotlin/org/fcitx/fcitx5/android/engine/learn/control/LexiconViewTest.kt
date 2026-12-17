/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.learn.control

import org.fcitx.fcitx5.android.engine.runtime.UserWord
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class LexiconViewTest {

    private fun word(text: String, idle: Int, order: Long) = UserWord(text, "", UserWord.Kind.ADDED, idle = idle, order = order)

    private val words = listOf(
        word("旧", 100, 1),
        word("新", 0, 3),
        word("中", LexiconView.UNUSED_DAYS - 1, 2),
        word("没", UserWord.NEVER, 0),
    )

    private fun texts(recent: Boolean, unused: Boolean) = LexiconView.arrange(words, recent, unused).joinToString("") { it.text }

    @Test
    fun asTheyComeOrLatestFirst() {
        assertEquals("旧新中没", texts(recent = false, unused = false))
        assertEquals("新中旧没", texts(recent = true, unused = false))
    }

    // a word whose last use is not known is not 「很久没用」: none goes in a bulk delete for it
    @Test
    fun onlyThoseKnownNotUsedForLong() {
        assertEquals("旧", texts(recent = false, unused = true))
        assertEquals("旧", texts(recent = true, unused = true))
        assertTrue(LexiconView.unused(word("满", LexiconView.UNUSED_DAYS, 0)))
        assertFalse(LexiconView.unused(word("差", LexiconView.UNUSED_DAYS - 1, 0)))
    }
}
