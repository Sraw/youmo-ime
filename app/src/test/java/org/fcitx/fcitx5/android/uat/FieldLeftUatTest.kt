/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import android.text.InputType
import android.view.inputmethod.EditorInfo
import android.view.inputmethod.InputBinding
import android.view.inputmethod.InputMethod
import android.widget.TextView
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.core.FakeHostApi
import org.fcitx.fcitx5.android.core.HostApi
import org.fcitx.fcitx5.android.host.HostEvent
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** What was written by hand and not yet put in, given back by the engine's focus out once its field is left. */
@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi")
class FieldLeftUatTest {

    private val fake = FakeHostApi().apply { inputMethodEntryCached = KeyboardHarness.PINYIN }

    private var written = ""

    /** The engine's part: a focus out commits what was written. */
    private val host = object : HostApi by fake {
        override suspend fun focusOutIn() = out { fake.focusOutIn() }
        override suspend fun deactivate(uid: Int) = out { fake.deactivate(uid) }
        override suspend fun focus(focus: Boolean) = if (focus) fake.focus(true) else out { fake.focus(false) }

        private suspend fun out(focus: suspend () -> Unit) {
            focus()
            if (written.isEmpty()) return
            val text = written
            written = ""
            // the host has its own thread: by its answer the system has started the next box
            withContext(Dispatchers.Main) {}
            check(fake.events.tryEmit(HostEvent.Commit(text, -1)))
            check(fake.events.tryEmit(HostEvent.InputPanel.EMPTY))
        }
    }

    private val harness = lazy { KeyboardHarness(host = host) }
    private val h by harness

    @After
    fun close() {
        if (harness.isInitialized()) h.close()
    }

    /** Another box tapped: its input started and the one before finished in one go, the old connection closed by then. */
    private fun goTo(inputType: Int = InputType.TYPE_CLASS_TEXT, imeOptions: Int = 0, terminal: Boolean = false, fieldId: Int = SECOND) {
        h.closeConnection()
        h.start(inputType = inputType, imeOptions = imeOptions, fieldId = fieldId, terminal = terminal)
    }

    private val text get() = h.field.text.toString()
    private val offer get() = h.service.getString(R.string.left_unwritten, "人")
    private fun insert() = h.tap(
        KeyboardHarness.all(h.notice()!!.contentView).first { it is TextView && it.text == h.service.getString(R.string.left_unwritten_insert) },
    )

    @Test
    @Uat("HW-09")
    fun leftForAnotherBoxItIsOfferedThereAndGoesInOnlyByATap() {
        h.start(fieldId = FIRST)
        val left = h.field
        written = "人"
        goTo()
        assertEquals("nothing by itself", "", text)
        assertEquals("", left.text.toString())
        assertTrue(h.noticeTexts().toString(), offer in h.noticeTexts())
        insert()
        assertEquals("人", text)
        assertTrue("its notice gone", offer !in h.noticeTexts())
    }

    @Test
    @Uat("HW-09")
    fun leftAloneTheOfferGoesAndNothingIsTyped() {
        h.start(fieldId = FIRST)
        written = "人"
        goTo()
        h.advance(20_000)
        assertFalse(offer in h.noticeTexts())
        assertEquals("", text)
    }

    @Test
    @Uat("HW-09")
    fun fromOrToAPasswordAnIncognitoBoxOrATerminalItIsDropped() {
        val password = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_PASSWORD
        val incognito = EditorInfo.IME_FLAG_NO_PERSONALIZED_LEARNING
        val privates = listOf<Pair<String, (Int) -> Unit>>(
            "password" to { id -> goTo(inputType = password, fieldId = id) },
            "incognito" to { id -> goTo(imeOptions = incognito, fieldId = id) },
            "terminal" to { id -> goTo(terminal = true, fieldId = id) },
        )
        h.start(fieldId = FIRST)
        for ((name, open) in privates) {
            goTo(fieldId = FIRST)
            written = "人"
            open(SECOND)
            assertEquals("to a $name box", "" to false, text to (offer in h.noticeTexts()))
            written = "人"
            goTo(fieldId = FIRST)
            assertEquals("from a $name box", "" to false, text to (offer in h.noticeTexts()))
        }
    }

    @Test
    @Uat("HW-09")
    fun anOfferUpAsAPasswordBoxIsTappedGoes() {
        h.start(fieldId = FIRST)
        written = "人"
        goTo()
        assertTrue(offer in h.noticeTexts())
        goTo(inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_PASSWORD, fieldId = FIRST)
        assertFalse(offer in h.noticeTexts())
        assertEquals("", text)
    }

    // a web page's or Compose's boxes share one view: going from one to the next only restarts it
    @Test
    @Uat("HW-09")
    fun anotherBoxOfTheSameViewIsAnotherBox() {
        h.start(fieldId = -1) { it.setText("abc"); it.setSelection(3) }
        written = "人"
        h.field.setText("")
        h.restart(inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_WEB_EDIT_TEXT)
        assertEquals("", text)
        assertTrue(offer in h.noticeTexts())
    }

    // its input finished as the app's screen goes, the next box started a moment later
    @Test
    @Uat("HW-09")
    fun leftWithNoBoxTheNextOneOffersIt() {
        h.start(fieldId = FIRST)
        written = "人"
        h.finish()
        assertFalse(offer in h.noticeTexts())
        goTo()
        assertEquals("", text)
        assertTrue(h.noticeTexts().toString(), offer in h.noticeTexts())
        insert()
        assertEquals("人", text)
    }

    @Test
    @Uat("HW-09")
    fun leftWithNoBoxAPasswordNextDropsIt() {
        h.start(fieldId = FIRST)
        written = "人"
        h.finish()
        goTo(inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_PASSWORD)
        assertEquals("" to false, text to (offer in h.noticeTexts()))
        goTo(fieldId = FIRST)
        assertEquals("" to false, text to (offer in h.noticeTexts()))
    }

    // boxes started with no keyboard up offer nothing and drop nothing, but one of a password does
    @Test
    @Uat("HW-09")
    fun withNoKeyboardShownItWaitsFiveMinutesThroughOtherBoxesButAPassword() {
        val password = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_PASSWORD
        for ((minutes, type, offered) in listOf(
            Triple(4L, InputType.TYPE_CLASS_TEXT, true), Triple(6L, InputType.TYPE_CLASS_TEXT, false), Triple(1L, password, false),
        )) {
            h.start(fieldId = FIRST)
            written = "人"
            h.finish()
            h.service.onWindowHidden()
            for ((id, its) in listOf(SECOND to type, 3 to InputType.TYPE_CLASS_TEXT)) {
                h.service.onStartInput(EditorInfo().apply { inputType = its; fieldId = id; packageName = "app" }, false)
                h.service.onWindowHidden()
                h.idle()
            }
            h.advance(minutes * 60_000)
            h.service.onWindowShown()
            h.idle()
            assertEquals("$minutes $type", offered, offer in h.noticeTexts())
            h.advance(10_000)
        }
    }

    // after a turn the focus out waits (resizeKept): the engine ends what was written only as the app is let go
    @Test
    @Uat("HW-09")
    fun endedAsItsAppIsLetGoItStaysOutOfTheNextAppsBox() {
        (h.service.onCreateInputMethodInterface() as InputMethod).bindInput(InputBinding(null, null, 1, 0))
        h.start(fieldId = FIRST)
        h.finish()
        written = "人"
        h.service.onUnbindInput()
        goTo()
        assertEquals("", text)
        assertTrue(h.noticeTexts().toString(), offer in h.noticeTexts())
    }

    @Test
    @Uat("HW-09")
    fun theSameBoxRestartedKeepsIt() {
        h.start(fieldId = LAYOUTS)
        written = "人"
        h.restart()
        assertEquals("人", text)
        assertFalse(offer in h.noticeTexts())
    }

    @Test
    @Uat("HW-09")
    fun theKeyboardPutAwayItGoesIn() {
        h.start(fieldId = FIRST)
        written = "人"
        h.hide()
        assertEquals("人", text)
    }

    private companion object {
        const val FIRST = 1
        const val SECOND = 2

        /** A box of its own by its layout's id. */
        const val LAYOUTS = 0x7f0a0012
    }
}
