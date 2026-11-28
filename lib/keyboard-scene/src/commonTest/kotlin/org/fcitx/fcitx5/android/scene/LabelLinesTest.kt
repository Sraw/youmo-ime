/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.scene

import org.fcitx.fcitx5.android.scene.Fixtures.near
import org.fcitx.fcitx5.android.scene.Fixtures.texts
import org.fcitx.fcitx5.android.scene.engine.Content
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

class LabelLinesTest {

    private val env = Fixtures.portrait
    private val d = Fixtures.DENSITY

    private fun face(s: Scene, id: String) = (s.keys.first { it.id == id }.shape as Shape.Rect).box

    @Test
    @Uat("SP-76")
    fun aLabelsLinesAfterTheFirstSmallerInOneLinesHeight() {
        val s = Forms.scene("luan17", Forms.env("luan17", env))
        for ((id, lines) in listOf("h" to listOf("HP", "a ia ua"), "x" to listOf("X", "o uai uan ü"), "d" to listOf("D", "u"))) {
            val t = texts(s, id).filter { it.text in lines }
            assertEquals(lines, t.map { it.text }, id)
            near(Content.LINES_SCALE * t[0].size, t[1].size, "$id: the finals smaller")
            assertTrue(t[1].baseline > t[0].baseline, "$id: the finals under")
            val f = face(s, id)
            // FakeMeasurer's 0.6 em a letter
            fun wide(x: Op.Text) = 0.6 * x.text.length * x.size
            near(f.centerX, t[0].x + wide(t[0]) / 2, "$id centred")
            near(f.centerX, t[1].x + wide(t[1]) / 2, "$id centred")
            assertTrue(t.all { it.x >= f.left && it.x + wide(it) <= f.right + 0.01 }, "$id inside its face")
        }
        // a key whose lines fit keeps its size
        near(texts(s, "d").first { it.text == "D" }.size, 20 * d)
    }
}
