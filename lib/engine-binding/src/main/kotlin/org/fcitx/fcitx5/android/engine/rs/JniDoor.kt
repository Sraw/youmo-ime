/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.engine.rs.ffi.FfiConverterBoolean
import org.fcitx.fcitx5.android.engine.rs.ffi.FfiConverterInt
import org.fcitx.fcitx5.android.engine.rs.ffi.FfiConverterOptionalTypeRsAction
import org.fcitx.fcitx5.android.engine.rs.ffi.FfiConverterOptionalTypeRsTableKeyboard
import org.fcitx.fcitx5.android.engine.rs.ffi.FfiConverterRustBuffer
import org.fcitx.fcitx5.android.engine.rs.ffi.FfiConverterSequenceBoolean
import org.fcitx.fcitx5.android.engine.rs.ffi.FfiConverterSequenceTypeRsChoice
import org.fcitx.fcitx5.android.engine.rs.ffi.FfiConverterSequenceUShort
import org.fcitx.fcitx5.android.engine.rs.ffi.FfiConverterTypeEngineError
import org.fcitx.fcitx5.android.engine.rs.ffi.FfiConverterTypeRsAction
import org.fcitx.fcitx5.android.engine.rs.ffi.FfiConverterTypeRsGlidePath
import org.fcitx.fcitx5.android.engine.rs.ffi.FfiConverterTypeRsHostOut
import org.fcitx.fcitx5.android.engine.rs.ffi.FfiConverterTypeRsSnapshot
import org.fcitx.fcitx5.android.engine.rs.ffi.FfiConverterUInt
import org.fcitx.fcitx5.android.engine.rs.ffi.RsAction
import org.fcitx.fcitx5.android.engine.rs.ffi.RsChoice
import org.fcitx.fcitx5.android.engine.rs.ffi.RsGlidePath
import org.fcitx.fcitx5.android.engine.rs.ffi.RsHostOut
import org.fcitx.fcitx5.android.engine.rs.ffi.RsSnapshot
import org.fcitx.fcitx5.android.engine.rs.ffi.RsTableKeyboard
import org.fcitx.fcitx5.android.engine.rs.ffi.RustEngine
import org.fcitx.fcitx5.android.engine.rs.ffi.Time
import java.io.File
import java.nio.ByteBuffer
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicLong

/**
 * The doors of one [RustEngine] the host calls at keys, commits and pages through plain JNI (the ffi crate's
 * `jni_door.rs`, registered when this loads the library) instead of JNA, answering the bytes UniFFI would, read by
 * the same generated converters. Holds a count of the engine till [release]; on the engine's thread, as its doors.
 */
class JniDoor internal constructor(private val handle: Long, private val free: (Long) -> Unit) {

    constructor(engine: RustEngine) : this(engine.uniffiCloneHandle(), { JniDoor.release(it) })

    // as UniFFI's own objects: each call holds the count, released by whichever ends last, the release or a call
    // still in flight on the engine's thread (RustEngines.awaitWrites releases from another)
    private val released = AtomicBoolean(false)
    private val calls = AtomicLong(1)

    private inline fun <T> lent(call: (Long) -> T): T {
        do {
            val c = calls.get()
            check(c != 0L) { "the JNI door was released" }
        } while (!calls.compareAndSet(c, c + 1))
        try {
            return call(handle)
        } finally {
            if (calls.decrementAndGet() == 0L) free(handle)
        }
    }

    fun onEvent(time: Time, im: String, event: Int, arg: Int, learning: Boolean, payload: RsAction?): RsSnapshot {
        val bytes = payload?.let { p ->
            ByteBuffer.allocate(FfiConverterOptionalTypeRsAction.allocationSize(p).toInt()).also { FfiConverterOptionalTypeRsAction.write(p, it) }.array()
        }
        return read(lent { onEvent(it, time.now, time.uptime, time.offset, im, event, arg, learning, bytes) }, FfiConverterTypeRsSnapshot::read)
    }

    @Suppress("LongParameterList")
    fun context(time: Time, im: String, before: String, learning: Boolean, cleared: Boolean, started: Boolean, after: String?, selected: Boolean, said: Boolean): Boolean {
        val flags = listOf(learning, cleared, started, selected, said).foldIndexed(0) { i, f, on -> if (on) f or (1 shl i) else f }
        return read(lent { context(it, time.now, time.uptime, time.offset, im, before, flags, after) }, FfiConverterBoolean::read)
    }

    fun make(time: Time, im: String) {
        read(lent { make(it, time.now, time.uptime, time.offset, im) }, FfiConverterBoolean::read)
    }

    fun glide(time: Time, im: String, glide: RsGlidePath): RsAction? =
        read(lent { glide(it, time.now, time.uptime, time.offset, im, bytesOf(glide, FfiConverterTypeRsGlidePath)) }, FfiConverterOptionalTypeRsAction::read)

    fun ink(time: Time, ink: RsAction, shown: Boolean, im: String) {
        read(lent { ink(it, time.now, time.uptime, time.offset, bytesOf(ink, FfiConverterTypeRsAction), shown, im) }, FfiConverterBoolean::read)
    }

    fun inkSent(time: Time, ink: RsAction, im: String) {
        read(lent { inkSent(it, time.now, time.uptime, time.offset, bytesOf(ink, FfiConverterTypeRsAction), im) }, FfiConverterBoolean::read)
    }

    fun tableKeys(im: String): List<UShort> = read(lent { tableKeys(it, im) }, FfiConverterSequenceUShort::read)

    fun candidates(im: String, from: Int, count: Int): List<RsChoice> = read(lent { candidates(it, im, from, count) }, FfiConverterSequenceTypeRsChoice::read)

    fun offers(im: String, index: Int): UInt = read(lent { offers(it, im, index) }, FfiConverterUInt::read)

    fun inkEnded(): Int = read(lent { inkEnded(it) }, FfiConverterInt::read)

    fun tableKeyboard(im: String): RsTableKeyboard? = read(lent { tableKeyboard(it, im) }, FfiConverterOptionalTypeRsTableKeyboard::read)

    fun withheld(text: String): Boolean = read(lent { withheld(it, text) }, FfiConverterBoolean::read)

    fun withheldOf(texts: List<String>): List<Boolean> = read(lent { withheldOf(it, texts.toTypedArray()) }, FfiConverterSequenceBoolean::read)

    /** [RustHost.sendKey] of the host [host] names (a `uniffiCloneHandle()` the caller holds till [releaseHost]), typing into this engine. */
    @Suppress("LongParameterList")
    fun hostSendKey(host: Long, time: Time, sym: Int, states: Int, up: Boolean, virtual: Boolean, timestamp: Int, payload: RsAction?): RsHostOut {
        val bytes = payload?.let { bytesOf(it, FfiConverterOptionalTypeRsAction) }
        val flags = (if (up) 1 else 0) or (if (virtual) 2 else 0)
        return read(lent { hostSendKey(it, host, time.now, time.uptime, time.offset, sym, states, flags, timestamp, bytes) }, FfiConverterTypeRsHostOut::read)
    }

    /** [lent] for a test: [call] given the handle as a door is. */
    internal fun <T> lentFor(call: (Long) -> T): T = lent(call)

    /** Gives the engine's count back, on any thread, once; a call in flight gives it as it ends. Calls after it throw once none is in flight. */
    fun release() {
        if (released.compareAndSet(false, true) && calls.decrementAndGet() == 0L) free(handle)
    }

    private fun <T> bytesOf(value: T, converter: FfiConverterRustBuffer<T>): ByteArray =
        ByteBuffer.allocate(converter.allocationSize(value).toInt()).also { converter.write(value, it) }.array()

    private inline fun <T> read(bytes: ByteArray?, value: (ByteBuffer) -> T): T {
        val buf = ByteBuffer.wrap(checkNotNull(bytes) { "the JNI door answered nothing" })
        if (buf.get().toInt() == 0) return value(buf)
        throw FfiConverterTypeEngineError.read(buf)
    }

    companion object {
        init {
            // the JVM tests' build lies where JNA is told to look; Android's in the APK's libraries
            val dir = System.getProperty("jna.library.path")
            val lib = dir?.let { File(it, System.mapLibraryName(LIB)) }
            if (lib != null && lib.isFile) loadHost(lib) else System.loadLibrary(LIB)
        }

        // a JVM binds a file's natives in one class loader, and Robolectric has one a sandbox: the next loads a copy
        // (RustEditing's doors alone there; an engine's handle is of JNA's library)
        private fun loadHost(lib: File) = try {
            System.load(lib.path)
        } catch (e: UnsatisfiedLinkError) {
            val copy = File.createTempFile(LIB, lib.name)
            try {
                lib.copyTo(copy, overwrite = true)
                System.load(copy.path)
            } catch (again: UnsatisfiedLinkError) {
                throw again.apply { addSuppressed(e) }
            } finally {
                copy.delete()
            }
        }

        private const val LIB = "youmo_engine_ffi"

        /** The library loaded and its natives bound, which this class's first use does. */
        fun load() = Unit

        @JvmStatic private external fun onEvent(
            handle: Long, now: Long, uptime: Long, offset: Int, im: String, event: Int, arg: Int, learning: Boolean, payload: ByteArray?,
        ): ByteArray?

        /** [flags]: learning, cleared, started, selected, said from the lowest bit up. */
        @JvmStatic private external fun context(
            handle: Long, now: Long, uptime: Long, offset: Int, im: String, before: String, flags: Int, after: String?,
        ): ByteArray?

        @JvmStatic private external fun make(handle: Long, now: Long, uptime: Long, offset: Int, im: String): ByteArray?

        @JvmStatic private external fun glide(handle: Long, now: Long, uptime: Long, offset: Int, im: String, path: ByteArray): ByteArray?

        @JvmStatic private external fun ink(handle: Long, now: Long, uptime: Long, offset: Int, piece: ByteArray, shown: Boolean, im: String): ByteArray?

        @JvmStatic private external fun inkSent(handle: Long, now: Long, uptime: Long, offset: Int, piece: ByteArray, im: String): ByteArray?

        @JvmStatic private external fun tableKeys(handle: Long, im: String): ByteArray?

        @JvmStatic private external fun candidates(handle: Long, im: String, from: Int, count: Int): ByteArray?

        @JvmStatic private external fun offers(handle: Long, im: String, index: Int): ByteArray?

        @JvmStatic private external fun inkEnded(handle: Long): ByteArray?

        @JvmStatic private external fun tableKeyboard(handle: Long, im: String): ByteArray?

        @JvmStatic private external fun withheld(handle: Long, text: String): ByteArray?

        @JvmStatic private external fun withheldOf(handle: Long, texts: Array<String>): ByteArray?

        /** [flags]: release, virtual from the lowest bit up. */
        @JvmStatic private external fun hostSendKey(
            handle: Long, host: Long, now: Long, uptime: Long, offset: Int, sym: Int, states: Int, flags: Int, timestamp: Int, payload: ByteArray?,
        ): ByteArray?

        /** Gives back [hostSendKey]'s host count, on the host's thread after its close. */
        @JvmStatic external fun releaseHost(host: Long)

        @JvmStatic private external fun release(handle: Long)
    }
}
