/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.input.keyboard.CodeRowHeight
import org.fcitx.fcitx5.android.input.keyboard.ImKeyboards
import org.fcitx.fcitx5.android.input.keyboard.KeyboardHeightCap
import org.fcitx.fcitx5.android.input.keyboard.KeyboardSizes

/** The code row's and the keyboard's sizes by the board crate's `code_row` and `keyboard_sizes`; on any thread. */
object RustCodeRowHeight {
    private fun of(op: Int, layout: ImKeyboards.Layout, floats: Boolean = false) =
        KeyPolicyDoor.figures(op, layout.ordinal.toDouble(), figure(floats), 0.0)?.get(0)?.toInt()

    /** Thin where the library did not load, as the keyboard is then the full one. */
    fun keyboardDp(layout: ImKeyboards.Layout, floats: Boolean): Int = of(6, layout, floats) ?: if (floats) 0 else CodeRowHeight.THIN_DP

    fun stripDp(layout: ImKeyboards.Layout): Int = of(7, layout) ?: CodeRowHeight.FLOAT_DP

    fun showsStrip(layout: ImKeyboards.Layout): Boolean = of(8, layout) == 1
}

/** [KeyboardSizes]' sums. Where the library did not load, the plain keyboard of the settings' own numbers. */
class RustKeyboardSizes(private val sizes: KeyboardSizes) {
    private fun of(op: Int, a: Double = 0.0, b: Double = 0.0, c: Double = 0.0, d: Double = 0.0): Double? = all(op, a, b, c, d)?.get(0)

    private fun all(op: Int, a: Double, b: Double, c: Double, d: Double = 0.0): DoubleArray? {
        val (height, side, bottom) = Triple(sizes.height, sizes.sidePadding, sizes.bottomPadding)
        val theme = sizes.theme
        return KeyPolicyDoor.figures(
            op, figure(height.follow), height.portrait.toDouble(), height.landscape.toDouble(),
            figure(side.follow), side.portrait.toDouble(), side.landscape.toDouble(),
            figure(bottom.follow), bottom.portrait.toDouble(), bottom.landscape.toDouble(), figure(sizes.bottomFlush),
            theme.height?.portrait ?: Double.NaN, theme.height?.landscape ?: Double.NaN,
            theme.sidePadding?.portrait ?: Double.NaN, theme.sidePadding?.landscape ?: Double.NaN,
            theme.bottomPadding?.portrait ?: Double.NaN, theme.bottomPadding?.landscape ?: Double.NaN,
            sizes.bottomOver.first.toDouble(), sizes.bottomOver.second.toDouble(), a, b, c, d,
        )
    }

    private fun plain(setting: KeyboardSizes.Setting, landscape: Boolean) = if (landscape) setting.landscape else setting.portrait

    fun heightPx(screen: Int, landscape: Boolean, density: Float, large: Boolean): Int =
        of(9, screen.toDouble(), figure(landscape), density.toDouble(), figure(large))?.toInt() ?: (screen * plain(sizes.height, landscape) / PERCENT)

    fun percentHeightPx(screen: Int, width: Int, landscape: Boolean): Int =
        of(10, screen.toDouble(), width.toDouble(), figure(landscape))?.toInt() ?: (screen * plain(sizes.height, landscape) / PERCENT)

    fun sidePaddingDp(landscape: Boolean): Double = of(11, figure(landscape)) ?: plain(sizes.sidePadding, landscape).toDouble()

    fun bottomPaddingDp(landscape: Boolean): Double = of(12, figure(landscape)) ?: plain(sizes.bottomPadding, landscape).toDouble()

    /** Px kept under the keys: in the place of the system's [bar] under the window, and over that. */
    fun bottomPx(landscape: Boolean, bar: Int, density: Float): Pair<Int, Int> =
        all(100, figure(landscape), bar.toDouble(), density.toDouble())?.let { it[0].toInt() to it[1].toInt() }
            ?: ((if (sizes.bottomFlush) 0 else bar) to (plain(sizes.bottomPadding, landscape) * density).toInt())

    /** The keys' distance from the screen's edge now, dp, over a [bar] in dp: where 自己调 starts. */
    fun fromEdgeDp(landscape: Boolean, bar: Double): Int = of(101, figure(landscape), bar)?.toInt() ?: plain(sizes.bottomPadding, landscape)

    /** What a way up keeps over the system's bar when 自己调 is kept without its slider moved, -1 where it is placed from the edge. */
    fun keptOverDp(landscape: Boolean): Int = of(103, figure(landscape))?.toInt() ?: -1

    fun flush(landscape: Boolean): Boolean = of(13, figure(landscape))?.let { it != 0.0 } ?: sizes.bottomFlush

    val compact: Boolean get() = of(14) == 1.0

    companion object {
        private const val PERCENT = 100

        /** 底部边距's list: 跟随主题, 贴底, 自己调, then from [OLD_STEP] 无, 少, 多, which only older versions stored. */
        const val OWN = 2
        const val OLD_STEP = 3

        fun bottomChoice(follow: Boolean, portrait: Int, landscape: Int, flush: Boolean, over: Pair<Int, Int> = -1 to -1): Int =
            KeyPolicyDoor.figures(102, figure(follow), portrait.toDouble(), landscape.toDouble(), figure(flush), over.first.toDouble(), over.second.toDouble())?.get(0)?.toInt() ?: 0

        @Suppress("LongParameterList")
        fun keysHeight(
            requested: Int, available: Int, barsHeight: Int, bottomPadding: Int, handleHeight: Int = 0, rows: Double = KeyboardHeightCap.DEFAULT_ROWS,
            density: Float = 1f,
        ): Int = KeyPolicyDoor.figures(
            15, requested.toDouble(), available.toDouble(), barsHeight.toDouble(), bottomPadding.toDouble(), handleHeight.toDouble(), rows, density.toDouble(),
        )?.get(0)?.toInt() ?: requested

        /** The keyboard's room under the [statusBar], above the navigation keys. */
        fun room(displayHeight: Int, statusBar: Int, imeNav: Int, flush: Boolean): Int =
            KeyPolicyDoor.figures(16, displayHeight.toDouble(), statusBar.toDouble(), imeNav.toDouble(), figure(flush))?.get(0)?.toInt() ?: (displayHeight - statusBar - imeNav)
    }
}

/** 选输入法's cells by the board crate's `finger_menu`: the methods shown (更多… after them), where the finger starts, the current one's place. */
class RustInputMethodMenu private constructor(val methods: List<String>, val start: Int, val current: Int?) {
    companion object {
        /** The finger on [toward] (where 🌐 goes now); 更多… alone where the library did not load. */
        fun of(enabled: List<String>, current: String, fit: Int, toward: String? = null): RustInputMethodMenu = KeyPolicyDoor.ask(64) {
            text(current).number(fit).texts(enabled).text(toward)
        }?.run {
            val start = number()
            val at = number().takeIf { it >= 0 }
            RustInputMethodMenu(all { text()!! }, start, at)
        } ?: RustInputMethodMenu(emptyList(), 0, null)
    }
}
