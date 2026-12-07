/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */

package org.fcitx.fcitx5.android.input

/**
 * Each run once the selection settles or at its time-out, as times rather than timers: the platform calls [tick] once
 * [wakeAt] comes, so a replay and the Rust port decide alike.
 */
class SettleWaiters(private val settled: () -> Boolean) {

    private class Waiter(val at: Long, val block: () -> Unit)

    private val waiters = ArrayList<Waiter>()

    /** Uptime ms the platform is to [tick] at; [NEVER] for none. */
    val wakeAt: Long
        get() {
            var at = NEVER
            for (w in waiters) if (w.at < at) at = w.at
            return at
        }

    fun add(nowMs: Long, timeoutMs: Long, block: () -> Unit) {
        if (settled()) return block()
        waiters += Waiter(nowMs + timeoutMs, block)
    }

    /** None run later. */
    fun drop() = waiters.clear()

    fun wake() {
        if (waiters.isEmpty() || !settled()) return
        for (w in waiters.toList()) if (waiters.remove(w)) w.block()
    }

    /** Those timed out by [nowMs], the earliest first and the first added of a time, as a looper ran them. */
    fun tick(nowMs: Long) {
        while (true) {
            var due: Waiter? = null
            for (w in waiters) if (w.at <= nowMs && (due == null || w.at < due.at)) due = w
            waiters.remove(due ?: return)
            due.block()
        }
    }

    companion object {
        const val NEVER = Long.MAX_VALUE
    }
}
