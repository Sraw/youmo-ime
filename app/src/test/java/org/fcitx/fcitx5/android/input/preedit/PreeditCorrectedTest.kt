/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.preedit

import android.text.Spanned
import android.text.style.ForegroundColorSpan
import android.view.ViewGroup
import android.widget.TextView
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.core.FormattedText
import org.fcitx.fcitx5.android.core.TextFormatFlag
import org.fcitx.fcitx5.android.core.toSpannedString
import org.fcitx.fcitx5.android.data.theme.ThemeManager
import org.fcitx.fcitx5.android.host.HostEvent
import org.fcitx.fcitx5.android.input.candidates.SceneBar
import org.fcitx.fcitx5.android.input.keyboard.canvas.SceneThemesRule
import org.fcitx.fcitx5.android.uat.PrefsRule
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config

/** A piece of the code the engine read other than as typed is drawn in the theme's hint colour, above the candidates only. */
@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class)
class PreeditCorrectedTest {

    @get:Rule
    val prefs = PrefsRule()

    @get:Rule
    val themes = SceneThemesRule()

    private val code = FormattedText(arrayOf("ni ", "hao"), intArrayOf(0, TextFormatFlag.Corrected.flag), -1)

    private fun Spanned.colours() = getSpans(0, length, ForegroundColorSpan::class.java).map { Triple(getSpanStart(it), getSpanEnd(it), it.foregroundColor) }

    @Test
    @Uat("PY-183")
    fun aCorrectedPieceIsInTheHintColour() {
        val ctx = RuntimeEnvironment.getApplication()
        val theme = ThemeManager.activeTheme
        val ui = PreeditUi(ctx, theme)
        val empty = FormattedText(emptyArray(), IntArray(0), -1)
        ui.update(HostEvent.InputPanel(code, empty, empty))
        val up = (ui.root as ViewGroup).getChildAt(0) as TextView
        val hint = SceneBar.of(ctx, theme).plain.commentColor.value
        assertEquals(listOf(Triple(3, 6, hint)), (up.text as Spanned).colours())
        // the theme's own hint colour where it sets no bar
        assertEquals(theme.candidateCommentColor, hint)
    }

    // the field's colours are the app's own: none set there
    @Test
    fun noColourWhereNoneIsGiven() {
        assertTrue(code.toSpannedString(0).colours().isEmpty())
    }
}
