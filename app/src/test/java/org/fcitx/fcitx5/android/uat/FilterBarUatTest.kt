/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import android.graphics.Rect
import android.view.View
import android.view.accessibility.AccessibilityEvent
import android.view.accessibility.AccessibilityManager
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
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.learn.control.BlockScope
import org.fcitx.fcitx5.android.engine.learn.control.LearningResult
import org.fcitx.fcitx5.android.engine.learn.control.MenuItem
import org.fcitx.fcitx5.android.engine.learn.control.WordKind
import org.fcitx.fcitx5.android.engine.runtime.Keyboard
import org.fcitx.fcitx5.android.host.HostEvent
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.input.bar.ui.ToolButton
import org.fcitx.fcitx5.android.input.candidates.expanded.ExpandedCandidateLayout
import org.fcitx.fcitx5.android.input.keyboard.BaseKeyboard
import org.fcitx.fcitx5.android.input.keyboard.KeyAction
import org.fcitx.fcitx5.android.input.keyboard.KeyActionListener
import org.fcitx.fcitx5.android.input.keyboard.KeyDrawing
import org.fcitx.fcitx5.android.input.shortcut.KeyCommand
import org.fcitx.fcitx5.android.input.shortcut.KeyShortcut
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
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/**
 * 展开候选's bar under the list and the keys: 全/单, 调/笔, the four tones or five strokes, ×, each to the engine as a key
 * of the host's own (the Rust engine filters: typist's tests and the device cases hold what it lists), drawn as the
 * engine answers ([EngineState.filter], set here as it would). The list drags.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi")
class FilterBarUatTest {

    @get:Rule
    val prefs = PrefsRule()

    private var open: KeyboardHarness? = null
    private val h get() = open!!

    @After
    fun close() {
        open?.close()
        open = null
        EngineState.reset()
    }

    // what the engine's answer says of the bar, as the Rust host tells it
    private fun answered(typing: Boolean = true, singles: Boolean = false) {
        EngineState.filterState.value = EngineState.FilterState(typing, singles)
        h.idle()
    }

    private val kind = AppPrefs.getInstance().internal.expandedFilterKind

    private fun start(im: InputMethodEntry = KeyboardHarness.PINYIN) {
        open = KeyboardHarness(TestThemes.PixelLight, im = im).start()
    }

    private fun page() {
        typed("hao")
        answered()
        candidates(*Array(80) { "字$it" })
        h.tap(h.described(h.service.getString(R.string.expand_candidates_list)))
    }

    private fun layout() = KeyboardHarness.find<ExpandedCandidateLayout>(h.inputView)?.takeIf { h.shown(it) }

    private fun bar() = layout()?.filterBar

    private fun typed(pinyin: String) {
        val preedit = if (pinyin.isEmpty()) FormattedText.Empty else FormattedText(arrayOf(pinyin), intArrayOf(0), pinyin.length)
        h.api.inputPanelCached = HostEvent.InputPanel(preedit, FormattedText.Empty, FormattedText.Empty)
        h.emit(h.api.inputPanelCached)
    }

    private fun candidates(vararg words: String) {
        h.api.candidates = Array(words.size) { CandidateWord("", words[it], "") }
        h.emit(HostEvent.Candidates(words.size, h.api.candidates.toList()))
    }

    private fun said() = h.keys(bar()!!).map { it.description }

    private fun tap(description: Int) = h.tap(h.keys(bar()!!).single { it.description == h.service.getString(description) })

    private val filters = Keyboard.FILTER_STROKES + Keyboard.FILTER_TONES +
        listOf(Keyboard.FILTER_SINGLES_ON, Keyboard.FILTER_SINGLES_OFF, Keyboard.FILTER_CLEAR)

    private fun sent() = h.api.calls.filter { "up=false" in it }.mapNotNull { call -> filters.firstOrNull { "sym=${UNICODE + it}," in call } }

    private fun string(id: Int) = h.service.getString(id)

    @Test
    @Uat("PY-145", "AX-20")
    fun theBarsKeysFilterByToneStrokeAndLoneCharactersThePageStaying() {
        // strokes unless tones were chosen: the lines drawn on the keys read as the bar's kind
        assertEquals(AppPrefs.FILTER_STROKE, kind.getValue())
        prefs.set(kind, AppPrefs.FILTER_TONE)
        start()
        page()
        val tones = listOf(R.string.a11y_filter_tone_1, R.string.a11y_filter_tone_2, R.string.a11y_filter_tone_3, R.string.a11y_filter_tone_4)
        val strokes = listOf(R.string.a11y_key_stroke_h, R.string.a11y_key_stroke_s, R.string.a11y_key_stroke_p, R.string.a11y_key_stroke_n, R.string.a11y_key_stroke_z)
        assertEquals(
            listOf(R.string.a11y_filter_singles_off, R.string.a11y_filter_tones) + tones + R.string.a11y_filter_clear,
            said().map { d -> (tones + strokes + FILTER_KEYS).first { string(it) == d } },
        )
        h.api.calls.clear()
        tap(R.string.a11y_filter_tone_3)
        tap(R.string.a11y_filter_tone_4)
        assertEquals(listOf(Keyboard.FILTER_TONES.first + 2, Keyboard.FILTER_TONES.first + 3), sent())
        // 调 → 笔: the strokes in their place, kept for the next opening; nothing to the engine
        h.api.calls.clear()
        tap(R.string.a11y_filter_tones)
        assertEquals(AppPrefs.FILTER_STROKE, kind.getValue())
        assertEquals(listOf(string(R.string.a11y_filter_singles_off), string(R.string.a11y_filter_strokes)) + strokes.map(::string) + string(R.string.a11y_filter_clear), said())
        tap(R.string.a11y_key_stroke_s)
        // 单 once the engine lists lone characters only, not on the tap
        tap(R.string.a11y_filter_singles_off)
        assertEquals(string(R.string.a11y_filter_singles_off), said().first())
        answered(singles = true)
        assertEquals(string(R.string.a11y_filter_singles_on), said().first())
        tap(R.string.a11y_filter_singles_on)
        tap(R.string.a11y_filter_clear)
        assertEquals(
            listOf(Keyboard.FILTER_STROKES.first + 1, Keyboard.FILTER_SINGLES_ON, Keyboard.FILTER_SINGLES_OFF, Keyboard.FILTER_CLEAR),
            sent(),
        )
        assertNotNull("the page stays", layout())
    }

    @Test
    @Uat("PY-145")
    fun loneCharactersLastTillWhatIsTypedEndsTheKindChosenAfterIt() {
        prefs.set(kind, AppPrefs.FILTER_TONE)
        start()
        page()
        tap(R.string.a11y_filter_singles_off)
        answered(singles = true)
        tap(R.string.a11y_filter_tones)
        // closed and opened again, the same input: as it was
        h.tap(h.described(string(R.string.hide_candidates_list)))
        h.tap(h.described(string(R.string.expand_candidates_list)))
        assertEquals(listOf(string(R.string.a11y_filter_singles_on), string(R.string.a11y_filter_strokes)), said().take(2))
        // committed: the page goes; the next input lists every candidate again, its strokes still chosen
        typed("")
        answered(typing = false)
        assertNull(layout())
        page()
        assertEquals(listOf(string(R.string.a11y_filter_singles_off), string(R.string.a11y_filter_strokes)), said().take(2))
    }

    @Test
    @Uat("PY-149")
    fun filteredAllAwayThePageSaysSoAndStaysForTheBarOrBackspaceToTakeItBack() {
        start()
        page()
        fun nothingLeft() = KeyboardHarness.all(layout()!!).filterIsInstance<TextView>()
            .any { h.shown(it) && it.text.toString() == string(R.string.expanded_nothing_left) }
        assertTrue("not while there are candidates", !nothingLeft())
        candidates()
        assertTrue("said in the list's place", nothingLeft())
        h.api.calls.clear()
        tap(R.string.a11y_filter_clear)
        assertEquals(listOf(Keyboard.FILTER_CLEAR), sent())
        candidates(*Array(80) { "字$it" })
        assertTrue("gone with the candidates back", !nothingLeft())
        candidates()
        h.api.calls.clear()
        h.tap(h.keys(KeyboardHarness.find<ExpandedCandidateLayout.Keyboard>(h.inputView)!!).single { it.description == string(R.string.a11y_key_backspace) })
        // XK BackSpace
        assertTrue(h.api.calls.toString(), h.api.calls.any { it.startsWith("sendKey") && "sym=${0xff08}," in it && "up=false" in it })
        typed("")
        assertNull(layout())
    }

    @Test
    @Uat("PY-186")
    fun whileOfferingWhatComesNextTheBarHasNoKey() {
        start()
        typed("")
        answered(typing = false)
        candidates(*Array(80) { "字$it" })
        h.tap(h.described(h.service.getString(R.string.expand_candidates_list)))
        assertNotNull(layout())
        assertEquals(emptyList<String>(), said())
        answered()
        assertEquals(string(R.string.a11y_filter_singles_off), said().first())
    }

    @Test
    @Uat("PY-145", "TBL-94")
    fun aTableHasStrokesAndTonesStrokeTonesAloneAndEnglishNoBar() {
        start(InputMethodEntry(InputMethodCatalog.WUBI, "五笔", "", "五", "zh_CN"))
        page()
        assertEquals(string(R.string.a11y_filter_singles_off), said().first())
        assertTrue(said().toString(), string(R.string.a11y_key_stroke_h) in said() && string(R.string.a11y_filter_tone_1) !in said())
        assertTrue(said().toString(), string(R.string.a11y_filter_strokes) in said() || string(R.string.a11y_filter_tones) in said())
        val ends = { listOf(h.keys(bar()!!).first().bounds.left, h.keys(bar()!!).last().bounds.right) }
        val table = ends()
        close()
        // 笔画's typed strokes filter already: tones alone, 全/单 and × where a table's are
        start(InputMethodEntry(InputMethodCatalog.STROKE, "笔画", "", "笔画", "zh_CN"))
        page()
        assertEquals(
            listOf(R.string.a11y_filter_singles_off, R.string.a11y_filter_tone_1, R.string.a11y_filter_tone_2,
                R.string.a11y_filter_tone_3, R.string.a11y_filter_tone_4, R.string.a11y_filter_clear).map(::string),
            said(),
        )
        assertEquals(table, ends())
        close()
        start(KeyboardHarness.ENGLISH)
        page()
        assertNotNull(layout())
        assertNull(bar())
    }

    @Test
    @Uat("PY-146")
    fun aDragTurnsTheListATapPicksAndALongPressOpensTheMenu() {
        // under 笔画筛选 the page's left part draws (ExpandedZonesUatTest): its right part drags
        prefs.set(AppPrefs.getInstance().keyboard.keyDrawing, KeyDrawing.StrokeFilter)
        start()
        page()
        val rv = layout()!!.recyclerView
        fun first() = (0 until rv.childCount).map(rv::getChildAt).filter { it.top >= 0 }.minOf(rv::getChildAdapterPosition)
        val b = h.box(rv)
        val right = h.box(layout()!!).let { it.left + it.width() * RIGHT }.toInt()
        val from = Rect(right - 1, b.centerY() - 1, right + 1, b.centerY() + 1)
        h.api.calls.clear()
        h.drag(from, from.exactCenterX(), from.exactCenterY() - 200 * h.service.resources.displayMetrics.density, steps = 16)
        h.after(500)
        h.relayout()
        assertTrue("dragged down the list", first() > 0)
        assertTrue("no stroke sent: ${h.api.calls}", h.api.calls.none { it.startsWith("sendKey") })
        h.api.calls.clear()
        h.tap(cell(rv, word(rv, first())))
        assertTrue(h.api.calls.toString(), h.api.calls.any { it.startsWith("select(") })
        typed("hao")
        h.api.learned = { LearningResult.Menu("字20", WordKind.DICTIONARY, listOf(MenuItem.BLOCK, MenuItem.PIN), null, BlockScope.EVERYWHERE) }
        val v = cell(rv, word(rv, first()))
        val f = h.finger(v, h.at(v))
        h.after(AppPrefs.getInstance().keyboard.longPressDelay.getValue().toLong() + 50)
        f.up(h.at(v))
        assertNotNull("the menu", h.inputView.candidateActionMenu)
    }

    @Test
    @Uat("LS-52")
    @Config(qualifiers = "w851dp-h393dp-land-440dpi")
    fun inLandscapeTheBarIsUnderTheListAndTheKeysAcrossThePage() {
        prefs.set(kind, AppPrefs.FILTER_TONE)
        start()
        page()
        val bar = h.box(bar()!!)
        val list = h.box(layout()!!.recyclerView)
        val page = h.box(layout()!!)
        assertTrue("$bar under $list", bar.top >= list.bottom && bar.bottom == page.bottom)
        assertEquals(page.width(), bar.width())
        h.api.calls.clear()
        tap(R.string.a11y_filter_tone_2)
        assertEquals(listOf(Keyboard.FILTER_TONES.first + 1), sent())
    }

    private fun word(rv: RecyclerView, position: Int): String =
        KeyboardHarness.all(rv.findViewHolderForAdapterPosition(position)!!.itemView).filterIsInstance<TextView>().first().text.toString()

    private fun cell(rv: View, word: String): View {
        val text = KeyboardHarness.all(rv).filterIsInstance<TextView>().first { h.shown(it) && it.text.toString() == word }
        return generateSequence(text as View) { it.parent as? View }.first { it.hasOnClickListeners() }
    }

    // one switch for the command and the key, whichever turned it; nothing typed or no such key, nothing sent
    @Test
    @Uat("KB-486")
    fun theCommandIsTheBarsKeyFoldedOrNot() {
        fun command(): List<Int> {
            h.api.calls.clear()
            KeyboardHarness.all(h.keyboard).filterIsInstance<BaseKeyboard>().first { it.keyActionListener != null }
                .keyActionListener!!.onKeyAction(KeyAction.ShortcutAction(KeyShortcut.Command(KeyCommand.Singles)), KeyActionListener.Source.Keyboard)
            h.idle()
            assertEquals(emptyList<String>(), h.api.calls.filter { it.startsWith("commitFirst") || it.startsWith("select(") })
            return sent()
        }
        start()
        val am = h.service.getSystemService(AccessibilityManager::class.java)
        shadowOf(am).setEnabled(true)
        fun announced() = shadowOf(am).sentAccessibilityEvents
            .filter { it.eventType == AccessibilityEvent.TYPE_ANNOUNCEMENT }.map { it.text.joinToString() }
        assertEquals("nothing typed", emptyList<Int>(), command())
        typed("hao")
        answered()
        candidates("好", "号")
        assertEquals(listOf(Keyboard.FILTER_SINGLES_ON), command())
        assertNull("still folded", layout())
        val on = string(R.string.filter_singles_on)
        assertFalse("not taken by the engine yet", on in announced())
        answered(singles = true)
        assertTrue(on in announced())
        page()
        answered(singles = true)
        assertTrue(string(R.string.a11y_filter_singles_on) in said())
        h.api.calls.clear()
        tap(R.string.a11y_filter_singles_on)
        assertEquals(listOf(Keyboard.FILTER_SINGLES_OFF), sent())
        assertEquals(listOf(Keyboard.FILTER_SINGLES_OFF), command())
        close()
        start(im = KeyboardHarness.ENGLISH)
        typed("hel")
        answered()
        assertEquals("English has no such key", emptyList<Int>(), command())
    }

    // 形 on the candidate bar: shown and lit as the engine answers, a tap the host's own key
    @Test
    @Uat("PY-340")
    fun theAuxCodeButtonIsShownAndLitAsTheEngineSaysAndATapIsTheHostsKey() {
        start()
        typed("zhen")
        candidates("真", "镇", "针")
        val button = { h.inputView.findViewById<ToolButton>(R.id.aux_code_btn) }
        answered()
        assertFalse(h.shown(button()))
        EngineState.filterState.value = EngineState.FilterState(typing = true, auxOffered = true)
        h.idle()
        assertTrue(h.shown(button()))
        assertFalse(button().checked())
        assertEquals(h.service.getString(R.string.aux_code_button), button().contentDescription)
        h.api.calls.clear()
        button().performClick()
        h.idle()
        assertTrue(h.api.calls.any { "up=false" in it && "sym=${UNICODE + Keyboard.FILTER_AUX}," in it })
        EngineState.filterState.value = EngineState.FilterState(typing = true, auxOffered = true, auxOn = true)
        h.idle()
        assertTrue(button().checked())
    }

    private fun ToolButton.checked() = createAccessibilityNodeInfo().isChecked

    private companion object {
        // of the page's width: its right part, which scrolls, over the list
        const val RIGHT = 0.78f
        val FILTER_KEYS = listOf(R.string.a11y_filter_singles_off, R.string.a11y_filter_singles_on, R.string.a11y_filter_tones, R.string.a11y_filter_strokes, R.string.a11y_filter_clear)
    }
}
