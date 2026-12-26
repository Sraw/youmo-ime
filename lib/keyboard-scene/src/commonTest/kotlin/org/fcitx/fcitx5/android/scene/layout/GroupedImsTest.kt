// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

package org.fcitx.fcitx5.android.scene.layout

import org.fcitx.fcitx5.android.scene.testData
import kotlin.test.Test
import kotlin.test.assertEquals

/** Which grouped boards 双拼 types too: every letter there, however few the keys, as the engine takes them. */
class GroupedImsTest {
    private val k18 = testData("k18.xml").replaceFirst("id=\"k18\"", "id=\"my-k18\" based-on=\"k18\"")
    private val sources = LayoutCheck.Sources(
        mapOf("k18" to testData("k18.xml")), mapOf("grouped-bottom" to testData("grouped-bottom.xml"))
    )

    // 18 键 with its rows made one, of [groups]
    private fun ims(vararg groups: String): List<String> {
        val row = groups.joinToString("", "<row>", "</row>") { "<key id=\"$it\" label=\"$it\" letters=\"$it\"/>" }
        val text = k18.substringBefore("<row>") + row + k18.substringAfterLast("</row>")
        return LayoutCheck.check(text, sources, "0.6.1", strict = true).ims
    }

    @Test
    fun shuangpinTakesEveryLetterHoweverFewTheKeys() {
        assertEquals(listOf("pinyin", "shuangpin", "table"), ims("abcde", "fghij", "klmno", "pqrst", "uvwxy", "z"))
        assertEquals(listOf("pinyin"), ims("ab", "cd", "ef", "gh", "ij", "kl", "mn", "op", "rs", "tu", "vw", "xyz"), "no q")
    }
}
