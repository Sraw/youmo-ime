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
import org.fcitx.fcitx5.android.core.FormattedText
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

/** 回车键直接发送 in the boxes of QQ 9.3.75, WeChat 8.0.80 and Telegram 13.4.6, as they declared them on a phone. */
@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi")
class ChatReturnUatTest {

    private val prefs get() = AppPrefs.getInstance().keyboard
    private var h: KeyboardHarness? = null
    private val done = mutableListOf<Int>()

    @Before
    fun on() = prefs.enterSends.setValue(true)

    @After
    fun off() {
        prefs.enterSends.setValue(false)
        h?.close()
    }

    private fun box(app: String, inputType: Int, imeOptions: Int, content: Int = 0): KeyboardHarness {
        h?.close()
        done.clear()
        return KeyboardHarness(im = KeyboardHarness.PINYIN).also { h = it }
            .start(inputType, imeOptions, packageName = app, contentMimeTypes = Array(content) { "image/$it" })
            // a soft Enter comes here as IME_NULL: left to the field, which types the line
            .also { it.field.setOnEditorActionListener { _, action, _ -> (action != EditorInfo.IME_NULL).also { acted -> if (acted) done += action } } }
    }

    private fun qqChat() = box(QQ, 0xa0001, 0x44000006)
    private fun weChatChat() = box(WECHAT, 0x224001, 0x40000006, content = 3)
    private fun telegramChat() = box(TELEGRAM, 0x224001, 0x50000006, content = 5)

    /** Tapped, then given back as the host gives back a key no input method took. */
    private fun KeyboardHarness.tapReturn(label: Int) {
        tap(describedKey(service.getString(label)))
        emit(HostEvent.Key(FcitxKeyMapping.FcitxKey_Return, KeyStates.Virtual.states.toInt(), 0, false, 0))
    }

    private fun sendsAndBreaksTheLineWhenHeld(h: KeyboardHarness) {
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

    private fun typesANewLine(h: KeyboardHarness) {
        h.tapReturn(R.string.a11y_key_enter)
        assertEquals("\n", h.field.text.toString())
        assertEquals(emptyList<Int>(), done)
    }

    @Test
    @Uat("KB-470")
    fun qqsChatBoxSendsByActionAndHoldingBreaksTheLine() = sendsAndBreaksTheLineWhenHeld(qqChat())

    @Test
    @Uat("KB-470")
    fun weChatsChatBoxSendsByActionAndHoldingBreaksTheLine() = sendsAndBreaksTheLineWhenHeld(weChatChat())

    @Test
    @Uat("KB-470")
    fun telegramsChatBoxSendsByActionAndHoldingBreaksTheLine() = sendsAndBreaksTheLineWhenHeld(telegramChat())

    @Test
    @Uat("KB-470")
    fun theirOtherBoxesKeepTheirNewLine() {
        typesANewLine(box(QQ, 0x20001, 0x48000006)) // a Qzone post
        typesANewLine(box(WECHAT, 0x224001, 0x40000006)) // a Moments post, a comment there
        typesANewLine(box(WECHAT, 0x2c001, 0x2000001)) // a favourites note
        typesANewLine(box(TELEGRAM, 0x224001, 0x50000006)) // a caption while picking a picture
        typesANewLine(box(TELEGRAM, 0x2ac001, 0x44000006)) // a bio
        typesANewLine(box(TELEGRAM, 0x22c001, 0x44000006)) // a new channel's description
    }

    @Test
    @Uat("KB-470")
    fun withTheSettingOffTheChatBoxesKeepTheirNewLine() {
        prefs.enterSends.setValue(false)
        typesANewLine(qqChat())
        typesANewLine(weChatChat())
        typesANewLine(telegramChat())
    }

    /** Return is the input method's while letters are typed; the key says Send again once they are gone. */
    @Test
    @Uat("KB-470")
    fun whileLettersAreTypedReturnIsNotSend() {
        for (h in sequence { yield(weChatChat()); yield(telegramChat()) }) {
            h.typed("ni")
            h.tap(h.describedKey(h.service.getString(R.string.a11y_key_enter)))
            assertEquals(emptyList<Int>(), done)
            h.typed("")
            h.describedKey(h.service.getString(R.string.a11y_key_action_send))
        }
    }

    private fun KeyboardHarness.typed(code: String) =
        emit(HostEvent.InputPanel(FormattedText(arrayOf(code), intArrayOf(0), code.length), FormattedText.Empty, FormattedText.Empty))

    private companion object {
        const val QQ = "com.tencent.mobileqq"
        const val WECHAT = "com.tencent.mm"
        const val TELEGRAM = "org.telegram.messenger"
    }
}
