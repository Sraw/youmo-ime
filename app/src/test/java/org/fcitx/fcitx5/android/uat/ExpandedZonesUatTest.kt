/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import android.graphics.Rect
import android.view.View
import android.widget.TextView
import androidx.recyclerview.widget.RecyclerView
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.core.CandidateWord
import org.fcitx.fcitx5.android.core.EngineState
import org.fcitx.fcitx5.android.core.FormattedText
import org.fcitx.fcitx5.android.core.InputMethodEntry
import org.fcitx.fcitx5.android.core.UNICODE
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.data.theme.TestThemes
import org.fcitx.fcitx5.android.engine.runtime.Keyboard
import org.fcitx.fcitx5.android.host.HostEvent
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.input.candidates.expanded.ExpandedCandidateLayout
import org.fcitx.fcitx5.android.input.candidates.expanded.ExpandedZonesMask
import org.fcitx.fcitx5.android.input.keyboard.KeyDrawing
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/**
 * 展开候选's page in two while pinyin is typed and 笔画筛选 draws: a line on its left 70% filters as 筛选方式 reads it (the
 * bar's key, to the engine), a tap there still picks; its right drags the list. The first time it opens so a mask names
 * the two, taking no touch.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi")
class ExpandedZonesUatTest {

    @get:Rule
    val prefs = PrefsRule()

    private var open: KeyboardHarness? = null
    private val h get() = open!!

    private val kind = AppPrefs.getInstance().internal.expandedFilterKind
    private val seen = AppPrefs.getInstance().internal.expandedZonesHintSeen

    @After
    fun close() {
        open?.close()
        open = null
        EngineState.reset()
    }

    private fun start(drawing: KeyDrawing = KeyDrawing.StrokeFilter, im: InputMethodEntry = KeyboardHarness.PINYIN) {
        prefs.set(AppPrefs.getInstance().keyboard.keyDrawing, drawing)
        open = KeyboardHarness(TestThemes.PixelLight, im = im).start()
    }

    private fun page(typing: Boolean = true) {
        val preedit = FormattedText(arrayOf("hao"), intArrayOf(0), 3)
        h.api.inputPanelCached = HostEvent.InputPanel(preedit, FormattedText.Empty, FormattedText.Empty)
        h.emit(h.api.inputPanelCached)
        EngineState.filterState.value = EngineState.FilterState(typing = typing)
        h.idle()
        val words = Array(80) { "字$it" }
        h.api.candidates = Array(words.size) { CandidateWord("", words[it], "") }
        h.emit(HostEvent.Candidates(words.size, h.api.candidates.toList()))
        h.tap(h.described(h.service.getString(R.string.expand_candidates_list)))
    }

    private fun layout() = KeyboardHarness.find<ExpandedCandidateLayout>(h.inputView)?.takeIf { h.shown(it) }!!

    private fun mask() = KeyboardHarness.find<ExpandedZonesMask>(h.inputView)

    private val rv: RecyclerView get() = layout().recyclerView

    private fun first() = (0 until rv.childCount).map(rv::getChildAt).filter { it.top >= 0 }.minOf(rv::getChildAdapterPosition)

    private val filters = Keyboard.FILTER_STROKES + Keyboard.FILTER_TONES

    private fun sent() = h.api.calls.filter { "up=false" in it }.mapNotNull { call -> filters.firstOrNull { "sym=${UNICODE + it}," in call } }

    private fun dp(v: Float) = v * h.service.resources.displayMetrics.density

    /** A line from [share] of the page's width across, the list's middle down, by [dx], [dy] dp. */
    private fun line(share: Float, dx: Float, dy: Float) {
        val page = h.box(layout())
        val x = (page.left + page.width() * share).toInt()
        val y = h.box(rv).centerY()
        h.drag(Rect(x - 1, y - 1, x + 1, y + 1), x + dp(dx), y + dp(dy), steps = 16)
        h.after(500)
        h.relayout()
    }

    private fun cell(position: Int): View {
        val word = KeyboardHarness.all(rv.findViewHolderForAdapterPosition(position)!!.itemView).filterIsInstance<TextView>().first().text.toString()
        val text = KeyboardHarness.all(rv).filterIsInstance<TextView>().first { h.shown(it) && it.text.toString() == word }
        return generateSequence(text as View) { it.parent as? View }.first { it.hasOnClickListeners() }
    }

    // a finger's tap, through the page's touch handling
    private fun touch(v: View) {
        val f = h.finger(v, h.at(v))
        h.after(50)
        f.up(h.at(v))
    }

    @Test
    @Uat("PY-348")
    fun aLineOnTheLeftFiltersByStrokeTheListStayingAndATapThereStillPicks() {
        seen.setValue("1")
        start()
        page()
        h.api.calls.clear()
        // 丿: down to the left
        line(0.4f, -40f, 60f)
        assertEquals(listOf(Keyboard.FILTER_STROKES.first + 2), sent())
        assertEquals(0, first())
        h.api.calls.clear()
        touch(cell(0))
        assertTrue(h.api.calls.toString(), h.api.calls.any { it.startsWith("select(") })
        assertEquals(emptyList<Int>(), sent())
    }

    @Test
    @Uat("PY-349")
    fun theRightPartScrollsAndFiltersNothing() {
        seen.setValue("1")
        start()
        page()
        h.api.calls.clear()
        line(0.78f, 0f, -200f)
        assertTrue("dragged down the list", first() > 0)
        assertEquals(emptyList<Int>(), sent())
    }

    @Test
    @Uat("PY-350")
    fun tonesChosenTheLeftReadsTones() {
        seen.setValue("1")
        prefs.set(kind, AppPrefs.FILTER_TONE)
        start()
        page()
        h.api.calls.clear()
        // ˋ: down to the right
        line(0.2f, 60f, 60f)
        assertEquals(listOf(Keyboard.FILTER_TONES.first + 3), sent())
    }

    @Test
    @Uat("PY-351")
    fun notSplitWhereStrokesAreNotDrawnNorForEnglishNorWhileOffering() {
        start(drawing = KeyDrawing.Off)
        page()
        assertNull(layout().zones)
        assertNull("no mask", mask())
        close()
        start(im = KeyboardHarness.ENGLISH)
        page()
        assertNull(layout().zones)
        close()
        start()
        page(typing = false)
        assertNull(layout().zones)
        assertEquals("", seen.getValue())
    }

    @Test
    @Uat("PY-352")
    fun theMaskShowsTheFirstTimeATouchStillPicksAndOnceMoreWhereTouchedAtOnce() {
        // 移除动画: Robolectric's frames move the clock, a fade past a tap's long press
        prefs.set(AppPrefs.getInstance().advanced.disableAnimation, true)
        start()
        page()
        assertNotNull("the mask the first time", mask())
        h.api.calls.clear()
        // soon after (the page slid in): it goes, the tap picks, and it shows once more
        h.after(200)
        touch(cell(0))
        assertTrue(h.api.calls.toString(), h.api.calls.any { it.startsWith("select(") })
        h.after(500)
        assertNull(mask())
        assertEquals("1-early", seen.getValue())
        close()
        start()
        page()
        assertNotNull("again: touched away too soon", mask())
        h.after(3000)
        assertNull("gone by itself", mask())
        close()
        start()
        page()
        assertNull("not a third time", mask())
        // 「再显示一次候选页分区提示」
        close()
        seen.setValue("")
        start()
        page()
        assertNotNull(mask())
    }
}
