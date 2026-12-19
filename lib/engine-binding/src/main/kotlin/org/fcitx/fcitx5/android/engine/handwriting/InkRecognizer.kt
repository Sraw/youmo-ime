/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.handwriting

import org.fcitx.fcitx5.android.engine.rs.ffi.InkNetsDoor
import org.fcitx.fcitx5.android.engine.rs.ffi.RsInkException
import org.fcitx.fcitx5.android.engine.rs.ffi.RsInkRecognizer

/**
 * A written character by the core's recognizer (`handwriting/recognizer.rs`: its features, the two models' scores
 * weighed as the training code does, and each character's frequency), [image] and [path] run here.
 * [chars] (chars.txt): a class each code point, a line break ending it none; [prior]: each one's log frequency.
 * @throws IllegalArgumentException for a frequency missing
 */
class InkRecognizer(image: InkNet, path: InkNet, chars: String, prior: FloatArray) {

    private val nets = Nets(image, path)

    private val recognizer = refusedAsArgument { RsInkRecognizer(nets, chars, prior) }

    /**
     * The [count] likeliest, best first, of [strokes] (x, y pairs).
     * @throws IllegalArgumentException for no ink, a stroke not pairs or a model's scores not one a character; what a
     * model threw, as it threw it
     */
    fun character(strokes: List<FloatArray>, count: Int = CHARACTERS): InkReading = synchronized(nets) {
        require(count >= 0) { "count $count" }
        nets.failure = null
        val read = try {
            refusedAsArgument { recognizer.character(strokes, count.toUInt()) }
        } catch (e: RsInkException.Net) {
            throw nets.failure ?: IllegalStateException(e.message, e)
        }
        InkReading(read.texts, read.scores.toDoubleArray())
    }

    // a model's failure crosses to Rust as none and is thrown here again, onnxruntime's and a LinkageError alike
    private class Nets(private val image: InkNet, private val path: InkNet) : InkNetsDoor {
        var failure: Throwable? = null

        override fun image(x: FloatArray, shape: List<Long>): FloatArray? = run(image, x, shape)

        override fun path(x: FloatArray, shape: List<Long>): FloatArray? = run(path, x, shape)

        @Suppress("TooGenericExceptionCaught")
        private fun run(net: InkNet, x: FloatArray, shape: List<Long>): FloatArray? = try {
            net.run(x, shape.toLongArray())
        } catch (e: Throwable) {
            failure = e
            null
        }
    }

    private inline fun <T> refusedAsArgument(block: () -> T): T = try {
        block()
    } catch (e: RsInkException.Refused) {
        throw IllegalArgumentException(e.reason, e)
    }

    companion object {
        const val CHARACTERS = 20
    }
}
