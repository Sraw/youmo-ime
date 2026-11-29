/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.bar.ui.idle

import android.view.View
import android.view.ViewGroup
import android.widget.HorizontalScrollView
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.Uat
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config

/** A password manager's chips scroll under the finger, with no scrollbar under them to take for a slider. */
@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi")
class InlineSuggestionsUiTest {

    private fun View.tree(): List<View> = listOf(this) + ((this as? ViewGroup)?.let { g -> (0 until g.childCount).flatMap { g.getChildAt(it).tree() } } ?: emptyList())

    @Test
    @Uat("TB-90")
    fun theChipsStripHasNoScrollbar() {
        val views = InlineSuggestionsUi(RuntimeEnvironment.getApplication()).root.tree()
        assertEquals(1, views.filterIsInstance<HorizontalScrollView>().size)
        assertTrue("no view under the chips draws a scrollbar", views.none { it.isHorizontalScrollBarEnabled || it.isVerticalScrollBarEnabled })
    }
}
