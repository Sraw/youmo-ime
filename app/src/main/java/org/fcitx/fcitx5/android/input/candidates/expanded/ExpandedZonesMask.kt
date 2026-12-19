/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.candidates.expanded

import android.annotation.SuppressLint
import android.content.Context
import android.os.SystemClock
import android.util.TypedValue
import android.view.Gravity
import android.view.ViewGroup
import android.widget.LinearLayout
import android.widget.TextView
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.engine.rs.RustExpandedZones
import splitties.dimensions.dp

/**
 * 展开候选's two parts named over the page the first time it opens split: shown, held, gone by itself or at the first
 * touch, which still does what it does (the mask takes none). [colors] as [RustExpandedZones.hintColors] gives them;
 * [gone] is told how long after showing a touch took it away, -1 where it went by itself.
 */
@SuppressLint("ViewConstructor")
class ExpandedZonesMask(context: Context, colors: IntArray, tones: Boolean, private val animates: Boolean, private val gone: (Long) -> Unit) :
    LinearLayout(context) {

    private val times = RustExpandedZones.times
    private var shownAt = 0L
    private var going = false

    init {
        orientation = HORIZONTAL
        importantForAccessibility = IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS
        val left = if (tones) R.string.expanded_zones_draw_tones else R.string.expanded_zones_draw_strokes
        addView(part(left, colors[0], colors[1]), LayoutParams(0, LayoutParams.MATCH_PARENT, times.share))
        addView(part(R.string.expanded_zones_scroll, colors[2], colors[3]), LayoutParams(0, LayoutParams.MATCH_PARENT, 1 - times.share))
    }

    private fun part(text: Int, fill: Int, ink: Int) = TextView(context).apply {
        setText(text)
        setTextColor(ink)
        setBackgroundColor(fill)
        gravity = Gravity.CENTER
        val pad = dp(PAD_DP)
        setPadding(pad, pad, pad, pad)
        // the system's font size, smaller where the part is narrow, never under 12sp
        setAutoSizeTextTypeUniformWithConfiguration(MIN_SP, MAX_SP, 1, TypedValue.COMPLEX_UNIT_SP)
    }

    fun show() {
        shownAt = SystemClock.uptimeMillis()
        alpha = if (animates) 0f else 1f
        if (animates) animate().alpha(1f).setDuration(times.inMs)
        postDelayed({ leave(-1) }, times.inMs + times.stayMs)
    }

    /** A finger down anywhere on the page. */
    fun touched() = leave(SystemClock.uptimeMillis() - shownAt)

    private fun leave(after: Long) {
        if (going) return
        going = true
        gone(after)
        animate().cancel()
        if (animates) animate().alpha(0f).setDuration(times.outMs).withEndAction(::away) else away()
    }

    private fun away() {
        (parent as? ViewGroup)?.removeView(this)
    }

    private companion object {
        const val PAD_DP = 8
        const val MIN_SP = 12
        const val MAX_SP = 20
    }
}
