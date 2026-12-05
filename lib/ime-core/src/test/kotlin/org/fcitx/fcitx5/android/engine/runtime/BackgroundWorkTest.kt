/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.runtime

import org.fcitx.fcitx5.android.engine.assertRows
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test
import java.util.concurrent.Executor
import java.util.concurrent.RejectedExecutionException

class BackgroundWorkTest {

    // a count of its own: the process's is shared with other tests' threads
    private val work = BackgroundCount()

    @Test
    fun countedFromHandedTillRunEvenWhenItThrows() {
        val queued = ArrayList<Runnable>()
        val e = work.counted(Executor { queued += it })
        e.execute {}
        e.execute { error("boom") }
        assertEquals(2, work.busy)
        queued[0].run()
        assertEquals(1, work.busy)
        assertThrows(IllegalStateException::class.java) { queued[1].run() }
        assertEquals(0, work.busy)
    }

    // counted down once even when execute throws, or the idle signal never comes
    @Test
    fun workAnExecutorThrowsOnIsCountedDownOnceAndRethrown() {
        data class Row(val why: String, val executor: Executor, val work: Runnable, val thrown: Class<out Throwable>)
        assertRows(
            listOf(
                Row("refused", throwing(RejectedExecutionException()), Runnable {}, RejectedExecutionException::class.java),
                // a thread that cannot be started throws an Error, not a RuntimeException
                Row("never started", throwing(OutOfMemoryError("pthread_create")), Runnable {}, OutOfMemoryError::class.java),
                // run inline, the work's own finally has counted it down already; not twice
                Row("thrown inline", Executor { it.run() }, Runnable { error("x") }, IllegalStateException::class.java),
            ),
            { it.why },
        ) { row ->
            val count = BackgroundCount()
            assertThrows(row.thrown) { count.counted(row.executor).execute(row.work) }
            assertEquals(0, count.busy)
        }
    }

    // what a closing engine waits for: a write of its own still running, not work done before
    @Test
    fun awaitIdleWaitsTillTheLastCountedWorkHasRunOrTheTimeIsUp() {
        assertTrue(work.awaitIdle(0))
        val queued = ArrayList<Runnable>()
        work.counted(Executor { queued += it }).execute {}
        assertFalse(work.awaitIdle(10))
        val ran = Thread { Thread.sleep(50); queued.single().run() }.apply { start() }
        assertTrue(work.awaitIdle(10_000))
        ran.join()
        assertEquals(0, work.busy)
    }

    private fun throwing(t: Throwable) = Executor { throw t }
}
