/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.scene

import org.fcitx.fcitx5.android.scene.Shape.Path.Op.Close
import org.fcitx.fcitx5.android.scene.Shape.Path.Op.LineTo
import org.fcitx.fcitx5.android.scene.Shape.Path.Op.MoveTo
import org.fcitx.fcitx5.android.scene.theme.SvgSubset
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

// a key's shape and touch area are shapes, Rect now, Path for what comes (arc)
class ShapeTest {

    @Test
    fun boxes() {
        val b = Box(0.0, 0.0, 10.0, 20.0)
        assertTrue(b.contains(0.0, 0.0))
        assertFalse(b.contains(10.0, 5.0), "half-open: the next key's")
        assertEquals(Box(1.0, 2.0, 7.0, 16.0), b.inset(1.0, 2.0, 3.0, 4.0))
        assertEquals(Box(5.0, 5.0, 10.0, 20.0), b.intersect(Box(5.0, 5.0, 30.0, 30.0)))
        assertEquals(Box(0.0, 0.0, 30.0, 30.0), b.union(Box(5.0, 5.0, 30.0, 30.0)))
        assertFalse(Box(0.0, 0.0, 0.0, 5.0).hasSize)
    }

    @Test
    fun aRoundedRectLeavesItsCornersOut() {
        val r = Shape.Rect(Box(0.0, 0.0, 100.0, 100.0), listOf(20.0, 0.0, 20.0, 0.0))
        assertFalse(r.contains(1.0, 1.0), "outside the top-left curve")
        assertTrue(r.contains(99.0, 1.0), "a square top-right")
        assertTrue(r.contains(50.0, 50.0))
        assertFalse(r.contains(99.0, 99.0), "outside the bottom-right curve")
        assertTrue(r.contains(1.0, 99.0))
        assertEquals(r.box, r.bounds)
    }

    @Test
    fun aPathByEvenOdd() {
        // a triangle with a triangle cut out
        val p = Shape.Path(
            listOf(
                MoveTo(0.0, 0.0), LineTo(100.0, 0.0), LineTo(0.0, 100.0), Close,
                MoveTo(10.0, 10.0), LineTo(30.0, 10.0), LineTo(10.0, 30.0), Close,
            ),
        )
        assertEquals(Box(0.0, 0.0, 100.0, 100.0), p.bounds)
        assertTrue(p.contains(5.0, 50.0))
        assertFalse(p.contains(15.0, 15.0), "the hole")
        assertFalse(p.contains(80.0, 80.0))
        assertFalse(Shape.Path(emptyList()).contains(0.0, 0.0))
    }

    @Test
    fun movedEveryPointAsMuch() {
        val p = Shape.Path(listOf(MoveTo(0.0, 0.0), LineTo(100.0, 0.0), LineTo(0.0, 100.0), Close))
        assertEquals(Shape.Path(listOf(MoveTo(3.0, -2.0), LineTo(103.0, -2.0), LineTo(3.0, 98.0), Close)), p.moved(3.0, -2.0))
        val radii = listOf(1.0, 2.0, 3.0, 4.0)
        assertEquals(Shape.Rect(Box(3.0, -2.0, 103.0, 58.0), radii), Shape.Rect(Box(0.0, 0.0, 100.0, 60.0), radii).moved(3.0, -2.0))
    }

    @Test
    fun anIconFitsItsBoxCentredAndUnstretched() {
        val wide = SvgSubset.Icon(48.0, 24.0, emptyList())
        assertEquals(SvgSubset.Fit(0.5, 10.0, 26.0), wide.fit(Box(10.0, 20.0, 34.0, 44.0)))
        val tall = SvgSubset.Icon(10.0, 40.0, emptyList(), 5.0, -10.0)
        assertEquals(SvgSubset.Fit(1.0, 2.0, 10.0), tall.fit(Box(0.0, 0.0, 24.0, 40.0)))
        val square = SvgSubset.Icon(24.0, 24.0, emptyList())
        assertEquals(SvgSubset.Fit(2.0, 0.0, 0.0), square.fit(Box(0.0, 0.0, 48.0, 48.0)))
    }
}
