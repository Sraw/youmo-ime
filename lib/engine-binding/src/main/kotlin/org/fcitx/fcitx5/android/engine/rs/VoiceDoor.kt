/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import java.nio.ByteBuffer
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicLong

/**
 * [RsVoiceRun.push] through plain JNI (the ffi crate's `voice_door.rs`, registered as [JniDoor] loads the library):
 * the bytes UniFFI would write, read by the same generated converters. Holds a count of the run till [release].
 */
internal class VoiceDoor(run: RsVoiceRun) {
    private val handle = run.uniffiCloneHandle()
    private val released = AtomicBoolean(false)
    private val calls = AtomicLong(1)

    fun push(event: RsVoiceEvent): List<RsVoiceOp> {
        val bytes = ByteBuffer.allocate(FfiConverterTypeRsVoiceEvent.allocationSize(event).toInt())
            .also { FfiConverterTypeRsVoiceEvent.write(event, it) }.array()
        do {
            val c = calls.get()
            check(c != 0L) { "the voice door was released" }
        } while (!calls.compareAndSet(c, c + 1))
        val answer = try {
            push(handle, bytes)
        } finally {
            if (calls.decrementAndGet() == 0L) release(handle)
        }
        val buf = ByteBuffer.wrap(checkNotNull(answer) { "the voice door answered nothing" })
        if (buf.get().toInt() == 0) return FfiConverterSequenceTypeRsVoiceOp.read(buf)
        throw FfiConverterTypeEngineError.read(buf)
    }

    fun release() {
        if (released.compareAndSet(false, true) && calls.decrementAndGet() == 0L) release(handle)
    }

    companion object {
        init {
            JniDoor.load()
        }

        @JvmStatic private external fun push(handle: Long, event: ByteArray): ByteArray?

        @JvmStatic private external fun release(handle: Long)
    }
}
