/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.scene.theme

/** An outline in the box it is drawn in, its corners (0, 0) and (1, 1). */
data class ShapePath(val segments: List<Segment>) {
    sealed interface Segment {
        data class Move(val x: Double, val y: Double) : Segment
        data class Line(val x: Double, val y: Double) : Segment
        data class Quad(val cx: Double, val cy: Double, val x: Double, val y: Double) : Segment
        data class Cubic(val c1x: Double, val c1y: Double, val c2x: Double, val c2y: Double, val x: Double, val y: Double) : Segment
        data object Close : Segment
    }
}
