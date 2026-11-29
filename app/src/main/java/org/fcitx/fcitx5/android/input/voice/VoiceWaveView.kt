/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice

import android.content.Context
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.RectF
import android.os.SystemClock
import android.view.View
import androidx.annotation.VisibleForTesting
import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.pow
import kotlin.math.sin

/**
 * Stepped about 30 times a second while shown, drawn only when a bar has moved: where the GPU has no partial
 * updates each frame redraws the whole keyboard window, at 60 Hz more CPU than the recognizer.
 */
class VoiceWaveView(context: Context) : View(context) {

    var color: Int
        get() = paint.color
        set(value) {
            paint.color = value
            invalidate()
        }

    var active = false
        set(value) {
            field = value
            if (value) step()
        }

    /** The models read in: a pulse runs along the bars, not the microphone's level, which is not to be talked to yet. */
    var loading = false
        set(value) {
            if (field == value) return
            field = value
            step()
        }

    /** 关闭动画 or the system's 移除动画: the loading pulse stands still, the status line saying it alone. */
    var still = false

    private val paint = Paint(Paint.ANTI_ALIAS_FLAG)
    private val rect = RectF()

    private var target = 0f
    private var shown = 0f
    // the easing by the time gone, not the frame
    private var lastFrame = 0L

    private val shape = FloatArray(BARS) { i -> 1f - 0.55f * abs(i - (BARS - 1) / 2f) / ((BARS - 1) / 2f) }

    // each bar's height in px as drawn: quiet, they are dots of the bar's width that do not move
    private val drawn = FloatArray(BARS)
    private val next = FloatArray(BARS)
    private var stepping = false
    private val tick = Runnable {
        stepping = false
        frame()
    }

    @VisibleForTesting
    internal var redraws = 0
        private set

    @VisibleForTesting
    internal val shownLevel get() = shown

    fun level(level: Float) {
        target = level.coerceIn(0f, 1f)
    }

    private fun step() {
        if (stepping) return
        stepping = true
        postOnAnimationDelayed(tick, GAP_MS)
    }

    private fun frame() {
        val now = SystemClock.uptimeMillis()
        val t = now / 1000f
        val frames = if (lastFrame == 0L) 1f else ((now - lastFrame) / FRAME_MS).coerceIn(0f, MAX_FRAMES)
        lastFrame = now
        shown += ((if (active) target else 0f) - shown) * (1f - (1f - EASE).pow(frames))
        val bar = width / (BARS * 2f - 1f)
        var moved = false
        for (i in 0 until BARS) {
            val h = if (loading) loadingBar(i, t, bar) else talkingBar(i, t, bar)
            if (abs(h - drawn[i]) >= STILL_PX) moved = true
            next[i] = h
        }
        if (moved) {
            next.copyInto(drawn)
            redraws++
            invalidate()
        }
        // stopped: the next start eases in from its first frame, not by the time it stood still
        if (isShown && (if (loading) !still else active || shown > SETTLED)) step() else lastFrame = 0L
    }

    private fun talkingBar(i: Int, t: Float, bar: Float): Float {
        val wave = (sin(2 * PI * (t * (SWELL_HZ + shown * TALK_HZ) - i * PHASE)).toFloat() + 1f) / 2f
        val rest = REST * (0.6f + 0.4f * wave)
        return maxOf((rest + shape[i] * shown * (0.55f + 0.45f * wave)).coerceAtMost(1f) * height, bar)
    }

    private fun loadingBar(i: Int, t: Float, bar: Float): Float {
        // from before the first bar to past the last, then again
        val at = if (still) -LOAD_REACH else (t * LOAD_HZ % 1f) * (BARS - 1 + 2 * LOAD_REACH) - LOAD_REACH
        val lift = (1f - abs(i - at) / LOAD_REACH).coerceAtLeast(0f)
        return maxOf((REST + LOAD_LIFT * lift) * height, bar)
    }

    override fun onSizeChanged(w: Int, h: Int, oldw: Int, oldh: Int) {
        drawn.fill(w / (BARS * 2f - 1f))
    }

    override fun onDraw(canvas: Canvas) {
        val bar = width / (BARS * 2f - 1f)
        val mid = height / 2f
        for (i in 0 until BARS) {
            val x = i * bar * 2f
            rect.set(x, mid - drawn[i] / 2f, x + bar, mid + drawn[i] / 2f)
            canvas.drawRoundRect(rect, bar / 2f, bar / 2f, paint)
        }
    }

    override fun onVisibilityChanged(changedView: View, visibility: Int) {
        super.onVisibilityChanged(changedView, visibility)
        if (visibility == VISIBLE) step()
    }

    override fun onDetachedFromWindow() {
        super.onDetachedFromWindow()
        removeCallbacks(tick)
        stepping = false
        lastFrame = 0L
    }

    companion object {
        private const val BARS = 7
        // per 60 Hz frame
        private const val EASE = 0.25f
        private const val FRAME_MS = 1000f / 60
        private const val MAX_FRAMES = 10f
        // the vsync after it is 1/30 s on from the last at 60, 90 and 120 Hz: the bars' swell needs no more
        private const val GAP_MS = 25L
        // less is not seen
        private const val STILL_PX = 0.5f
        private const val REST = 0.12f
        private const val SWELL_HZ = 0.6f
        private const val TALK_HZ = 2.4f
        private const val PHASE = 0.13f
        private const val SETTLED = 0.005f
        private const val LOAD_HZ = 0.8f
        private const val LOAD_REACH = 1.5f
        private const val LOAD_LIFT = 0.45f
    }
}
