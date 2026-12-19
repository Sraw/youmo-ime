/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import android.text.InputType
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.core.EngineNotices
import org.fcitx.fcitx5.android.core.InputMethodEntry
import org.fcitx.fcitx5.android.host.HostEvent
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.utils.appContext
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** The one notice that a table's order changed with the upgrade; whom and where it is due is the engine's (old_order.rs). */
@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi")
class OrderNoticeUatTest {

    private val h = KeyboardHarness()
    private val said = listOf(appContext.getString(R.string.order_changed))

    @After
    fun tearDown() {
        h.close()
        EngineNotices.forgetToldOnce()
    }

    @Test
    @Uat("TBL-110")
    fun theChangedOrderIsSaidAsTheKeyboardShowsAndNotAgain() {
        h.api.orderNotice = true
        h.start()
        h.idle()
        assertEquals(said, h.noticeTexts())
        h.after(9_000)
        assertEquals(emptyList<String>(), h.noticeTexts())
        h.another()
        h.idle()
        assertEquals(emptyList<String>(), h.noticeTexts())
    }

    @Test
    @Uat("TBL-110")
    fun theChangedOrderIsSaidAsItsInputMethodIsChosen() {
        h.start()
        h.idle()
        assertEquals(emptyList<String>(), h.noticeTexts())
        h.api.orderNotice = true
        h.emit(HostEvent.InputMethodChanged(InputMethodEntry("engine-wubi", "五笔", "", "五", "zh_CN")))
        h.idle()
        assertEquals(said, h.noticeTexts())
    }

    // the engine, loading as the keyboard showed, answered for the field before
    @Test
    @Uat("TBL-110")
    fun theChangedOrderDueAsThePasswordIsTypedWaitsForTheNextField() {
        h.api.orderNotice = true
        h.start(inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_PASSWORD)
        h.idle()
        assertEquals(emptyList<String>(), h.noticeTexts())
        assertTrue(h.api.orderNotice)
        h.restart(InputType.TYPE_CLASS_TEXT)
        h.idle()
        assertEquals(said, h.noticeTexts())
        assertFalse(h.api.orderNotice)
    }
}
