/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.candidates.expanded

import android.graphics.Paint
import android.graphics.Typeface
import android.os.Looper
import android.text.Layout
import android.text.Spanned
import android.view.ViewGroup
import android.widget.FrameLayout
import android.widget.TextView
import androidx.paging.PagingData
import io.mockk.every
import io.mockk.mockkObject
import io.mockk.unmockkObject
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.core.CandidateWord
import org.fcitx.fcitx5.android.core.EngineState
import org.fcitx.fcitx5.android.data.theme.TestThemes
import org.fcitx.fcitx5.android.data.theme.ThemeManager
import org.fcitx.fcitx5.android.engine.reading.ReadingStyle
import org.fcitx.fcitx5.android.engine.rs.RustBar
import org.fcitx.fcitx5.android.input.bar.CandidateBarHeight
import org.fcitx.fcitx5.android.input.candidates.CandidateItemUi
import org.fcitx.fcitx5.android.input.candidates.ReadingSpan
import org.fcitx.fcitx5.android.input.candidates.SceneBar
import org.fcitx.fcitx5.android.scene.engine.BarLook
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import splitties.dimensions.dp

/** Measured as CandidateItemUi draws it (a copy of its hint's baseline and the readings' floor): a change missed by one puts words in too few spans. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class)
class GridReadingWidthTest {

    @After
    fun off() {
        EngineState.candidateReadingState.value = ReadingStyle.OFF
    }

    private val word = CandidateWord("", "银行", "", readings = listOf("yín", "háng"))

    private fun drawn(bar: BarLook = SceneBar.of(ctx, TestThemes.PixelLight)): Float {
        val ui = CandidateItemUi(ctx, TestThemes.PixelLight, bar)
        ui.updateCandidate(word)
        val text = (ui.root as ViewGroup).getChildAt(0) as TextView
        val scale = ThemeManager.prefs.candidateTextSize.getValue() / CandidateBarHeight.DEFAULT_TEXT_SP.toFloat()
        return Layout.getDesiredWidth(text.text, text.paint) / text.paint.textSize * scale
    }

    private val ctx get() = RuntimeEnvironment.getApplication()

    @Test
    fun theHintStandsInTheThemesBarHeight() {
        val grid = object : GridPagingCandidateViewAdapter(TestThemes.PixelLight) {}
        val rooms = listOf(80.0, 140.0).map { percent ->
            val bar = SceneBar.of(ctx, TestThemes.PixelLight).copy(heightPercent = percent)
            grid.bar = bar
            assertEquals("$percent", drawn(bar), grid.annotatedWidth(word, hint = true), 0.01f)
            val row = grid.onCreateViewHolder(FrameLayout(ctx), 0).itemView.layoutParams.height
            assertEquals(ctx.dp(RustBar.heightDp(ThemeManager.prefs.candidateTextSize.getValue(), ReadingStyle.OFF, percent)), row)
            val ui = CandidateItemUi(ctx, TestThemes.PixelLight, bar).apply { updateCandidate(word) }
            val text = ((ui.root as ViewGroup).getChildAt(0) as TextView).text as Spanned
            text.getSpans(0, text.length, ReadingSpan::class.java).first().hintRoom
        }
        assertTrue("a taller bar, the hint's baseline lower", rooms[1] > rooms[0])
    }

    @Test
    @Uat("PY-111")
    fun aWordWithReadingsIsMeasuredAsItIsDrawnInEachStyle() {
        val grid = object : GridPagingCandidateViewAdapter(TestThemes.PixelLight) {}
        for (style in listOf(ReadingStyle.OFF, ReadingStyle.PINYIN, ReadingStyle.ZHUYIN)) {
            EngineState.candidateReadingState.value = style
            assertEquals("$style", drawn(), grid.annotatedWidth(word, hint = style == ReadingStyle.OFF), 0.01f)
        }
    }

    // a wide font measured as the system's gave a word too narrow a cell
    @Test
    fun aWordIsMeasuredInTheFontItIsDrawnIn() {
        mockkObject(SceneBar)
        try {
            every { SceneBar.typeface(any(), any()) } returns Typeface.MONOSPACE
            val grid = object : GridPagingCandidateViewAdapter(TestThemes.PixelLight) {}
            for (name in listOf("labelPaint", "readingPaint")) {
                val paint = GridPagingCandidateViewAdapter::class.java.getDeclaredField(name).apply { isAccessible = true }.get(grid) as Paint
                assertEquals(name, Typeface.MONOSPACE, paint.typeface)
            }
        } finally {
            unmockkObject(SceneBar)
        }
    }

    // each page read in asks every word before it again, in order
    @Test
    fun aLongListsWordsAreMeasuredOnceEach() {
        val words = List(960) { i ->
            CandidateWord("", (0x4E00 + i).toChar().toString(), "", readings = if (i % 2 == 0) listOf("yín") else emptyList())
        }
        val grid = object : GridPagingCandidateViewAdapter(TestThemes.PixelLight) {}
        // it comes back through the main looper: waited for on this thread it never would
        val given = CoroutineScope(Dispatchers.Main).launch { grid.submitData(PagingData.from(words)) }
        repeat(500) {
            shadowOf(Looper.getMainLooper()).idle()
            if (grid.itemCount == 0) Thread.sleep(10)
        }
        given.cancel()
        assertEquals(words.size, grid.itemCount)
        repeat(3) { words.indices.forEach(grid::measureWidth) }
        assertEquals(words.size, grid.wordsMeasured)
    }
}
