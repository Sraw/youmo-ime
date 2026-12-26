/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.scene.rules

/** The letters keyboard split in two for the thumbs, as Gboard splits it; widths are shares of the keyboard's width. */
object SplitKeyboard {

    const val HALF_KEYS = 5

    const val KEY_DP = 48

    const val MIN_GAP = 0.12
    const val MAX_GAP = 0.4

    private const val LETTER = 0.1

    /** Across a wide screen the keys at its middle are out of either thumb's reach, so the other boards go to a side. */
    enum class Dock { RIGHT, LEFT, FULL }

    const val DOCK_SHARE = 0.42
    const val DOCK_MIN_DP = 320
    const val DOCK_MAX_DP = 420

    fun dockWidth(widthDp: Int): Int =
        (widthDp * DOCK_SHARE).toInt().coerceIn(DOCK_MIN_DP, DOCK_MAX_DP).coerceAtMost(widthDp)

    const val DOCK_MIN_FREE_DP = 120

    /** Null on a keyboard a board at a side would all but fill (a phone upright split all the same). */
    fun side(dock: Dock, splitting: Boolean, lettersShown: Boolean, widthDp: Int): Dock? {
        if (!splitting || lettersShown || dock == Dock.FULL) return null
        return dock.takeIf { widthDp - dockWidth(widthDp) >= DOCK_MIN_FREE_DP }
    }

    const val ONE_HANDED_SHARE = 0.8

    const val ONE_HANDED_MIN_FREE_DP = 56

    data class Placement(val side: Dock, val widthDp: Int)

    fun placement(oneHanded: Dock, dock: Dock, splitting: Boolean, lettersShown: Boolean, widthDp: Int): Placement? = when {
        splitting -> side(dock, true, lettersShown, widthDp)?.let { Placement(it, dockWidth(widthDp)) }
        oneHanded == Dock.FULL -> null
        else -> (widthDp * ONE_HANDED_SHARE).toInt().coerceAtMost(DOCK_MAX_DP)
            .takeIf { widthDp - it >= ONE_HANDED_MIN_FREE_DP }?.let { Placement(oneHanded, it) }
    }

    /** `wide_side`: what sits beside a narrow keyboard docked by a split. */
    enum class WideSide { PAD, COLUMNS, NONE }

    /** The swap button between a docked keyboard and its pad, as wide as the side buttons. */
    const val SWAP_DP = ONE_HANDED_MIN_FREE_DP

    /** A side column is this share of the narrow keyboard (its layout is 1 : 5 : 1). */
    const val COLUMN_SHARE = 0.2

    enum class AreaKind { PAD, COLUMNS }

    /** Dp from the screen's left. Columns' area spans both columns and the keyboard between them, drawn under it. */
    data class Area(val kind: AreaKind, val xDp: Int, val widthDp: Int)

    data class Wide(val boardXDp: Int, val area: Area?)

    /**
     * Only for a split's dock (a [placement] with splitting on: never one-handed nor floating), on any screen; null, also
     * where the side area has no room, keeps the dock as it is. Panels ([narrow] false) keep their side under a pad and
     * sit centred under columns. [cut] is how far a cutout reaches in under the keys from the left and right: no side key
     * goes under it.
     */
    fun wide(side: WideSide, dock: Placement?, narrow: Boolean, widthDp: Int, cut: Pair<Int, Int> = 0 to 0): Wide? {
        val p = dock ?: return null
        val k = p.widthDp
        return when (side) {
            WideSide.NONE -> null
            WideSide.PAD -> {
                val left = p.side == Dock.LEFT
                val clear = if (left) cut.second else cut.first
                val pad = minOf(k, widthDp - k - SWAP_DP - clear)
                if (!narrow || pad < DOCK_MIN_FREE_DP) return null
                Wide(if (left) 0 else widthDp - k, Area(AreaKind.PAD, if (left) widthDp - pad - clear else clear, pad))
            }
            WideSide.COLUMNS -> {
                val column = (k * COLUMN_SHARE).toInt()
                val whole = k + 2 * column
                val room = widthDp - cut.first - cut.second
                if (whole > room) return null
                val area = Area(AreaKind.COLUMNS, cut.first + (room - whole) / 2, whole).takeIf { narrow }
                Wide(area?.let { it.xDp + column } ?: (cut.first + (room - k) / 2), area)
            }
        }
    }

    enum class Window { LETTERS, OTHER_LAYOUT, PICKER, CLIPBOARD, EXPANDED_CANDIDATES, OTHER }

    /** The expanded candidates go as the board they are opened from, so they neither widen nor narrow it. */
    fun docks(window: Window, lettersLast: Boolean): Boolean = when (window) {
        Window.OTHER_LAYOUT, Window.PICKER, Window.CLIPBOARD -> true
        Window.EXPANDED_CANDIDATES -> !lettersLast
        Window.LETTERS, Window.OTHER -> false
    }

    class Sizes(widthDp: Int) {
        val gap: Double = (1 - 2.0 * HALF_KEYS * KEY_DP / widthDp.coerceAtLeast(1)).coerceIn(MIN_GAP, MAX_GAP)

        val letter: Double = (1 - gap) / 2 / HALF_KEYS

        fun width(width: Double): Double = width / LETTER * letter

        fun <K> row(left: List<K>, right: List<K>, gap: K): List<Pair<K, Double>> {
            require(left.size == HALF_KEYS && right.size == HALF_KEYS) { "a half of other than $HALF_KEYS keys" }
            return left.map { it to letter } + (gap to this.gap) + right.map { it to letter }
        }
    }
}
