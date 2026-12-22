/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import android.text.InputType
import android.view.MotionEvent
import android.view.View
import android.widget.TextView
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.core.EngineState
import org.fcitx.fcitx5.android.core.FcitxKeyMapping
import org.fcitx.fcitx5.android.core.KeyStates
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.host.HostEvent
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.input.keyboard.KeyDrawing
import org.fcitx.fcitx5.android.input.shortcut.KeyCommand
import org.fcitx.fcitx5.android.input.shortcut.SwipeSlot
import org.fcitx.fcitx5.android.input.shortcut.SwipeSlots
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi")
class KeyboardFieldsUatTest {

    @get:Rule
    val prefs = PrefsRule()

    private var harness: KeyboardHarness? = null

    @After
    fun close() {
        harness?.close()
    }

    private fun english(inputType: Int = InputType.TYPE_CLASS_TEXT) = KeyboardHarness(im = KeyboardHarness.ENGLISH).also { harness = it }.start(inputType).also {
        it.emit(HostEvent.InputMethodChanged(KeyboardHarness.ENGLISH))
    }

    private fun KeyboardHarness.glideHello(lift: Boolean = true) {
        val o = box(key("o"))
        drag(key("h"), o.exactCenterX(), o.exactCenterY(), steps = 12, lift = lift)
    }

    // fcitx hands Backspace back with nothing typed; the editor deletes what it takes for one character
    @Test
    @Uat("KB-10")
    fun backspaceTakesAnEmojiWithItsSkinToneWhole() {
        val h = english()
        h.field.setText("👍🏽")
        h.field.setSelection(h.field.text.length)
        h.idle()
        h.tap(h.keyWithId(R.id.button_backspace)!!)
        assertTrue(h.api.calls.toString(), h.api.calls.any { "sym=${FcitxKeyMapping.FcitxKey_BackSpace}," in it })
        h.emit(HostEvent.Key(FcitxKeyMapping.FcitxKey_BackSpace, KeyStates.Virtual.states.toInt(), 0, false, 0))
        assertEquals("", h.field.text.toString())
    }

    @Test
    @Uat("KB-33")
    fun aGlideDrawsTheFingersTrail() {
        prefs.set(AppPrefs.getInstance().keyboard.keyDrawing, KeyDrawing.Glide)
        val h = english()
        h.glideHello(lift = false)
        assertFalse("offerGlide" in h.api.calls)
        h.capture("KeyboardFieldsUatTest/glide_trail")
    }

    // a menu or 滑选 a swipe opened keeps glides off till its finger lifts; the finger taken away lifts nothing
    @Test
    @Uat("KB-33")
    fun aGlideIsReadAfterASwipesTouchIsTakenAway() {
        prefs.set(AppPrefs.getInstance().keyboard.keyDrawing, KeyDrawing.Glide)
        for (command in listOf(KeyCommand.EditMenu, KeyCommand.SwipeSelect)) {
            harness?.close()
            prefs.set(AppPrefs.getInstance().internal.keySwipes, SwipeSlots.Default.with("full/q", up = true, SwipeSlot.Command(command)).serialize())
            val h = english()
            h.field.setText("hello")
            h.field.setSelection(5)
            h.idle()
            val q = h.key("q")
            val finger = h.finger(q, h.at(q))
            for (i in 1..6) finger.move(h.at(q, dy = -10f * i, ms = 16))
            finger.move(h.at(q, dx = -21f, dy = -60f, ms = 16))
            finger.send(MotionEvent.ACTION_CANCEL, h.at(q, dx = -21f, dy = -60f))
            h.idle()
            h.glideHello()
            assertEquals("$command: ${h.api.calls}", 1, h.api.calls.count { it == "offerGlide" })
        }
    }

    @Test
    @Uat("KB-36")
    fun noGlideInAPasswordAnAddressOrAnEmail() {
        prefs.set(AppPrefs.getInstance().keyboard.keyDrawing, KeyDrawing.Glide)
        for (variation in listOf(
            InputType.TYPE_TEXT_VARIATION_PASSWORD,
            InputType.TYPE_TEXT_VARIATION_URI,
            InputType.TYPE_TEXT_VARIATION_EMAIL_ADDRESS,
        )) {
            harness?.close()
            val h = english(InputType.TYPE_CLASS_TEXT or variation)
            if (variation == InputType.TYPE_TEXT_VARIATION_PASSWORD) {
                h.glideHello(lift = false)
                h.capture("KeyboardFieldsUatTest/password_no_trail")
                h.release()
            }
            h.glideHello()
            assertFalse("$variation: ${h.api.calls}", "offerGlide" in h.api.calls)
        }
        harness?.close()
        harness = null
    }

    // a password switched to Chinese stays one
    @Test
    @Uat("PR-110")
    fun noGlideInAPasswordInChinese() {
        prefs.set(AppPrefs.getInstance().keyboard.keyDrawing, KeyDrawing.Glide)
        fun offered(variation: Int): Int {
            harness?.close()
            val h = KeyboardHarness(im = KeyboardHarness.PINYIN).also { harness = it }.start(InputType.TYPE_CLASS_TEXT or variation)
            h.emit(HostEvent.InputMethodChanged(KeyboardHarness.PINYIN))
            h.glideHello()
            return h.api.calls.count { it == "offerGlide" }
        }
        assertEquals("an ordinary field's is read", 1, offered(InputType.TYPE_TEXT_VARIATION_NORMAL))
        assertEquals(harness!!.api.calls.toString(), 0, offered(InputType.TYPE_TEXT_VARIATION_PASSWORD))
    }

    @Test
    @Uat("EN-19")
    fun aNoSuggestionsFieldAndSuggestionsOffStillGlide() {
        prefs.set(AppPrefs.getInstance().keyboard.keyDrawing, KeyDrawing.Glide)
        english(InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS).glideHello()
        assertEquals(harness!!.api.calls.toString(), 1, harness!!.api.calls.count { it == "offerGlide" })
        harness?.close()
        // 单词提示 is the engine's option; the keyboard reads it as the host last said
        val suggests = EngineState.englishSuggests.value
        EngineState.englishSuggestsState.value = false
        try {
            english().glideHello()
            assertEquals(harness!!.api.calls.toString(), 1, harness!!.api.calls.count { it == "offerGlide" })
        } finally {
            EngineState.englishSuggestsState.value = suggests
        }
    }

    private fun KeyboardHarness.button(text: String): View {
        val t = KeyboardHarness.all(inputView).firstOrNull { shown(it) && it is TextView && it.text.toString() == text }
            ?: error("no $text in ${texts(inputView)}")
        return generateSequence(t) { it.parent as? View }.first { it.hasOnClickListeners() }
    }

    @Test
    @Uat("TB-26")
    fun theResultReplacesTheWholeSum() {
        val h = english()
        h.field.setText("1+2*2")
        h.field.setSelection(5)
        h.idle()
        // English passes keys on as they are
        h.emit(HostEvent.Commit("=", -1))
        h.tap(h.button("5"))
        assertEquals("5", h.field.text.toString())
        h.field.setText("价格 1+2*")
        h.field.setSelection(7)
        h.idle()
        h.emit(HostEvent.Commit("2", -1))
        h.tap(h.button("5"))
        assertEquals("价格 5", h.field.text.toString())
    }

    // after Chinese punctuation a sum is offered as after 。; with the cursor mid-number, the sum before it is not the one written
    @Test
    @Uat("TB-98")
    fun aSumAfterAChineseCommaButNotMidNumber() {
        val h = english()
        h.field.setText("好的，3+")
        h.field.setSelection(5)
        h.idle()
        h.emit(HostEvent.Commit("3", -1))
        h.tap(h.button("3+3=6"))
        assertEquals("好的，3+3=6", h.field.text.toString())
        h.field.setText("10*5")
        h.field.setSelection(3)
        h.idle()
        h.emit(HostEvent.Commit("2", -1))
        assertEquals("10*25", h.field.text.toString())
        assertTrue("10*2 is not the sum", KeyboardHarness.all(h.inputView).none { h.shown(it) && it is TextView && it.text.contains('=') })
    }
}
