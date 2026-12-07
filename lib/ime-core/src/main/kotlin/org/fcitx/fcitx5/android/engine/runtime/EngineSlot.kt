/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.runtime

import java.util.concurrent.TimeUnit

/**
 * Where a host's engine is made from its [P] and closed. Each engine reads and writes the same files, so one is made
 * only once the one before has stopped writing: [close] waits for that, and when its writes outlast the wait the next
 * [make] waits longer. A close that may not wait (the main thread's) leaves that wait to the next [make]. Made and
 * closed on the host's thread; [awaitClosed] called on any.
 */
class EngineSlot<P>(
    private val make: (P) -> EngineDoors,
    private val closeWaitMillis: Long = CLOSE_WAIT_MILLIS,
    private val lingerWaitMillis: Long = LINGER_WAIT_MILLIS,
) {
    // closed with its writes still running
    @Volatile
    private var lingering: EngineDoors? = null

    // [lingering]'s close did not wait: the next make waits as it would have
    @Volatile
    private var closeWaitOwed = false

    // those whose writes outlasted every wait, each looked at again by each make and [awaitClosed], so it is let go
    // once done; guarded by itself, waited for outside it
    private val abandoned = ArrayList<EngineDoors>()

    private fun abandonedNow(): List<EngineDoors> = synchronized(abandoned) { abandoned.toList() }

    private fun letGo(engine: EngineDoors) = synchronized(abandoned) { abandoned.removeAll { it === engine } }

    private fun waitForClosed() {
        if (closeWaitOwed) settled(closeWaitMillis)
        for (late in abandonedNow()) if (late.awaitWrites(0)) letGo(late)
        // past this the new one opens the files anyway: a disk that slow fails either way
        lingering?.let { if (!it.awaitWrites(lingerWaitMillis)) synchronized(abandoned) { abandoned += it } }
        lingering = null
    }

    fun make(parts: P): EngineDoors {
        waitForClosed()
        return make.invoke(parts)
    }

    /**
     * Closes [engine], the one [make] made last, and waits for its writes; false if they outlast the wait. Not
     * [waits] (on the main thread), only writes already done are seen: the next [make] waits for the rest. Waited for
     * even when the close throws, as its writes may run all the same.
     */
    fun close(engine: EngineDoors, waits: Boolean = true): Boolean {
        var done = false
        try {
            engine.close()
        } finally {
            lingering = engine
            closeWaitOwed = !waits
            done = if (waits) settled(closeWaitMillis) else engine.awaitWrites(0).also { if (it) lingering = null }
        }
        return done || !waits
    }

    /**
     * Waits up to [timeoutMillis] in all for the writes of the engines closed before them; false if they outlast it.
     * The host stopped.
     */
    fun awaitClosed(timeoutMillis: Long): Boolean {
        val start = System.nanoTime()
        var wait = timeoutMillis
        val closed = lingering
        for (engine in listOfNotNull(closed) + abandonedNow()) {
            if (!engine.awaitWrites(wait)) return false
            if (engine !== closed) letGo(engine)
            wait = (timeoutMillis - TimeUnit.NANOSECONDS.toMillis(System.nanoTime() - start)).coerceAtLeast(0)
        }
        return true
    }

    // the close's own wait: past it the next make waits longer
    private fun settled(waitMillis: Long): Boolean {
        closeWaitOwed = false
        val late = lingering ?: return true
        if (late.awaitWrites(waitMillis)) {
            lingering = null
            return true
        }
        return false
    }

    companion object {
        const val CLOSE_WAIT_MILLIS = 5_000L
        const val LINGER_WAIT_MILLIS = 30_000L
    }
}
