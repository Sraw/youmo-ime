/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main.settings.im

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Canvas
import android.graphics.Paint
import android.text.TextPaint
import android.util.TypedValue
import android.view.View
import org.fcitx.fcitx5.android.engine.rs.RustSchemes
import org.fcitx.fcitx5.android.utils.styledColor
import splitties.dimensions.dp

/** 键位图: each key's letter, its initials and its finals, on the rows of a keyboard; the zero-initial line is the page's. */
@SuppressLint("ViewConstructor")
class SchemeMapView(context: Context, private val map: RustSchemes.KeyMap) : View(context) {

    private val text = TextPaint(Paint.ANTI_ALIAS_FLAG).apply { textAlign = Paint.Align.CENTER }
    private val edge = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeWidth = context.dp(1f)
        color = context.styledColor(android.R.attr.textColorSecondary)
        alpha = EDGE_ALPHA
    }
    private val letter = context.styledColor(android.R.attr.textColorSecondary)
    private val main = context.styledColor(android.R.attr.textColorPrimary)
    private val initial = context.styledColor(android.R.attr.colorAccent)

    // every key as tall as the fullest one asks
    private val lines = maxOf(LEAST_LINES, map.rows.flatten().maxOfOrNull { said(it).size } ?: 0) + ROOM_UNDER
    private val rowHeight = (context.dp(LINE_DP) * lines).toInt()

    init {
        // read out a key at a time in one go: 27 stops would bury the page's buttons
        contentDescription = map.rows.flatten().joinToString("，") { k -> listOf(k.key, k.initials, k.finals).filter { it.isNotEmpty() }.joinToString(" ") }
    }

    override fun onMeasure(widthMeasureSpec: Int, heightMeasureSpec: Int) =
        setMeasuredDimension(MeasureSpec.getSize(widthMeasureSpec), rowHeight * map.rows.size)

    override fun onDraw(canvas: Canvas) {
        val most = map.rows.maxOf { it.size }
        val cell = width.toFloat() / most
        val gap = context.dp(2f)
        map.rows.forEachIndexed { r, row ->
            val left = (width - cell * row.size) / 2
            row.forEachIndexed { i, key ->
                val x = left + cell * i
                val y = (rowHeight * r).toFloat()
                canvas.drawRoundRect(x + gap, y + gap, x + cell - gap, y + rowHeight - gap, gap * 2, gap * 2, edge)
                said(key).forEachIndexed { n, (what, color) ->
                    line(canvas, what, color, x + cell / 2, y + gap + rowHeight * (n + 1) / lines, cell - gap * TEXT_GAPS)
                }
            }
        }
    }

    private fun said(key: RustSchemes.Key) =
        (listOf(key.key to letter, key.initials to initial) + key.finals.split(' ').map { it to main }).filter { it.first.isNotEmpty() }

    private fun line(canvas: Canvas, what: String, color: Int, x: Float, y: Float, room: Float) {
        text.color = color
        val asked = TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_SP, TEXT_SP, resources.displayMetrics)
        text.textSize = minOf(asked, rowHeight / lines)
        val wide = text.measureText(what)
        if (wide > room) text.textSize *= room / wide
        canvas.drawText(what, x, y, text)
    }

    private companion object {
        const val LINE_DP = 13f
        const val TEXT_SP = 12f
        const val EDGE_ALPHA = 90
        const val TEXT_GAPS = 3

        // the key, an initial and two finals
        const val LEAST_LINES = 4
        const val ROOM_UNDER = 0.6f
    }
}
