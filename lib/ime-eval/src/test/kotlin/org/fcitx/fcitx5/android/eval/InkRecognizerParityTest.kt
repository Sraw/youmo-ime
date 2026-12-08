/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.eval

import org.fcitx.fcitx5.android.engine.handwriting.InkRecognizer
import org.junit.Rule
import org.junit.Test
import java.io.File
import kotlin.random.Random

/**
 * The Rust engine's golden file for a written character (lib/engine-rs/parity/handwriting/recognizer*): made-up scores
 * of the two models and frequencies through [InkRecognizer], with what each model was run on. Numbers are their bits.
 * `-Pparity.record=true` writes it anew.
 * contract: read by lib/engine-rs/core/tests/ink_recognizer_parity.rs.
 */
class InkRecognizerParityTest {
    @get:Rule
    val golden = SameLines()

    @Test
    fun kotlinReadsCharactersAsTheGoldenFileSays() {
        val dir = File(System.getProperty("parity.dir") ?: "../engine-rs/parity", "handwriting")
        val input = File(dir, "recognizer-in.txt")
        val output = File(dir, "recognizer.tsv")
        val made = cases(Random(SEED))
        if (System.getProperty("parity.record") == "true") {
            input.writeText(made.joinToString("") { "$it\n" })
            output.writeText(made.joinToString("") { "${read(it)}\n" })
        }
        golden.check(input.name, input.readLines(), made)
        golden.check(output.name, output.readLines(), input.readLines().map(::read))
    }

    /** `count<TAB>strokes<TAB>line break after the characters<TAB>characters<TAB>frequencies<TAB>image scores<TAB>path scores`. */
    private fun cases(random: Random): List<String> {
        fun case(
            n: Int,
            count: Int = InkRecognizer.CHARACTERS,
            strokes: String = INK[random.nextInt(INK.size)],
            end: String = listOf("", "n", "rn")[random.nextInt(3)],
            prior: List<Float> = List(n) { -random.nextFloat() * 16 },
            image: List<Float> = scores(random, n),
            path: List<Float> = scores(random, n),
        ): String {
            // one in eight beyond the BMP
            val chars = (0 until n).joinToString("") { Character.toString(if (it % 8 == 5) 0x20000 + it else 0x4e00 + it) }
            return listOf(count, strokes, end, chars, bits(prior), bits(image), bits(path)).joinToString("\t")
        }

        fun few(n: Int, of: List<Float>) = List(n) { of[random.nextInt(of.size)] }
        val lines = ArrayList<String>()
        repeat(CASES) {
            val n = 1 + random.nextInt(60)
            lines += case(n)
            // few values: many ties, some among the last let in
            lines += case(n, prior = few(n, listOf(0f, -5f)), image = few(n, listOf(0f, 1f, 2f)), path = few(n, listOf(0f, 1f)))
            // a model's zeros of both signs, its infinities and NaN
            lines += case(n, image = few(n, ODD), path = few(n, listOf(-0f, 0f, 3f)))
            lines += case(n, prior = few(n, ODD + List(20) { 0f }))
        }
        lines += listOf(0, 1, 5, 100).map { case(40, count = it) }
        // a frequency NaN: above all, in class order
        lines += case(30, prior = List(30) { if (it % 9 == 4) Float.NaN else -1f })
        lines += case(30, image = List(30) { Float.NEGATIVE_INFINITY })
        lines += List(3) { case(MANY) }
        lines += case(0)
        // refused: ink that is none, an odd stroke, scores or frequencies missing
        lines += listOf("", "_", "1.0,2.0,3.0").map { case(3, strokes = it) }
        lines += listOf(case(3, image = emptyList()), case(3, path = emptyList()), case(3, image = scores(random, 2)), case(3, path = scores(random, 4)))
        lines += listOf(case(3, prior = emptyList()), case(3, prior = listOf(0f, 0f)), case(0, prior = listOf(0f)))
        return lines
    }

    // as a model's: most low, a few near the top
    private fun scores(random: Random, n: Int) = List(n) { random.nextFloat() * 8 - 4 + if (random.nextInt(6) == 0) random.nextFloat() * 18 else 0f }

    private fun read(line: String): String {
        val f = line.split('\t')
        val runs = ArrayList<String>()
        fun net(name: String, scores: String) = { x: FloatArray, shape: LongArray ->
            runs += "$name ${shape.joinToString(",")} ${x.size}"
            floats(scores)
        }
        val ended = f[3] + f[2].replace("r", "\r").replace("n", "\n")
        val reading = runCatching { InkRecognizer(net("image", f[5]), net("path", f[6]), ended, floats(f[4])).character(strokes(f[1]), f[0].toInt()) }
            .fold({ r -> r.texts.indices.joinToString(" ") { "${r.texts[it]}/${bits(r.scores[it])}" } }, { "! ${it.message}" })
        return "${runs.joinToString("; ")}\t$reading"
    }

    private fun strokes(s: String) =
        if (s.isEmpty()) emptyList() else s.split(';').map { if (it == "_") FloatArray(0) else it.split(',').map(String::toFloat).toFloatArray() }

    private fun floats(s: String) = if (s.isEmpty()) FloatArray(0) else s.split(',').map { Float.fromBits(it.toUInt(16).toInt()) }.toFloatArray()

    private fun bits(v: List<Float>) = v.joinToString(",") { it.toBits().toUInt().toString(16) }

    private fun bits(v: Double) = if (v.isNaN()) "nan" else v.toRawBits().toULong().toString(16)

    private companion object {
        const val SEED = 20261208
        const val CASES = 60
        const val MANY = 1500

        // a tap among them, a stroke of no point beside one
        val INK = listOf("10.0,10.0,90.0,12.0;50.0,10.0,48.0,90.0", "5.0,5.0", "_;0.0,0.0,30.0,0.0,30.0,30.0", "10.0,90.0,50.0,10.0,90.0,90.0")

        val ODD = listOf(0f, 0f, 0f, 0f, 1f, 1f, 1f, 2f, 2f, 2f, -0f, Float.NEGATIVE_INFINITY, Float.NEGATIVE_INFINITY) +
            listOf(-3f, -2f, 4f, 5f, 6f, 1.5f, 2.5f, 0.5f, -0.5f, 0.25f, 3f, 3f, 3f, 7f, 7f, 8f, 9f, 9f, 1f, 2f) +
            listOf(Float.NaN, Float.POSITIVE_INFINITY)
    }
}
