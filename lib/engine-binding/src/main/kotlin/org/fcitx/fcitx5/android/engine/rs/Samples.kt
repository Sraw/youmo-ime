/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import java.nio.ByteBuffer
import java.nio.ByteOrder

/** The voice door's Samples' lift: little-endian f32s, read in bulk. */
internal fun samplesOf(bytes: ByteArray): FloatArray {
    require(bytes.size % Float.SIZE_BYTES == 0) { "samples of ${bytes.size} bytes" }
    val out = FloatArray(bytes.size / Float.SIZE_BYTES)
    ByteBuffer.wrap(bytes).order(ByteOrder.LITTLE_ENDIAN).asFloatBuffer().get(out)
    return out
}

/** Samples' lower. */
internal fun samplesBytes(samples: FloatArray): ByteArray {
    val bytes = ByteArray(samples.size * Float.SIZE_BYTES)
    ByteBuffer.wrap(bytes).order(ByteOrder.LITTLE_ENDIAN).asFloatBuffer().put(samples)
    return bytes
}
