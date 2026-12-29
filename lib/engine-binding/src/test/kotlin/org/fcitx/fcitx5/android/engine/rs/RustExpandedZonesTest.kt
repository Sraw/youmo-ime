/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** bar_door.rs's doors to expanded_zones.rs, whose own tests hold the rules. */
class RustExpandedZonesTest {
    @Test
    fun splitWhileStrokesOrTonesFilterWhatIsTyped() {
        assertTrue(RustExpandedZones.split(RustBar.FILTER_TONES, typing = true, strokesDrawn = true, screenReader = false))
        assertTrue(RustExpandedZones.split(RustBar.FILTER_KINDS, typing = true, strokesDrawn = true, screenReader = false))
        assertFalse(RustExpandedZones.split(RustBar.FILTER_NONE, typing = true, strokesDrawn = true, screenReader = false))
        assertFalse(RustExpandedZones.split(RustBar.FILTER_KINDS, typing = true, strokesDrawn = true, screenReader = true))
        assertTrue(RustExpandedZones.draws(699f, 1000f))
        assertFalse(RustExpandedZones.draws(700f, 1000f))
        assertEquals(0.7f, RustExpandedZones.times.share)
        assertEquals(listOf(150L, 1800L, 300L), RustExpandedZones.times.let { listOf(it.inMs, it.stayMs, it.outMs) })
    }

    @Test
    fun aLineIsTheBarsKeyPastTheLift() {
        // a 50dp row at density 2, 筛选灵敏度 中: 24dp
        assertEquals(48f, RustExpandedZones.linePx("Medium", 100f, 2f))
        val pie = floatArrayOf(100f, 0f, 80f, 30f, 60f, 60f, 0f, 0f)
        assertEquals("stroke-p", RustExpandedZones.drawn(tones = false, pie, 6))
        assertEquals("tone-4", RustExpandedZones.drawn(tones = true, floatArrayOf(0f, 0f, 30f, 30f, 60f, 60f), 6))
        assertNull(RustExpandedZones.drawn(tones = false, floatArrayOf(0f, 60f, 0f, 0f), 4))
    }

    @Test
    fun theMaskShowsOnceOrAgainWhereTouchedAwayAtOnce() {
        assertTrue(RustExpandedZones.hintDue(""))
        val early = RustExpandedZones.hintShown("", 200)
        assertEquals("1-early", early)
        assertTrue(RustExpandedZones.hintDue(early))
        assertFalse(RustExpandedZones.hintDue(RustExpandedZones.hintShown("", -1)))
        val colors = RustExpandedZones.hintColors(0xFF1A73E8.toInt(), 0xFFFFFFFF.toInt(), 0xFFF1F3F4.toInt())!!
        assertEquals(4, colors.size)
        assertEquals(0xBF, colors[0] ushr 24)
    }
}
