/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */

package org.fcitx.fcitx5.android.input

import android.os.Handler
import android.os.Looper
import android.os.SystemClock

/** One main-looper message at a pure class's [wakeAt] (Long.MAX_VALUE for none), [tick]ing it; [rewake] after each change. */
class MainWake(private val wakeAt: () -> Long, private val tick: (Long) -> Unit) {

    private val handler by lazy { Handler(Looper.getMainLooper()) }
    private var at = Long.MAX_VALUE

    private val run = Runnable {
        at = Long.MAX_VALUE
        tick(SystemClock.uptimeMillis())
        rewake()
    }

    fun rewake() {
        val next = wakeAt()
        if (next == at) return
        // none posted, none to take back: the service is not held by the looper
        if (at != Long.MAX_VALUE) handler.removeCallbacks(run)
        at = next
        if (next != Long.MAX_VALUE) handler.postAtTime(run, next)
    }
}
