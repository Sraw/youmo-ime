/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.pet

/**
 * The cells of a grid the pet draws on, as few rectangles: each row's runs, a run the same as the one above it merged
 * into it. What the pet takes of the touches above the keyboard, the rest left to the app.
 */
object PetHitShape {

    /** In cells: [right] and [bottom] past the last. */
    data class Cells(val left: Int, val top: Int, val right: Int, val bottom: Int)

    fun of(columns: Int, rows: Int, drawn: (Int, Int) -> Boolean): List<Cells> {
        val out = ArrayList<Cells>()
        // the runs of the row before, by their left and right, still open below
        var open = HashMap<Long, Int>()
        for (r in 0 until rows) {
            val next = HashMap<Long, Int>()
            var c = 0
            while (c < columns) {
                if (!drawn(c, r)) {
                    c++
                    continue
                }
                val start = c
                while (c < columns && drawn(c, r)) c++
                val key = start.toLong() shl Int.SIZE_BITS or c.toLong()
                val i = open[key]
                if (i != null) {
                    out[i] = out[i].copy(bottom = r + 1)
                    next[key] = i
                } else {
                    next[key] = out.size
                    out += Cells(start, r, c, r + 1)
                }
            }
            open = next
        }
        return out
    }
}
