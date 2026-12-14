/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import android.content.res.Configuration
import android.graphics.Rect
import android.widget.TextView
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.assertRows
import org.fcitx.fcitx5.android.core.CandidateWord
import org.fcitx.fcitx5.android.core.FormattedText
import org.fcitx.fcitx5.android.data.theme.ThemeManager
import org.fcitx.fcitx5.android.host.HostEvent
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.input.keyboard.KeyboardStyle
import org.fcitx.fcitx5.android.input.keyboard.OneHanded
import org.fcitx.fcitx5.android.input.keyboard.SplitDock
import org.fcitx.fcitx5.android.input.keyboard.WideSide
import org.fcitx.fcitx5.android.input.keyboard.WideSideKeyboard
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/** An unfolded foldable upright (7.6 in, as the fold76 AVD): the side area beside the nine keys. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "w673dp-h841dp-port-420dpi")
class FoldableUatTest {

    private var harness: KeyboardHarness? = null
    private val h: KeyboardHarness
        get() = harness ?: KeyboardHarness(im = KeyboardHarness.PINYIN, keyboards = KeyboardHarness.NINE_KEYS).also { harness = it }

    @get:Rule
    val prefs = PrefsRule()

    @After
    fun close() {
        harness?.close()
    }

    private fun side(): WideSideKeyboard? =
        KeyboardHarness.all(h.inputView).filterIsInstance<WideSideKeyboard>().firstOrNull { h.shown(it) }

    private fun sent() = h.api.calls.filter { it.startsWith("sendKey") && "up=false" in it }

    private fun board(): Rect = h.box(h.board)

    private val width get() = h.keyboard.width

    private val arrows get() = listOf(R.string.split_dock_move_left, R.string.split_dock_move_right).map(h.service::getString)

    private fun arrow() = KeyboardHarness.all(h.inputView).firstOrNull { h.shown(it) && it.contentDescription?.toString() in arrows }

    private fun sideKey(label: String) = h.keys(side()!!).first { it.label == label }

    @Test
    @Uat("LS-60")
    fun aPadBesideTheNineKeysTypesAsTheNumberPad() {
        prefs.set(ThemeManager.prefs.splitDock, SplitDock.Right)
        h.start()
        val pad = side() ?: error("no side area")
        assertEquals(WideSideKeyboard.PAD, pad.layout)
        val b = board()
        val p = h.box(pad)
        assertTrue("$p $b", p.left <= 2 && p.right < b.left)
        assertTrue("level with the keys, not at the window's top: $p $b", Math.abs(p.top - b.top) <= 2 && Math.abs(p.bottom - b.bottom) <= 2)
        val a = h.box(arrow()!!)
        assertTrue("$a $p $b", a.left >= p.right && a.right <= b.left)
        h.tap(sideKey("7"))
        val fromSide = sent().last()
        h.tap(h.key("123"))
        h.tap(h.key("7"))
        assertEquals(fromSide, sent().last())
        h.captureBoard("FoldableUatTest/pad_right_pad", pad)
        h.captureBoard("FoldableUatTest/pad_right_nine")
    }

    @Test
    @Uat("LS-63")
    fun theSwapButtonMovesTheKeysAndThePadTogether() {
        prefs.set(ThemeManager.prefs.splitDock, SplitDock.Right)
        h.start()
        h.tap(arrow()!!)
        assertEquals(SplitDock.Left, ThemeManager.prefs.splitDock.getValue())
        val b = board()
        val p = h.box(side()!!)
        assertTrue("$p $b", b.left <= 2 && p.left > b.right && p.right >= width - 2)
    }

    @Test
    @Uat("LS-64")
    fun columnsCentreTheNineKeys() {
        prefs.set(ThemeManager.prefs.wideSide, WideSide.Columns)
        h.start()
        val c = side() ?: error("no columns")
        assertEquals(WideSideKeyboard.COLUMNS, c.layout)
        val b = board()
        val r = h.box(c)
        assertTrue("$r $b", r.left < b.left && r.right > b.right && Math.abs(r.top - b.top) <= 2)
        assertTrue("$b", Math.abs((b.left + b.right) / 2 - width / 2) < width / 20)
        assertNull(arrow())
        val comma = h.keys(c).first { it.label == "，" || it.label == "," }
        assertTrue("${comma.bounds} $b", comma.bounds.right <= b.left)
        h.tap(comma)
        assertTrue(sent().toString(), sent().isNotEmpty())
        h.captureBoard("FoldableUatTest/columns", c)
    }

    @Test
    @Uat("LS-65", "LS-66")
    fun noneAndFullLeaveNoSideArea() {
        prefs.set(ThemeManager.prefs.wideSide, WideSide.None)
        h.start()
        assertNull(side())
        assertNotNull(arrow())
        h.close()
        harness = null
        prefs.set(ThemeManager.prefs.wideSide, WideSide.Pad)
        prefs.set(ThemeManager.prefs.splitDock, SplitDock.Full)
        h.start()
        assertNull(side())
    }

    @Test
    @Uat("LS-67")
    fun oneHandedOrFloatingHasNoSideArea() {
        prefs.setStyle(KeyboardStyle.ONE_HANDED, side = OneHanded.Right)
        h.start()
        assertNull(side())
        h.close()
        harness = null
        prefs.setStyle(KeyboardStyle.FLOATING)
        h.start()
        assertNull(side())
    }

    @Test
    @Uat("LS-60")
    fun panelsStayDockedWithoutAPad() {
        h.start()
        h.tap(h.key("123"))
        assertNull(side())
        assertNotNull(arrow())
    }

    @Test
    @Config(qualifiers = "w337dp-h841dp-port-420dpi")
    @Uat("LS-34")
    fun theOuterScreenHasNoSideArea() {
        h.start()
        assertNull(side())
    }

    @Test
    @Config(qualifiers = "w851dp-h393dp-land-440dpi")
    @Uat("LS-34")
    fun aPhoneOnItsSideSplitsWithoutASideArea() {
        h.start()
        assertNull(side())
    }

    @Test
    @Config(qualifiers = "w1280dp-h800dp-land-240dpi")
    @Uat("LS-72")
    fun aTabletTurnedIsLarge() {
        h.start()
        val pad = side() ?: error("no side area")
        assertTrue("${h.box(pad)} ${board()}", h.box(pad).right < board().left)
        h.captureBoard("FoldableUatTest/tablet_pad", pad)
    }


    private fun typed(code: String, vararg words: String) {
        val panel = HostEvent.InputPanel(FormattedText(arrayOf(code), intArrayOf(0), code.length), FormattedText.Empty, FormattedText.Empty, code = true)
        h.api.inputPanelCached = panel
        h.emit(panel)
        h.api.candidates = Array(words.size) { CandidateWord("", words[it], "") }
        h.api.candidatesCached = HostEvent.Candidates(words.size, h.api.candidates.toList())
        h.emit(h.api.candidatesCached)
    }

    private fun shownTexts(): List<String> =
        KeyboardHarness.all(h.service.window.window!!.decorView).filter { h.shown(it) && it is TextView }.map { (it as TextView).text.toString() }.toList()

    /** Folded or unfolded as the system tells the service: the configuration's size changes, nothing else. */
    private fun resizedTo(qualifiers: String) {
        RuntimeEnvironment.setQualifiers(qualifiers)
        h.service.onConfigurationChanged(Configuration(h.service.resources.configuration))
        h.idle()
        h.relayout()
    }

    @Test
    @Uat("LS-61")
    fun halfTypedPinyinStaysThroughAFoldAndAnUnfold() {
        prefs.set(ThemeManager.prefs.splitDock, SplitDock.Right)
        h.start()
        typed("ni h", "你好", "你会", "你还")
        val calls = h.api.calls.size
        resizedTo("w337dp-h841dp-port-420dpi")
        val folded = shownTexts()
        val sideFolded = side()
        resizedTo("w673dp-h841dp-port-420dpi")
        val unfolded = shownTexts()
        val since = h.api.calls.drop(calls)
        h.tap(h.entry("你好") ?: error("no 你好 to pick in $unfolded"))
        val picked = h.api.calls.drop(calls).filter { it.startsWith("select(") }
        h.emit(HostEvent.Commit("你好", -1))
        assertRows(
            "folded: the code and the candidates" to { assertTrue(folded.toString(), "ni h" in folded && "你好" in folded) },
            "folded: no side area" to { assertNull(sideFolded) },
            "unfolded: the code, the candidates and the side area" to {
                assertTrue(unfolded.toString(), "ni h" in unfolded && "你好" in unfolded)
                assertNotNull(side())
            },
            "nothing told to the engine: no focus out, no reset" to { assertTrue(since.toString(), since.none { it.startsWith("focus") || it.startsWith("reset") }) },
            "你好 picked from the kept page" to { assertEquals(listOf("select(0)"), picked.map { it.substringBefore(",").removeSuffix(")") + ")" }) },
            "and typed" to { assertEquals("你好", h.field.text.toString()) },
        )
    }

    @Test
    @Uat("LS-62")
    fun aKeyHeldThroughAFoldTypesNothing() {
        prefs.set(ThemeManager.prefs.splitDock, SplitDock.Right)
        h.start()
        val calls = h.api.calls.size
        h.press(h.key("6"))
        resizedTo("w337dp-h841dp-port-420dpi")
        h.after(1500)
        h.release()
        h.after(500)
        val sent = h.api.calls.drop(calls).filter { it.startsWith("sendKey") || it.startsWith("select") }
        assertTrue(sent.toString(), sent.isEmpty())
        assertEquals("", h.field.text.toString())
    }

    @Test
    @Uat("LS-61")
    fun anAppRemadeForTheFoldKeepsTheCodeForItsSameField() {
        prefs.set(ThemeManager.prefs.splitDock, SplitDock.Right)
        h.start(fieldId = 7)
        typed("ni h", "你好", "你会")
        val calls = h.api.calls.size
        resizedTo("w337dp-h841dp-port-420dpi")
        h.recreate()
        val shown = shownTexts()
        val kept = h.api.calls.drop(calls)
        h.another()
        val left = h.api.calls.drop(calls).drop(kept.size)
        assertRows(
            "the same field remade: code and candidates still up" to { assertTrue(shown.toString(), "ni h" in shown && "你好" in shown) },
            "the engine kept its code: no focus out" to { assertTrue(kept.toString(), kept.none { it == "focus(false)" || it == "focusOutIn()" }) },
            "another field next: the code goes as at any finish" to { assertTrue(left.toString(), left.any { it == "focus(false)" || it == "focusOutIn()" }) },
        )
    }
}
