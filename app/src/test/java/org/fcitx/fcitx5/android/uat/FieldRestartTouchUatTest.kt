/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import android.os.SystemClock
import android.view.MotionEvent
import android.view.View
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.assertRows
import org.fcitx.fcitx5.android.core.FcitxKeyMapping
import org.fcitx.fcitx5.android.core.FormattedText
import org.fcitx.fcitx5.android.core.UNICODE
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.data.theme.TestThemes
import org.fcitx.fcitx5.android.engine.runtime.Keyboard
import org.fcitx.fcitx5.android.host.HostEvent
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.input.ShownKey
import org.fcitx.fcitx5.android.input.keyboard.ImKeyboards
import org.fcitx.fcitx5.android.input.keyboard.KeyDrawing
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

/** An app may restart its field's input after every edit: what the thumbs have going is still the field's. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi")
class FieldRestartTouchUatTest {

    @get:Rule
    val prefs = PrefsRule()

    private var open: KeyboardHarness? = null
    private val h get() = open!!

    @After
    fun close() {
        open?.close()
    }

    private fun harness(keyboards: ImKeyboards.Chosen? = null) {
        prefs.set(AppPrefs.getInstance().keyboard.keyDrawing, KeyDrawing.StrokeFilter)
        open = KeyboardHarness(TestThemes.PixelLight, KeyboardHarness.PINYIN, keyboards = keyboards).start()
    }

    private fun composing() {
        h.api.inputPanelCached = HostEvent.InputPanel(FormattedText(arrayOf("hao"), intArrayOf(0), 3), FormattedText.Empty, FormattedText.Empty)
        h.emit(h.api.inputPanelCached)
        h.api.calls.clear()
    }

    private fun downs() = h.api.calls.filter { it.startsWith("sendKey") && "up=false" in it }

    private fun strokesSent() = downs().filter { call -> Keyboard.STROKES.any { "sym=${UNICODE + it}," in call } }

    private fun tapped(k: ShownKey): List<String> {
        composing()
        h.tap(k)
        return downs().also { assertTrue(it.toString(), it.isNotEmpty() && strokesSent().isEmpty()) }
    }

    @Test
    @Uat("T9-101")
    fun aHeldStrokeOutlivesItsFieldsRestart() {
        harness(KeyboardHarness.NINE_KEYS)
        composing()
        val two = h.nineKey("2")
        val down = 0.6f * h.box(two).height() / h.service.resources.displayMetrics.density
        h.touch(two, *Array(7) { h.at(two, 0f, down * it / 6, if (it == 0) 0 else 16) })
        h.restart()
        h.advance(150)
        assertEquals(downs().toString(), 1, strokesSent().size)
    }

    // on the nine keys, wide enough that the first finger's drift may still start a two-finger swipe: its tap waits
    @Test
    @Uat("KB-101")
    fun aTapWaitingForTheOtherThumbOutlivesItsFieldsRestart() {
        harness(KeyboardHarness.NINE_KEYS)
        val first = tapped(h.nineKey("4"))
        val second = tapped(h.nineKey("6"))
        composing()
        val from = h.box(h.nineKey("4"))
        val other = h.box(h.nineKey("6"))
        val dp = h.service.resources.displayMetrics.density
        h.drag(from, from.exactCenterX(), from.exactCenterY() + 14f * dp, steps = 4, lift = false)
        h.secondFingerThenLift(other.exactCenterX(), other.exactCenterY(), firstLifts = true) {
            assertEquals("waits", emptyList<String>(), downs())
            h.restart()
        }
        assertEquals(first + second, downs())
    }

    @Test
    @Uat("LC-54")
    fun aKeyHeldIsTypedAfterItsFieldsRestartAndNotInAnotherField() {
        // a keyboard of its own each: the first row's restart is not the second's start
        fun held(typed: Boolean, begin: KeyboardHarness.() -> Unit) {
            open?.close()
            harness()
            val key = h.key("q")
            val q = tapped(key)
            composing()
            val finger = h.finger(key, h.at(key))
            h.begin()
            finger.up(h.at(key))
            assertEquals(if (typed) q else emptyList(), downs())
        }
        assertRows(
            "the same field restarted: the finger is still typing in it" to { held(typed = true) { restart() } },
            "another field: the key was not pressed for it" to { held(typed = false) { another() } },
        )
    }

    // its repeat is kept by keepsTouch alone, not by a tap typed on the lift
    @Test
    @Uat("LC-54")
    fun aBackspaceHeldGoesOnDeletingAfterItsFieldsRestartAndStopsOnItsLift() {
        harness()
        fun deletes() = downs().count { "sym=${FcitxKeyMapping.FcitxKey_BackSpace}," in it }
        val back = h.keyNamed("backspace")
        val finger = h.finger(back, h.at(back))
        h.advance(1000)
        val held = deletes()
        h.restart()
        h.advance(1000)
        val restarted = deletes()
        finger.up(h.at(back))
        h.advance(1000)
        assertRows(
            "repeating before the restart" to { assertTrue("$held deletes", held > 1) },
            "still repeating after it" to { assertTrue("$held, then $restarted deletes", restarted > held) },
            "nothing more after the lift" to { assertEquals(restarted, deletes()) },
        )
    }

    // the part of the keyboard no key takes tells no lift: taken for a finger still down, the next restart would reset nothing
    @Test
    fun withNoFingerOnAKeyTheRestartAttachesTheKeyboardAnew() {
        fun attachedAnew(touch: (View) -> Unit) {
            open?.close()
            harness()
            val keys = h.inputView.findViewById<View>(R.id.keyboard_view)
            touch(keys)
            var attached = false
            keys.addOnAttachStateChangeListener(object : View.OnAttachStateChangeListener {
                override fun onViewAttachedToWindow(v: View) {
                    attached = true
                }

                override fun onViewDetachedFromWindow(v: View) = Unit
            })
            h.restart()
            assertTrue("attached anew", attached)
        }
        assertRows(
            "a key tapped and let go" to { attachedAnew { h.tap(h.key("q")) } },
            "a touch beside every key, its lift not told" to {
                attachedAnew { keys ->
                    val now = SystemClock.uptimeMillis()
                    val down = MotionEvent.obtain(now, now, MotionEvent.ACTION_DOWN, -1f, -1f, 0)
                    assertFalse("no key takes it", keys.dispatchTouchEvent(down))
                    down.recycle()
                }
            },
        )
    }
}
