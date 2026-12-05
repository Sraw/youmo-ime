/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.runtime

import org.fcitx.fcitx5.android.assertRows
import org.fcitx.fcitx5.android.engine.runtime.EngineChoice.Kind.KOTLIN
import org.fcitx.fcitx5.android.engine.runtime.EngineChoice.Kind.RUST
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.FileNotFoundException

class EngineChoiceTest {

    // an engine that tells how it was closed and waited for; [writing] says whether its writes are still running
    private class Door(val kind: EngineChoice.Kind, var writing: Boolean = false, val closeThrows: Boolean = false) :
        EngineDoors by Engines({ throw FileNotFoundException(it) }, null) {
        var closed = false
        val waits = ArrayList<Long>()

        override fun close() {
            closed = true
            if (closeThrows) throw IllegalStateException("the Rust engine panicked")
        }

        override fun awaitWrites(timeoutMillis: Long): Boolean {
            waits += timeoutMillis
            return !writing
        }
    }

    private fun choice(rust: Boolean = true, wanted: Boolean = false) = EngineChoice<Unit>({ Door(KOTLIN) }, closeWaitMillis = 5, lingerWaitMillis = 30).apply {
        if (rust) this.rust = { Door(RUST) }
        rustWanted = { wanted }
    }

    private fun EngineChoice<Unit>.made(): EngineChoice.Kind = (make(Unit) as Door).kind.also { assertEquals(it, inUse) }

    @Test
    fun theRustEngineIsMadeOnlyWhereRegisteredAndWanted() {
        assertRows(
            "neither: Kotlin's" to { assertEquals(KOTLIN, choice(rust = false).made()) },
            "registered, not wanted: Kotlin's" to { assertEquals(KOTLIN, choice().made()) },
            "wanted in a build without it: Kotlin's" to { assertEquals(KOTLIN, choice(rust = false, wanted = true).made()) },
            "both: Rust's" to { assertEquals(RUST, choice(wanted = true).made()) },
        )
        assertNull(choice().inUse)
    }

    @Test
    fun aCloseWaitsForTheEnginesWritesAndTheNextFollowsTheSwitch() {
        var wanted = false
        val choice = choice().apply { rustWanted = { wanted } }
        val first = choice.make(Unit) as Door
        assertTrue(choice.close(first))
        assertTrue(first.closed)
        assertEquals(listOf(5L), first.waits)
        wanted = true
        assertEquals(RUST, choice.made())
        assertNull(choice.kept)
    }

    // the next engine would open the files the late one still writes: the same kind, after a longer wait, till the process restarts
    @Test
    fun writesOutlastingTheCloseKeepThisKindAndTheNextWaitsForThem() {
        var wanted = false
        val choice = choice().apply { rustWanted = { wanted } }
        val late = (choice.make(Unit) as Door).apply { writing = true }
        assertFalse(choice.close(late))
        assertEquals(KOTLIN, choice.kept)
        wanted = true
        val next = choice.make(Unit) as Door
        assertEquals(listOf(5L, 30L), late.waits)
        assertEquals(KOTLIN, next.kind)
        assertEquals(KOTLIN, choice.inUse)
        // waited for once: a later make does not wait for it again
        assertTrue(choice.close(next))
        assertEquals(KOTLIN, choice.made())
        assertEquals(listOf(5L, 30L), late.waits)
    }

    // the library not loading (a build's fault) leaves typing to Kotlin's engine, told each time, and a later make tries again
    @Test
    fun aRustFactoryThatThrowsFallsBackToKotlins() {
        var failure: Throwable? = UnsatisfiedLinkError("no libyoumo_engine_ffi.so")
        val told = ArrayList<Throwable>()
        val choice = choice(wanted = true).apply {
            rust = { failure?.let { throw it } ?: Door(RUST) }
            onRustFailed = { told += it }
        }
        assertEquals(KOTLIN, choice.made())
        assertTrue(choice.rustFailed is UnsatisfiedLinkError)
        failure = IllegalStateException("a conversion")
        assertEquals(KOTLIN, choice.made())
        assertTrue(choice.rustFailed is IllegalStateException)
        assertNull("nothing kept: only a close that times out keeps", choice.kept)
        failure = null
        assertEquals(RUST, choice.made())
        assertNull(choice.rustFailed)
        assertEquals(2, told.size)
    }

    // the main thread's close waits for nothing: the next make, on the host's thread, waits as the close would have
    @Test
    fun aCloseThatMayNotWaitLeavesTheWaitToTheNextMake() {
        var wanted = false
        val choice = choice().apply { rustWanted = { wanted } }
        val late = (choice.make(Unit) as Door).apply { writing = true }
        assertTrue("nothing timed out yet", choice.close(late, waits = false))
        assertEquals("only looked", listOf(0L), late.waits)
        assertNull(choice.kept)
        wanted = true
        assertEquals(KOTLIN, choice.made())
        assertEquals("the close's wait, then the longer one", listOf(0L, 5L, 30L), late.waits)
        assertEquals(KOTLIN, choice.kept)
        // done by the close: nothing left for the next make
        val choice2 = choice()
        val done = choice2.make(Unit) as Door
        assertTrue(choice2.close(done, waits = false))
        choice2.make(Unit)
        assertEquals(listOf(0L), done.waits)
        assertNull(choice2.kept)
    }

    @Test
    fun writesDoneBeforeTheNextMakeFollowTheSwitch() {
        var wanted = false
        val choice = choice().apply { rustWanted = { wanted } }
        val late = (choice.make(Unit) as Door).apply { writing = true }
        choice.close(late, waits = false)
        late.writing = false
        wanted = true
        assertEquals(RUST, choice.made())
        assertEquals(listOf(0L, 5L), late.waits)
        assertNull(choice.kept)
    }

    // a close that throws (a panic in the Rust engine's) still waits and keeps: the next must not open files still written
    @Test
    fun aCloseThatThrowsIsWaitedForAllTheSame() {
        val choice = EngineChoice<Unit>({ Door(KOTLIN, writing = true, closeThrows = true) }, closeWaitMillis = 5, lingerWaitMillis = 30)
        val late = choice.make(Unit) as Door
        assertThrows(IllegalStateException::class.java) { choice.close(late) }
        assertEquals(listOf(5L), late.waits)
        assertEquals(KOTLIN, choice.kept)
        choice.make(Unit)
        assertEquals(listOf(5L, 30L), late.waits)
    }

    // what replaces the files with the host stopped waits for the engine closed before
    @Test
    fun awaitClosedWaitsForAnEngineStillWriting() {
        val choice = choice()
        assertTrue("none closed", choice.awaitClosed(7))
        val late = (choice.make(Unit) as Door).apply { writing = true }
        assertFalse(choice.close(late))
        assertFalse(choice.awaitClosed(7))
        late.writing = false
        assertTrue(choice.awaitClosed(7))
        assertEquals(listOf(5L, 7L, 7L), late.waits)
    }

    @Test
    fun eachEngineMadeIsTold() {
        val told = ArrayList<EngineChoice.Kind>()
        var wanted = false
        val choice = choice().apply {
            rustWanted = { wanted }
            onMade = { parts, kind -> assertSame(Unit, parts); told += kind }
        }
        choice.make(Unit)
        wanted = true
        choice.make(Unit)
        choice.rust = { throw UnsatisfiedLinkError("gone") }
        choice.make(Unit)
        assertEquals(listOf(KOTLIN, RUST, KOTLIN), told)
    }
}
