/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard.canvas

import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.scene.Icons
import org.fcitx.fcitx5.android.scene.theme.IconPath
import org.fcitx.fcitx5.android.scene.theme.ShapePath.Segment
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Test
import java.io.File
import kotlin.math.abs
import kotlin.math.ceil
import kotlin.math.floor
import kotlin.math.pow
import kotlin.math.sqrt

// contract: the icon names a theme file may use, as the theme reader lets them by
class SceneIconsTest {
    @Test
    fun theThemesIconsAreTheAppsAlike() {
        assertEquals(Icons.ALL, SceneIcons.names)
        assertEquals(Icons.RETURN.toSet(), Icons.RETURN.filter { SceneIcons.returnName(SceneIcons.of(it)!!) == it }.toSet())
        assertNull(SceneIcons.of("rocket"))
    }

    @Test
    fun eachIconsInkIsItsDrawablesPaths() {
        // contract: Icons.INK is each drawable's paths' bounds (curves at their extremes, out to a hundredth), what the engine keeps marks off
        val found = SceneIcons.names.sorted().associateWith { name ->
            val id = SceneIcons.of(name)!!
            val file = R.drawable::class.java.fields.first { it.getInt(null) == id }.name
            val xml = File("src/main/res/drawable/$file.xml").readText()
            // a group's transform or a stroke would put the paths' ink elsewhere than their numbers
            assertFalse(name, Regex("translate|scale|rotation|strokeColor|viewport(Width|Height)=\"(?!24\")").containsMatchIn(xml))
            val bounds = Regex("pathData=\"([^\"]+)\"").findAll(xml).map { (IconPath.parse(it.groupValues[1]) as IconPath.Read.Ok).segments }
                .map(::bounds).reduce { a, b -> listOf(minOf(a[0], b[0]), minOf(a[1], b[1]), maxOf(a[2], b[2]), maxOf(a[3], b[3])) }
            Icons.Ink(floor(bounds[0] * HUNDRED + EPSILON) / HUNDRED, floor(bounds[1] * HUNDRED + EPSILON) / HUNDRED, ceil(bounds[2] * HUNDRED - EPSILON) / HUNDRED, ceil(bounds[3] * HUNDRED - EPSILON) / HUNDRED)
        }
        assertEquals(found.entries.joinToString("\n") { (n, i) -> "\"$n\" to Ink(${i.left}, ${i.top}, ${i.right}, ${i.bottom})," }, found, Icons.INK)
    }

    // left, top, right, bottom of what the segments draw: each curve's ends and where it turns back
    private fun bounds(segments: List<Segment>): List<Double> {
        val xs = mutableListOf<Double>()
        val ys = mutableListOf<Double>()
        var x = 0.0
        var y = 0.0
        var startX = 0.0
        var startY = 0.0
        fun turns(p0: Double, p1: Double, p2: Double, p3: Double): List<Double> {
            // the cubic's derivative / 3: a t² + b t + c
            val a = -p0 + 3 * p1 - 3 * p2 + p3
            val b = 2 * (p0 - 2 * p1 + p2)
            val c = p1 - p0
            val ts = if (abs(a) < EPSILON) listOfNotNull(if (abs(b) < EPSILON) null else -c / b) else {
                val disc = b * b - 4 * a * c
                if (disc < 0) emptyList() else listOf((-b + sqrt(disc)) / (2 * a), (-b - sqrt(disc)) / (2 * a))
            }
            return ts.filter { it > 0 && it < 1 }.map { t -> (1 - t).pow(3) * p0 + 3 * (1 - t).pow(2) * t * p1 + 3 * (1 - t) * t * t * p2 + t.pow(3) * p3 }
        }
        for (s in segments) {
            when (s) {
                is Segment.Move -> { x = s.x; y = s.y; startX = x; startY = y }
                is Segment.Line -> { xs += listOf(x, s.x); ys += listOf(y, s.y); x = s.x; y = s.y }
                // a quad as the cubic it is
                is Segment.Quad -> {
                    xs += listOf(x, s.x) + turns(x, x + 2 * (s.cx - x) / 3, s.x + 2 * (s.cx - s.x) / 3, s.x)
                    ys += listOf(y, s.y) + turns(y, y + 2 * (s.cy - y) / 3, s.y + 2 * (s.cy - s.y) / 3, s.y)
                    x = s.x; y = s.y
                }
                is Segment.Cubic -> {
                    xs += listOf(x, s.x) + turns(x, s.c1x, s.c2x, s.x)
                    ys += listOf(y, s.y) + turns(y, s.c1y, s.c2y, s.y)
                    x = s.x; y = s.y
                }
                Segment.Close -> { x = startX; y = startY }
            }
        }
        return listOf(xs.min(), ys.min(), xs.max(), ys.max())
    }

    private companion object {
        const val HUNDRED = 100.0
        const val EPSILON = 1e-6
    }
}
