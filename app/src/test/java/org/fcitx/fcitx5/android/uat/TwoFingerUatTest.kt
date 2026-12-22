/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import android.os.SystemClock
import android.view.MotionEvent
import android.view.ViewGroup
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.core.FormattedText
import org.fcitx.fcitx5.android.core.UNICODE
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.data.theme.TestThemes
import org.fcitx.fcitx5.android.engine.rs.RustTwoFinger
import org.fcitx.fcitx5.android.engine.runtime.Keyboard
import org.fcitx.fcitx5.android.host.HostEvent
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.input.ShownKey
import org.fcitx.fcitx5.android.input.keyboard.KeyDrawing
import org.fcitx.fcitx5.android.input.shortcut.KeyCommand
import org.fcitx.fcitx5.android.input.shortcut.KeyShortcut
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

/** 两指手势: two fingers swiped together over the letters run their way's command and type nothing; two thumbs typing type. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi", shadows = [HideRecordingShadow::class])
class TwoFingerUatTest {

    @get:Rule
    val prefs = PrefsRule()

    private val kind = AppPrefs.getInstance().internal.expandedFilterKind
    private val gestures = AppPrefs.getInstance().internal.twoFingerGestures
    private var open: KeyboardHarness? = null
    private val h get() = open!!

    @After
    fun close() {
        open?.close()
    }

    private fun start(composing: Boolean = true, drawing: KeyDrawing = KeyDrawing.StrokeFilter) {
        prefs.set(AppPrefs.getInstance().keyboard.keyDrawing, drawing)
        open = KeyboardHarness(TestThemes.PixelLight, KeyboardHarness.PINYIN).start()
        if (composing) {
            h.api.inputPanelCached = HostEvent.InputPanel(FormattedText(arrayOf("zhong"), intArrayOf(0), 5), FormattedText.Empty, FormattedText.Empty)
            h.emit(h.api.inputPanelCached)
        }
        h.api.calls.clear()
        HideRecordingShadow.hides.clear()
    }

    private fun keysSent() = h.api.calls.filter { it.startsWith("sendKey") && "up=false" in it }

    private fun swipe(dx: Float, dy: Float) {
        val s = h.key("s")
        h.twoFingers(s, h.key("k"), dx * s.bounds.width(), dy * s.bounds.height())
    }

    // 0.8.0's default: left and right flip 筛选方式 and back; a line drawn after is a tone
    @Test
    @Uat("KB-451")
    fun twoFingersLeftFlipToTonesAndALineIsATone() {
        start()
        assertTrue("zhong typed", h.api.composingCached)
        assertEquals(AppPrefs.FILTER_STROKE, kind.getValue())
        swipe(-2.5f, 0f)
        assertEquals(AppPrefs.FILTER_TONE, kind.getValue())
        assertEquals(emptyList<String>(), keysSent())
        // zhong stays for the tone to filter, as on iOS and HarmonyOS
        assertEquals(emptyList<String>(), committed())
        val x = h.key("x")
        h.drag(x, x.bounds.exactCenterX() + 2 * x.bounds.width(), x.bounds.exactCenterY() - 1.5f * x.bounds.height())
        h.advance(200)
        assertEquals(listOf(true), keysSent().map { "sym=${UNICODE + Keyboard.FILTER_TONES.first + 1}," in it })
        h.api.calls.clear()
        swipe(2.5f, 0f)
        assertEquals(AppPrefs.FILTER_STROKE, kind.getValue())
        assertEquals(emptyList<String>(), keysSent())
        // the ⋯ panel pulled down over what is typed, nothing committed
        swipe(0f, 0.9f)
        assertTrue(panelOpen())
        assertEquals(emptyList<String>(), committed() + keysSent())
    }

    private fun committed() = h.api.calls.filter { it.startsWith("commitFirst") || it.startsWith("select(") }

    @Test
    @Uat("KB-452")
    fun twoFingersDownOpenThePanelTillSetToNoneAndUpHidesWhenSetSo() {
        start(composing = false)
        swipe(0f, 0.9f)
        assertTrue("the panel open", panelOpen())
        assertFalse("not the toolbar", toolbarOpen())
        assertEquals(emptyList<String>(), keysSent())
        h.tap(h.described(h.service.getString(R.string.back_to_keyboard)))
        h.idle()
        h.relayout()
        assertFalse(panelOpen())
        // up: nothing by default
        swipe(0f, -0.9f)
        assertEquals(0, HideRecordingShadow.hides.size)
        prefs.set(gestures, RustTwoFinger.with(gestures.getValue(), 1, "none"))
        swipe(0f, 0.9f)
        assertFalse(panelOpen())
        prefs.set(gestures, RustTwoFinger.with(gestures.getValue(), 1, "toolbar"))
        swipe(0f, 0.9f)
        assertTrue("the toolbar, chosen", toolbarOpen())
        swipe(0f, 0.9f)
        assertFalse(toolbarOpen())
        prefs.set(gestures, RustTwoFinger.with(gestures.getValue(), 0, "hide_keyboard"))
        swipe(0f, -0.9f)
        assertEquals(1, HideRecordingShadow.hides.size)
        assertEquals(emptyList<String>(), keysSent())
        prefs.set(gestures, RustTwoFinger.with(gestures.getValue(), -1, "off"))
        HideRecordingShadow.hides.clear()
        swipe(0f, -0.9f)
        assertEquals(0, HideRecordingShadow.hides.size)
    }

    private fun panelOpen(): Boolean {
        val gear = h.service.getString(R.string.open_input_method_settings)
        return KeyboardHarness.all(h.inputView).any { it.contentDescription?.toString() == gear && h.shown(it) }
    }

    private fun toolbarOpen(): Boolean {
        val shut = h.service.getString(R.string.hide_toolbar)
        return KeyboardHarness.all(h.inputView).any { it.contentDescription?.toString() == shut && h.shown(it) }
    }

    // the second thumb down before the first is up, neither moving: both keys typed in turn, no command run; pinyin typed,
    // 笔画筛选 holds the first's tap till a lift, still in turn
    @Test
    @Uat("KB-453")
    fun twoThumbsTypingTypeBothKeysInTurn() {
        for (composing in listOf(false, true)) {
            open?.close()
            start(composing)
            h.twoFingers(h.key("s"), h.key("k"), 0f, 0f)
            h.twoFingers(h.key("d"), h.key("j"), 0f, 0f)
            h.advance(200)
            val letters = listOf("s", "k", "d", "j").map { "key=$it," }
            assertEquals("composing $composing", letters, keysSent().map { call -> letters.firstOrNull { it in call } ?: call })
            assertEquals(AppPrefs.FILTER_STROKE, kind.getValue())
            assertEquals(0, HideRecordingShadow.hides.size)
        }
    }

    // the quick commands on a key's swipe: 一声…四声 filter as the bar's keys, 切换笔画/声调筛选 flips 筛选方式
    @Test
    @Uat("KB-454")
    fun aKeysSwipeFiltersByAToneOrFlipsTheFilter() {
        prefs.setShortcuts("full/q" to KeyShortcut.Command(KeyCommand.Tone2), "full/p" to KeyShortcut.Command(KeyCommand.FilterKind))
        start(drawing = KeyDrawing.Off)
        for (k in listOf("q", "p")) {
            val b = h.key(k).bounds
            h.drag(h.key(k), b.exactCenterX(), b.exactCenterY() + b.height())
        }
        h.advance(200)
        assertEquals(listOf(true), keysSent().map { "sym=${UNICODE + Keyboard.FILTER_TONES.first + 1}," in it })
        assertEquals(AppPrefs.FILTER_TONE, kind.getValue())
    }
}

/**
 * Two fingers down on [a] then, [laterMs] after, on [b], both moved by [dx], [dy] together in [steps], then lifted in
 * turn: a two-finger swipe, or with [dx] and [dy] 0 two thumbs typing.
 */
private fun KeyboardHarness.twoFingers(a: ShownKey, b: ShownKey, dx: Float, dy: Float, laterMs: Long = 30, steps: Int = 10) {
    val props = Array(2) { MotionEvent.PointerProperties().apply { id = it; toolType = MotionEvent.TOOL_TYPE_FINGER } }
    val target = (inputView.parent as? ViewGroup) ?: inputView
    val at = listOf(a, b).map { floatArrayOf(it.bounds.exactCenterX(), it.bounds.exactCenterY()) }
    val downAt = SystemClock.uptimeMillis()
    fun send(action: Int, n: Int, moved: Float, from: Int = 0) {
        val coords = at.drop(from).take(n).map { (x, y) -> MotionEvent.PointerCoords().apply { this.x = x + dx * moved; this.y = y + dy * moved } }
        val e = MotionEvent.obtain(downAt, SystemClock.uptimeMillis(), action, n, props.copyOfRange(from, from + n), coords.toTypedArray(), 0, 0, 1f, 1f, 0, 0, 0, 0)
        target.dispatchTouchEvent(e)
        e.recycle()
    }
    send(MotionEvent.ACTION_DOWN, 1, 0f)
    after(laterMs)
    send(MotionEvent.ACTION_POINTER_DOWN or (1 shl MotionEvent.ACTION_POINTER_INDEX_SHIFT), 2, 0f)
    for (i in 1..steps) {
        after(16)
        send(MotionEvent.ACTION_MOVE, 2, i.toFloat() / steps)
    }
    after(16)
    send(MotionEvent.ACTION_POINTER_UP, 2, 1f)
    after(16)
    send(MotionEvent.ACTION_UP, 1, 1f, from = 1)
    idle()
    relayout()
}
