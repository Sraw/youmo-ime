/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.engine.rs.ffi.EngineException
import org.fcitx.fcitx5.android.engine.rs.ffi.FfiConverterSequenceTypeRsVoiceOp
import org.fcitx.fcitx5.android.engine.rs.ffi.FfiConverterTypeEngineError
import org.fcitx.fcitx5.android.engine.rs.ffi.FfiConverterTypeRsVoiceEvent
import org.fcitx.fcitx5.android.engine.rs.ffi.RsVoiceEvent
import org.fcitx.fcitx5.android.engine.rs.ffi.RsVoiceOp
import org.fcitx.fcitx5.android.engine.rs.ffi.RsVoiceRun
import org.fcitx.fcitx5.android.engine.rs.ffi.UniffiLib
import java.nio.ByteBuffer
import java.util.concurrent.atomic.AtomicLong

/**
 * [RsVoiceRun.push] through plain JNI (the ffi crate's `voice_door.rs`, registered as [JniDoor] loads the library):
 * the bytes UniFFI would write, read by the same generated converters. Holds a count of the run till [release], or
 * till the door is collected unreleased.
 */
internal class VoiceDoor(run: RsVoiceRun) {
    private val held = Held(run.uniffiCloneHandle())
    private val cleanable = UniffiLib.CLEANER.register(this, held)

    /** Throws [EngineException] (a released door's push too, as the run's own panic). */
    fun push(event: RsVoiceEvent): List<RsVoiceOp> {
        val bytes = ByteBuffer.allocate(FfiConverterTypeRsVoiceEvent.allocationSize(event).toInt())
            .also { FfiConverterTypeRsVoiceEvent.write(event, it) }.array()
        held.enter()
        val answer = try {
            push(held.handle, bytes)
        } finally {
            held.done()
        }
        val buf = ByteBuffer.wrap(answer ?: throw EngineException.Panic("the voice door answered nothing"))
        if (buf.get().toInt() == 0) return FfiConverterSequenceTypeRsVoiceOp.read(buf)
        throw FfiConverterTypeEngineError.read(buf)
    }

    /** At most once, whether called or cleaned. */
    fun release() = cleanable.clean()

    // apart from the door: a cleaner's action holding it would keep it reachable
    private class Held(val handle: Long) : Runnable {
        private val calls = AtomicLong(1)

        fun enter() {
            do {
                val c = calls.get()
                if (c == 0L) throw EngineException.Panic("the voice door was released")
            } while (!calls.compareAndSet(c, c + 1))
        }

        override fun run() = done()

        fun done() {
            if (calls.decrementAndGet() == 0L) release(handle)
        }
    }

    companion object {
        init {
            JniDoor.load()
        }

        @JvmStatic private external fun push(handle: Long, event: ByteArray): ByteArray?

        @JvmStatic private external fun release(handle: Long)
    }
}
