/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.handwriting

/** One of the recognizer's two models, run by the app (onnxruntime): a score per class of [x] of [shape]. */
fun interface InkNet {
    fun run(x: FloatArray, shape: LongArray): FloatArray
}

/** Characters, best first; [scores] are log-probabilities the text before may re-weigh (the engine's `HandwritingSession`). */
class InkReading(val texts: List<String>, val scores: DoubleArray) {
    init {
        require(texts.size == scores.size) { "a score for each reading" }
    }

    companion object {
        val NONE = InkReading(emptyList(), DoubleArray(0))
    }
}
