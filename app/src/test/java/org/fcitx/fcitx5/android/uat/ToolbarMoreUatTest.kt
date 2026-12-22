/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import android.graphics.Rect
import android.graphics.drawable.ShapeDrawable
import android.view.View
import android.widget.TextView
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.data.theme.ThemeManager
import org.fcitx.fcitx5.android.engine.handwriting.InkReading
import org.fcitx.fcitx5.android.host.HostEvent
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.input.bar.ui.ToolButton
import org.fcitx.fcitx5.android.input.handwriting.HandwritingRecognition
import org.fcitx.fcitx5.android.input.keyboard.KeyboardStyle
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

/** The menu key as ⋯ where the toolbar has nothing to show, 手写 in the panel as on the bar, the narrowest bar's middle. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi", shadows = [HideRecordingShadow::class])
class ToolbarMoreUatTest {

    private var harness: KeyboardHarness? = null
    private val h: KeyboardHarness get() = harness ?: KeyboardHarness().also { harness = it }

    @get:Rule
    val prefs = PrefsRule()

    // the app's recognizer is native, not on the JVM: one that loads and reads nothing, so 手写 stays on
    private val reader = HandwritingRecognition.shared.reader.also {
        HandwritingRecognition.shared.reader = object : HandwritingRecognition.Reader {
            override val loadable = true
            override fun load() = Unit
            override fun read(strokes: List<FloatArray>): InkReading? = null
        }
    }

    @After
    fun close() {
        harness?.close()
        HandwritingRecognition.shared.reader = reader
    }

    private fun s(id: Int) = h.service.getString(id)

    private val internal get() = AppPrefs.getInstance().internal

    private fun has(d: Int) = KeyboardHarness.all(h.inputView).any { h.shown(it) && it.contentDescription?.toString() == s(d) }

    private fun panelOpen() = has(R.string.back_to_keyboard)

    private fun backToKeyboard() {
        h.tap(h.described(s(R.string.back_to_keyboard)))
        h.after(1000)
        h.relayout()
    }

    // none of the toolbar's to show: the menu key is ⋯ itself, but the arrow back over a clipboard suggestion; a greyed 手写 counts
    @Test
    @Uat("TB-69")
    fun aToolbarWithNothingToShowHasMoreForTheMenuKey() {
        prefs.set(internal.toolbarButtons, "-undo,-redo,-cursor_move,-clipboard,-globe,|,emoji,handwriting,voice,hide")
        h.start()
        val cells = ToolbarSpacingUatTest.barCells(h)
        assertEquals(cells.toString(), s(R.string.toolbar_more), cells.first().first)
        assertFalse("never opened", has(R.string.hide_toolbar) || has(R.string.expand_toolbar))
        ToolbarSpacingUatTest.assertOnSlots(cells)
        h.tap(h.described(s(R.string.toolbar_more)))
        h.waitFor("⋯'s panel") { h.relayout(); panelOpen() }
        backToKeyboard()
        h.copied("a clip to paste")
        h.waitFor("the clip offered") { h.relayout(); KeyboardHarness.all(h.bar).any { h.shown(it) && it is TextView && it.text.toString() == "a clip to paste" } }
        assertFalse(has(R.string.toolbar_more))
        h.tap(h.described(s(R.string.toolbar_back)))
        h.relayout()
        assertEquals(cells, ToolbarSpacingUatTest.barCells(h))
        assertFalse(has(R.string.hide_toolbar))
        prefs.set(internal.toolbarButtons, "handwriting,|,emoji,voice,hide")
        h.emit(HostEvent.InputMethodChanged(KeyboardHarness.ENGLISH))
        h.relayout()
        assertFalse(has(R.string.toolbar_more))
        h.tap(h.described(s(R.string.expand_toolbar)))
        h.relayout()
        assertTrue(has(R.string.hide_toolbar))
        val greyed = h.described(h.service.getString(R.string.handwriting_unavailable, s(R.string.handwriting))) as ToolButton
        assertEquals(0.38f, greyed.alpha, 0.01f)
    }

    private fun offered(text: String) {
        h.waitFor("$text offered") { h.relayout(); KeyboardHarness.all(h.bar).any { h.shown(it) && it is TextView && it.text.startsWith(text) } }
    }

    // buttons in every slot: a clip and a sum over all but the first and the last, told to a screen reader, and back
    @Test
    @Uat("TB-395")
    fun aFullBarMakesWayForAClipAndASumAndIsAsItWas() {
        val pins = "emoji,handwriting,voice,hide,|,theme,globe,redo,clipboard,cursor_move"
        for (stored in listOf("undo,|,$pins,+", "undo,-more,|,$pins,input_method_settings,+,!more")) {
            prefs.set(internal.toolbarButtons, stored)
            h.start()
            h.relayout()
            val cells = ToolbarSpacingUatTest.barCells(h)
            assertEquals(stored, 10, cells.size)
            assertFalse(stored, has(R.string.expand_toolbar))
            fun covered() {
                val now = ToolbarSpacingUatTest.barCells(h).map { it.first }
                assertEquals(stored, listOf(s(R.string.toolbar_back), cells.last().first), listOf(now.first(), now.last()))
                assertTrue("$stored: $now", now.none { n -> n in cells.dropLast(1).map { it.first } })
            }
            for (clip in listOf("one clip", "the next clip")) {
                h.copied(clip)
                offered(clip)
                covered()
                h.tap(h.described(s(R.string.toolbar_back)))
                h.relayout()
                assertEquals(stored, cells, ToolbarSpacingUatTest.barCells(h))
            }
            h.field.setText("3+4")
            h.field.setSelection(3)
            h.idle()
            h.emit(HostEvent.Commit("=", -1))
            offered("3+4=7")
            covered()
            h.tap(h.described(s(R.string.toolbar_back)))
            h.relayout()
            assertEquals(stored, cells, ToolbarSpacingUatTest.barCells(h))
        }
    }

    // with a toolbar to open the arrow opens it, and what it put away does not come back by another keyboard or a fold
    @Test
    @Uat("TB-395")
    fun theArrowOverASumOpensTheToolbarAndTheSumIsGone() {
        h.start()
        h.relayout()
        val cells = ToolbarSpacingUatTest.barCells(h)
        h.field.setText("3+4")
        h.field.setSelection(3)
        h.idle()
        h.emit(HostEvent.Commit("=", -1))
        offered("3+4=7")
        h.tap(h.described(s(R.string.expand_toolbar)))
        h.after(500)
        h.relayout()
        h.tap(h.key("123"))
        h.relayout()
        h.tap(h.key(s(R.string.picker_back)))
        h.relayout()
        assertTrue(has(R.string.hide_toolbar))
        h.tap(h.described(s(R.string.hide_toolbar)))
        h.after(500)
        h.relayout()
        assertEquals(cells, ToolbarSpacingUatTest.barCells(h))
        assertFalse(KeyboardHarness.all(h.bar).any { h.shown(it) && it is TextView && it.text.startsWith("3+4") })
    }

    @Test
    @Uat("TB-394")
    fun moreAtTheLeftWithNothingToOpenHasNoArrowBesideIt() {
        prefs.set(internal.toolbarButtons, "-undo,-redo,-cursor_move,-clipboard,-globe,|,emoji,handwriting,voice,hide,|,more")
        h.start()
        assertFalse(has(R.string.toolbar_more) || has(R.string.expand_toolbar) || has(R.string.hide_toolbar))
        h.tap(h.described(s(R.string.status_area)))
        h.waitFor("⋯'s panel") { h.relayout(); panelOpen() }
        backToKeyboard()
        // the arrow stays an arrow where the toolbar has a button, and its panel is ⋯'s still
        prefs.set(internal.toolbarButtons, "undo,|,emoji,handwriting,voice,hide,|,more")
        h.relayout()
        h.tap(h.described(s(R.string.expand_toolbar)))
        h.relayout()
        assertTrue(has(R.string.undo) && has(R.string.status_area) && has(R.string.hide_toolbar))
        h.tap(h.described(s(R.string.status_area)))
        h.waitFor("⋯'s panel") { h.relayout(); panelOpen() }
    }

    @Test
    @Uat("TB-67")
    fun handwritingInMoresPanelIsGreyedAndLitAsOnTheBar() {
        prefs.set(internal.toolbarButtons, "undo,redo,cursor_move,clipboard,quick_input,handwriting,|,emoji,voice,hide")
        prefs.set(internal.handwritingOpen, true)
        h.start()
        h.tap(h.described(s(R.string.expand_toolbar)))
        assertEquals(s(R.string.handwriting), ToolbarSpacingUatTest.openMore(h).first())
        val lit = entry(s(R.string.handwriting))
        assertEquals(1f, lit.alpha, 0.01f)
        assertEquals(ThemeManager.activeTheme.genericActiveBackgroundColor, background(lit))
        backToKeyboard()
        h.emit(HostEvent.InputMethodChanged(KeyboardHarness.ENGLISH))
        h.relayout()
        val greyedName = h.service.getString(R.string.handwriting_unavailable, s(R.string.handwriting))
        assertEquals(greyedName, ToolbarSpacingUatTest.openMore(h).first())
        val greyed = entry(greyedName)
        assertEquals(0.38f, greyed.alpha, 0.01f)
        assertEquals(ThemeManager.activeTheme.keyBackgroundColor, background(greyed))
    }

    private fun entry(label: String): View {
        val text = KeyboardHarness.all(h.inputView).first { h.shown(it) && it is TextView && it.text.toString() == label }
        return generateSequence(text) { it.parent as? View }.first { it.hasOnClickListeners() }
    }

    private fun background(cell: View): Int =
        KeyboardHarness.all(cell).firstNotNullOf { (it.background as? ShapeDrawable)?.paint?.color }

    // the floating keyboard at its narrowest (260 dp): a clipboard suggestion and a sum's result each over all but the ends
    @Test
    @Uat("TB-68")
    fun theSmallestBarHoldsAClipAndASum() {
        prefs.setStyle(KeyboardStyle.FLOATING)
        prefs.set(internal.floatingPortraitWidthDp, 260f)
        h.start()
        val cells = ToolbarSpacingUatTest.barCells(h)
        val middle = Rect(cells.first().second.right, cells.first().second.top, cells.last().second.left, cells.first().second.bottom)
        val ends = listOf(cells.first(), cells.last())
        fun assertInMiddle(what: String, text: String) {
            val view = KeyboardHarness.all(h.bar).first { h.shown(it) && it is TextView && it.text.startsWith(text) } as TextView
            for (v in generateSequence<View>(view) { it.parent as? View }.takeWhile { it !== h.bar }.filter { it.hasOnClickListeners() } + view) {
                val b = h.box(v)
                assertTrue("$what $b in the middle $middle", b.left >= middle.left - 1 && b.right <= middle.right + 1)
            }
            assertEquals(what, ends, ToolbarSpacingUatTest.barCells(h))
        }
        val clip = "a clip far longer than the narrowest bar's"
        h.copied("$clip middle")
        h.waitFor("the clip offered") { h.relayout(); KeyboardHarness.all(h.bar).any { h.shown(it) && it is TextView && it.text.startsWith(clip) } }
        assertInMiddle("the clip", clip)
        h.field.setText("123456789*987654321")
        h.field.setSelection(19)
        h.idle()
        h.emit(HostEvent.Commit("=", -1))
        h.relayout()
        val sum = "123456789*987654321=1.21932631"
        h.waitFor("the sum offered") { h.relayout(); KeyboardHarness.all(h.bar).any { h.shown(it) && it is TextView && it.text.startsWith(sum) } }
        assertInMiddle("the sum", sum)
        h.field.setSelection(0)
        h.relayout()
        // the clip is back from under the sum: the arrow lets it go
        for (key in listOf(R.string.expand_toolbar, R.string.hide_toolbar)) {
            h.tap(h.described(s(key)))
            h.relayout()
        }
        assertEquals(cells, ToolbarSpacingUatTest.barCells(h))
    }
}
