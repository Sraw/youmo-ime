/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.candidates.horizontal

import android.app.Activity
import android.os.Looper
import android.widget.FrameLayout
import androidx.recyclerview.widget.LinearLayoutManager
import androidx.recyclerview.widget.RecyclerView
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.core.CandidateWord
import org.fcitx.fcitx5.android.data.theme.TestThemes
import org.fcitx.fcitx5.android.input.candidates.CandidateViewHolder
import org.fcitx.fcitx5.android.input.candidates.SceneBar
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class)
class HorizontalCandidateViewAdapterTest {

    // one-handed or floating: a long candidate is cut anew for the bar's new width without waiting for a key
    @Test
    @GraphicsMode(GraphicsMode.Mode.NATIVE)
    fun aLongCandidateIsCutAnewWhenTheBarIsResized() {
        val activity = Robolectric.buildActivity(Activity::class.java).setup().get()
        val adapter = HorizontalCandidateViewAdapter(TestThemes.PixelDark, SceneBar.of(activity, TestThemes.PixelDark))
        val bar = RecyclerView(activity).apply {
            layoutManager = LinearLayoutManager(activity, RecyclerView.HORIZONTAL, false)
            itemAnimator = null
            this.adapter = adapter
        }
        activity.setContentView(FrameLayout(activity).apply { addView(bar, FrameLayout.LayoutParams(600, 100)) })
        val long = "今天晚上我们一起去海边看星星然后吃烧烤"
        adapter.updateCandidates(listOf(CandidateWord("", "你", ""), CandidateWord("", long, "")), 2)
        fun shownAt(width: Int): String {
            bar.layoutParams = bar.layoutParams.apply { this.width = width }
            shadowOf(Looper.getMainLooper()).idle()
            return (bar.findViewHolderForAdapterPosition(1) as CandidateViewHolder).ui.drawnText.toString()
        }
        val cut = shownAt(600)
        assertTrue(cut, cut.endsWith("…"))
        assertEquals(long, shownAt(100_000))
        assertEquals(cut, shownAt(600))
    }
}
