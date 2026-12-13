/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.scene.layout

import org.fcitx.fcitx5.android.scene.Fixtures.ok
import org.fcitx.fcitx5.android.scene.Uat
import org.fcitx.fcitx5.android.scene.testData
import kotlin.test.Test
import kotlin.test.assertEquals

// a user's 注音 boards, apart from LayoutCheckTest for its size
class ZhuyinLayoutCheckTest {
    private val sources = LayoutCheck.Sources(listOf("qwerty", "zhuyin", "zhuyin-nine").associateWith { testData("$it.xml") }, mapOf("grouped-bottom" to testData("grouped-bottom.xml")))

    private fun own(id: String) = testData("$id.xml").replaceFirst("id=\"$id\"", "id=\"my-$id\" based-on=\"$id\"")

    private fun check(text: String) = LayoutCheck.check(text, sources, "0.7.3", strict = true)

    private fun errors(text: String) = check(text).errors.map { it.key }

    private fun replaceKey(text: String, key: String, with: String) =
        text.replaceFirst(Regex("<key id=\"${Regex.escape(key)}\"[^>]*?/>"), with)

    @Test
    fun aZhuyinBoardIsOnesOwnToStartFrom() {
        for (id in listOf("zhuyin", "zhuyin-nine")) {
            assertEquals(emptyList(), errors(own(id)), id)
            assertEquals(id, LayoutCheck.baseId(LayoutReader.layout(own(id)).ok(), sources))
        }
        // another family's base is held to its own family's
        val zhuyinOnQwerty = own("zhuyin").replace("based-on=\"zhuyin\"", "based-on=\"qwerty\"")
        assertEquals(emptyList(), errors(zhuyinOnQwerty))
        assertEquals("zhuyin", LayoutCheck.baseId(LayoutReader.layout(zhuyinOnQwerty).ok(), sources))
    }

    @Test
    @Uat("ST-350")
    fun aZhuyinBoardIsTypedByPinyinAndLacksItsSymbols() {
        fun lacks(r: LayoutCheck.Report) = r.warnings.filter { it.key == "lacks" }.map { it.args }
        for (id in listOf("zhuyin", "zhuyin-nine")) {
            val r = check(own(id))
            assertEquals(listOf("pinyin"), r.ims, id)
            assertEquals(emptyList(), lacks(r), id)
            assertEquals("0.7.3", r.minApp, id)
        }
        // 大千's ㄅ (on 1) and ˇ (on 3) gone: told as 注音, not as digits
        val full = replaceKey(replaceKey(own("zhuyin"), "1", ""), "3", "")
        assertEquals(listOf(listOf("zhuyin", "ˇ ㄅ")), lacks(check(full)))
        // a group key of 注音九键, and the ˙ on ˉ's list made a ~
        val nine = own("zhuyin-nine").replace(Regex("<key id=\"r1c2\"[\\s\\S]*?</key>"), "")
            .replace("<item text=\"˙\" send=\"action:tone-5\"/>", "<item text=\"~\"/>")
        assertEquals(listOf(listOf("zhuyin", "˙ ㄅㄉㄚ")), lacks(check(nine)))
        // a key moved, its symbol kept: nothing lacked
        assertEquals(emptyList(), lacks(check(own("zhuyin").replace("label=\"ㄅ\"", "label=\"ㄅ\" width=\"5\""))))
    }
}
