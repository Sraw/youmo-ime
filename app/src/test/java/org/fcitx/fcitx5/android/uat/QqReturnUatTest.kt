/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import android.view.inputmethod.EditorInfo
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.core.FcitxKeyMapping
import org.fcitx.fcitx5.android.core.KeyStates
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.host.HostEvent
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** 回车键直接发送 in QQ's boxes, declared as QQ 9.3.75 did on a phone with its own 回车发送 off. */
@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi")
class QqReturnUatTest {

    private val prefs get() = AppPrefs.getInstance().keyboard
    private var h: KeyboardHarness? = null

    @Before
    fun on() = prefs.enterSends.setValue(true)

    @After
    fun off() {
        prefs.enterSends.setValue(false)
        h?.close()
    }

    private fun box(inputType: Int, imeOptions: Int) =
        KeyboardHarness(im = KeyboardHarness.PINYIN).also { h = it }.start(inputType, imeOptions, packageName = "com.tencent.mobileqq")

    /** Tapped, then given back as the host gives back a key no input method took. */
    private fun KeyboardHarness.tapReturn(label: Int) {
        tap(describedKey(service.getString(label)))
        emit(HostEvent.Key(FcitxKeyMapping.FcitxKey_Return, KeyStates.Virtual.states.toInt(), 0, false, 0))
    }

    @Test
    @Uat("KB-470")
    fun theChatBoxSendsByActionAndHoldingBreaksTheLine() {
        val h = box(0xa0001, 0x44000006)
        val done = mutableListOf<Int>()
        h.field.setOnEditorActionListener { _, action, _ -> done += action; true }
        h.press(h.describedKey(h.service.getString(R.string.a11y_key_action_send)))
        h.after(prefs.longPressDelay.getValue() + 100L)
        h.release()
        h.after(100)
        assertEquals("\n", h.field.text.toString())
        assertEquals(emptyList<Int>(), done)
        h.tapReturn(R.string.a11y_key_action_send)
        assertEquals(listOf(EditorInfo.IME_ACTION_SEND), done)
        assertEquals("\n", h.field.text.toString())
    }

    @Test
    @Uat("KB-470")
    fun aQzonePostKeepsItsNewLine() {
        val h = box(0x20001, 0x48000006)
        h.tapReturn(R.string.a11y_key_enter)
        assertEquals("\n", h.field.text.toString())
    }
}
