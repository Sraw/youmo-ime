/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.common

import android.os.Looper
import android.view.View
import android.view.ViewGroup
import android.widget.TextView
import androidx.appcompat.app.AlertDialog
import com.google.android.material.floatingactionbutton.FloatingActionButton
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.core.InputMethodEntry
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.ui.main.settings.SettingsRoute
import org.fcitx.fcitx5.android.uat.SettingsHarness
import org.fcitx.fcitx5.android.until
import org.fcitx.fcitx5.android.utils.styledColor
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.shadows.ShadowDialog
import splitties.dimensions.dp
import java.time.Duration

/** 输入法 → ＋: a name stood closer to the description of the entry above than to its own. */
@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class, qualifiers = "zh-rCN-w393dp-h851dp-port-440dpi")
class TwoLineItemTest {

    private val addable = listOf("engine-wubi", "engine-cangjie", "engine-ziranma", "engine-erbi", "engine-stroke")

    private fun adding(test: (SettingsHarness, AlertDialog) -> Unit) = SettingsHarness().use { st ->
        st.api.availableIme = arrayOf(KeyboardHarness.PINYIN) + addable.map { InputMethodEntry(it, it, "", "", "zh_CN") }
        st.api.enabledIme = arrayOf(KeyboardHarness.PINYIN)
        st.activity
        st.open(SettingsRoute.InputMethodList)
        fun fab() = KeyboardHarness.all(st.activity.window.decorView).filterIsInstance<FloatingActionButton>().firstOrNull { it.isShown }
        until("page", step = { shadowOf(Looper.getMainLooper()).idleFor(Duration.ofMillis(100)) }) { fab() != null }
        fab()!!.performClick()
        st.idle()
        val dialog = ShadowDialog.getLatestDialog() as AlertDialog
        try {
            test(st, dialog)
        } finally {
            dialog.dismiss()
        }
    }

    private fun AlertDialog.row(at: Int): ViewGroup = (listView.adapter.getView(at, null, listView) as ViewGroup).apply {
        measure(View.MeasureSpec.makeMeasureSpec(listView.width, View.MeasureSpec.EXACTLY), View.MeasureSpec.UNSPECIFIED)
        layout(0, 0, measuredWidth, measuredHeight)
    }

    private fun ViewGroup.lines() = KeyboardHarness.all(this).filterIsInstance<TextView>().toList()

    @Test
    @Uat("ST-491")
    fun eachEntryIsARowTheNameOverItsDescription() = adding { st, dialog ->
        assertEquals(addable.size, dialog.listView.adapter.count)
        for (at in addable.indices) {
            val row = dialog.row(at)
            val (name, about) = row.lines()
            assertTrue("${name.text}: ${row.height}", row.height >= st.activity.dp(64))
            // its own description right under it, the next row's name two paddings away
            assertEquals(name.bottom, about.top)
            assertTrue(name.top >= st.activity.dp(12) && row.height - about.bottom >= st.activity.dp(12))
            assertTrue(about.textSize < name.textSize)
            assertEquals(dialog.context.styledColor(android.R.attr.textColorSecondary), about.currentTextColor)
            // one stop of a screen reader: the row
            assertFalse(KeyboardHarness.all(row).any { it.isFocusable || it.isClickable })
        }
        assertEquals(listOf("五笔", st.s(R.string.im_wubi_about)), dialog.row(0).lines().map { it.text.toString() })
    }

    @Test
    @Uat("ST-491")
    fun aTapAddsThatEntry() = adding { st, dialog ->
        val list = dialog.listView
        list.performItemClick(list.adapter.getView(4, null, list), 4, 4)
        until("added", step = { shadowOf(Looper.getMainLooper()).idleFor(Duration.ofMillis(100)) }) { st.api.enabledIme.size == 2 }
        assertEquals("engine-stroke", st.api.enabledIme.last().uniqueName)
        assertFalse(dialog.isShowing)
    }

    @Test
    @Uat("ST-491")
    fun whatDoesNotFitScrollsUnderABarThatStays() {
        RuntimeEnvironment.setQualifiers("+w851dp-h393dp-land")
        RuntimeEnvironment.setFontScale(2f)
        adding { _, dialog ->
            assertTrue(dialog.listView.canScrollVertically(1))
            assertFalse(dialog.listView.isScrollbarFadingEnabled)
            assertTrue(dialog.listView.paddingBottom > 0)
        }
    }
}
