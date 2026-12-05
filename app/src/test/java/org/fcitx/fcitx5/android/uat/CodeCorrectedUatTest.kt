/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import android.text.Spanned
import android.text.style.ForegroundColorSpan
import android.widget.HorizontalScrollView
import android.widget.TextView
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.assertRows
import org.fcitx.fcitx5.android.core.FormattedText
import org.fcitx.fcitx5.android.core.TextFormatFlag
import org.fcitx.fcitx5.android.data.theme.ThemeManager
import org.fcitx.fcitx5.android.host.HostEvent
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.input.candidates.SceneBar
import org.fcitx.fcitx5.android.input.preedit.CodeRowStyle
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** A piece of the code the engine read other than as typed: in the hint colour on the strip, none in the field's composing text. */
@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi")
class CodeCorrectedUatTest {

    @get:Rule
    val prefs = PrefsRule()

    private var harness: KeyboardHarness? = null

    @After
    fun close() {
        harness?.close()
    }

    // "hao" read from a slipped key
    private val panel = HostEvent.InputPanel(
        FormattedText(arrayOf("ni ", "hao"), intArrayOf(0, TextFormatFlag.Corrected.flag), 6),
        FormattedText.Empty, FormattedText.Empty, code = true,
    )

    private fun typedWith(style: CodeRowStyle): KeyboardHarness {
        // one left open keeps its service on the prefs' listeners, remade at a later change
        harness?.close()
        if (ThemeManager.prefs.codeRow.getValue() != style) prefs.set(ThemeManager.prefs.codeRow, style)
        return KeyboardHarness(codeRow = style).also {
            harness = it
            it.start()
            it.api.inputPanelCached = panel
            it.emit(panel)
        }
    }

    // each coloured piece's text and colour
    private fun CharSequence.coloured() = (this as? Spanned)?.let { s ->
        s.getSpans(0, s.length, ForegroundColorSpan::class.java).map { s.subSequence(s.getSpanStart(it), s.getSpanEnd(it)).toString() to it.foregroundColor }
    }.orEmpty()

    @Test
    @Uat("PY-183")
    fun aCorrectedPieceIsGreyOnTheStripAndNotInTheField() {
        val inField = typedWith(CodeRowStyle.InField).field.text.let { it.toString() to it.coloured() }
        val h = typedWith(CodeRowStyle.Floating)
        val row = h.inputView.findViewById<HorizontalScrollView>(R.id.code_row_text)
        val strip = KeyboardHarness.all(row).filterIsInstance<TextView>().map { it.text }.first { it.isNotEmpty() }
        val hint = SceneBar.of(h.inputView.context, h.inputView.theme).plain.commentColor.value
        assertRows(
            // the app's field has colours of its own
            "in the field: the code, no colour of ours" to { assertEquals("ni hao" to emptyList<Pair<String, Int>>(), inField) },
            "on the strip: the corrected piece in the hint colour" to { assertEquals(listOf("hao" to hint), strip.coloured()) },
        )
    }
}
