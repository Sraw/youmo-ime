/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input

import android.os.SystemClock
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

/**
 * When the bar's sum is worked out anew after ⌫: its deletion is in the field by the cursor report, not by a read
 * right after the key event.
 */
internal class SumAfterBackspace(private val field: Field, private val scope: CoroutineScope) {

    interface Field {
        /** The app's last report is where the cursor is expected. */
        val told: Boolean

        /** No report is expected any more. */
        val settled: Boolean
        val selecting: Boolean
        fun offer()
    }

    private var waiting = false

    // a held ⌫ repeats every 50 ms: the field, read over binder, is read once after the last
    private var held = false
    private var pressedAt = NEVER
    private var later: Job? = null

    fun backspace(deletes: Boolean) {
        val now = SystemClock.uptimeMillis()
        held = now - pressedAt < HELD_MS
        later?.cancel()
        pressedAt = now
        waiting = deletes
    }

    /** The field's cursor told, [alone] with nothing selected. */
    fun reported(alone: Boolean) {
        if (!waiting || !field.told) return
        // the place may be one passed on the way, told again: read again then. An app telling once of all that came
        // meanwhile never settles
        if (field.settled) waiting = false
        if (held) {
            later?.cancel()
            later = scope.launch {
                delay(HELD_MS)
                if (field.told && !field.selecting) field.offer()
            }
        } else if (alone) {
            field.offer()
        }
    }

    fun forget() {
        waiting = false
        pressedAt = NEVER
        later?.cancel()
    }

    private companion object {
        const val HELD_MS = 200L
        const val NEVER = -HELD_MS
    }
}
