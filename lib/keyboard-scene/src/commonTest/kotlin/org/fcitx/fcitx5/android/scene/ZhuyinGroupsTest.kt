/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.scene

import org.fcitx.fcitx5.android.scene.theme.Argb
import kotlin.test.Test
import kotlin.test.assertEquals

/** The zhuyin boards' key classes: a theme colours one group of symbols with one rule, as `zhuyin/<any>.initial`. */
class ZhuyinGroupsTest {

    private val mark = Argb(0xff123456.toInt())

    // the keys whose resting face is [mark]
    private fun marked(board: String, select: String): Set<String> {
        val scene = Forms.scene(board, Forms.env(board, Forms.block), Fixtures.theme("<style select=\"$select\" fill=\"#123456\"/>"))
        return scene.keys.filter { k -> k.faces.getValue(emptySet()).filterIsInstance<Op.Fill>().any { it.color == mark } }.map { it.id }.toSet()
    }

    // the full board's keys by what their label is, not by their class
    private fun labelled(board: String, symbols: String): Set<String> =
        Forms.scene(board, Forms.env(board, Forms.block)).keys.filter { it.label?.length == 1 && it.label in symbols.map(Char::toString) }.map { it.id }.toSet()

    @Test
    @Uat("ST-260")
    fun eachClassOfTheFullBoardIsItsGroupAlone() {
        val groups = mapOf("initial" to INITIALS, "medial" to MEDIALS, "final" to FINALS, "tone" to TONES)
        for ((group, symbols) in groups) {
            val keys = labelled("zhuyin", symbols)
            assertEquals(symbols.length, keys.size, group)
            assertEquals(keys, marked("zhuyin", "zhuyin/*.$group"), group)
        }
        assertEquals(41, groups.keys.flatMap { marked("zhuyin", "key.$it") }.size, "every symbol key in one group")
    }

    @Test
    @Uat("ST-260")
    fun theNineKeysTonesAreAClassTheirMixedGroupsNone() {
        assertEquals(setOf("r1c1", "r2c1", "r3c1", "r4c1"), marked("zhuyin-nine", "zhuyin-nine/*.tone"))
        for (group in listOf("initial", "medial", "final")) assertEquals(emptySet(), marked("zhuyin-nine", "zhuyin-nine/*.$group"), group)
        // the classes are the zhuyin boards' alone
        assertEquals(emptySet(), marked("qwerty", "key.initial"))
    }

    private companion object {
        const val INITIALS = "ㄅㄆㄇㄈㄉㄊㄋㄌㄍㄎㄏㄐㄑㄒㄓㄔㄕㄖㄗㄘㄙ"
        const val MEDIALS = "ㄧㄨㄩ"
        const val FINALS = "ㄚㄛㄜㄝㄞㄟㄠㄡㄢㄣㄤㄥㄦ"
        const val TONES = "ˇˋˊ˙"
    }
}
