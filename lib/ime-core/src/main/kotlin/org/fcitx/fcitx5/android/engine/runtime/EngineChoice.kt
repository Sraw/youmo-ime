/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.runtime

/**
 * Which engine a host makes from its [P]: Kotlin's, or the one a build registered as [rust] while [rustWanted]. Both
 * read and write the same files, so an engine is made only once the one before has stopped writing: [close] waits for
 * that; when its writes outlast the wait, this process keeps making that kind ([kept]), and the next waits longer
 * before it is made. Made and closed on the host's thread; [inUse] and [kept] are read on any.
 */
class EngineChoice<P>(
    private val kotlin: (P) -> EngineDoors,
    private val closeWaitMillis: Long = CLOSE_WAIT_MILLIS,
    private val lingerWaitMillis: Long = LINGER_WAIT_MILLIS,
) {
    enum class Kind { KOTLIN, RUST }

    /** Registered only by builds that carry the Rust engine. */
    @Volatile
    var rust: ((P) -> EngineDoors)? = null

    /** The switch, asked at each [make]. */
    @Volatile
    var rustWanted: () -> Boolean = { false }

    /** The kind made last; null before the first. */
    @Volatile
    var inUse: Kind? = null
        private set

    /** Set once a close timed out: made whatever is wanted till the process restarts, when those writes are gone. */
    @Volatile
    var kept: Kind? = null
        private set

    /** Why the Rust engine, though wanted, was last made as Kotlin's: its factory threw (its library did not load). */
    @Volatile
    var rustFailed: Throwable? = null
        private set

    /** Told of [rustFailed] as it happens, for the log. */
    @Volatile
    var onRustFailed: (Throwable) -> Unit = {}

    // closed with its writes still running
    @Volatile
    private var lingering: EngineDoors? = null

    fun make(parts: P): EngineDoors {
        // past this the new one opens the files anyway: a disk that slow fails either way
        lingering?.awaitWrites(lingerWaitMillis)
        lingering = null
        val rust = rust.takeIf { (kept ?: if (rustWanted()) Kind.RUST else Kind.KOTLIN) == Kind.RUST }
        if (rust != null) {
            // a library that does not load is a build's fault, not the user's: typing goes on with Kotlin's
            val failed = try {
                return rust(parts).also {
                    inUse = Kind.RUST
                    rustFailed = null
                }
            } catch (e: LinkageError) {
                e
            } catch (@Suppress("TooGenericExceptionCaught") e: RuntimeException) {
                e
            }
            rustFailed = failed
            onRustFailed(failed)
        }
        return kotlin(parts).also { inUse = Kind.KOTLIN }
    }

    /** Closes [engine], the one [make] made last, and waits for its writes; false if they outlast the wait. */
    fun close(engine: EngineDoors): Boolean {
        engine.close()
        if (engine.awaitWrites(closeWaitMillis)) return true
        lingering = engine
        kept = inUse
        return false
    }

    companion object {
        const val CLOSE_WAIT_MILLIS = 5_000L
        const val LINGER_WAIT_MILLIS = 30_000L
    }
}
