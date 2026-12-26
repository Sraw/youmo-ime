/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2021-2024 Fcitx5 for Android Contributors
 */

package org.fcitx.fcitx5.android.input.candidates.expanded

import android.content.Context
import android.content.res.Resources
import android.graphics.Paint
import android.graphics.Rect
import android.text.Layout
import android.text.SpannableStringBuilder
import android.text.TextPaint
import android.util.LruCache
import android.util.TypedValue
import android.view.ViewGroup
import androidx.annotation.VisibleForTesting
import androidx.recyclerview.widget.GridLayoutManager
import org.fcitx.fcitx5.android.core.CandidateWord
import org.fcitx.fcitx5.android.core.EngineState
import org.fcitx.fcitx5.android.data.theme.Theme
import org.fcitx.fcitx5.android.data.theme.ThemeManager
import org.fcitx.fcitx5.android.engine.reading.ReadingStyle
import org.fcitx.fcitx5.android.engine.rs.RustBar
import org.fcitx.fcitx5.android.input.bar.CandidateBarHeight
import org.fcitx.fcitx5.android.input.candidates.CandidateViewHolder
import org.fcitx.fcitx5.android.input.candidates.SceneBar
import org.fcitx.fcitx5.android.input.candidates.ReadingSpan
import org.fcitx.fcitx5.android.utils.appContext
import splitties.dimensions.dp
import splitties.views.dsl.core.matchParent

abstract class GridPagingCandidateViewAdapter(theme: Theme) : PagingCandidateViewAdapter(theme) {

    companion object {
        // 20f here is chosen randomly, since we only care about the ratio
        private const val TEXT_SIZE = 20f

        // a page read in has every word before it asked again, in order: fewer kept than are listed would find none
        private const val WIDTHS_KEPT = 4096
    }

    // the input view, and with it this adapter, is made anew when 候选字号 changes
    private val textSp = ThemeManager.prefs.candidateTextSize.getValue()
    private val textScale = textSp / CandidateBarHeight.DEFAULT_TEXT_SP.toFloat()

    // the words' own: a wide font measured as the system's is squeezed into its cell
    private val drawnTypeface = SceneBar.typeface(theme, SceneBar.of(appContext, theme).plain)

    private val measuredWidths = object : LruCache<String, Float>(WIDTHS_KEPT) {
        private val cachedPaint = Paint().apply {
            textSize = TEXT_SIZE
            typeface = drawnTypeface
        }
        private val cachedRect = Rect()
        override fun create(key: String): Float {
            cachedPaint.getTextBounds(key, 0, key.length, cachedRect)
            return cachedRect.width() / TEXT_SIZE
        }
    }

    private val labelPaint = Paint().apply {
        textSize = TEXT_SIZE
        typeface = drawnTypeface
    }

    fun measureWidth(position: Int): Float {
        // the span lookup reads ahead of what is shown: getItem would have Paging load for it
        val candidate = peek(position) ?: return 0f
        // by its advance, not its ink: the space after the number is part of its width
        val label = SceneBar.label(bar?.labelStyle, position + offset).let { if (it.isEmpty()) 0f else labelPaint.measureText(it) / TEXT_SIZE * textScale }
        if (candidate.readings.isEmpty()) return label + measuredWidths[candidate.textWithComment()] * textScale
        val hint = EngineState.candidateReading.value == ReadingStyle.OFF
        val key = listOf(hint, candidate.shown, candidate.readings.joinToString("\u0001"), candidate.comment, candidate.spaceBetweenComment)
            .joinToString("\u0000")
        return label + (annotatedWidths[key] ?: annotatedWidth(candidate, hint).also { annotatedWidths.put(key, it) })
    }

    // measured once each as the grid lays out again and again
    private val annotatedWidths = LruCache<String, Float>(WIDTHS_KEPT)

    /** Words measured so far, one asked for again after it was dropped counted again. */
    @VisibleForTesting
    internal val wordsMeasured get() = measuredWidths.missCount() + annotatedWidths.missCount()

    private val readingPaint = TextPaint().apply { typeface = drawnTypeface }

    // with no bar yet, the window's own [context]'s scenes where there is one, the app's where none (measuring)
    private fun barPercent(context: Context? = null): Double = bar?.heightPercent ?: context?.let(SceneBar::heightPercent) ?: SceneBar.heightPercent()

    /** At the candidates' own size, since a reading's floor does not scale with the words. */
    @VisibleForTesting
    internal fun annotatedWidth(candidate: CandidateWord, hint: Boolean): Float {
        val metrics = Resources.getSystem().displayMetrics
        val paint = readingPaint.apply { textSize = TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_SP, textSp.toFloat(), metrics) }
        val floor = TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_SP, CandidateBarHeight.HINT_FLOOR_SP, metrics)
        val annotated = SpannableStringBuilder()
        if (hint) {
            val fm = paint.fontMetrics
            val bar = TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_DIP, RustBar.heightDp(textSp, ReadingStyle.OFF, barPercent()).toFloat(), metrics)
            val baseline = (bar - (fm.bottom - fm.top)) / 2 - fm.top
            ReadingSpan.annotate(annotated, candidate.shown, candidate.readings, 0, ReadingSpan.hintSize(paint, baseline, floor), baseline)
        } else {
            ReadingSpan.annotate(annotated, candidate.shown, candidate.readings, 0, floor = floor)
        }
        if (candidate.comment.isNotBlank()) annotated.append(if (candidate.spaceBetweenComment) " " else "").append(candidate.comment)
        return Layout.getDesiredWidth(annotated, paint) / paint.textSize * textScale
    }

    override fun onCreateViewHolder(parent: ViewGroup, viewType: Int): CandidateViewHolder {
        return super.onCreateViewHolder(parent, viewType).apply {
            itemView.apply {
                layoutParams = GridLayoutManager.LayoutParams(matchParent, dp(RustBar.heightDp(textSp, EngineState.candidateReading.value, barPercent(context))))
            }
        }
    }
}