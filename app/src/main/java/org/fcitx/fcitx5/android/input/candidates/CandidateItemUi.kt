/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2021-2023 Fcitx5 for Android Contributors
 */

package org.fcitx.fcitx5.android.input.candidates

import android.content.Context
import android.graphics.Typeface
import android.text.Layout
import android.text.SpannableStringBuilder
import android.util.TypedValue
import androidx.annotation.ColorInt
import androidx.core.text.buildSpannedString
import androidx.core.text.color
import org.fcitx.fcitx5.android.core.CandidateWord
import org.fcitx.fcitx5.android.core.EngineState
import org.fcitx.fcitx5.android.data.theme.Theme
import org.fcitx.fcitx5.android.data.theme.ThemeManager
import org.fcitx.fcitx5.android.engine.reading.ReadingStyle
import org.fcitx.fcitx5.android.input.AutoScaleTextView
import org.fcitx.fcitx5.android.input.bar.CandidateBarHeight
import org.fcitx.fcitx5.android.input.keyboard.CustomGestureView
import org.fcitx.fcitx5.android.scene.engine.BarLook
import org.fcitx.fcitx5.android.scene.engine.CandidateLook
import splitties.dimensions.dp
import splitties.views.dsl.core.Ui
import splitties.views.dsl.core.add
import splitties.views.dsl.core.lParams
import splitties.views.dsl.core.matchParent
import splitties.views.dsl.core.view
import splitties.views.dsl.core.wrapContent
import splitties.views.gravityCenter
import java.text.BreakIterator
import kotlin.math.roundToInt

class CandidateItemUi(override val ctx: Context, val theme: Theme, val bar: BarLook = SceneBar.of(ctx, theme)) : Ui {

    private val textSp = ThemeManager.prefs.candidateTextSize.getValue()

    /**
     * On the bar, its width: a candidate but the first wider (its label and comment counted) than [BAR_SHARE] of it shows its start, or it would
     * push the rest off the bar unseen; null (the expanded list) shows all whole.
     */
    var barWidth: (() -> Int)? = null

    // the bar's width the shown candidate was measured against, -1 where it was not
    private var measuredOn = -1

    /** Whether the bar's width changed since the shown candidate was measured against it. */
    fun resized() = measuredOn >= 0 && barWidth?.invoke() != measuredOn

    private val text = view(::AutoScaleTextView) {
        scaleMode = AutoScaleTextView.Mode.Proportional
        // the view is made anew when 候选字号 changes
        textSize = textSp.toFloat() // sp
        isSingleLine = true
        gravity = gravityCenter
        setTextColor(bar.plain.color.value)
        SceneBar.typeface(theme, bar.plain)?.let { typeface = it }
    }

    override val root = view(::CustomGestureView) {
        background = SceneBar.candidateBackground(ctx, bar, bar.plain)

        /**
         * candidate long press feedback is handled by [org.fcitx.fcitx5.android.input.BaseInputView.showCandidateActionMenu]
         */
        longPressFeedbackEnabled = false

        add(text, lParams(wrapContent, matchParent) {
            gravity = gravityCenter
        })
    }

    private val floor get() = TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_SP, CandidateBarHeight.HINT_FLOOR_SP, ctx.resources.displayMetrics)

    // set again only as it changes
    private var shown: CandidateLook = bar.plain

    // none for a holder cleared (index -1): it is let go of, not shown
    private fun label(index: Int) = if (index < 0) "" else SceneBar.label(bar.labelStyle, index)

    private fun show(look: CandidateLook) {
        if (look == shown) return
        // the face alone (fill, pressed, shape): the words drawn anew below anyway
        if (look.copy(color = shown.color, labelColor = shown.labelColor, commentColor = shown.commentColor, font = shown.font, weight = shown.weight) != shown) root.background = SceneBar.candidateBackground(ctx, bar, look)
        if (look.font != shown.font || look.weight != shown.weight) text.typeface = SceneBar.typeface(theme, look) ?: Typeface.DEFAULT
        shown = look
    }

    /** [index] -1: drawn as any but the first, no label; [lit]: drawn as what space commits. */
    fun updateCandidate(candidate: CandidateWord, index: Int = -1, lit: Boolean = index == 0) {
        val look = bar.candidate(first = lit, selected = false)
        show(look)
        val fg = look.color.value
        val altFg = look.commentColor.value
        val label = label(index)
        val whole = candidate.text
        var cut = -1
        var shownText = whole
        var readings = candidate.readings
        // a candidate of no reading (an emoji, English) is centred below the room too, so it stands on its neighbours'
        // baseline; zhuyin, or a hint's reading, take no room above
        val style = EngineState.candidateReading.value
        val hint = style == ReadingStyle.OFF
        text.setPadding(0, if (style == ReadingStyle.PINYIN) (text.textSize * CandidateBarHeight.READING_LINE).roundToInt() else 0, 0, 0)
        fun annotated(builder: SpannableStringBuilder) {
            if (hint && readings.isNotEmpty()) {
                val fm = text.paint.fontMetrics
                val baseline = (ctx.dp(CandidateBarHeight.dp(textSp, ReadingStyle.OFF, bar.heightPercent)) - (fm.bottom - fm.top)) / 2 - fm.top
                val size = ReadingSpan.hintSize(text.paint, baseline, floor)
                ReadingSpan.annotate(builder, shownText, readings, altFg, size, baseline)
            } else {
                ReadingSpan.annotate(builder, shownText, readings, altFg, floor = floor)
            }
        }
        // the bar's first by place too: with none lit (快速输入 with nothing typed) cutting it would show nothing more
        val width = barWidth?.takeIf { !lit && index != 0 && whole.codePointCount(0, whole.length) > BAR_LEAST }?.invoke() ?: 0
        measuredOn = if (width > 0) width else -1
        // measured and not cut: drawn as measured
        val asIs = if (width <= 0) null else {
            val drawn = SpannableStringBuilder().also(::annotated)
            // the label and the comment are in the same view: the half is theirs too
            val aside = SpannableStringBuilder(label).apply { appendComment(candidate, altFg) }
            cut = cutAt(drawn, width * BAR_SHARE - Layout.getDesiredWidth(aside, text.paint))
            if (cut < 0) drawn else {
                shownText = whole.substring(0, cut) + "…"
                readings = readings.take(whole.codePointCount(0, cut))
                null
            }
        }
        text.text = buildSpannedString {
            if (label.isNotEmpty()) color(look.labelColor.value) { append(label) }
            color(fg) { if (asIs != null) append(asIs) else annotated(this) }
            appendComment(candidate, altFg)
        }
        // the theme's number or dot is not read out, only the candidate
        text.contentDescription = when {
            cut >= 0 -> candidate.textWithComment()
            label.isEmpty() -> null
            else -> text.text.subSequence(label.length, text.text.length)
        }
    }

    // where [drawn] is cut to fit [room] with its "…", at a character's edge (an emoji of several code points whole);
    // -1 if it fits, never fewer than [BAR_LEAST] characters
    private fun cutAt(drawn: CharSequence, room: Float): Int {
        val paint = text.paint
        if (Layout.getDesiredWidth(drawn, paint) <= room) return -1
        val left = room - paint.measureText("…")
        val edges = BreakIterator.getCharacterInstance().apply { setText(drawn.toString()) }
        // each character's end but the last's
        val ends = generateSequence { edges.next().takeIf { it != BreakIterator.DONE && it < drawn.length } }.toList()
        if (ends.isEmpty()) return -1
        // a prefix only widens as it grows: the longest that fits found by halves, the first [BAR_LEAST] kept anyway
        var kept = minOf(BAR_LEAST, ends.size) - 1
        var over = ends.size
        while (over - kept > 1) {
            val mid = (kept + over) / 2
            if (Layout.getDesiredWidth(drawn, 0, ends[mid], paint) <= left) kept = mid else over = mid
        }
        // "…" for the last character alone would take its room and hide it
        return if (kept == ends.size - 1) -1 else ends[kept]
    }

    /** The shown text and what is read out, for tests. */
    internal val drawnText: CharSequence get() = text.text
    internal val spoken: CharSequence? get() = text.contentDescription

    companion object {
        // room left beside it for the first and the next few
        const val BAR_SHARE = 0.5f
        const val BAR_LEAST = 5
    }
}

internal fun SpannableStringBuilder.appendComment(candidate: CandidateWord, @ColorInt fg: Int) {
    if (candidate.comment.isBlank()) return
    if (candidate.spaceBetweenComment) append(" ")
    color(fg) { append(candidate.comment) }
}
