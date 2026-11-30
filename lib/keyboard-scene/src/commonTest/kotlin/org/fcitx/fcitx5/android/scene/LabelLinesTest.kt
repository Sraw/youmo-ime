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

    // a pack's 乱序17 written with its finals under the initials (the app's own has none)
    private val twoLines = "luan17-full-names"

    @Test
    fun aLabelsLinesAfterTheFirstSmallerInOneLinesHeight() {
        val s = Forms.scene(twoLines, Forms.env(twoLines, env))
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
    fun luan17sKeysShowOnlyTheirInitials() {
        val s = Forms.scene("luan17", Forms.env("luan17", env))
        val initials = "HP Sh Zh B X MS L D Y WZ JK NR Ch Q G CF T".split(' ')
        val labels = "hszbxmldywjncqgft".map { id -> texts(s, id.toString()).filter { it.part == Part.Label.xml }.map { it.text } }
        assertEquals(initials.map(::listOf), labels)
    }

    @Test
    @Uat("SP-76")
    fun aLabelsLinesGiveWayToTheKeysMarksAsOneLabel() {
        // short keys, and a long shortcut on x and q: a pack's two lines and 乱序17's own one alike
        for ((board, prefix, lines) in listOf(Triple(twoLines, "full", 2), Triple("luan17", "luan17", 1))) {
            val form = Forms.env(board, Fixtures.compact.copy(height = 400.0))
            val extra = mapOf("$prefix/x:down" to MarkContent.Text("abcdefgh"), "$prefix/q:down" to MarkContent.Text("【】"))
            val s = Forms.scene(board, form.copy(marks = form.marks.copy(shortcuts = form.marks.shortcuts + extra, user = extra.keys)))
            for (id in listOf("x", "q", "h")) {
                val (labels, marks) = texts(s, id).partition { it.part == Part.Label.xml }
                assertEquals(lines, labels.size, "$board $id")
                val drawn = marks.map(::ink) + icons(s, id).map { it.box }
                assertTrue(drawn.isNotEmpty(), "$board $id: its marks drawn")
                for (l in labels) for (m in drawn) assertFalse(ink(l).meets(m), "$board $id: ${l.text} under a mark at $m")
            }
        }
    }
}
