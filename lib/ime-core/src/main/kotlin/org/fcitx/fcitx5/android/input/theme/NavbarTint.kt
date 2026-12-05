/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.theme

/** The navigation bar under a docked keyboard where the system, not the keyboard, paints it. */
object NavbarTint {

    private const val VANILLA_ICE_CREAM = 35

    /**
     * Whether the system paints the bar under the keys itself, so it is given their colour. One UI 7 does without
     * saying so; another system shows it by the bar being there while the keyboard's window has no room under it.
     */
    fun systemPaints(sdk: Int, oneUi: Boolean, barShown: Boolean, barRoomUnderKeys: Boolean): Boolean =
        sdk >= VANILLA_ICE_CREAM && oneUi || barShown && !barRoomUnderKeys

    /**
     * What the keys are over: the keyboard's [board] colour, or with a picture (null) its bottom row as shown, till
     * it is read the theme's dark of it ([background]).
     */
    fun base(board: Int?, pictureBottom: Int?, background: Int): Int = board ?: pictureBottom ?: background

    /** What is under the bar: the theme's own `navbar` wins; else what the keys end on, their fill's bottom edge ([keysBottom]), over [base]. */
    fun color(themeNavbar: Int?, keysBottom: Int?, base: Int): Int = themeNavbar ?: over(keysBottom, base)

    /**
     * Laid over the base under the keys' canvas (their bottom padding, the bar's room), so the fill they end on goes on
     * to the screen's edge: null where the base, [board] (null: a picture), shows that already.
     */
    fun underKeys(keysBottom: Int?, board: Int?): Int? = keysBottom?.takeUnless { it == board }

    /** The bar's room: the theme's own colour first. */
    fun strip(themeNavbar: Int?, keysBottom: Int?, board: Int?): Int? = themeNavbar ?: underKeys(keysBottom, board)

    // as seen over an opaque base: a bar the system paints has no alpha
    private fun over(top: Int?, under: Int): Int {
        val a = (top ?: return under) ushr ALPHA
        if (a == BYTE) return top
        fun mix(shift: Int) = ((top shr shift and BYTE) * a + (under shr shift and BYTE) * (BYTE - a) + BYTE / 2) / BYTE shl shift
        return (BYTE shl ALPHA) or mix(RED) or mix(GREEN) or mix(0)
    }

    /** The picture's pixels on the board's bottom edge, laid as [PictureWindow.centerCrop]: its row and its columns. */
    fun bottomRow(picWidth: Int, picHeight: Int, boardWidth: Int, boardHeight: Int): Row {
        val p = PictureWindow.centerCrop(picWidth, picHeight, boardWidth.toFloat(), boardHeight.toFloat())
        val from = (-p.dx / p.scale).toInt().coerceIn(0, picWidth - 1)
        val to = ((boardWidth - p.dx) / p.scale).toInt().coerceIn(from + 1, picWidth)
        val y = ((boardHeight - p.dy) / p.scale).toInt() - 1
        return Row(y.coerceIn(0, picHeight - 1), from, to - from)
    }

    data class Row(val y: Int, val x: Int, val width: Int)

    /** Their mean, each as much as it is opaque, darkened as the picture is to [brightness]%; opaque. Null: none seen. */
    fun average(pixels: IntArray, brightness: Int): Int? {
        var r = 0L
        var g = 0L
        var b = 0L
        var a = 0L
        for (c in pixels) {
            val alpha = (c ushr ALPHA).toLong()
            r += (c shr RED and BYTE) * alpha
            g += (c shr GREEN and BYTE) * alpha
            b += (c and BYTE) * alpha
            a += alpha
        }
        if (a == 0L) return null
        val keep = brightness.coerceIn(0, PERCENT)
        fun mean(sum: Long) = (sum / a * keep / PERCENT).toInt()
        return (BYTE shl ALPHA) or (mean(r) shl RED) or (mean(g) shl GREEN) or mean(b)
    }

    private const val PERCENT = 100
    private const val BYTE = 0xFF
    private const val ALPHA = 24
    private const val RED = 16
    private const val GREEN = 8
}
