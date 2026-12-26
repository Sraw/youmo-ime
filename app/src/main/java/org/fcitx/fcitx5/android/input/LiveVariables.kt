/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input

import android.os.Handler
import android.os.Looper
import androidx.annotation.VisibleForTesting
import org.fcitx.fcitx5.android.engine.rs.RustLiveVariables
import org.fcitx.fcitx5.android.input.keyboard.KeyClock
import java.util.Calendar

/**
 * A keyboard's texts of variables kept current: one timer, set only while some are in sight and for when they may next
 * change, and then only those that did are drawn again. Main thread.
 */
class LiveVariables {
    private val texts = RustLiveVariables(KeyClock::calendar)
    private val sources = HashMap<Int, Source>()
    private var made = 0
    private val handler = Handler(Looper.getMainLooper())
    private val turn = Runnable { turned() }

    // when the timer goes off, by the wall clock; -1 none
    private var at = -1L

    @VisibleForTesting
    internal var wakeups = 0
        private set

    @VisibleForTesting
    internal val waits: Boolean get() = at >= 0

    @VisibleForTesting
    internal val held: Int get() = sources.size

    /** True while a value is drawn anew: nothing a screen reader is to hear of. */
    var quiet = false
        private set

    fun quietly(draw: () -> Unit) {
        quiet = true
        try {
            draw()
        } finally {
            quiet = false
        }
    }

    /** What one part of the keyboard shows; [redraw] as one of its texts says another. Held till [close], what draws it too. */
    inner class Source internal constructor(private val by: Int, internal val redraw: () -> Unit) {
        /** From now on, none for nothing of variables; [clock] as read before they were filled in. */
        fun show(templates: List<String>, clock: Calendar = KeyClock.calendar()) {
            texts.show(by, templates, clock)
            settle()
        }

        fun none() = show(emptyList())

        fun close() {
            none()
            sources -= by
        }
    }

    fun source(redraw: () -> Unit) = made++.let { by -> Source(by, redraw).also { sources[by] = it } }

    /** Whether the keyboard is on screen, the screen on. */
    fun seen(on: Boolean) {
        texts.seen(on)
        if (on) redrawn()
        settle()
    }

    private fun turned() {
        wakeups++
        at = -1
        redrawn()
        settle()
    }

    private fun redrawn() = texts.turn().forEach { by -> sources[by]?.let { quietly { it.redraw() } } }

    private fun settle() {
        val wait = texts.wait()
        if (wait == null) {
            if (at >= 0) handler.removeCallbacks(turn)
            at = -1
            return
        }
        val then = KeyClock.now() + wait
        if (then == at) return
        handler.removeCallbacks(turn)
        at = then
        handler.postDelayed(turn, wait + LATE_MS)
    }

    private companion object {
        // the timer runs by another clock than the wall's: a hair early, it would find nothing changed and be set again
        const val LATE_MS = 4L
    }
}
