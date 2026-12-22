/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import android.graphics.Rect
import android.os.SystemClock
import android.text.InputType
import android.view.InputDevice
import android.view.MotionEvent
import android.widget.TextView
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.input.framesInTime
import org.fcitx.fcitx5.android.uat.ToolbarSpacingUatTest.Companion.barCells
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import kotlin.math.abs

/** 按钮均匀排开: the closed bar's buttons over all of it, with 显示展开按钮 off. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "zh-rCN-w393dp-h851dp-port-440dpi")
class ToolbarEvenUatTest {
    private val h = KeyboardHarness()

    @get:Rule
    val prefs = PrefsRule()

    private val internal get() = AppPrefs.getInstance().internal

    @Before
    fun even() {
        prefs.set(internal.toolbarExpandButton, false)
        prefs.set(internal.toolbarEvenSpacing, true)
    }

    @After
    fun close() = h.close()

    private fun s(id: Int) = h.service.getString(id)

    private fun start(stored: String, inputType: Int = InputType.TYPE_CLASS_TEXT) {
        prefs.set(internal.toolbarButtons, stored)
        h.start(inputType)
        h.relayout()
    }

    private fun shown(text: String) = KeyboardHarness.all(h.bar).any { h.shown(it) && it is TextView && it.text.startsWith(text) }

    private fun offered(text: String) = h.waitFor("$text offered") { h.relayout(); shown(text) }

    // 1080 px, ten slots of 108
    @Test
    @Uat("TB-396")
    fun theButtonsStandEvenlyOverTheWholeBarInTheirOrder() {
        for ((stored, count) in listOf(
            "undo,|,emoji,hide,|,clipboard" to 3, "undo,|,emoji,handwriting,voice,hide" to 4,
            "undo,|,emoji,handwriting,voice,hide,|,theme,globe,redo" to 7,
        )) {
            start(stored)
            val cells = barCells(h)
            assertEquals(stored, count, cells.size)
            val bar = h.box(h.bar)
            assertEquals(stored, listOf(bar.left, bar.right), listOf(cells.first().second.left, cells.last().second.right))
            assertTrue(stored, cells.all { it.second.width() == 108 })
            val gaps = cells.zipWithNext { a, b -> b.second.left - a.second.right }
            assertTrue("$stored: $gaps", gaps.max() - gaps.min() <= 1)
            assertEquals(s(R.string.hide_keyboard), cells.last().first)
        }
        // as without it where it does not count
        prefs.set(internal.toolbarExpandButton, true)
        h.relayout()
        val sides = barCells(h)
        assertEquals(s(R.string.expand_toolbar), sides.first().first)
        prefs.set(internal.toolbarEvenSpacing, false)
        h.relayout()
        assertEquals(sides, barCells(h))
    }

    @Test
    @Uat("TB-396")
    fun aFullBarOrOneButtonStandsAsBefore() {
        for (stored in listOf("-more,|,emoji,handwriting,voice,hide,|,theme,globe,redo,undo,clipboard,cursor_move,+,!more", "undo,|,hide", "undo,|,|,clipboard")) {
            start(stored)
            val even = barCells(h)
            prefs.set(internal.toolbarEvenSpacing, false)
            h.relayout()
            assertEquals(stored, barCells(h), even)
            prefs.set(internal.toolbarEvenSpacing, true)
        }
    }

    // 撤销 at 0, 收起 at 972: a finger at 400 is nearer the first
    @Test
    @Uat("TB-396")
    fun aTapBetweenTwoIsTheNearersAndASwipeBegunThereOpensTheToolbar() {
        start("undo,redo,|,clipboard,hide")
        val rest = barCells(h)
        val bar = h.box(h.bar)
        fun at(x: Int) = Rect(bar.left + x, bar.top, bar.left + x + 1, bar.bottom)
        h.drag(at(700), bar.left + 100f, bar.exactCenterY())
        assertTrue(barCells(h).toString(), barCells(h).map { it.first }.containsAll(listOf(s(R.string.undo), s(R.string.redo))))
        assertEquals("the opened row is as it is without", bar.right - 108, barCells(h).last().second.left)
        assertEquals(bar.right - 216, barCells(h).single { it.first == s(R.string.clipboard) }.second.left)
        h.drag(at(300), bar.left + 900f, bar.exactCenterY())
        assertEquals(rest, barCells(h))
        // from a button too, which is then not tapped
        h.drag(at(50), bar.left + 600f, bar.exactCenterY())
        assertTrue(s(R.string.undo) in barCells(h).map { it.first })
        h.drag(at(300), bar.left + 900f, bar.exactCenterY())
        framesInTime { h.drag(at(400), bar.left + 400f, bar.exactCenterY()) }
        clipboardOpens()
    }

    private fun clipboardOpens() = h.waitFor("the clipboard's page") {
        h.relayout()
        barCells(h).none { (name) -> name == s(R.string.clipboard) }
    }

    // a real finger moves a little all through its tap
    @Test
    @Uat("TB-396")
    fun aTapThatTremblesIsATap() {
        for ((even, off) in listOf(true to 0f, true to 300f, false to 0f)) {
            prefs.set(internal.toolbarEvenSpacing, even)
            start("undo,redo,|,clipboard,hide")
            val clipboard = h.described(s(R.string.clipboard))
            val trembling = (1..12).map { h.at(clipboard, dx = if (it % 2 == 0) 1f else -1f, dy = (it % 3 - 1).toFloat(), ms = 16) }
            val points = (listOf(h.at(clipboard)) + trembling).map { it.copy(x = it.x + off) }
            val began = SystemClock.uptimeMillis()
            framesInTime { h.touch(clipboard, *points.toTypedArray()) }
            assertEquals("no longer than it says", 192L, SystemClock.uptimeMillis() - began)
            clipboardOpens()
        }
    }

    @Test
    @Uat("TB-396")
    fun addressSuggestionsCoverTheBarTillTheArrowBack() {
        val email = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_EMAIL_ADDRESS
        start("undo,|,emoji,voice,hide,|,clipboard", email)
        val names = barCells(h).map { it.first }
        assertEquals(listOf(s(R.string.expand_toolbar), s(R.string.hide_keyboard)), names)
        assertTrue(shown("@qq.com"))
        h.tap(h.described(s(R.string.expand_toolbar)))
        h.after(500)
        h.relayout()
        assertFalse(shown("@qq.com"))
        assertTrue(s(R.string.undo) in barCells(h).map { it.first })
        h.drag(h.described(s(R.string.undo)), h.box(h.bar).exactCenterX(), h.box(h.bar).exactCenterY())
        assertFalse("put away till others are offered", shown("@qq.com"))
        assertEquals(4, barCells(h).size)
        h.field.setText("a")
        h.field.setSelection(1)
        h.idle()
        offered("@qq.com")
        // with it off they stand in the middle again
        prefs.set(internal.toolbarEvenSpacing, false)
        h.relayout()
        assertTrue(shown("@qq.com"))
        assertTrue(s(R.string.clipboard) in barCells(h).map { it.first })
    }

    @Test
    @Uat("TB-396")
    fun aClipCoversTheBarAndTheButtonsComeBackAsTheyWere() {
        start("undo,-more,|,emoji,voice,hide,+,!more")
        val rest = barCells(h)
        h.copied("a clip")
        offered("a clip")
        assertEquals(listOf(s(R.string.expand_toolbar), s(R.string.hide_keyboard)), barCells(h).map { it.first })
        h.tap(h.described(s(R.string.expand_toolbar)))
        h.after(500)
        h.relayout()
        h.drag(h.described(s(R.string.undo)), h.box(h.bar).exactCenterX(), h.box(h.bar).exactCenterY())
        assertEquals(rest, barCells(h))
    }

    @Test
    @Uat("TB-396")
    fun noButtonStandsUnderAPetInTheBar() {
        start("undo,|,emoji,voice,hide")
        val bar = h.box(h.bar)
        for (start in listOf(true, false)) {
            h.inputView.kawaiiBar.petRoom(start, 200)
            h.relayout()
            val reach = h.inputView.kawaiiBar.endSlotPx + 200
            val cells = barCells(h).map { it.second }
            assertEquals(3, cells.size)
            assertEquals(listOf(bar.left, bar.right), listOf(cells.first().left, cells.last().right))
            val pet = if (start) bar.left + cells.first().width() until bar.left + reach else bar.right - reach until bar.right - cells.last().width()
            assertTrue("$pet: $cells", cells.none { it.left < pet.last && it.right > pet.first })
        }
    }

    // its repeat goes on while the finger drifts, as on the other two
    @Test
    @Uat("TB-396")
    fun anArrowHeldAtRestIsNoSwipe() {
        start("undo,|,cursor_left,hide")
        val rest = barCells(h)
        h.drag(h.described(rest.first().first), h.box(h.bar).exactCenterX(), h.box(h.bar).exactCenterY())
        assertEquals(rest, barCells(h))
    }

    private val now = SystemClock.uptimeMillis()

    private val second = 1 shl MotionEvent.ACTION_POINTER_INDEX_SHIFT

    // [fingers]: each one's id and where on the bar it is
    private fun send(action: Int, vararg fingers: Pair<Int, Float>) {
        val y = h.bar.height / 2f
        val ids = fingers.map { MotionEvent.PointerProperties().apply { id = it.first } }.toTypedArray()
        val at = fingers.map { (_, x) -> MotionEvent.PointerCoords().apply { this.x = x; this.y = y } }.toTypedArray()
        val e = MotionEvent.obtain(now, now, action, fingers.size, ids, at, 0, 0, 1f, 1f, 0, 0, InputDevice.SOURCE_TOUCHSCREEN, 0)
        h.bar.dispatchTouchEvent(e)
        e.recycle()
    }

    // a finger at [first], then one at [other]; the first lifted, then the other, neither having moved
    private fun twoTaps(first: Float, other: Float) {
        send(MotionEvent.ACTION_DOWN, 0 to first)
        send(MotionEvent.ACTION_POINTER_DOWN or second, 0 to first, 1 to other)
        send(MotionEvent.ACTION_POINTER_UP, 0 to first, 1 to other)
        send(MotionEvent.ACTION_MOVE, 1 to other + 2)
        send(MotionEvent.ACTION_UP, 1 to other + 2)
        h.idle()
        h.relayout()
    }

    // the first slid onto the button it is nearer; the second is on 收起 itself, whose tap it is once the first has lifted
    @Test
    @Uat("TB-396")
    fun aSecondFingerIsWhereItIs() {
        start("undo,redo,|,clipboard,hide")
        val bar = h.box(h.bar)
        val hide = h.described(s(R.string.hide_keyboard))
        val rest = barCells(h)
        var clicked = false
        hide.setOnClickListener { clicked = true }
        // the first finger's own tap, which would open the page over the bar
        h.described(s(R.string.clipboard)).setOnClickListener {}
        val onHide = h.box(hide).exactCenterX() - bar.left
        send(MotionEvent.ACTION_DOWN, 0 to 400f)
        assertTrue("clipboard's", h.described(s(R.string.clipboard)).isPressed)
        send(MotionEvent.ACTION_POINTER_DOWN or second, 0 to 400f, 1 to onHide)
        assertTrue(hide.isPressed)
        send(MotionEvent.ACTION_CANCEL, 0 to 400f, 1 to onHide)
        // apart from each other as far as a swipe, neither having moved
        twoTaps(400f, onHide)
        assertTrue("收起 tapped", clicked)
        assertEquals("the toolbar stays shut", rest, barCells(h))
    }

    // the empty middle, then the open toolbar's buttons: two fingers apart are no swipe there either
    @Test
    @Uat("TB-396")
    fun twoFingersOnTheMiddleOrTheOpenToolbarAreNoSwipe() {
        prefs.set(internal.toolbarEvenSpacing, false)
        start("undo,redo,theme,globe,emoji,|,hide")
        val rest = barCells(h)
        val bar = h.box(h.bar)
        twoTaps(300f, 800f)
        assertEquals("shut", rest, barCells(h))
        h.drag(Rect(bar.left + 300, bar.top, bar.left + 301, bar.bottom), bar.left + 800f, bar.exactCenterY())
        val open = barCells(h)
        assertTrue("$open", open.size >= rest.size + 4)
        val (first, other) = open[0] to open[3]
        val tapped = mutableListOf<String>()
        for ((name) in listOf(first, other)) h.described(name).setOnClickListener { tapped += name }
        twoTaps(first.second.exactCenterX() - bar.left, other.second.exactCenterX() - bar.left)
        assertEquals("each its own", listOf(first.first, other.first), tapped)
        assertEquals("open", open, barCells(h))
    }

    @Test
    @Uat("TB-396")
    fun addressSuggestionsPutAwayStayAwayAsTheFieldRestarts() {
        val email = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_EMAIL_ADDRESS
        start("undo,|,emoji,voice,hide", email)
        h.tap(h.described(s(R.string.expand_toolbar)))
        h.after(500)
        h.relayout()
        h.drag(h.described(s(R.string.undo)), h.box(h.bar).exactCenterX(), h.box(h.bar).exactCenterY())
        assertEquals(3, barCells(h).size)
        h.service.onStartInput(h.info, true)
        h.service.onStartInputView(h.info, true)
        h.idle()
        h.relayout()
        assertFalse(shown("@qq.com"))
        assertEquals(3, barCells(h).size)
        start("undo,|,emoji,voice,hide", email)
        assertTrue("another field's", shown("@qq.com"))
    }

    // what is said of the dictionaries needs the middle
    @Test
    @Uat("TB-396")
    fun whileTheDictionariesAreMadeTheButtonsStandAtTheSides() {
        start("undo,|,emoji,hide")
        val rest = barCells(h)
        assertEquals(h.box(h.bar).left, rest.first().second.left)
        h.inputView.kawaiiBar.sayWork("正在升级词库", 10)
        h.relayout()
        assertTrue(abs(barCells(h).first().second.right - barCells(h).last().second.left) <= 1)
        h.inputView.kawaiiBar.sayWork(null, 0)
        h.relayout()
        assertEquals(rest, barCells(h))
    }
}
