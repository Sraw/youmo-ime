/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

/** A made-up picture of a skin, row by row, not premultiplied. */
class Pixels(val width: Int, val height: Int, val argb: IntArray = IntArray(width * height)) {
    /** [src] put at [x], [y] in place of what is there. */
    fun paste(src: Pixels, x: Int, y: Int) {
        for (row in 0 until src.height) for (col in 0 until src.width) {
            if (x + col in 0 until width && y + row in 0 until height) argb[(y + row) * width + x + col] = src.argb[row * src.width + col]
        }
    }

    companion object {
        fun argbOf(a: Int, r: Int, g: Int, b: Int): Int = (a shl 24) or (r shl 16) or (g shl 8) or b

        fun filled(w: Int, h: Int, argb: Int) = Pixels(w, h, IntArray(w * h) { argb })
    }
}
