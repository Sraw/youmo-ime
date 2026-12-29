/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import android.content.res.Configuration
import android.graphics.Rect
import android.view.View
import android.widget.TextView
import androidx.core.graphics.Insets
import androidx.core.view.DisplayCutoutCompat
import androidx.core.view.WindowInsetsCompat
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.assertRows
import org.fcitx.fcitx5.android.core.CandidateWord
import org.fcitx.fcitx5.android.core.FormattedText
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.data.theme.ThemeManager
import org.fcitx.fcitx5.android.engine.learn.control.BlockScope
import org.fcitx.fcitx5.android.engine.learn.control.LearningResult
import org.fcitx.fcitx5.android.engine.learn.control.MenuItem
import org.fcitx.fcitx5.android.engine.learn.control.WordKind
import org.fcitx.fcitx5.android.host.HostEvent
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.input.candidates.expanded.ExpandedCandidateLayout
import org.fcitx.fcitx5.android.input.keyboard.KeyboardStyle
import org.fcitx.fcitx5.android.input.keyboard.OneHanded
import org.fcitx.fcitx5.android.input.keyboard.SplitDock
import org.fcitx.fcitx5.android.input.keyboard.WideSide
import org.fcitx.fcitx5.android.input.keyboard.WideSideKeyboard
import org.fcitx.fcitx5.android.input.keyboard.canvas.PopupSceneView
import org.fcitx.fcitx5.android.input.picker.PickerGridView
import org.fcitx.fcitx5.android.input.picker.PickerLayout
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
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

/** The side area beside the nine keys: an unfolded foldable upright (7.6 in, as the fold76 AVD), a phone on its side, a tablet. */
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
        h.chinesePunctuation()
        val comma = h.keys(c).first { it.label == "，" }
        assertTrue("${comma.bounds} $b", comma.bounds.right <= b.left)
        h.tap(comma)
        assertTrue(sent().toString(), sent().isNotEmpty())
        h.captureBoard("FoldableUatTest/columns", c)
        // as they type, the marks turned English
        h.chinesePunctuation(marks = emptyMap())
        val shown = h.keys(c).map { it.label }
        assertTrue("$shown", "," in shown && "，" !in shown)
    }

    // a cutout's strip is padded like the side margins: the side area's places start after either
    @Test
    @Uat("LS-60", "LS-64", "LS-78")
    fun theSideAreaStartsAfterTheSideMargin() {
        prefs.set(AppPrefs.getInstance().keyboard.keyboardSidePaddingFollowTheme, false)
        prefs.set(AppPrefs.getInstance().keyboard.keyboardSidePadding, 24)
        // a screen this wide counts as turned (ScreenShape.landscape), so its padding is the landscape one
        prefs.set(AppPrefs.getInstance().keyboard.keyboardSidePaddingLandscape, 24)
        val margin = (24 * h.service.resources.displayMetrics.density).toInt()
        prefs.set(ThemeManager.prefs.wideSide, WideSide.Columns)
        h.start()
        val r = h.box(side() ?: error("no columns"))
        assertTrue("$r in $width", Math.abs(r.left - (width - r.right)) <= 2 && r.left >= margin - 2)
        val b = board()
        assertTrue("$b", Math.abs((b.left + b.right) / 2 - width / 2) <= 2)
        harness?.close()
        harness = null
        prefs.set(ThemeManager.prefs.wideSide, WideSide.Pad)
        prefs.set(ThemeManager.prefs.splitDock, SplitDock.Right)
        h.start()
        val p = h.box(side() ?: error("no pad"))
        assertTrue("$p", Math.abs(p.left - margin) <= 2 && p.right < board().left)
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
    @Uat("LS-34", "LS-72")
    fun theOuterScreenHasNoSideArea() {
        h.start()
        assertNull(side())
    }

    @Test
    @Config(qualifiers = "w851dp-h393dp-land-440dpi")
    @Uat("LS-83")
    fun aPhoneOnItsSideHasThePadToo() {
        prefs.set(ThemeManager.prefs.splitDock, SplitDock.Left)
        h.start()
        val pad = side() ?: error("no side area")
        assertEquals(WideSideKeyboard.PAD, pad.layout)
        val b = board()
        val p = h.box(pad)
        assertTrue("$p $b in $width", b.left <= 2 && p.left > b.right && p.right >= width - 2)
        val density = h.service.resources.displayMetrics.density
        val low = h.keys(pad).filter { it.label in listOf("1", "5", "9", "0") }.minOf { minOf(it.bounds.height(), it.bounds.width()) / density }
        assertTrue("a key $low dp", low >= 32)
        h.tap(sideKey("7"))
        assertEquals(1, sent().size)
        h.captureBoard("FoldableUatTest/phone_turned_pad", pad)
    }

    @Test
    @Config(qualifiers = "w851dp-h393dp-land-440dpi")
    @Uat("LS-83")
    fun aPhoneOnItsSideHasTheColumnsToo() {
        prefs.set(ThemeManager.prefs.wideSide, WideSide.Columns)
        h.start()
        assertEquals(WideSideKeyboard.COLUMNS, (side() ?: error("no columns")).layout)
        val b = board()
        assertTrue("$b", Math.abs((b.left + b.right) / 2 - width / 2) < width / 20)
        assertNull(arrow())
    }

    /** The input view [wide] px across: a window less than the screen, whose navigation bar is at its side. */
    private fun across(wide: Int) {
        val v = h.inputView
        val high = v.height
        v.measure(View.MeasureSpec.makeMeasureSpec(wide, View.MeasureSpec.EXACTLY), View.MeasureSpec.makeMeasureSpec(high, View.MeasureSpec.EXACTLY))
        v.layout(0, 0, wide, high)
    }

    @Test
    @Config(qualifiers = "w851dp-h393dp-land-440dpi")
    @Uat("LS-83")
    fun theSideAreaStaysOffANavigationBarBesideIt() {
        prefs.set(ThemeManager.prefs.splitDock, SplitDock.Left)
        h.start()
        val wide = h.inputView.width - (48 * h.service.resources.displayMetrics.density).toInt()
        across(wide)
        val p = h.box(side() ?: error("no side area"))
        assertTrue("$p in $wide", p.right in wide - 3..wide && p.left > board().right)
        prefs.set(ThemeManager.prefs.wideSide, WideSide.Columns)
        across(wide)
        val c = h.box(side() ?: error("no columns"))
        assertTrue("$c in $wide", Math.abs(c.left - (wide - c.right)) <= 3)
    }

    @Test
    @Config(qualifiers = "w851dp-h393dp-land-440dpi")
    @Uat("LS-83")
    fun noSideKeyGoesUnderACutoutTheKeysReachUnder() {
        prefs.set(ThemeManager.prefs.landscapeUnderCutout, true)
        val cut = 150
        // before Android 11 a cutout is told as itself alone, from it on as the insets of its type
        val turned = WindowInsetsCompat.Builder().setDisplayCutout(DisplayCutoutCompat(Rect(cut, 0, 0, 0), null))
            .setInsets(WindowInsetsCompat.Type.displayCutout(), Insets.of(cut, 0, 0, 0)).build().toWindowInsets()!!
        h.start()
        h.inputView.dispatchApplyWindowInsets(turned)
        h.relayout()
        val p = h.box(side() ?: error("no side area"))
        assertTrue("$p", p.left in cut..cut + 3 && board().right >= width - 2)
        // at the other side only the keyboard is under it
        prefs.set(ThemeManager.prefs.splitDock, SplitDock.Left)
        h.relayout()
        assertTrue("${board()}", board().left <= 2)
        assertTrue("${h.box(side()!!)}", h.box(side()!!).right >= width - 2)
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

    /** Turned by 180°: no size changes, only the window's hidden configuration (its rotation, or its bounds below Android 11). */
    private fun turnedOver() {
        val c = Configuration(h.service.resources.configuration)
        val window = Configuration::class.java.getField("windowConfiguration").get(c)!!
        val int = Int::class.javaPrimitiveType
        val rotation = runCatching { window.javaClass.getMethod("setRotation", int) }.getOrNull()
        if (rotation != null) {
            rotation.invoke(window, (window.javaClass.getMethod("getRotation").invoke(window) as Int + 2) % 4)
        } else {
            window.javaClass.getMethod("setAppBounds", int, int, int, int).invoke(window, 0, 0, 1, 1)
        }
        assertEquals("only the hidden bit", 0x20000000, h.service.resources.configuration.diff(c))
        h.service.onConfigurationChanged(c)
        h.idle()
        h.relayout()
    }

    @Test
    @Uat("LC-47")
    fun turnedOverTheKeyboardAndTheCodeStay() {
        h.start()
        typed("ni h", "你好", "你会")
        val view = h.inputView
        val calls = h.api.calls.size
        turnedOver()
        val shown = shownTexts()
        val since = h.api.calls.drop(calls)
        assertRows(
            "not made anew" to { assertTrue(view === h.inputView) },
            "the code and the candidates" to { assertTrue(shown.toString(), "ni h" in shown && "你好" in shown) },
            "nothing told to the engine: no focus out, no reset" to { assertTrue(since.toString(), since.none { it.startsWith("focus") || it.startsWith("reset") }) },
            "nothing typed" to { assertEquals("", h.field.text.toString()) },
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

    private fun committed(since: Int) = h.api.calls.drop(since).filter { it.startsWith("sendKey") || it.startsWith("select") }

    private fun popupUp() = KeyboardHarness.all(h.inputView).any { it is PopupSceneView && h.shown(it) }

    @Test
    @Uat("LS-62")
    fun aLongPressPopupUpThroughAFoldIsCancelled() {
        harness = KeyboardHarness()
        h.start()
        val calls = h.api.calls.size
        h.press(h.key("a"))
        h.after(AppPrefs.getInstance().keyboard.longPressDelay.getValue() + 100L)
        val before = h.popupChoices().map { it.text }
        resizedTo("w337dp-h841dp-port-420dpi")
        val after = popupUp()
        h.release()
        h.after(500)
        assertRows(
            "the popup was up" to { assertTrue(before.toString(), before.isNotEmpty()) },
            "folded: no popup" to { assertFalse(after) },
            "nothing typed" to { assertTrue(committed(calls).toString(), committed(calls).isEmpty()) },
            "the field empty" to { assertEquals("", h.field.text.toString()) },
        )
    }

    @Test
    @Uat("LS-62")
    fun anEmojiTonePickerUpThroughAFoldIsCancelled() {
        harness = KeyboardHarness()
        h.start()
        h.tap(h.described(h.service.getString(R.string.a11y_key_emoji)))
        h.tap(KeyboardHarness.find<PickerLayout>(h.inputView)!!.tabsUi.root.getChildAt(2))
        val grid = KeyboardHarness.find<PickerGridView>(h.inputView)!!
        var thumb: View? = null
        repeat(30) {
            thumb = thumb ?: KeyboardHarness.cells(grid).firstOrNull { KeyboardHarness.cellText(it) == "👍" }
            if (thumb == null) grid.scrollBy(0, grid.height / 3).also { h.relayout() }
        }
        val calls = h.api.calls.size
        h.press(thumb ?: error("no 👍 in the grid"))
        h.after(AppPrefs.getInstance().keyboard.longPressDelay.getValue() + 100L)
        val tones = h.popupChoices().map { it.text }
        resizedTo("w337dp-h841dp-port-420dpi")
        val after = popupUp()
        h.release()
        h.after(500)
        assertRows(
            "the tones were up" to { assertTrue(tones.toString(), tones.any { it.startsWith("👍") && it != "👍" }) },
            "folded: no tones" to { assertFalse(after) },
            "nothing typed" to { assertTrue(committed(calls).toString(), committed(calls).isEmpty()) },
            "the field empty" to { assertEquals("", h.field.text.toString()) },
        )
    }

    @Test
    @Uat("LS-62")
    fun theCandidateMenuUpThroughAFoldCloses() {
        h.api.learned = { LearningResult.Menu("你好", WordKind.DICTIONARY, listOf(MenuItem.BLOCK, MenuItem.PIN), null, BlockScope.EVERYWHERE) }
        h.start()
        typed("ni h", "你好", "你会")
        val calls = h.api.calls.size
        val word = KeyboardHarness.all(h.inputView).filterIsInstance<TextView>().first { h.shown(it) && it.text.toString() == "你好" }
        generateSequence(word as View) { it.parent as? View }.first { it.isLongClickable }.performLongClick()
        h.idle()
        val menu = h.inputView.candidateActionMenu
        val wasUp = menu?.isShowing == true
        resizedTo("w337dp-h841dp-port-420dpi")
        val shown = shownTexts()
        assertRows(
            "the menu was up" to { assertTrue(wasUp) },
            "folded: the menu closed" to { assertFalse(menu?.isShowing == true || h.inputView.candidateActionMenu?.isShowing == true) },
            "the code kept" to { assertTrue(shown.toString(), "ni h" in shown && "你好" in shown) },
            "nothing typed" to { assertTrue(committed(calls).toString(), committed(calls).isEmpty()) },
            "the field empty" to { assertEquals("", h.field.text.toString()) },
        )
    }

    @Test
    @Uat("LS-62")
    fun expandedCandidatesThroughAFoldClose() {
        harness = KeyboardHarness()
        h.start()
        typed("ni h", *Array(80) { "字$it" })
        val calls = h.api.calls.size
        h.tap(h.described(h.service.getString(R.string.expand_candidates_list)))
        val wasUp = KeyboardHarness.find<ExpandedCandidateLayout.Keyboard>(h.inputView)?.let(h::shown) == true
        resizedTo("w337dp-h841dp-port-420dpi")
        val shown = shownTexts()
        assertRows(
            "expanded" to { assertTrue(wasUp) },
            "folded: back on the keyboard" to { assertFalse(KeyboardHarness.find<ExpandedCandidateLayout.Keyboard>(h.inputView)?.let(h::shown) == true) },
            "the code kept" to { assertTrue(shown.toString(), "ni h" in shown && "字0" in shown) },
            "nothing typed" to { assertTrue(committed(calls).toString(), committed(calls).isEmpty()) },
            "the field empty" to { assertEquals("", h.field.text.toString()) },
        )
    }

    @Test
    @Uat("LS-61")
    fun aFoldToAScreenOfAnotherDensityKeepsTheCode() {
        h.start()
        typed("ni h", "你好", "你会")
        val calls = h.api.calls.size
        resizedTo("w337dp-h841dp-port-480dpi")
        val shown = shownTexts()
        val since = h.api.calls.drop(calls)
        assertRows(
            "the code and the candidates" to { assertTrue(shown.toString(), "ni h" in shown && "你好" in shown) },
            "nothing told to the engine" to { assertTrue(since.toString(), since.none { it.startsWith("focus") || it.startsWith("reset") }) },
        )
    }
}
