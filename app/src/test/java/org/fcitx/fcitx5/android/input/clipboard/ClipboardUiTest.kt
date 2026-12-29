/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.clipboard

import android.app.Activity
import android.os.Looper
import android.view.View
import android.view.ViewGroup
import android.widget.TextView
import androidx.recyclerview.widget.LinearLayoutManager
import androidx.recyclerview.widget.RecyclerView
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.data.theme.ThemeManager
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.Shadows.shadowOf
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

    // the ⏎ comes in the space's room: the tabs and the buttons after it stay where they were
    @Test
    fun theEnterKeyMovesNoOtherButton() {
        val ctx = RuntimeEnvironment.getApplication()
        val ui = ClipboardUi(ctx, ThemeManager.activeTheme)
        val bar = ui.extension
        fun places(enter: Boolean, room: Boolean = true, width: Int = ctx.dp(393)): List<Int> {
            ui.showLock(shown = true, locked = enter, enter = enter, enterRoom = room)
            bar.measure(View.MeasureSpec.makeMeasureSpec(width, View.MeasureSpec.EXACTLY), View.MeasureSpec.makeMeasureSpec(ctx.dp(40), View.MeasureSpec.EXACTLY))
            bar.layout(0, 0, width, ctx.dp(40))
            return listOf(ui.recentTab, ui.favoritesTab, ui.searchButton, ui.deleteAllButton, ui.lockButton).flatMap { listOf(it.left, it.right) }
        }
        val narrow = ctx.dp(300)
        for (width in listOf(ctx.dp(393), narrow)) {
            val without = places(false, width = width)
            assertEquals(View.GONE, ui.enterButton.visibility)
            assertEquals(without, places(true, width = width))
            assertEquals(View.VISIBLE, ui.enterButton.visibility)
            assertTrue("before the search: ${ui.enterButton.right}", ui.enterButton.right <= ui.searchButton.left)
        }
        // a field of one line, where it never comes: no room kept, a narrow bar's tabs keep their sides
        places(false, width = narrow)
        val squeezed = ui.favoritesTab.width
        places(false, room = false, width = narrow)
        assertTrue("one line: ${ui.favoritesTab.width} wider than $squeezed", ui.favoritesTab.width > squeezed)
    }

    // the list takes a card out while the page's fade is still to start: left in the fade, it had a parent once the list wanted it back
    @Test
    fun aCardTakenOutAsThePageIsShownAgainHasNoOtherParent() {
        val activity = Robolectric.buildActivity(Activity::class.java).setup().get()
        val ui = ClipboardUi(activity, ThemeManager.activeTheme)
        ui.recentList.layoutManager = LinearLayoutManager(activity)
        ui.recentList.adapter = object : RecyclerView.Adapter<RecyclerView.ViewHolder>() {
            override fun onCreateViewHolder(parent: ViewGroup, viewType: Int) =
                object : RecyclerView.ViewHolder(TextView(activity).apply { text = "card" }) {}
            override fun onBindViewHolder(holder: RecyclerView.ViewHolder, position: Int) = Unit
            override fun getItemCount() = 5
        }
        activity.setContentView(ui.root)
        shadowOf(Looper.getMainLooper()).idle()
        ui.show(ClipboardPage.Recent, ClipboardShows.Empty)
        shadowOf(Looper.getMainLooper()).idle()
        // as the list, then the list again after a page more is read
        repeat(2) {
            ui.show(ClipboardPage.Recent, ClipboardShows.List)
            val card = ui.recentList.getChildAt(0) ?: error("no card")
            ui.recentList.removeView(card)
            ui.root.viewTreeObserver.dispatchOnPreDraw()
            assertNull("$it: ${card.parent}", card.parent)
            ui.recentList.addView(card, 0)
        }
    }
}
