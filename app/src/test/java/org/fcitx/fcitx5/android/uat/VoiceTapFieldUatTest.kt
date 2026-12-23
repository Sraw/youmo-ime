/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import android.inputmethodservice.InputMethodService
import android.text.InputType
import android.view.ViewGroup
import android.view.inputmethod.EditorInfo
import android.widget.TextView
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.input.voice.VoiceTap
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/** A tapped talk that ends otherwise than by a stop; after each, the microphone closed once. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi")
class VoiceTapFieldUatTest : VoiceTapUat() {

    private val offer get() = h.service.getString(R.string.left_unwritten, "你好")

    // a web page's or Compose's boxes share one view: going from one to the next only restarts it
    @Test
    @Uat("VO-30")
    fun anotherBoxOfTheSameViewIsOfferedWhatOnlyTheCardShowed() {
        allowMicrophone()
        val plain = InputType.TYPE_CLASS_TEXT
        // the next box's type, whether the first is one not to be learned from, and whether it is offered
        for ((type, unlearned, offered) in listOf(Triple(plain, false, true), Triple(password, false, false), Triple(plain, true, false))) {
            h.start(fieldId = -1, imeOptions = if (unlearned) EditorInfo.IME_FLAG_NO_PERSONALIZED_LEARNING else 0) { it.setText("甲乙"); it.setSelection(0, 2) }
            tapMic()
            voice.heard("你好")
            h.advance(100)
            assertTrue(shown().toString(), "你好" in shown())
            h.field.setText("")
            h.field.imeOptions = 0
            h.restart(inputType = type)
            assertEquals("$type $unlearned", "", text())
            h.advance(500)
            assertEquals("$type $unlearned", "" to offered, text() to (offer in h.noticeTexts()))
            if (!offered) continue
            h.tap(insertButton())
            assertEquals("你好", text())
        }
    }

    private val password = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_PASSWORD

    private fun insertButton() =
        KeyboardHarness.all(h.notice()!!.contentView).first { it is TextView && it.text == string(R.string.left_unwritten_insert) }

    // the window shown again before the first offer's turn on the main thread
    @Test
    @Uat("VO-30")
    fun offeredTwiceAtOnceItStillGoesInAPassword() {
        h.start(fieldId = -1)
        h.service.leftUnwritten("你好", sensitive = false)
        h.service.onWindowShown()
        h.advance(500)
        assertTrue(offer in h.noticeTexts())
        val insert = insertButton()
        h.restart(inputType = password)
        h.advance(500)
        assertFalse(offer in h.noticeTexts())
        insert.performClick()
        h.advance(100)
        assertEquals("", text())
    }

    @Test
    @Uat("VO-30")
    fun withNoKeyboardShownItIsOfferedForFiveMinutes() {
        for ((minutes, offered) in listOf(4L to true, 6L to false)) {
            h.start(fieldId = -1)
            h.service.onWindowHidden()
            h.service.leftUnwritten("你好", sensitive = false)
            h.advance(minutes * 60_000)
            h.service.onWindowShown()
            h.advance(500)
            assertEquals("$minutes", offered, offer in h.noticeTexts())
            h.advance(10_000)
        }
    }

    // the boxes started meanwhile with no keyboard up offer nothing and drop nothing, but one of a password does
    @Test
    @Uat("VO-30")
    fun withNoKeyboardShownItWaitsThroughOtherBoxesButAPassword() {
        for ((type, offered) in listOf(InputType.TYPE_CLASS_TEXT to true, password to false)) {
            h.start(fieldId = -1)
            h.service.onWindowHidden()
            h.service.leftUnwritten("你好", sensitive = false)
            for ((id, its) in listOf(8 to type, 9 to InputType.TYPE_CLASS_TEXT)) {
                h.service.onStartInput(EditorInfo().apply { inputType = its; fieldId = id; packageName = "app" }, false)
                h.service.onWindowHidden()
                h.advance(60_000)
            }
            h.service.onWindowShown()
            h.advance(500)
            assertEquals("$type", offered, offer in h.noticeTexts())
            h.advance(10_000)
        }
    }

    // the page's next box starts with no keyboard up to be told of it, or one slow to come
    @Test
    @Uat("VO-30")
    fun hiddenThenAnotherBoxOfTheSameViewIsOfferedWhatOnlyTheCardShowed() {
        allowMicrophone()
        h.start(fieldId = -1) { it.setText("甲乙"); it.setSelection(0, 2) }
        tapMic()
        voice.heard("你好")
        h.advance(100)
        voice.held = true
        h.hide()
        h.service.onWindowHidden()
        // the framework starts no input view with it
        InputMethodService::class.java.getDeclaredField("mShowInputRequested").apply { isAccessible = true }.setBoolean(h.service, false)
        h.advance(100)
        h.field.setText("")
        h.restart(inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_MULTI_LINE) {
            h.advance(100)
            // the rest recognized, with nowhere to go
            voice.release()
            h.advance(300)
        }
        h.service.onWindowShown()
        h.advance(100)
        assertFalse(talking)
        assertEquals("" to true, text() to (offer in h.noticeTexts()))
    }

    // selected with the talk not told of it yet, what is heard next shows on the card alone
    @Test
    @Uat("VO-30")
    fun heardJustAfterASelectionThenAnotherBoxItIsOffered() {
        allowMicrophone()
        h.start(fieldId = 1) { it.setText("甲乙丙"); it.setSelection(3) }
        tapMic()
        h.field.setSelection(0, 2)
        h.service.onUpdateSelection(3, 3, 0, 2, -1, -1)
        voice.heard("你好")
        h.advance(10)
        assertEquals("甲乙丙", text())
        h.closeConnection()
        h.start(fieldId = 2)
        h.advance(500)
        assertEquals("" to true, text() to (offer in h.noticeTexts()))
    }

    // the text stays in the box it composed in: not typed again in the next, nor offered there
    @Test
    @Uat("VO-30")
    fun whatComposedStaysInItsBoxAloneWhenAnotherOfTheSameViewIsTapped() {
        allowMicrophone()
        h.start(fieldId = -1)
        tapMic()
        voice.heard("你好")
        h.advance(100)
        assertEquals("你好", text())
        // the run busy: told of nothing till the leaving
        h.restart()
        h.advance(500)
        assertEquals("你好", text())
        assertFalse(offer in h.noticeTexts())
    }

    // the framework closes the first box's connection before it tells of the second
    @Test
    @Uat("VO-30")
    fun anotherBoxOfTheAppIsOfferedWhatTheFirstCouldNotTake() {
        allowMicrophone()
        h.start(fieldId = 1) { it.setText("甲乙"); it.setSelection(0, 2) }
        val first = h.field
        tapMic()
        voice.heard("你好")
        h.advance(100)
        h.closeConnection()
        h.start(fieldId = 2)
        h.advance(500)
        assertEquals("甲乙" to "", first.text.toString() to text())
        assertTrue(h.noticeTexts().toString(), offer in h.noticeTexts())
    }

    // the page tapped where it has no box, then the next box
    @Test
    @Uat("VO-30")
    fun leftForAPageWithNoBoxTheNextBoxIsOfferedIt() {
        allowMicrophone()
        h.start(fieldId = 1) { it.setText("甲乙"); it.setSelection(0, 2) }
        tapMic()
        voice.heard("你好")
        h.advance(100)
        h.closeConnection()
        h.service.onFinishInput()
        h.service.onStartInput(EditorInfo().apply { packageName = h.info.packageName }, false)
        h.advance(500)
        assertFalse(offer in h.noticeTexts())
        h.start(fieldId = 2)
        h.advance(500)
        assertEquals("" to true, text() to (offer in h.noticeTexts()))
    }

    @Test
    @Uat("VO-29")
    fun textSelectedWhileTalkingIsNotComposedOver() {
        allowMicrophone()
        h.start { it.setText("甲乙丙"); it.setSelection(3) }
        tapMic()
        h.field.setSelection(0, 2)
        h.advance(200)
        voice.heard("你好")
        h.advance(100)
        assertEquals("甲乙丙", text())
        assertTrue(shown().toString(), "你好" in shown())
        tapMic()
        h.advance(500)
        assertEquals("你好丙", text().replace("。", ""))
    }

    @Test
    @Uat("VO-30")
    fun anotherFieldGetsNothingTheFirstGetsWhatWasSaid() {
        allowMicrophone()
        h.start()
        val first = h.field
        tapMic()
        voice.heard("你好，")
        h.advance(100)
        h.start()
        h.advance(500)
        assertEquals("你好", first.text.toString())
        assertEquals("", text())
        assertFalse(talking)
        assertNull(mask())
        voice.release()
        h.advance(500)
        assertEquals("", text())
        assertEquals(1, voice.closes)
    }

    @Test
    @Uat("VO-30")
    fun theKeyboardHiddenStopsItAndTypesTheRestOnceRecognized() {
        allowMicrophone()
        h.start(MULTI_LINE)
        tapMic()
        voice.heard("今天天气，")
        voice.heard("很好，")
        h.advance(100)
        assertEquals("今天天气，很好，", text())
        voice.held = true
        voice.said += "我们走吧"
        h.hide()
        h.advance(100)
        // stopped as by a tap: what composed taken away, not left as text; the tail still recorded
        assertEquals("今天天气，", text())
        assertEquals(-1 to -1, composing())
        assertEquals(1, voice.finishes)
        assertEquals(0, voice.closes)
        voice.release()
        h.advance(100)
        assertEquals("今天天气，很好，我们走吧", text())
        assertFalse(talking)
        assertEquals(1, voice.closes)
    }

    // settled in the moment before: the main thread has not typed it yet
    @Test
    @Uat("VO-30")
    fun theKeyboardHiddenJustAfterWordsSettledTheyAreTypedOnce() {
        allowMicrophone()
        h.start(MULTI_LINE)
        tapMic()
        voice.heard("今天天气，")
        voice.heard("很好，")
        assertEquals("", text())
        h.hide()
        h.advance(500)
        assertEquals("今天天气，很好，", text())
        assertFalse(talking)
    }

    @Test
    @Uat("VO-30")
    fun theKeyboardHiddenThenAnotherFieldTheFirstKeepsWhatWasHeard() {
        allowMicrophone()
        h.start(MULTI_LINE)
        val first = h.field
        tapMic()
        voice.heard("今天天气，")
        voice.heard("很好，")
        h.advance(100)
        voice.held = true
        voice.said += "我们走吧"
        h.hide()
        h.advance(100)
        assertEquals("今天天气，", first.text.toString())
        h.start()
        h.advance(100)
        assertEquals("今天天气，很好，", first.text.toString())
        assertEquals("", text())
        assertFalse(talking)
        voice.release()
        h.advance(500)
        assertEquals("今天天气，很好，", first.text.toString())
        assertEquals("", text())
        assertEquals(1, voice.closes)
    }

    @Test
    @Uat("VO-30")
    fun theKeyboardHiddenAfterTheStopTheRestStillComesIn() {
        allowMicrophone()
        h.start(MULTI_LINE)
        tapMic()
        voice.heard("今天天气，")
        voice.heard("很好，")
        h.advance(100)
        voice.held = true
        voice.said += "我们走吧"
        // stopped by the minute's quiet: a tap would have typed what showed at once
        h.advance(VoiceTap.QUIET_MS + 100)
        assertEquals(1, voice.finishes)
        h.hide()
        h.advance(100)
        assertEquals("今天天气，", text())
        assertEquals(-1 to -1, composing())
        assertEquals(1, voice.finishes)
        assertTrue(talking)
        voice.release()
        h.advance(100)
        assertEquals("今天天气，很好，我们走吧", text())
        assertFalse(talking)
        assertEquals(1, voice.closes)
    }

    @Test
    @Uat("VO-30")
    fun theMaskThrownAwayWithTheKeysWhatWasHeardIsTyped() {
        allowMicrophone()
        h.start(MULTI_LINE)
        tapMic()
        voice.heard("今天天气，")
        voice.hearing("很好")
        h.advance(100)
        val mask = mask()!!
        assertTrue(mask.isAttachedToWindow)
        (mask.parent as ViewGroup).removeView(mask)
        h.advance(100)
        assertEquals("今天天气，很好", text())
        assertEquals(-1 to -1, composing())
        assertFalse(talking)
        voice.release()
        h.advance(100)
        assertEquals("今天天气，很好", text())
        assertEquals(1, voice.closes)
    }

    @Test
    @Uat("VO-30")
    fun inputRestartedInTheSameFieldTalksOn() {
        allowMicrophone()
        h.start(MULTI_LINE, fieldId = 7)
        tapMic()
        voice.heard("今天天气，")
        voice.heard("很好，")
        h.advance(100)
        assertEquals("今天天气，很好，", text())
        // a WebView's field, an app's restartInput: a new EditorInfo
        h.restart()
        h.advance(100)
        assertTrue(talking)
        assertEquals("今天天气，", text())
        voice.hearing("我们")
        h.advance(100)
        assertEquals("今天天气，很好，我们", text())
        voice.hearing("我们走吧")
        tapMic()
        assertEquals("今天天气，很好，我们走吧。", text())
        assertEquals(1, voice.opened)
        assertEquals(1, voice.closes)
    }

    @Test
    @Uat("VO-31")
    fun givenUpWhatWasHeardIsTypedAfterWhatWent() {
        allowMicrophone()
        h.start(MULTI_LINE)
        tapMic()
        voice.heard("今天天气，")
        voice.heard("很好，")
        h.advance(100)
        voice.held = true
        voice.stuck = true
        // stopped by the minute's quiet (a tap types what shows at once), then a tap ends the tail
        h.advance(VoiceTap.QUIET_MS + 100)
        tapMic()
        h.advance(15_100)
        assertEquals("今天天气，很好，", text())
        assertEquals(-1 to -1, composing())
        assertTrue(shown().toString(), string(R.string.voice_tap_cut_short) in shown())
        assertFalse(talking)
        assertEquals(1, voice.closes)
    }

    @Test
    @Uat("VO-31")
    fun givenUpWithNothingTypedSaysNothingWasHeard() {
        allowMicrophone()
        h.start()
        tapMic()
        voice.held = true
        voice.stuck = true
        voice.said += "我们走吧"
        // stopped by the minute's quiet (a tap types what shows at once), then a tap ends the tail
        h.advance(VoiceTap.QUIET_MS + 100)
        tapMic()
        h.advance(15_100)
        assertTrue(shown().toString(), string(R.string.voice_hold_nothing) in shown())
        assertEquals("", text())
        assertFalse(talking)
        assertEquals(1, voice.closes)
    }

    @Test
    @Uat("VO-31")
    fun givenUpWithOnlyTheTailHeardItIsTypedAndSaidCutShort() {
        allowMicrophone()
        h.start(MULTI_LINE)
        tapMic()
        voice.hearing("我们走吧")
        h.advance(100)
        voice.held = true
        voice.stuck = true
        // stopped by the minute's quiet (a tap types what shows at once), then a tap ends the tail
        h.advance(VoiceTap.QUIET_MS + 100)
        tapMic()
        h.advance(15_100)
        assertEquals("我们走吧", text())
        assertEquals(-1 to -1, composing())
        assertTrue(shown().toString(), string(R.string.voice_tap_cut_short) in shown())
        assertFalse(talking)
        assertEquals(1, voice.closes)
    }

    @Test
    @Uat("VO-31")
    fun aMinuteWithNothingSaidStopsIt() {
        allowMicrophone()
        h.start()
        tapMic()
        h.advance(VoiceTap.QUIET_MS / 2)
        voice.hearing("你好")
        h.advance(VoiceTap.QUIET_MS - 1000)
        assertTrue(talking)
        assertEquals(0, voice.finishes)
        h.advance(2000)
        assertEquals(1, voice.finishes)
        assertEquals("你好", text())
        assertFalse(talking)
        assertEquals(1, voice.closes)
    }
}
