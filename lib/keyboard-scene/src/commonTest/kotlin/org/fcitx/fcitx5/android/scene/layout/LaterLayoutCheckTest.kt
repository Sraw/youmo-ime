/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.scene.layout

import org.fcitx.fcitx5.android.scene.testData
import kotlin.test.Test
import kotlin.test.assertEquals

class LaterLayoutCheckTest {
    // a binding this build does not know is told as a later app's, not as a mistake
    @Test
    fun aLaterAppsBindingAsksForAnUpdate() {
        val text = testData("qwerty.xml").replaceFirst("id=\"qwerty\"", "id=\"my-qwerty\" based-on=\"qwerty\"").replaceFirst("{case:a}", "{later:a}")
        val of = { app: String -> text.replaceFirst("<defaults", "<meta min-app=\"$app\"/>\n  <defaults") }
        val errors = { t: String -> LayoutCheck.check(t, LayoutCheck.Sources(emptyMap(), emptyMap()), "0.6.1").errors }
        assertEquals(listOf(LayoutCheck.Finding(0, "newer", listOf("9.0.0"))), errors(of("9.0.0")))
        assertEquals(List(2) { listOf("read") }, listOf(text, of("0.6.0")).map { t -> errors(t).map { it.key } })
    }
}
