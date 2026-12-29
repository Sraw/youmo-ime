/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.scene.theme

import org.fcitx.fcitx5.android.scene.Box

/** An icon's SVG as read: paths filled alone. */
object SvgSubset {
    /** [x], [y] the viewBox's origin (Material Symbols' `0 -960 960 960`). */
    data class Icon(val width: Double, val height: Double, val paths: List<Path>, val x: Double = 0.0, val y: Double = 0.0) {
        /** SVG's `xMidYMid meet`, so a wide icon is not stretched; both drawers use it. */
        fun fit(box: Box): Fit {
            val scale = minOf(box.width / width, box.height / height)
            return Fit(scale, box.left + (box.width - width * scale) / 2 - x * scale, box.top + (box.height - height * scale) / 2 - y * scale)
        }
    }

    data class Fit(val scale: Double, val dx: Double, val dy: Double)

    /** [color] null where it takes the key's icon-color (no fill, or currentColor: Material icons write none). */
    data class Path(val segments: List<ShapePath.Segment>, val evenOdd: Boolean, val alpha: Double, val color: Argb? = null)
}
