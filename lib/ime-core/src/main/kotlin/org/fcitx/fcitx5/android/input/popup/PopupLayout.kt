/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.popup

import org.fcitx.fcitx5.android.input.UndoChipPlacement.Box
import org.fcitx.fcitx5.android.input.shortcut.EditMenuLayout
import kotlin.math.abs

/** A key's popups over it, in window pixels: where a long press's keys, a menu's cells and the preview bubble go, and which of them the finger starts on. */
object PopupLayout {

    /** Keys up over the trigger, from its top left; [rows] from the bottom, each slot's key, -1 empty; the finger on [startRow]'s [column]. */
    class Placed(val x: Int, val y: Int, val rows: List<IntArray>, val startRow: Int, val column: Int, private val keyWidth: Int, private val keyHeight: Int) {
        val first: Int get() = rows[startRow][column]

        internal fun focus(below: Float, at: Float = Float.NaN, aboveAt: Float = Float.NaN) =
            PopupFocus(rows, startRow, column, keyWidth * PopupFocus.STEP, keyHeight * PopupFocus.STEP, below, at, aboveAt)
    }

    /**
     * A long press's [count] keys.
     * @param outer empty: not laid out yet
     * @param lift how far above the trigger's top the popup's bottom is
     * @param split where the keys set apart start: drawn in rows of their own above the others
     * @param inRow the key's own among those before [split] (one row): in focus first, the rest round it; -1, the first
     */
    class Keys(private val outer: Box, private val trigger: Box, private val keyHeight: Int, private val lift: Int, count: Int, split: Int, private val inRow: Int) {

        // each group's first index, size and rows from the bottom. A row of the key's own alone (九键's 1) goes
        // in with the rest, which fill their rows (10 as 5×2, not 9 with a gap over a lone 1)
        private val ownRow = inRow >= 0 && !(split == 1 && count > 1)
        private val groups: List<IntRange> = (if (ownRow || inRow < 0) split else count).coerceIn(0, count).let { at ->
            listOf(0 until at, at until count).filter { !it.isEmpty() }
        }

        val columns: Int
        private val groupRows: List<Int>

        init {
            // up to 5 a row, rows as even as may be; round() left fewer slots than entries for 13, 17, 21… entries
            val evenly = groups.drop(if (ownRow) 1 else 0).maxOfOrNull { ceilDiv(it.count(), ceilDiv(it.count(), ROW)) } ?: 0
            // the rest no narrower than they would be (a key of one letter would stack its symbols one a row)
            var c = if (ownRow) maxOf(groups[0].count(), evenly) else evenly
            fun rowsOf(c: Int) = groups.map { ceilDiv(it.count(), c) }
            // rows too tall for the room above the key (16 items in landscape): wider rows till they fit
            val above = if (outer.isEmpty) Int.MAX_VALUE else trigger.top - outer.top - lift
            while (rowsOf(c).sum() * keyHeight > above && c < count) c++
            columns = c
            groupRows = rowsOf(c)
        }

        /** What its keys share, for the engine to size them. */
        val room: Int? get() = if (outer.isEmpty) null else outer.width

        /**
         * [x][Placed.x] made up of 2 parts: from the trigger's left to its centred key's, and from the left-most column to the
         * one in focus; by the screen's edge the key's own at that end, and moved in where keys wider than the trigger at an
         * edge would leave the outer bounds. All the rows are above [lift]:
         *
         * ```
         *                    c───┬───┬───┐
         *                    │   │ 4 │ 5 │
         *                    ├───┼───┼───┤
         *                    │ 3 │ 1 │ 2 │
         *                    └───┴───┴───┘ ─┐lift
         *                        o──┐      ─┘
         *                        │a │
         *                        └──┘
         * ```
         * o: the trigger's top left; c: the popup's. [opensOn]: the key under the finger, its group's first row in focus; -1 as
         * [inRow] says.
         */
        fun place(keyWidth: Int, opensOn: Int): Placed {
            val column = firstColumn(columns, keyWidth, outer, trigger)
            val centred = (trigger.width - keyWidth) / 2 - keyWidth * column
            val x = if (outer.isEmpty) centred else (trigger.left + centred).coerceIn(outer.left, outer.right - columns * keyWidth) - trigger.left
            val order = columnOrder(columns, column)
            val rows = groups.flatMapIndexed { g, group ->
                // each group round the column in focus, nearest first, its own key first (PopupFocus.ownFirst)
                val own = if (opensOn in group) opensOn - group.first else if (g == 0) inRow else -1
                val priority = if (own >= 0) PopupFocus.ownFirst(group.count(), own) else null
                List(groupRows[g]) { r ->
                    IntArray(columns) { col ->
                        val at = r * columns + order[col]
                        val index = group.first + (priority?.getOrNull(at) ?: at)
                        if (index <= group.last) index else -1
                    }
                }
            }
            val startRow = groups.indexOfFirst { opensOn in it }.takeIf { it >= 0 }?.let { g -> groupRows.take(g).sum() } ?: 0
            return Placed(x, -lift - keyHeight * rows.size, rows, startRow, column, keyWidth, keyHeight)
        }

        /** Cancelled below the key's bottom edge, in the popup's coordinates ([Placed.y] up). */
        fun focus(placed: Placed): PopupFocus = placed.focus(trigger.height.toFloat(), at = (trigger.height - placed.y).toFloat())
    }

    /**
     * A menu's row of [count] cells, its top [lift] above the trigger's. [start]: its cells stay where they are, that one over the
     * finger ([at]: the row's left and top; null just over the key). Opened by a swipe up, the finger already above the key: back
     * down onto the key cancels it; opened by a swipe [down], back up onto it does.
     */
    class Menu(
        private val outer: Box, private val trigger: Box, private val cellWidth: Int, private val cellHeight: Int, private val count: Int, private val lift: Int,
        private val start: Int? = null, private val at: EditMenuLayout.Spot? = null, private val down: Boolean = false,
    ) {
        fun place(): Placed {
            val column = start ?: firstColumn(count, cellWidth, outer, trigger)
            val x = when {
                at != null -> at.left - trigger.left
                start != null -> EditMenuLayout.rowLeft((trigger.left + trigger.right) shr 1, cellWidth, outer.left, outer.right, count, start) - trigger.left
                else -> (trigger.width - cellWidth) / 2 - cellWidth * column
            }
            val order = if (start != null) IntArray(count) { it } else columnOrder(count, column)
            return Placed(x, at?.let { it.top - trigger.top } ?: -lift, listOf(order), 0, column, cellWidth, cellHeight)
        }

        /** As a long press's keys pick. Opened down: a finger going on down from a swipe down is no going back. Else a fixed one's edge is the key's top, the finger above it as it opens. */
        fun focus(placed: Placed): PopupFocus =
            if (down) placed.focus(Float.POSITIVE_INFINITY, aboveAt = (trigger.height - placed.y).toFloat())
            else placed.focus(trigger.height.toFloat(), at = ((if (start != null) 0 else trigger.height) - placed.y).toFloat())
    }

    private val Box.isEmpty get() = left >= right || top >= bottom

    private fun ceilDiv(a: Int, b: Int) = (a + b - 1) / b

    /**
     * The one nearest the middle that leaves every column inside [outer], else the one past them least: keys wider
     * than the trigger may leave none that fits, and [Keys] moves itself in. Bounds not laid out yet: the middle one.
     */
    private fun firstColumn(count: Int, width: Int, outer: Box, trigger: Box): Int {
        val middle = (count - 1) / 2
        // every column is past empty bounds, and the search took one at the right: the popup opened left of the key
        if (outer.isEmpty) return middle
        val keyLeft = trigger.left + (trigger.width - width) / 2
        val leftSpace = keyLeft - outer.left
        val rightSpace = outer.right - (keyLeft + width)
        // not a column at a time: that loop never ended for keys of no width
        return (0 until count).minWith(
            compareBy<Int> { maxOf(width * it - leftSpace, width * (count - it - 1) - rightSpace, 0) }.thenBy { abs(it - middle) }
        )
    }

    /** Priority: centre, right, left (`6 4 2 0 1 3 5`), a place past an end skipped (`3 2 1 0`, `0 1 2 3`). */
    private fun columnOrder(count: Int, first: Int) = IntArray(count).also {
        var order = 0
        it[first] = order++
        for (i in 1 until count * 2) {
            val next = first + if (i % 2 == 0) -(i / 2) else (i + 1) / 2
            if (next in 0 until count) it[next] = order++
        }
    }

    /** The preview bubble's left and top: centred and kept inside the keyboard (a table's roots over A were wider than the half of it left of A), its bottom on the key's border's, [gap] up. */
    fun previewAt(key: Box, width: Int, height: Int, gap: Int, keyboard: Int): Pair<Int, Int> {
        val left = (key.left + key.right - width) / 2
        return (if (keyboard > width) left.coerceIn(0, keyboard - width) else left) to key.bottom - height - gap
    }

    /** How long still to show a bubble last shown [since] ms ago as its key lifts; 0 or less: gone now. */
    fun previewLeft(since: Long): Long = PREVIEW_MS - since

    /** One sooner after the last than its motion takes does not move (as a key typed fast). */
    fun previewMoves(since: Long, appearMs: Int?, goingMs: Int?): Boolean = since >= maxOf(appearMs ?: 0, goingMs ?: 0)

    /**
     * Those set apart are [mapped], shown as the engine will type them, as a Preset's are; so is a mark in
     * the row before them (the 14 keys' corner). Letters and digits are as they are.
     */
    fun labels(items: Array<String>, symbolsFrom: Int, asIs: Boolean, mapped: (String) -> String): Array<String> =
        Array(items.size) {
            val maps = !asIs && (it >= symbolsFrom || items[it].none(Char::isLetterOrDigit))
            if (maps) mapped(items[it]) else items[it]
        }

    /** One character goes through fcitx like any key; anything longer (a word, or "Tab") is committed as text. */
    fun typesAsKey(item: String): Boolean = item.codePointCount(0, item.length) == 1

    private const val ROW = 5
    private const val PREVIEW_MS = 100L
}
