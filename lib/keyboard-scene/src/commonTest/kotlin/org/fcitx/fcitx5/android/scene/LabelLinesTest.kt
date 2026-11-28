/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.scene

import org.fcitx.fcitx5.android.scene.Fixtures.icons
import org.fcitx.fcitx5.android.scene.Fixtures.near
import org.fcitx.fcitx5.android.scene.Fixtures.texts
import org.fcitx.fcitx5.android.scene.engine.Content
import org.fcitx.fcitx5.android.scene.engine.MarkContent
import org.fcitx.fcitx5.android.scene.engine.Part
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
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

    // FakeMeasurer's ink: 0.6 em a letter (1 em a wide one), 0.7 em above the baseline
    private fun ink(t: Op.Text) =
        Box(t.x, t.baseline - 0.7 * t.size, t.x + t.text.sumOf { if (it.code >= 0x2E80) 1.0 else 0.6 } * t.size, t.baseline)

    private fun Box.meets(o: Box) = left < o.right && o.left < right && top < o.bottom && o.top < bottom

    @Test
    @Uat("SP-76")
    fun aLabelsLinesGiveWayToTheKeysMarksAsOneLabel() {
        // short keys, and a long shortcut on the full keyboard's x and q drawn on 乱序17's too
        val form = Forms.env("luan17", Fixtures.compact.copy(height = 400.0))
        val extra = mapOf("full/x:down" to MarkContent.Text("abcdefgh"), "full/q:down" to MarkContent.Text("【】"))
        val s = Forms.scene("luan17", form.copy(marks = form.marks.copy(shortcuts = form.marks.shortcuts + extra, user = extra.keys)))
        for (id in listOf("x", "q", "h")) {
            val (labels, marks) = texts(s, id).partition { it.part == Part.Label.xml }
            assertEquals(2, labels.size, id)
            val drawn = marks.map(::ink) + icons(s, id).map { it.box }
            assertTrue(drawn.isNotEmpty(), "$id: its marks drawn")
            for (l in labels) for (m in drawn) assertFalse(ink(l).meets(m), "$id: ${l.text} under a mark at $m")
        }
    }
}
