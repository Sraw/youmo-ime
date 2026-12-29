/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.user

import org.fcitx.fcitx5.android.engine.runtime.UserWord
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** A list of the user's words, searched and ordered by the core's `WordPlaces` (whose own tests hold its rules). */
class WordPlacesTest {

    private fun word(text: String, pinyin: String, idle: Int = UserWord.NEVER, order: Long = 0) =
        UserWord(text, pinyin, UserWord.Kind.ADDED, idle = idle, order = order)

    private val places = WordPlaces(
        listOf(word("我你好", "wo ni hao", 100, 1), word("你好", "ni hao", 3, 3), word("世界", "shi jie", 60, 2), word("don't", "")),
    )

    private fun texts(query: String = "", recent: Boolean = false, unused: Boolean = false) =
        places.listed(query, recent, unused).words.joinToString { it.text }

    @Test
    fun theWordsComeBackAsAskedFor() {
        assertEquals("我你好, 你好, 世界, don't", texts())
        assertEquals("你好, 世界, 我你好, don't", texts(recent = true))
        assertEquals("我你好, 世界", texts(unused = true))
        assertEquals("你好, 我你好", texts(" NI'hao "))
        assertEquals("don't", texts("DONT"))
    }

    @Test
    fun itSaysHowManyThereAreBeforeTheSearch() {
        val found = places.listed("jie", unusedOnly = true)
        assertEquals(1, found.words.size)
        assertEquals(2, found.all)
        assertTrue(found.searched)
        assertFalse("nothing to look for", places.listed(" ' ").searched)
        assertEquals(0, WordPlaces(emptyList()).listed("a").all)
    }
}
