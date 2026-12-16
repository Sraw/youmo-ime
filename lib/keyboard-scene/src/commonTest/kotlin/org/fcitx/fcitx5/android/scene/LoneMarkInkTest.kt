/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.scene

import org.fcitx.fcitx5.android.scene.Fixtures.ok
import org.fcitx.fcitx5.android.scene.Fixtures.texts
import org.fcitx.fcitx5.android.scene.engine.Content
import org.fcitx.fcitx5.android.scene.engine.SceneBuilder
import org.fcitx.fcitx5.android.scene.engine.TextMeasurer
import org.fcitx.fcitx5.android.scene.engine.TextMetrics
import kotlin.math.abs
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

class LoneMarkInkTest {
    // a font sets ˉ ˊ ˇ ˋ high in the em, over a letter, and 乛 where it falls in a character: by the font's extent they sat at the key's top
    @Test
    fun aLoneToneMarkOrStrokeIsCentredByItsInk() {
        val high = TextMeasurer { text, font, weight, size ->
            FakeMeasurer.measure(text, font, weight, size).let { m -> if (text in "ˉˊˇˋ乛") m.copy(ink = Box(m.ink.left, -size, m.ink.right, -0.8 * size)) else m }
        }
        val tones = listOf("tone-1", "tone-2", "tone-3", "tone-4")
        for ((filterTones, ids) in listOf(true to tones, false to listOf("stroke-z"))) {
            val env = Forms.env("expanded-bottom", Forms.block).let {
                it.copy(input = it.input.copy(composing = true, filterKinds = true, filterStrokes = true, filterTones = filterTones))
            }
            val s = SceneBuilder(Fixtures.materialLight, env, high).build(Forms.layout("expanded-bottom"), Forms.fragments).ok()
            for (id in ids) {
                val t = texts(s, id).single()
                val ink = high.measure(t.text, t.font, t.weight, t.size).ink
                assertTrue(abs((s.keys.first { it.id == id }.shape as Shape.Rect).box.centerY - (t.baseline + (ink.top + ink.bottom) / 2)) <= 0.5, "$id: ink centred")
            }
        }
    }

    // a font without the glyph measures no ink: the font's extent, as any character's, not a box of no height at the baseline
    @Test
    fun aLoneMarkWithNoInkKeepsTheFontsExtent() {
        val inked = TextMetrics(advance = 10.0, ink = Box(1.0, -18.0, 9.0, -14.0), top = -20.0, bottom = 5.0)
        val empty = inked.copy(ink = Box(0.0, 0.0, 0.0, 0.0))
        for (mark in listOf("ˇ", "乛")) {
            assertEquals(Box(1.0, -18.0, 9.0, -14.0), Content.Measured(mark, inked, 23.0, "sans", 400).box, mark)
            assertEquals(Box(0.0, -20.0, 0.0, 5.0), Content.Measured(mark, empty, 23.0, "sans", 400).box, mark)
        }
    }
}
