/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.candidates.floating

import android.content.Context
import android.content.ContextWrapper
import android.graphics.drawable.Drawable
import android.view.LayoutInflater
import android.view.View
import android.view.ViewGroup
import androidx.recyclerview.widget.RecyclerView
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.core.CandidateWord
import org.fcitx.fcitx5.android.data.theme.TestThemes
import org.fcitx.fcitx5.android.host.HostEvent
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
class PagedCandidatesUiTest {

    // Splitties' recyclerView inflates a scrollbars layout :app's unit tests lack (isIncludeAndroidResources)
    private class PlainRecyclerViews(base: Context) : ContextWrapper(base) {
        private val inflater = object : LayoutInflater(this) {
            override fun cloneInContext(newContext: Context): LayoutInflater = this
            override fun inflate(resource: Int, root: ViewGroup?, attachToRoot: Boolean): View =
                RecyclerView(this@PlainRecyclerViews)
        }

        override fun getSystemService(name: String): Any? =
            if (name == LAYOUT_INFLATER_SERVICE) inflater else super.getSystemService(name)
    }

    @Test
    // View.hasOnLongClickListeners is API 30: the check's, not the code's
    @Config(sdk = [35], application = FcitxApplication::class)
    fun aRecycledCandidateHoldsNeitherItsTapNorItsLongPress() {
        val ui = PagedCandidatesUi(
            PlainRecyclerViews(RuntimeEnvironment.getApplication()), TestThemes.PixelDark, {},
            onCandidateClick = { _, _ -> }, onCandidateAction = { _, _, _ -> }, onPrevPage = {}, onNextPage = {}
        )
        val data = HostEvent.Paged(
            listOf(CandidateWord("1", "你", "")), 0, hasPrev = false, hasNext = false
        )
        ui.update(data, FloatingCandidatesOrientation.Horizontal)
        @Suppress("UNCHECKED_CAST")
        val adapter = ui.root.adapter as RecyclerView.Adapter<PagedCandidatesUi.UiHolder>
        val holder = adapter.createViewHolder(ui.root, adapter.getItemViewType(0))
        adapter.bindViewHolder(holder, 0)
        assertTrue(holder.itemView.hasOnLongClickListeners())
        adapter.onViewRecycled(holder)
        assertFalse(holder.itemView.hasOnClickListeners())
        assertFalse(holder.itemView.hasOnLongClickListeners())
    }

    // the first is what space commits, the cursor's: the cursor moved past it leaves it plain, no 首选加底色 block on it
    @Test
    @Uat("KB-131")
    @Config(application = FcitxApplication::class)
    fun theWindowsFirstIsItsCursors() {
        val ui = PagedCandidatesUi(
            PlainRecyclerViews(RuntimeEnvironment.getApplication()), TestThemes.PixelDark, {},
            onCandidateClick = { _, _ -> }, onCandidateAction = { _, _, _ -> }, onPrevPage = {}, onNextPage = {}
        )
        val words = listOf(CandidateWord("1", "你", ""), CandidateWord("2", "呢", ""))
        @Suppress("UNCHECKED_CAST")
        fun backgrounds(cursor: Int): List<Drawable?> {
            ui.update(HostEvent.Paged(words, cursor, hasPrev = false, hasNext = false), FloatingCandidatesOrientation.Horizontal)
            val adapter = ui.root.adapter as RecyclerView.Adapter<PagedCandidatesUi.UiHolder>
            return words.indices.map { i -> adapter.createViewHolder(ui.root, 0).also { adapter.bindViewHolder(it, i) }.itemView.background }
        }
        val moved = backgrounds(1)
        assertNull("past the cursor: plain", moved[0])
        assertNotNull("the cursor's: selected", moved[1])
        val none = backgrounds(-1)
        assertEquals("nothing space commits: none", listOf<Drawable?>(null, null), none)
    }
}
