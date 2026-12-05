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
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.FileNotFoundException

class EngineChoiceTest {

    // an engine that tells how it was closed and waited for; [writing] says whether its writes are still running
    private class Door(val kind: EngineChoice.Kind, var writing: Boolean = false) :
        EngineDoors by Engines({ throw FileNotFoundException(it) }, null) {
        var closed = false
        val waits = ArrayList<Long>()

        override fun close() {
            closed = true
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
}
