/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.runtime

import org.fcitx.fcitx5.android.assertRows
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test
import java.lang.reflect.Proxy

class EngineSlotTest {

    // an engine that tells how it was closed and waited for; [writing] says whether its writes are still running
    private class Door(var writing: Boolean = false, val closeThrows: Boolean = false) :
        EngineDoors by unasked {
        var closed = false
        val waits = ArrayList<Long>()

        override fun close() {
            closed = true
            if (closeThrows) throw IllegalStateException("the Rust engine panicked")
        }

        // done only as its wait ends
        var takesItsWait = false

        override fun awaitWrites(timeoutMillis: Long): Boolean {
            waits += timeoutMillis
            if (takesItsWait) Thread.sleep(timeoutMillis)
            return !writing
        }
    }

    private fun slot(make: () -> Door = { Door() }) = EngineSlot<Unit>({ make() }, closeWaitMillis = 5, lingerWaitMillis = 30)

    // an engine closed, waiting or not (the main thread's may not), then the next made: what the close said, the waits
    private data class Closed(val closeSaid: Boolean, val waits: List<Long>)

    private fun closeThenMake(waits: Boolean, writingAtClose: Boolean, writingAtMake: Boolean): Closed {
        val slot = slot()
        val first = (slot.make(Unit) as Door).apply { writing = writingAtClose }
        val said = slot.close(first, waits)
        assertTrue(first.closed)
        first.writing = writingAtMake
        slot.make(Unit)
        return Closed(said, first.waits.toList())
    }

    // the next engine must not open the files the one before still writes: waited for, and past the close's wait longer
    @Test
    fun theNextEngineIsMadeOnlyOnceTheWritesBeforeAreDone() {
        assertRows(
            "done within the close's wait" to {
                assertEquals(Closed(true, listOf(5L)), closeThenMake(waits = true, writingAtClose = false, writingAtMake = false))
            },
            "outlasting the close's wait: the next waits longer for them" to {
                assertEquals(Closed(false, listOf(5L, 30L)), closeThenMake(waits = true, writingAtClose = true, writingAtMake = true))
            },
            "a close that may not wait, done by then: only looked" to {
                assertEquals(Closed(true, listOf(0L)), closeThenMake(waits = false, writingAtClose = false, writingAtMake = false))
            },
            "a close that may not wait, done before the next make: that make waits as the close would have" to {
                assertEquals(Closed(true, listOf(0L, 5L)), closeThenMake(waits = false, writingAtClose = true, writingAtMake = false))
            },
            "a close that may not wait, outlasting the next make's waits" to {
                assertEquals(Closed(true, listOf(0L, 5L, 30L)), closeThenMake(waits = false, writingAtClose = true, writingAtMake = true))
            },
        )
    }

    // one still writing past every wait is let go once done (the Rust engine's handle freed), not dropped for good
    @Test
    fun anEngineWritingPastEveryWaitIsLookedAtTillItIsDone() {
        val slot = slot()
        val late = (slot.make(Unit) as Door).apply { writing = true }
        assertFalse(slot.close(late))
        val next = slot.make(Unit) as Door
        assertEquals(listOf(5L, 30L), late.waits)
        assertFalse("still writing: an import must not run over it", slot.awaitClosed(7))
        assertTrue(slot.close(next))
        slot.make(Unit)
        assertEquals("each later make only looks", listOf(5L, 30L, 7L, 0L), late.waits)
        late.writing = false
        slot.make(Unit)
        assertTrue(slot.awaitClosed(7))
        assertEquals("let go once done, then never asked again", listOf(5L, 30L, 7L, 0L, 0L), late.waits)
    }

    // a close that throws (a panic in the Rust engine's) still waits: the next must not open files still written
    @Test
    fun aCloseThatThrowsIsWaitedForAllTheSame() {
        val slot = slot { Door(writing = true, closeThrows = true) }
        val late = slot.make(Unit) as Door
        assertThrows(IllegalStateException::class.java) { slot.close(late) }
        assertEquals(listOf(5L), late.waits)
        slot.make(Unit)
        assertEquals(listOf(5L, 30L), late.waits)
    }

    // two in a row past every wait: the second does not make the first forgotten
    @Test
    fun everyEngineWritingPastEveryWaitIsWaitedFor() {
        val slot = slot()
        val first = (slot.make(Unit) as Door).apply { writing = true }
        assertFalse(slot.close(first))
        val second = (slot.make(Unit) as Door).apply { writing = true }
        assertFalse(slot.close(second))
        slot.make(Unit)
        second.writing = false
        assertFalse("the first still writing", slot.awaitClosed(7))
        first.writing = false
        assertTrue(slot.awaitClosed(7))
    }

    // the caller's wait is the whole: what the first engine took is not given again to the next
    @Test
    fun awaitClosedSharesItsWaitAmongTheEnginesStillWriting() {
        val slot = slot()
        val first = (slot.make(Unit) as Door).apply { writing = true }
        assertFalse(slot.close(first))
        val second = (slot.make(Unit) as Door).apply { writing = true }
        assertFalse(slot.close(second))
        slot.make(Unit)
        first.apply { writing = false; takesItsWait = true }
        second.writing = false
        assertTrue(slot.awaitClosed(50))
        assertEquals(50L, first.waits.last())
        assertTrue("given what the first left, not the whole again: ${second.waits}", second.waits.last() < 50L)
    }

    // what replaces the files with the host stopped waits for the engine closed before
    @Test
    fun awaitClosedWaitsForAnEngineStillWriting() {
        val slot = slot()
        assertTrue("none closed", slot.awaitClosed(7))
        val late = (slot.make(Unit) as Door).apply { writing = true }
        assertFalse(slot.close(late))
        assertFalse(slot.awaitClosed(7))
        late.writing = false
        assertTrue(slot.awaitClosed(7))
        assertEquals(listOf(5L, 7L, 7L), late.waits)
    }

    private companion object {
        // every other call is none of the slot's
        val unasked = Proxy.newProxyInstance(EngineDoors::class.java.classLoader, arrayOf(EngineDoors::class.java)) { _, method, _ -> error("asked ${method.name}") } as EngineDoors
    }
}
