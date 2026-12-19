/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.handwriting

import androidx.test.platform.app.InstrumentationRegistry
import org.fcitx.fcitx5.android.engine.handwriting.InkNet
import org.fcitx.fcitx5.android.engine.handwriting.InkRecognizer
import org.junit.Assume.assumeNotNull
import org.junit.Test
import java.io.File
import java.io.RandomAccessFile
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.nio.channels.FileChannel
import java.util.Locale

/**
 * Writes what Android reads of harmony/ink/check/inks.py's ink, for HarmonyOS to be held to: run by harmony/ink/check/record.sh.
 * A recorder, not a check: it asserts nothing, and skips in a connected run without the `ink` argument.
 */
class InkGoldenTest {

    @Test
    fun record() {
        val from = InstrumentationRegistry.getArguments().getString("ink")
        assumeNotNull(from)
        val dir = File(from!!)
        val prior = ByteBuffer.wrap(File(dir, "prior.data").readBytes()).order(ByteOrder.LITTLE_ENDIAN).asFloatBuffer()
        open(dir, "char_image").use { image ->
            open(dir, "char_path").use { path ->
                val recognizer = InkRecognizer(
                    InkNet { x, shape -> image.run(x, shape).values },
                    InkNet { x, shape -> path.run(x, shape).values },
                    File(dir, "chars.txt").readText(),
                    FloatArray(prior.remaining()).also(prior::get),
                )
                val lines = File(dir, "inks.tsv").readLines().map { line ->
                    val strokes = line.substringAfter('\t').split(';').map { s -> s.split(',').map(String::toFloat).toFloatArray() }
                    val r = recognizer.character(strokes)
                    r.texts.indices.joinToString(" ") { r.texts[it] + "%.4f".format(Locale.ROOT, r.scores[it]) }
                }
                val out = File(InstrumentationRegistry.getInstrumentation().targetContext.filesDir, "golden.tsv")
                out.writeText(lines.joinToString("\n", postfix = "\n"))
            }
        }
    }

    // the threads the app's AssetRecognizer gives them
    private fun open(dir: File, name: String) = RandomAccessFile(File(dir, "$name.ort"), "r").use {
        OrtModel.open(it.channel.map(FileChannel.MapMode.READ_ONLY, 0, it.length()), threads = 2)
    }
}
