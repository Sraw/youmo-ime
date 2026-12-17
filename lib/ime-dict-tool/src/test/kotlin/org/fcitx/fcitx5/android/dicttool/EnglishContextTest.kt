/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.dicttool

import org.junit.Assert.assertEquals
import org.junit.Test

/**
 * The pages are counted as the engine reads the words before the cursor (english/decoder.rs, `a_context_is_read_as_the_pages_were_counted`):
 * a spelling the data lacks is the word it was counted as.
 */
class EnglishContextTest {

    @Test
    fun aSpellingTheDataLacksIsCountedAsOneItHas() {
        val seen = listOf(
            "well" to 300, "we'll" to 20, "We'll" to 1, "we'd" to 300, "wed" to 15,
            "don't" to 300, "dont" to 15, "the" to 300, "The" to 2, "can't" to 300, "cant" to 40,
        )
        val words = EnglishVocabulary().apply { for ((word, times) in seen) add(List(times) { word }, sentence = false) }.words(100)
        fun counted(spelling: String, first: Boolean) = words.list[words.id(spelling, first)]
        val within = listOf("well", "WELL", "we'll", "WE'LL", "We'll", "wed", "WED", "we'd", "WE'D", "dont", "DONT", "don't", "THE", "The", "cant", "CANT")
        assertEquals(
            "well well we'll we'll we'll wed wed we'd we'd don't don't don't the the cant can't",
            within.joinToString(" ") { counted(it, first = false) },
        )
        // a sentence's first
        assertEquals("the well we'll don't wed", listOf("The", "Well", "We'll", "Dont", "Wed").joinToString(" ") { counted(it, first = true) })
    }
}
