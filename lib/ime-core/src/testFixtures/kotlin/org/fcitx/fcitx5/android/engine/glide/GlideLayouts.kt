/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.glide

import org.fcitx.fcitx5.android.engine.glide.GlideLayout.Companion.ROW_HEIGHT
import org.fcitx.fcitx5.android.engine.pinyin.NineKeyLetters
import kotlin.math.hypot

private fun GlideLayout.of(c: Char) = keys.filter { it.first.equals(c, ignoreCase = true) }.map { it.second }

/** The first key of [c]'s, on a split keyboard with two. */
fun GlideLayout.centre(c: Char): Pair<Float, Float> = requireNotNull(of(c).firstOrNull()) { "no key for '$c' in the layout" }

/** From ([px], [py]) to the nearest of [c]'s keys; infinite if it has none. */
fun GlideLayout.distance(c: Char, px: Float, py: Float): Float =
    of(c).minOfOrNull { (x, y) -> hypot(px - x, py - y) } ?: Float.POSITIVE_INFINITY

/** Keyboards to glide on in tests. */
object GlideLayouts {
    private val ROWS = listOf("qwertyuiop" to 0f, "asdfghjkl" to 0.5f, "zxcvbnm" to 1.5f)

    val QWERTY = GlideLayout(
        ROWS.withIndex().flatMap { (r, row) ->
            row.first.withIndex().map { (i, c) -> c to (row.second + i + 0.5f to ROW_HEIGHT * (r + 0.5f)) }
        }
    )

    val NINE_KEYS = GlideLayout(
        ('2'..'9').flatMap { d ->
            val k = d - '1'
            NineKeyLetters.STANDARD.letters(d).map { it to (k % 3 + 0.5f to ROW_HEIGHT * (k / 3 + 0.5f)) }
        }
    )
}
