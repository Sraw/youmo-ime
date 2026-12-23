/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import android.graphics.Rect
import android.text.InputType
import android.view.View
import android.widget.ImageView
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
import org.fcitx.fcitx5.android.input.bar.ui.idle.NumberRow
import org.fcitx.fcitx5.android.input.keyboard.CodeRowHeight
import org.fcitx.fcitx5.android.input.keyboard.ImKeyboard
import org.fcitx.fcitx5.android.input.keyboard.ImKeyboards
import org.fcitx.fcitx5.android.input.preedit.CodeRowStyle
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/** 工具栏占满编码行: the toolbar over the empty code row too, and the row's again from the first letter. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi")
class ToolbarFillsUatTest {

    @get:Rule
    val prefs = PrefsRule()

    private var harness: KeyboardHarness? = null
    private val h: KeyboardHarness get() = harness!!

    @After
    fun close() {
        harness?.close()
    }

    private fun open(on: Boolean, keyboards: ImKeyboards.Chosen = ImKeyboards.Chosen(), style: CodeRowStyle = CodeRowStyle.Embedded) {
        harness?.close()
        prefs.set(ThemeManager.prefs.toolbarFillsCodeRow, on)
        harness = KeyboardHarness(keyboards = keyboards, codeRow = style).also { it.start() }
        h.relayout()
    }

    private fun emit(panel: HostEvent.InputPanel, vararg words: String) {
        h.api.inputPanelCached = panel
        h.api.candidates = Array(words.size) { CandidateWord("", words[it], "") }
        h.api.candidatesCached = HostEvent.Candidates(words.size, h.api.candidates.toList())
        h.emit(panel)
        h.emit(h.api.candidatesCached)
        h.relayout()
    }

    private fun typed(code: String) = emit(
        HostEvent.InputPanel(FormattedText(arrayOf(code), intArrayOf(0), code.length), FormattedText.Empty, FormattedText.Empty, code = true),
        "你", "呢",
    )

    private fun cleared() = emit(HostEvent.InputPanel(FormattedText.Empty, FormattedText.Empty, FormattedText.Empty))

    private data class Places(val bar: Rect, val row: Rect, val keys: Rect, val keyboard: Rect)

    private fun row(): View = h.inputView.findViewById<View>(R.id.code_row_text).parent as View

    private fun places() = Places(h.box(h.bar), h.box(row()), h.box(h.board), h.box(h.keyboard))

    private fun button(description: Int) = h.described(h.service.getString(description))

    // as laid out: the menu key's is turned, and a turned view's place in the window is another corner's
    private fun icon(button: View): Rect = KeyboardHarness.all(button).filterIsInstance<ImageView>().first().let { v ->
        val at = h.box(v.parent as View)
        Rect(v.left, v.top, v.right, v.bottom).apply { offset(at.left, at.top) }
    }

    private fun dp(v: Int) = (h.inputView.resources.displayMetrics.density * v).toInt()

    // the menu key, open and shut, and ⌄: the button as tall as both, the icon as big as ever in their middle
    private fun assertFills(off: Places, icon: Rect) {
        val on = places()
        assertEquals(off.copy(bar = Rect(off.bar.left, off.row.top, off.bar.right, off.bar.bottom)), on)
        listOf(R.string.expand_toolbar, R.string.hide_keyboard).map(::button).forEach {
            assertEquals(on.bar.top to on.bar.bottom, h.box(it).run { top to bottom })
            assertEquals(on.bar.exactCenterY(), icon(it).exactCenterY(), 1f)
            assertEquals(icon.height(), icon(it).height())
        }
        // a held button's menu opens off the icons' line, not off the taller bar's
        assertEquals(off.bar.exactCenterY(), h.inputView.popup.menuRoom!!(0, 0)!!.barMiddle.toFloat(), 1f)
    }

    @Test
    @Uat("ST-570")
    fun nothingTypedTheToolbarFillsTheRowAndGivesItBackFromTheFirstLetter() {
        open(on = false)
        val off = places()
        val icon = icon(button(R.string.expand_toolbar))
        assertEquals(off.row.bottom, off.bar.top)
        assertEquals(off.bar.exactCenterY(), icon.exactCenterY(), 1f)
        typed("ni")
        val typing = places()
        assertEquals(off, typing)

        open(on = true)
        assertFills(off, icon)
        h.tap(button(R.string.expand_toolbar))
        h.after(500)
        h.relayout()
        assertEquals(off.row.top to off.bar.bottom, h.box(button(R.string.clipboard)).run { top to bottom })
        h.tap(button(R.string.hide_toolbar))
        h.after(500)
        h.relayout()
        typed("ni")
        assertEquals(typing, places())
        cleared()
        assertFills(off, icon)
    }

    @Test
    @Uat("ST-571")
    fun theTallRowOfFourteenKeysIsFilledWhole() {
        val fourteen = ImKeyboards.Chosen(pinyin = ImKeyboard.KEYS14)
        open(on = false, fourteen)
        val off = places()
        assertEquals(dp(CodeRowHeight.STRIP_DP).toFloat(), off.row.height().toFloat(), 1f)
        val icon = icon(button(R.string.expand_toolbar))
        open(on = true, fourteen)
        assertFills(off, icon)
        typed("ni")
        assertEquals(off, places())
        cleared()
        assertFills(off, icon)
    }

    @Test
    @Uat("ST-572")
    fun candidatesWithNothingTypedAndARowOverTheAppLeaveTheBarAsItIs() {
        open(on = false)
        val off = places()
        open(on = true)
        // 联想: words in the bar, nothing in the row
        emit(HostEvent.InputPanel(FormattedText.Empty, FormattedText.Empty, FormattedText.Empty), "好", "们")
        assertEquals(off, places())
        cleared()
        // a line said in the row with no code of the user's
        emit(HostEvent.InputPanel(FormattedText.Empty, FormattedText(arrayOf("拆字"), intArrayOf(0), -1), FormattedText.Empty))
        assertEquals(off, places())

        open(on = false, style = CodeRowStyle.Floating)
        val floating = h.box(h.bar)
        open(on = true, style = CodeRowStyle.Floating)
        assertEquals(floating, h.box(h.bar))
    }

    @Test
    @Uat("ST-572")
    fun aClipsHintAndTheNumbersLeaveTheBarAsItIsTillTheyAreGone() {
        val password = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_PASSWORD
        fun tapped(description: Int) {
            h.tap(button(description))
            h.after(500)
            h.relayout()
        }
        fun row(inputType: Int, comes: () -> Unit, goes: () -> Unit): () -> Unit = {
            fun begin(on: Boolean): Places {
                open(on)
                h.start(inputType)
                h.relayout()
                return places()
            }
            val off = begin(on = false)
            val filled = off.copy(bar = Rect(off.bar.left, off.row.top, off.bar.right, off.bar.bottom))
            assertEquals(filled, begin(on = true))
            comes()
            assertEquals(off, places())
            goes()
            assertEquals(filled, places())
        }
        assertRows(
            "a clip's hint" to row(
                InputType.TYPE_CLASS_TEXT,
                comes = {
                    h.copied("公园")
                    h.waitFor("公园 offered") { h.relayout(); KeyboardHarness.all(h.bar).any { h.shown(it) && it is TextView && it.text == "公园" } }
                },
                goes = { tapped(R.string.expand_toolbar) },
            ),
            "a password's numbers" to row(
                password,
                comes = { tapped(R.string.toolbar_number_row) },
                goes = {
                    KeyboardHarness.find<NumberRow>(h.bar)!!.onCollapseListener!!.invoke()
                    h.after(500)
                    h.relayout()
                },
            ),
        )
    }
}
