/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import org.fcitx.fcitx5.android.engine.pinyin.KeyBoxes

/** The typing keys of a keyboard as laid out in dp, for taps with a place. */
internal object Boards {
    val QWERTY = rows(Triple("qwertyuiop", 0f, 1f), Triple("asdfghjkl", 0.5f, 1f), Triple("zxcvbnm", 1.5f, 1f))
    val NINE = rows(Triple("23", 1.6f + 2.2f, 2.2f), Triple("456", 1.6f, 2.2f), Triple("789", 1.6f, 2.2f))

    private const val KEY_W = 40f
    private const val KEY_H = 56f

    // each row its characters, its start and key widths
    private fun rows(vararg rows: Triple<String, Float, Float>): Map<Char, KeyBoxes.Box> = buildMap {
        rows.forEachIndexed { r, (chars, offset, width) ->
            chars.forEachIndexed { i, c ->
                val left = (offset + i * width) * KEY_W
                put(c, KeyBoxes.Box(left, r * KEY_H, left + width * KEY_W, (r + 1) * KEY_H))
            }
        }
    }
}
