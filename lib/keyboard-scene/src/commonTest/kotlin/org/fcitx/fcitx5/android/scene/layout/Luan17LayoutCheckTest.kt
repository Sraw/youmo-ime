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
import kotlin.test.assertTrue

// a user's 乱序17 boards, apart from LayoutCheckTest for its size
class Luan17LayoutCheckTest {
    private val sources = LayoutCheck.Sources(listOf("qwerty", "luan17").associateWith { testData("$it.xml") }, mapOf("grouped-bottom" to testData("grouped-bottom.xml")))

    // the app's 乱序17 is a letters board; a user's made from it is of its own family
    private fun own() = testData("luan17.xml").replaceFirst("id=\"luan17\"", "id=\"my-17\" based-on=\"luan17\"").replaceFirst("family=\"letters\"", "family=\"luan17\"")

    private fun check(text: String) = LayoutCheck.check(text, sources, "0.7.3", strict = true)

    private fun lacks(r: LayoutCheck.Report) = r.warnings.filter { it.key == "lacks" }.map { it.args }

    private fun replaceKey(text: String, key: String, with: String) =
        text.replaceFirst(Regex("<key id=\"${Regex.escape(key)}\"[^>]*?/>"), with)

    @Test
    @Uat("ST-360")
    fun aLuan17BoardIsTypedByShuangpinAndLacksItsKeys() {
        val r = check(own())
        assertEquals(emptyList(), r.errors.map { it.key })
        assertEquals(listOf("shuangpin"), r.ims)
        assertEquals(emptyList(), lacks(r))
        assertEquals("0.7.3", r.minApp)
        // its keys keep the app's names
        assertTrue(r.warnings.none { it.key == "name-prefix" }, "${r.warnings}")
        // HP and CF gone: told by the letters they send
        assertEquals(listOf(listOf("luan17", "f h")), lacks(check(replaceKey(replaceKey(own(), "h", ""), "f", ""))))
        // a key moved and made wider: nothing lacked
        assertEquals(emptyList(), lacks(check(own().replace("label=\"HP\"", "label=\"HP\" width=\"30\""))))
        // on another base, held to 乱序17's
        val onQwerty = own().replace("based-on=\"luan17\"", "based-on=\"qwerty\"")
        assertEquals("luan17", LayoutCheck.baseId(LayoutReader.layout(onQwerty).ok(), sources))
    }
}
