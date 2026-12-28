/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import org.fcitx.fcitx5.android.input.inLandscape
import android.view.inputmethod.CursorAnchorInfo
import android.graphics.Matrix
import android.os.SystemClock
import android.view.InputDevice
import android.view.KeyCharacterMap
import android.view.KeyEvent
import android.view.View
import android.view.ViewGroup
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.TextView
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import androidx.recyclerview.widget.RecyclerView
import org.fcitx.fcitx5.android.assertRows
import org.fcitx.fcitx5.android.core.CandidateWord
import org.fcitx.fcitx5.android.core.FcitxKeyMapping
import org.fcitx.fcitx5.android.core.FormattedText
import org.fcitx.fcitx5.android.core.InputMethodEntry
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.cardReading
import org.fcitx.fcitx5.android.engine.learn.control.BlockScope
import org.fcitx.fcitx5.android.engine.learn.control.LearningOp
import org.fcitx.fcitx5.android.engine.learn.control.LearningResult
import org.fcitx.fcitx5.android.engine.learn.control.MenuItem
import org.fcitx.fcitx5.android.engine.learn.control.WordKind
import org.fcitx.fcitx5.android.engine.reading.CandidateCard
import org.fcitx.fcitx5.android.engine.reading.CharCard
import org.fcitx.fcitx5.android.engine.reading.WordCard
import org.fcitx.fcitx5.android.host.HostEvent
import org.fcitx.fcitx5.android.input.CandidatesView
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.input.candidates.CharCardView
import org.fcitx.fcitx5.android.input.candidates.WordCardView
import org.fcitx.fcitx5.android.input.candidates.floating.FloatingCandidatesMode
import org.fcitx.fcitx5.android.input.candidates.floating.FloatingCandidatesOrientation
import org.fcitx.fcitx5.android.input.keyboard.ImKeyboards
import org.fcitx.fcitx5.android.input.keyboard.T9Keyboard
import org.fcitx.fcitx5.android.input.keyboard.TextKeyboard
import org.fcitx.fcitx5.android.input.preedit.CodeRowStyle
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/**
 * A hardware keyboard's key events into the real service, on a fake engine. The configuration says a keyboard is
 * there (`qwerty-keysexposed`), as the system's evaluation of the touch keyboard reads it.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi-keysexposed-qwerty")
class HardwareKeyUatTest {

    private var h: KeyboardHarness? = null

    private fun entry(name: String, label: String = name) = InputMethodEntry(name, name, "", label, "zh_CN")
    private val wubi = entry(InputMethodCatalog.WUBI, "五")

    private fun harness(
        vararg enabled: InputMethodEntry = arrayOf(KeyboardHarness.PINYIN, KeyboardHarness.ENGLISH),
        im: InputMethodEntry = enabled.first(),
        keyboards: ImKeyboards.Chosen? = null,
        codeRow: CodeRowStyle = CodeRowStyle.Embedded,
    ) =
        KeyboardHarness(im = im, keyboards = keyboards, codeRow = codeRow).also {
            h = it
            it.api.availableIme = arrayOf(KeyboardHarness.PINYIN, KeyboardHarness.ENGLISH, wubi)
            it.api.enabledIme = arrayOf(*enabled)
        }

    @After
    fun close() {
        h?.close()
    }

    private var device = KeyCharacterMap.VIRTUAL_KEYBOARD

    private fun event(action: Int, code: Int, meta: Int, repeat: Int = 0): KeyEvent {
        val now = SystemClock.uptimeMillis()
        return KeyEvent(now, now, action, code, repeat, meta, device, 0, 0, InputDevice.SOURCE_KEYBOARD)
    }

    /** Whether the service took it. */
    private fun KeyboardHarness.down(code: Int, meta: Int = 0, repeat: Int = 0): Boolean =
        service.onKeyDown(code, event(KeyEvent.ACTION_DOWN, code, meta, repeat)).also { advance(20) }

    private fun KeyboardHarness.up(code: Int, meta: Int = 0): Boolean =
        service.onKeyUp(code, event(KeyEvent.ACTION_UP, code, meta)).also { advance(20) }

    /** Down and up, then what fcitx says of the input method. */
    private fun KeyboardHarness.press(vararg codes: Int) = codes.forEach {
        down(it)
        up(it)
        synced()
    }

    private fun KeyboardHarness.type(text: String) = text.forEach { press(KeyEvent.keyCodeFromString("KEYCODE_" + if (it == ' ') "SPACE" else it.uppercase())) }

    private var told: String? = null

    // fcitx tells of a switch with an IMChangeEvent; the fake engine only changes what it is on
    private fun KeyboardHarness.synced() {
        val now = api.inputMethodEntryCached
        if (now.uniqueName != told) {
            told = now.uniqueName
            emit(HostEvent.InputMethodChanged(now))
        }
    }

    private fun KeyboardHarness.shiftTap() {
        down(KeyEvent.KEYCODE_SHIFT_LEFT, KeyEvent.META_SHIFT_ON or KeyEvent.META_SHIFT_LEFT_ON)
        up(KeyEvent.KEYCODE_SHIFT_LEFT)
        synced()
    }

    private fun KeyboardHarness.ctrlSpace() {
        down(KeyEvent.KEYCODE_CTRL_LEFT, KeyEvent.META_CTRL_ON)
        down(KeyEvent.KEYCODE_SPACE, KeyEvent.META_CTRL_ON)
        up(KeyEvent.KEYCODE_SPACE, KeyEvent.META_CTRL_ON)
        up(KeyEvent.KEYCODE_CTRL_LEFT)
        synced()
    }

    private fun KeyboardHarness.ctrlShift() {
        down(KeyEvent.KEYCODE_CTRL_LEFT, KeyEvent.META_CTRL_ON)
        down(KeyEvent.KEYCODE_SHIFT_LEFT, KeyEvent.META_CTRL_ON or KeyEvent.META_SHIFT_ON)
        up(KeyEvent.KEYCODE_SHIFT_LEFT, KeyEvent.META_CTRL_ON)
        up(KeyEvent.KEYCODE_CTRL_LEFT)
        synced()
    }

    private val KeyboardHarness.current get() = api.inputMethodEntryCached.uniqueName

    private fun KeyboardHarness.sentKeys() = api.calls.filter { it.startsWith("sendKey") && "up=false" in it }
        .map { Regex("sym=(\\d+)").find(it)!!.groupValues[1].toInt() }
        // Shift, Ctrl and the like go to fcitx too, as on a device: not what was typed
        .filter { it !in 0xffe1..0xffee }
        .map { if (it == FcitxKeyMapping.FcitxKey_space) " " else if (it in 0x21..0x7e) it.toChar().toString() else "#$it" }

    private val KeyboardHarness.touchKeyboardUp get() = inputView.visibility == View.VISIBLE

    private val KeyboardHarness.candidatesView: CandidatesView
        get() = KeyboardHarness.find(service.window.window!!.decorView) ?: error("no CandidatesView")

    private fun KeyboardHarness.touchKeyboardButton() {
        val button = KeyboardHarness.all(service.window.window!!.decorView)
            .first { it.contentDescription == service.getString(R.string.show_touch_keyboard) }
        check(button.performClick())
        idle()
        relayout()
    }

    private inline fun <reified T : View> KeyboardHarness.showing(): Boolean = KeyboardHarness.all(inputView).any { it is T && shown(it) }

    private fun floatingWindowTyping(style: CodeRowStyle, code: String): Pair<String, List<String>> {
        val h = harness(codeRow = style).start()
        h.type(code.take(1))
        val panel = HostEvent.InputPanel(FormattedText(arrayOf(code), intArrayOf(0), code.length), FormattedText.Empty, FormattedText.Empty, code = true)
        h.api.inputPanelCached = panel
        h.emit(panel)
        h.emit(HostEvent.Paged(listOf(CandidateWord("", "你好", "")), 0, false, true))
        val shown = KeyboardHarness.all(h.candidatesView).filter { it.isShown }.filterIsInstance<TextView>()
            .map { it.text.toString() }.filter { it.isNotEmpty() }.toList()
        val field = h.field.text.toString()
        h.close()
        this.h = null
        return field to shown
    }

    @Test
    @Uat("HK-46")
    fun theCodeInTheFieldIsNotInTheFloatingWindowToo() {
        val inField = floatingWindowTyping(CodeRowStyle.InField, "nihao")
        val above = floatingWindowTyping(CodeRowStyle.Embedded, "nihao")
        assertRows(
            "in the field: the code there, the window the candidates alone" to {
                assertEquals("nihao", inField.first)
                assertFalse(inField.second.toString(), inField.second.any { "nihao" in it })
                assertTrue(inField.second.toString(), "你好" in inField.second)
            },
            "on the keyboard: the window draws the code over its candidates, the field none" to {
                assertEquals("", above.first)
                assertTrue(above.second.toString(), above.second.any { "nihao" in it })
            },
        )
    }

    @Test
    @Uat("HK-30")
    fun aCursorReportWithTheWindowGoneShowsNoTouchWindow() {
        val h = harness().start()
        h.type("a")
        val cv = h.candidatesView
        // the IME window not up (split screen): the view detached, its window token null; a touch window shown over it is
        // a BadTokenException
        val parent = cv.parent as ViewGroup
        parent.removeView(cv)
        assertFalse(cv.isAttachedToWindow)
        cv.updateCursorAnchor(floatArrayOf(10f, 900f, 10f, 860f), floatArrayOf(1000f, 2000f))
        cv.updateCursorAnchor(floatArrayOf(1000f, 2000f))
        h.advance(500)
        val popups = shadowOf(RuntimeEnvironment.getApplication())
        assertFalse(popups.latestPopupWindow?.isShowing == true)
        // the window back: the position put off is placed at its first draw
        parent.addView(cv)
        h.advance(500)
        assertTrue("touch window after the window came back", popups.latestPopupWindow?.isShowing == true)
    }

    @Test
    @Uat("HK-02")
    fun keysGoToTheEngineAndTheTouchKeyboardGoes() {
        val h = harness().start()
        assertTrue(h.touchKeyboardUp)
        h.type("nihao ")
        h.type("shi")
        h.press(KeyEvent.KEYCODE_3)
        assertEquals("nihao shi3".map { it.toString() }, h.sentKeys())
        assertFalse(h.touchKeyboardUp)
    }

    @Test
    @Uat("HK-04")
    fun enterAndEscapeGoToTheEngine() {
        val h = harness().start()
        h.type("abc")
        h.press(KeyEvent.KEYCODE_ENTER)
        h.type("xyz")
        h.press(KeyEvent.KEYCODE_ESCAPE)
        val m = FcitxKeyMapping
        assertEquals(listOf("a", "b", "c", "#${m.FcitxKey_Return}", "x", "y", "z", "#${m.FcitxKey_Escape}"), h.sentKeys())
    }

    @Test
    @Uat("HK-05")
    fun backspaceGoesToTheEngine() {
        val h = harness().start()
        h.type("nihao")
        h.press(KeyEvent.KEYCODE_DEL)
        assertEquals("nihao".map { it.toString() } + "#${FcitxKeyMapping.FcitxKey_BackSpace}", h.sentKeys())
    }

    @Test
    @Uat("HK-09")
    fun aShiftTapSwitchesChineseAndEnglish() {
        val h = harness().start()
        h.shiftTap()
        assertEquals(InputMethodCatalog.ENGLISH, h.current)
        h.type("hi ")
        h.shiftTap()
        assertEquals(InputMethodCatalog.PINYIN, h.current)
        h.type("ni ")
        assertEquals("hi ni ".map { it.toString() }, h.sentKeys())
    }

    @Test
    @Uat("HK-10")
    fun shiftWhileTypingSwitchesToEnglish() {
        val h = harness().start()
        h.type("ni")
        h.shiftTap()
        // the engine puts what was typed in as it is when it is switched away (fcitx's own)
        assertEquals(InputMethodCatalog.ENGLISH, h.current)
    }

    @Test
    @Uat("HK-11")
    fun shiftHeldTypesCapitalsAndSwitchesNothing() {
        val h = harness().start()
        h.shiftTap()
        h.api.calls.clear()
        h.down(KeyEvent.KEYCODE_SHIFT_LEFT, KeyEvent.META_SHIFT_ON)
        h.down(KeyEvent.KEYCODE_A, KeyEvent.META_SHIFT_ON)
        h.up(KeyEvent.KEYCODE_A, KeyEvent.META_SHIFT_ON)
        h.up(KeyEvent.KEYCODE_SHIFT_LEFT)
        h.press(KeyEvent.KEYCODE_B)
        assertEquals(InputMethodCatalog.ENGLISH, h.current)
        assertFalse(h.api.calls.toString(), h.api.calls.any { it.startsWith("activateIme") })
        assertTrue(h.sentKeys().toString(), h.sentKeys().containsAll(listOf("A", "b")))
    }

    @Test
    @Uat("HK-12")
    fun ctrlSpaceSwitchesAndTypesNoSpace() {
        val h = harness().start()
        h.ctrlSpace()
        assertEquals(InputMethodCatalog.ENGLISH, h.current)
        h.type("ok")
        h.ctrlSpace()
        assertEquals(InputMethodCatalog.PINYIN, h.current)
        h.type("ni ")
        assertEquals("okni ".map { it.toString() }, h.sentKeys())
    }

    @Test
    @Uat("HK-13")
    fun shiftBackFromEnglishIsWubiNotPinyin() {
        val h = harness(KeyboardHarness.PINYIN, KeyboardHarness.ENGLISH, wubi, im = wubi).start()
        h.synced()
        h.shiftTap()
        assertEquals(InputMethodCatalog.ENGLISH, h.current)
        h.shiftTap()
        assertEquals(InputMethodCatalog.WUBI, h.current)
    }

    @Test
    @Uat("HK-15")
    fun shiftThenCtrlToo() {
        val h = harness().start()
        h.down(KeyEvent.KEYCODE_SHIFT_LEFT, KeyEvent.META_SHIFT_ON)
        h.down(KeyEvent.KEYCODE_CTRL_LEFT, KeyEvent.META_SHIFT_ON or KeyEvent.META_CTRL_ON)
        h.up(KeyEvent.KEYCODE_CTRL_LEFT, KeyEvent.META_SHIFT_ON)
        h.up(KeyEvent.KEYCODE_SHIFT_LEFT)
        h.synced()
        assertEquals(InputMethodCatalog.ENGLISH, h.current)
    }

    @Test
    @Uat("HK-16")
    fun ctrlCAndCtrlVAreForTheApp() {
        val h = harness().start()
        h.api.calls.clear()
        for (code in listOf(KeyEvent.KEYCODE_C, KeyEvent.KEYCODE_V)) {
            h.down(KeyEvent.KEYCODE_CTRL_LEFT, KeyEvent.META_CTRL_ON)
            h.down(code, KeyEvent.META_CTRL_ON)
            h.up(code, KeyEvent.META_CTRL_ON)
            h.up(KeyEvent.KEYCODE_CTRL_LEFT)
        }
        // fcitx passes what it does not take on to the app (forwarded keys)
        assertEquals(InputMethodCatalog.PINYIN, h.current)
        assertFalse(h.api.calls.toString(), h.api.calls.any { it.startsWith("activateIme") || it.startsWith("enumerateIme") || it.startsWith("switchIme") })
    }

    @Test
    @Uat("HK-20")
    fun nineKeysTypedOnAndBack() {
        val h = harness(KeyboardHarness.PINYIN, KeyboardHarness.ENGLISH, keyboards = KeyboardHarness.NINE_KEYS).start()
        h.synced()
        h.type("2026hao ")
        assertEquals("2026hao ".map { it.toString() }, h.sentKeys())
        h.touchKeyboardButton()
        h.synced()
        assertTrue(h.touchKeyboardUp)
        assertTrue(h.showing<T9Keyboard>())
    }

    @Test
    @Uat("HK-25")
    fun noCandidatesWindowKeepsTheTouchKeyboard() {
        val mode = AppPrefs.getInstance().candidates.mode
        mode.setValue(FloatingCandidatesMode.Disabled)
        try {
            val h = harness().start()
            h.type("ni ")
            assertTrue(h.touchKeyboardUp)
            assertEquals("ni ".map { it.toString() }, h.sentKeys())
        } finally {
            mode.setValue(mode.defaultValue)
        }
    }

    @Test
    @Uat("HK-25a")
    fun shortcutsOffSwitchNothing() {
        val on = AppPrefs.getInstance().candidates.switchShortcuts
        on.setValue(false)
        try {
            val h = harness(KeyboardHarness.PINYIN, wubi, KeyboardHarness.ENGLISH).start()
            h.shiftTap()
            h.ctrlShift()
            h.ctrlSpace()
            assertEquals(InputMethodCatalog.PINYIN, h.current)
            h.type("ni ")
            assertEquals("ni ".map { it.toString() }, h.sentKeys().takeLast(3))
            on.setValue(true)
            h.shiftTap()
            assertEquals(InputMethodCatalog.ENGLISH, h.current)
        } finally {
            on.setValue(on.defaultValue)
        }
    }

    // a row all but as wide as the window ran out of it at both ends: the first one's number cut off, the page's arrow
    // under the button
    @Test
    @Uat("KB-131")
    fun aRowNearlyAsWideAsTheWindowKeepsItsNumberAndLeavesTheButton() {
        val h = harness().start()
        h.type("nihao")
        for (more in 0..12) {
            val words = (1..5).map { CandidateWord("$it", "你好" + "好".repeat(if (it == 5) more else 0), "") }
            h.emit(HostEvent.Paged(words, 0, true, true))
            h.relayout()
            val list = KeyboardHarness.all(h.candidatesView).filterIsInstance<RecyclerView>().single()
            val button = KeyboardHarness.all(h.candidatesView).first { it.contentDescription == h.service.getString(R.string.show_touch_keyboard) }
            assertTrue("$more: ${list.left}", list.left >= h.candidatesView.paddingLeft)
            assertTrue("$more: ${list.right} ${button.left}", list.right <= button.left)
        }
    }

    @Test
    @Uat("HK-26")
    fun theCandidatesWindowStandsUp() {
        val orientation = AppPrefs.getInstance().candidates.orientation
        orientation.setValue(FloatingCandidatesOrientation.Vertical)
        try {
            val h = harness().start()
            h.type("shi")
            val words = arrayOf("是", "时", "事").map { CandidateWord("", it, "") }.toTypedArray()
            h.emit(HostEvent.Paged(words.toList(), 0, false, true))
            val cells = KeyboardHarness.all(h.candidatesView).filterIsInstance<TextView>()
                .filter { it.text.toString() in listOf("是", "时", "事") }.toList()
            assertEquals(cells.toString(), 3, cells.size)
            val ys = cells.map { IntArray(2).also(it::getLocationInWindow)[1] }
            val xs = cells.map { IntArray(2).also(it::getLocationInWindow)[0] }
            assertTrue("$xs $ys", ys.zipWithNext().all { (a, b) -> b > a } && xs.distinct().size == 1)
        } finally {
            orientation.setValue(orientation.defaultValue)
        }
    }

    @Test
    @Uat("HK-27")
    fun unpluggedTheTouchKeyboardComesBack() {
        val h = harness().start()
        // the virtual id is also where the tracking starts, so would pass untracked
        device = 7
        h.type("ni ")
        assertFalse(h.touchKeyboardUp)
        val listener = h.service.inputDeviceListener
        listener.onInputDeviceRemoved(8)
        h.idle()
        assertFalse(h.touchKeyboardUp)
        listener.onInputDeviceRemoved(7)
        h.idle()
        assertTrue(h.touchKeyboardUp)
        h.tap(h.key("h"))
        assertTrue(h.api.calls.toString(), h.api.calls.last().startsWith("sendKey"))
    }

    @Test
    @Uat("HK-28")
    @Config(qualifiers = "w851dp-h393dp-land-440dpi-keysexposed-qwerty")
    fun landscapeSplitBack() {
        val h = harness().start()
        h.type("ni ")
        assertFalse(h.touchKeyboardUp)
        h.touchKeyboardButton()
        assertTrue(h.touchKeyboardUp)
        val keyboard = KeyboardHarness.find<TextKeyboard>(h.inputView)
        assertNotNull(keyboard)
        assertEquals(2, h.texts().count { it == "g" })
    }

    @Test
    @Uat("HK-47")
    @Config(qualifiers = "w851dp-h393dp-land-440dpi-keysexposed-qwerty")
    fun theFloatingWindowsCardsAreOneColumn() {
        val h = harness().start()
        h.api.learned = ::learned
        val yinhang = WordCard(
            "银行", listOf("yín", "háng"), listOf("ㄧㄣˊ", "ㄏㄤˊ"),
            listOf(WordCard.Row("银", "yín", "ㄧㄣˊ", "钅", 11, null), WordCard.Row("行", "háng", "ㄏㄤˊ", "行", 6, cardReading("hang", 2))),
        )
        h.api.candidateCards["银行"] = CandidateCard.Word("yín háng", yinhang)
        h.api.charCards["行"] = CharCard("行", listOf(CharCard.Row("háng", "ㄏㄤˊ", listOf("银行"), inWord = true)), "行", 6, null, null)
        h.type("y")
        h.emit(HostEvent.Paged(listOf(CandidateWord("", "银行", ""), CandidateWord("", "因为", "")), 0, false, false))
        val word = KeyboardHarness.all(h.candidatesView).filterIsInstance<TextView>().first { it.isShown && it.text.toString() == "银行" }
        generateSequence(word as View) { it.parent as? View }.first { it.isLongClickable }.performLongClick()
        h.idle()
        val menu = checkNotNull(h.candidatesView.candidateActionMenu)
        fun head() = (menu.listView!!.adapter.getView(0, null, menu.listView!!) as FrameLayout).getChildAt(0)
        check(head().performClick())
        h.idle()
        assertEquals(LinearLayout.VERTICAL, (head() as WordCardView).orientation)
        check((head() as WordCardView).rows[1].performClick())
        h.idle()
        assertEquals(LinearLayout.VERTICAL, (head() as CharCardView).orientation)
        assertTrue("back taken", h.service.onKeyDown(KeyEvent.KEYCODE_BACK, KeyEvent(KeyEvent.ACTION_DOWN, KeyEvent.KEYCODE_BACK)))
        assertFalse("only the card gone by back", menu.isShowing)
        assertTrue(h.candidatesView.isShown)
        generateSequence(word as View) { it.parent as? View }.first { it.isLongClickable }.performLongClick()
        h.idle()
        val again = checkNotNull(h.candidatesView.candidateActionMenu)
        assertTrue(again.isShowing)
        h.service.onFinishInputView(true)
        assertFalse("gone with the keyboard", again.isShowing)
    }

    // the window laid out anew knew no place till the field next told its cursor, which few tell unasked
    @Test
    @Uat("HK-26")
    fun turnedMidTypingTheCandidatesStayInTheWindow() {
        val h = harness().start()
        fun show() = h.emit(HostEvent.Paged(listOf(CandidateWord("", "是", ""), CandidateWord("", "时", "")), 0, false, true))
        h.type("shi")
        show()
        h.service.onUpdateCursorAnchorInfo(CursorAnchorInfo.Builder().setMatrix(Matrix()).setInsertionMarkerLocation(40f, 1900f, 1950f, 1960f, 0).build())
        h.idle()
        h.inLandscape {
            show()
            h.idle()
            val decor = h.service.window.window!!.decorView
            val at = h.candidatesView
            assertTrue("shown", at.isShown)
            assertTrue("${at.x},${at.y} ${at.height} in ${decor.width}x${decor.height}", at.y >= 0 && at.y + at.height <= decor.height && at.x + at.width <= decor.width)
            // the bottom left, as where a field tells no cursor; not the top left over the app
            assertTrue("${at.y} at the bottom of ${decor.height}", at.y + at.height > decor.height / 2)
        }
    }

    private fun learned(op: LearningOp): LearningResult {
        val inner = (op as? LearningOp.OnPage)?.op ?: op
        return if (inner is LearningOp.Menu) {
            LearningResult.Menu(
                inner.text, WordKind.DICTIONARY,
                listOf(MenuItem.DELETE, MenuItem.BLOCK),
                null, BlockScope.EVERYWHERE,
            )
        } else {
            LearningResult.Done(3)
        }
    }

    private fun KeyboardHarness.forgets() = api.calls.filter { it.startsWith("learning(") && "Menu(" !in it }

    @Test
    @Uat("HK-31")
    fun shiftDeleteForgetsTheHighlightedOnceHeld() {
        val h = harness().start()
        h.api.learned = ::learned
        h.type("dl")
        val words = arrayOf("带来", "点了").map { CandidateWord("", it, "") }.toTypedArray()
        h.emit(HostEvent.Paged(words.toList(), 1, false, false))
        h.api.calls.clear()
        h.down(KeyEvent.KEYCODE_SHIFT_LEFT, KeyEvent.META_SHIFT_ON)
        for (r in 0..10) h.down(KeyEvent.KEYCODE_FORWARD_DEL, KeyEvent.META_SHIFT_ON, repeat = r)
        h.up(KeyEvent.KEYCODE_FORWARD_DEL, KeyEvent.META_SHIFT_ON)
        h.up(KeyEvent.KEYCODE_SHIFT_LEFT)
        h.synced()
        val forgets = h.forgets()
        assertEquals(h.api.calls.toString(), 1, forgets.size)
        assertTrue(forgets.single(), "点了" in forgets.single())
        assertFalse(h.api.calls.toString(), h.api.calls.any { it.startsWith("sendKey(sym=${FcitxKeyMapping.FcitxKey_Delete}") })
        assertEquals(InputMethodCatalog.PINYIN, h.current)
    }

    @Test
    @Uat("HK-32")
    fun aQuickShiftDeleteIsNoShiftTap() {
        val h = harness().start()
        h.api.learned = ::learned
        h.type("dl")
        val words = arrayOf("带来", "点了").map { CandidateWord("", it, "") }.toTypedArray()
        h.emit(HostEvent.Paged(words.toList(), 1, false, false))
        h.api.calls.clear()
        h.service.onKeyDown(KeyEvent.KEYCODE_SHIFT_LEFT, event(KeyEvent.ACTION_DOWN, KeyEvent.KEYCODE_SHIFT_LEFT, KeyEvent.META_SHIFT_ON))
        h.service.onKeyDown(KeyEvent.KEYCODE_FORWARD_DEL, event(KeyEvent.ACTION_DOWN, KeyEvent.KEYCODE_FORWARD_DEL, KeyEvent.META_SHIFT_ON))
        h.service.onKeyUp(KeyEvent.KEYCODE_FORWARD_DEL, event(KeyEvent.ACTION_UP, KeyEvent.KEYCODE_FORWARD_DEL, KeyEvent.META_SHIFT_ON))
        h.service.onKeyUp(KeyEvent.KEYCODE_SHIFT_LEFT, event(KeyEvent.ACTION_UP, KeyEvent.KEYCODE_SHIFT_LEFT, 0))
        h.idle()
        h.synced()
        assertEquals(h.api.calls.toString(), 1, h.forgets().size)
        assertEquals(InputMethodCatalog.PINYIN, h.current)
    }
}
