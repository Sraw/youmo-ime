/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.runtime

/**
 * Which engine a host makes from its [P]: Kotlin's, or the one a build registered as [rust] while [rustWanted]. Both
 * read and write the same files, so an engine is made only once the one before has stopped writing: [close] waits for
 * that; when its writes outlast the wait, this process keeps making that kind ([kept]), and the next waits longer
 * before it is made. A close that may not wait (the main thread's) leaves that wait to the next [make]. Made and
 * closed on the host's thread; [inUse] and [kept] are read on any, [awaitClosed] called on any.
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

    /** Set once a close's wait timed out (or the next make's, for one that did not wait): made whatever is wanted till the process restarts. */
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

    /** Told of each engine made, with the [P] it was made from. */
    @Volatile
    var onMade: (P, Kind) -> Unit = { _, _ -> }

    // closed with its writes still running
    @Volatile
    private var lingering: EngineDoors? = null

    // [lingering]'s close did not wait: the next make waits as it would have
    @Volatile
    private var closeWaitOwed = false

    fun make(parts: P): EngineDoors {
        if (closeWaitOwed) settled(closeWaitMillis)
        // past this the new one opens the files anyway: a disk that slow fails either way
        lingering?.awaitWrites(lingerWaitMillis)
        lingering = null
        val rust = rust.takeIf { (kept ?: if (rustWanted()) Kind.RUST else Kind.KOTLIN) == Kind.RUST }
        if (rust != null) {
            // a library that does not load is a build's fault, not the user's: typing goes on with Kotlin's
            val made = try {
                rust(parts)
            } catch (e: LinkageError) {
                failed(e)
            } catch (@Suppress("TooGenericExceptionCaught") e: RuntimeException) {
                failed(e)
            }
            if (made != null) {
                inUse = Kind.RUST
                rustFailed = null
                onMade(parts, Kind.RUST)
                return made
            }
        }
        return kotlin(parts).also {
            inUse = Kind.KOTLIN
            onMade(parts, Kind.KOTLIN)
        }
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

    /** Waits up to [timeoutMillis] for the writes of an engine closed before them; false if they outlast it. The host stopped. */
    fun awaitClosed(timeoutMillis: Long): Boolean = lingering?.awaitWrites(timeoutMillis) ?: true

    private fun failed(e: Throwable): EngineDoors? {
        rustFailed = e
        onRustFailed(e)
        return null
    }

    // the close's own wait: past it this kind is kept
    private fun settled(waitMillis: Long): Boolean {
        closeWaitOwed = false
        val late = lingering ?: return true
        if (late.awaitWrites(waitMillis)) {
            lingering = null
            return true
        }
        kept = inUse
        return false
    }

    companion object {
        const val CLOSE_WAIT_MILLIS = 5_000L
        const val LINGER_WAIT_MILLIS = 30_000L
    }
}
