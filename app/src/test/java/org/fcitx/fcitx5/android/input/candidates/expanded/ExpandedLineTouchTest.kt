/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.candidates.expanded

import android.view.View
import androidx.recyclerview.widget.RecyclerView
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.core.CandidateWord
import org.fcitx.fcitx5.android.core.EngineState
import org.fcitx.fcitx5.android.core.FormattedText
import org.fcitx.fcitx5.android.core.UNICODE
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.data.theme.TestThemes
import org.fcitx.fcitx5.android.engine.runtime.Keyboard
import org.fcitx.fcitx5.android.host.HostEvent
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.input.keyboard.KeyDrawing
import org.fcitx.fcitx5.android.uat.PrefsRule
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/** Which touches on the left of 展开候选 are a line: not one drifting after its long press, but one that stops a fling. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi")
class ExpandedLineTouchTest {

    @get:Rule
    val prefs = PrefsRule()

    private lateinit var h: KeyboardHarness

    private val list: RecyclerView get() = KeyboardHarness.find<ExpandedCandidateLayout>(h.inputView)!!.recyclerView

    private val filters = Keyboard.FILTER_STROKES + Keyboard.FILTER_TONES

    private fun filtered() = h.api.calls.filter { call -> "up=false" in call && filters.any { "sym=${UNICODE + it}," in call } }

    @Before
    fun page() {
        prefs.set(AppPrefs.getInstance().keyboard.keyDrawing, KeyDrawing.StrokeFilter)
        AppPrefs.getInstance().internal.expandedZonesHintSeen.setValue("1")
        h = KeyboardHarness(TestThemes.PixelLight, im = KeyboardHarness.PINYIN).start()
        h.api.inputPanelCached = HostEvent.InputPanel(FormattedText(arrayOf("hao"), intArrayOf(0), 3), FormattedText.Empty, FormattedText.Empty)
        h.emit(h.api.inputPanelCached)
        EngineState.filterState.value = EngineState.FilterState(typing = true)
        h.idle()
        h.api.candidates = Array(80) { CandidateWord("", "字$it", "") }
        h.emit(HostEvent.Candidates(80, h.api.candidates.toList()))
        h.tap(h.described(h.service.getString(R.string.expand_candidates_list)))
        h.api.calls.clear()
    }

    @After
    fun close() {
        h.close()
        EngineState.reset()
    }

    // the page's second, on its left; the first words are on the bar, not here
    private fun cell(): View {
        val item = list.findViewHolderForAdapterPosition(1)!!.itemView
        return KeyboardHarness.all(item).first { it.hasOnClickListeners() }
    }

    // 丿, from [cell]'s middle
    private fun line(cell: View, heldFor: Long) {
        val f = h.finger(cell, h.at(cell))
        h.after(heldFor)
        for (i in 1..8) {
            f.move(h.at(cell, dx = -5f * i, dy = 8f * i))
            h.after(10)
        }
        f.up(h.at(cell, dx = -40f, dy = 64f))
        h.after(100)
    }

    @Test
    @Uat("PY-356")
    fun aDriftAfterTheLongPressFiltersNothing() {
        line(cell(), heldFor = 1500)
        assertEquals(emptyList<String>(), filtered())
        // the next touch draws again
        line(cell(), heldFor = 10)
        assertEquals(1, filtered().size)
    }

    // 丿 again, another finger down on the page before the first is a line, or once it is
    private fun twoFingers(lineFirst: Boolean) {
        val cell = cell()
        val from = h.box(cell)
        val dp = h.service.resources.displayMetrics.density
        val toX = from.exactCenterX() - 40 * dp
        val toY = from.exactCenterY() + 64 * dp
        if (lineFirst) {
            h.drag(cell, toX, toY, steps = 4, lift = false)
            h.secondFingerThenLift(from.exactCenterX(), from.exactCenterY())
        } else {
            h.drag(cell, from.exactCenterX() - 1, from.exactCenterY() + 1, steps = 1, lift = false)
            h.secondFingerThenLift(from.exactCenterX(), from.exactCenterY()) { h.move(toX, toY, steps = 4) }
        }
        h.after(100)
        assertEquals("no filter", emptyList<String>(), filtered())
        assertEquals("no word picked", emptyList<String>(), h.api.calls.filter { it.startsWith("select(") })
        line(cell(), heldFor = 10)
        assertEquals("the next line filters, once", 1, filtered().size)
    }

    @Test
    @Uat("PY-356")
    fun aSecondFingerBeforeTheLineEndsIt() = twoFingers(lineFirst = false)

    @Test
    @Uat("PY-356")
    fun aSecondFingerDuringTheLineEndsIt() = twoFingers(lineFirst = true)

    @Test
    @Uat("PY-356")
    fun aLineBegunWhileTheListSettlesFilters() {
        val cell = cell()
        list.smoothScrollBy(0, 4)
        assertNotEquals(RecyclerView.SCROLL_STATE_IDLE, list.scrollState)
        line(cell, heldFor = 0)
        assertEquals(1, filtered().size)
    }
}
