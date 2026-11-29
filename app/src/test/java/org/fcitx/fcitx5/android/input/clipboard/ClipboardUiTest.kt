/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.clipboard

import android.view.View
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.data.theme.ThemeManager
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import splitties.dimensions.dp

@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi")
class ClipboardUiTest {

    // a tab at its maxWidth gives no room as its padding shrinks: the other's sides give it all, the lock kept in
    @Test
    fun aTabAtItsMaxWidthLeavesTheOtherToMakeRoomForTheLock() {
        val ctx = RuntimeEnvironment.getApplication()
        val ui = ClipboardUi(ctx, ThemeManager.activeTheme)
        ui.recentTab.text = "Recently copied entries of the clipboard"
        val bar = ui.extension
        val height = View.MeasureSpec.makeMeasureSpec(ctx.dp(40), View.MeasureSpec.EXACTLY)
        fun on(width: Int) {
            bar.measure(View.MeasureSpec.makeMeasureSpec(width, View.MeasureSpec.EXACTLY), height)
            bar.layout(0, 0, width, ctx.dp(40))
        }
        on(ctx.dp(2000))
        val full = ui.favoritesTab.paddingLeft
        val capped = ui.recentTab.measuredWidth
        assertTrue("capped at its maxWidth: $capped", capped == ui.recentTab.maxWidth)
        val words = ui.favoritesTab.measuredWidth - 2 * full
        val buttons = listOf(ui.searchButton, ui.deleteAllButton, ui.lockButton).sumOf { it.measuredWidth }
        // room for the favourites' tab at half its padding, as the capped one cannot shrink
        val width = capped + words + full + buttons
        on(width)
        assertTrue("the lock in: ${ui.lockButton.right} of $width", ui.lockButton.right <= width)
        assertTrue("its words whole: ${ui.favoritesTab.width}", ui.favoritesTab.width >= words)
    }
}
