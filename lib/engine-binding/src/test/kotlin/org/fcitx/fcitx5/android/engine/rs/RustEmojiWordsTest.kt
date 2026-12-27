/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.junit.Assert.assertEquals
import org.junit.Test

class RustEmojiWordsTest {

    @Test
    fun aSearchFindsEmojiByTheirWordsPinyin() {
        val words = RustEmojiWords("@smileys\t😀 😃\n笑\t😄\txiao\n笑脸\t😃 😄\txiao lian\n点赞\t👍\tdian zan\n")
        assertEquals(listOf("😄", "😃"), words.search("xiao"))
        assertEquals(listOf("👍"), words.search("dz"))
        assertEquals(emptyList<String>(), words.search(""))
        assertEquals(emptyList<String>(), RustEmojiWords("").search("xiao"))
    }

    @Test
    fun aSearchThatPanicsFindsNone() {
        TouchLibrary.answerInTests = { error("a test's panic") }
        try {
            assertEquals(emptyList<String>(), RustEmojiWords("笑\t😄\txiao\n").search("xiao"))
        } finally {
            TouchLibrary.answerInTests = null
        }
    }
}
