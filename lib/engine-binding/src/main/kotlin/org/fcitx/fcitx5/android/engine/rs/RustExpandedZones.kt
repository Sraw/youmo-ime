/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

/**
 * 展开候选's page in two (the board crate's `expanded_zones`): a line drawn on its left filters, its right scrolls; and
 * the mask that names them the first time, its showings kept as `expanded_zones_hint_seen`.
 */
object RustExpandedZones {
    /** Whether the page is split: [filters] as [RustBar.filterBar] gives it, something [typing], 笔画筛选 drawing on the keys. */
    fun split(filters: Int, typing: Boolean, strokesDrawn: Boolean, screenReader: Boolean): Boolean =
        KeyPolicyDoor.ask(SPLIT) { number(filters).flag(typing).flag(strokesDrawn).flag(screenReader) }?.flag() == true

    /** Whether [x] of a page [width] wide is in the part a line is drawn on. */
    fun draws(x: Float, width: Float): Boolean = KeyPolicyDoor.ask(DRAWS) { number(x).number(width) }?.flag() == true

    /** How far a finger goes before it draws, in px: 笔画筛选灵敏度's [lift] (its name) of a row [row] px high. */
    fun linePx(lift: String, row: Float, density: Float): Float =
        KeyPolicyDoor.ask(LINE) { text(lift).number(row).number(density) }?.text()?.toFloat() ?: Float.MAX_VALUE

    /** A line drawn as the bar's key of its filter names it (`stroke-p`, `tone-4`); null where it is neither. */
    fun drawn(tones: Boolean, path: FloatArray, count: Int): String? =
        KeyPolicyDoor.ask(DRAWN) { flag(tones).number(count).apply { for (i in 0 until count) number(path[i]) } }?.text()

    /** Whether the mask shows as the page opens split, by the setting as stored. */
    fun hintDue(stored: String): Boolean = KeyPolicyDoor.ask(DUE) { text(stored) }?.flag() == true

    /** The setting once it showed: touched away [goneMs] after it came, -1 where it went by itself. */
    fun hintShown(stored: String, goneMs: Long): String = KeyPolicyDoor.ask(SHOWN) { text(stored).number(goneMs) }?.text() ?: stored

    /** Left fill, left text, right fill, right text, ARGB, from the theme's [accent], [key] and the page's [under]. */
    fun hintColors(accent: Int, key: Int, under: Int): IntArray? =
        KeyPolicyDoor.ask(COLORS) { number(accent).number(key).number(under) }?.all { number() }?.toIntArray()

    /** The left part's share of the page's width, then the mask's fade in, stay and fade out in ms. */
    class Times(val share: Float, val inMs: Long, val stayMs: Long, val outMs: Long)

    val times: Times by lazy {
        KeyPolicyDoor.ask(TIMES) {}?.let { Times(it.text()!!.toFloat(), it.number().toLong(), it.number().toLong(), it.number().toLong()) }
            ?: Times(1f, 0, 0, 0)
    }

    private const val SPLIT = 530
    private const val DRAWS = 531
    private const val LINE = 532
    private const val DRAWN = 533
    private const val DUE = 534
    private const val SHOWN = 535
    private const val COLORS = 536
    private const val TIMES = 537
}
