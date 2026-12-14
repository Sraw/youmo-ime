/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.stroke

import org.fcitx.fcitx5.android.engine.data.CodeTable
import org.fcitx.fcitx5.android.engine.data.syl
import org.fcitx.fcitx5.android.engine.learn.Learner
import org.fcitx.fcitx5.android.engine.session.Action
import org.fcitx.fcitx5.android.engine.user.UserModel
import org.junit.Assert.assertTrue
import org.junit.Test
import java.lang.management.ManagementFactory
import java.nio.ByteBuffer
import java.util.Locale
import kotlin.math.log10
import kotlin.random.Random

/**
 * 笔画 over a table the size of rime-stroke's and [OWN] words of the user's: what a key allocates where the index helps
 * least (a first stroke, `*` past what is expanded, a word, 分词 right after a whole character), its time printed.
 */
class StrokeSessionPerfTest {

    private val random = Random(SEED)

    private val chars = (0 until CHARS).map { (FIRST + it).toChar() }

    private val strokes: Strokes = run {
        val text = buildString {
            appendLine("...")
            for (c in chars) {
                repeat(if (random.nextInt(2) == 0) 2 else 1) {
                    append(c).append('\t')
                    repeat(1 + random.nextInt(MAX_STROKES)) { append(Strokes.KEYS[random.nextInt(Strokes.KEYS.length)]) }
                    appendLine()
                }
            }
        }
        // likeliest first by code point: a Zipf's curve over the table
        Strokes(CodeTable.load(ByteBuffer.wrap(Strokes.read(text.reader().buffered(), "stroke").build().toByteArray()))) { c ->
            -1f - log10(1f + c.codePointAt(0) - FIRST)
        }
    }

    private val words = List(WORDS) { String(CharArray(2 + random.nextInt(3)) { chars[random.nextInt(minOf(CHARS, COMMON))] }) }

    private val learner = Learner(strokeData).apply {
        repeat(OWN) {
            val w = String(CharArray(2 + random.nextInt(3)) { chars[random.nextInt(COMMON)] })
            model.own(UserModel.Entry(w, syl(*Array(w.length) { "a" })))
        }
    }

    private val session = StrokeSession(
        StrokeIndex(strokes),
        StrokeWords(strokes, words.size, words::get, { -2f - log10(1f + it) }).also { it.build() },
        strokeLanguage(learner),
    )

    // a common character's strokes, whole, then 分词: the word walk with the most to look through
    private val whole = (0 until 5).map { strokes.ordersOf(chars[it * 7].code).first() + StrokeKeys.SEPARATOR }

    private val threads = ManagementFactory.getThreadMXBean() as com.sun.management.ThreadMXBean

    private fun allocated() = threads.getThreadAllocatedBytes(Thread.currentThread().id)

    private fun typed(k: Char) = when (k) {
        StrokeKeys.WILDCARD -> StrokeKeys.ANY
        StrokeKeys.SEPARATOR -> StrokeKeys.SPLIT
        else -> StrokeKeys.CHARS[Strokes.KEYS.indexOf(k)]
    }

    @Test
    fun theWordBucketsAreMadeWithoutAnObjectAWord() {
        val made = StrokeWords(strokes, words.size, words::get, { -2f - log10(1f + it) })
        val bytes = allocated()
        made.build()
        val most = allocated() - bytes
        println("word buckets: ${most / 1024} KB allocated")
        assertTrue("$most bytes for the buckets", most < BUILD_BYTES)
    }

    @Test
    fun aKeyAllocatesLittleEvenForAFirstStrokeOrWildcards() {
        for (keys in listOf("h", "n", "h*", "h*z", "h**zz", "h****z", "hs*pn", "h'h", "hs'hs", "h'*z", "h'**zz", "h'*'p", "h'", "hs'") + whole) {
            var most = 0L
            val micros = ArrayList<Long>()
            repeat(TIMES + 1) { n ->
                session.apply(Action.Reset)
                for (k in keys) {
                    val bytes = allocated()
                    val start = System.nanoTime()
                    session.apply(Action.Key(typed(k)))
                    if (n > 0) {
                        micros += (System.nanoTime() - start) / NANOS_PER_MICRO
                        most = maxOf(most, allocated() - bytes)
                    }
                }
            }
            micros.sort()
            println("%-6s p50 %.2f ms  p95 %.2f ms  %d KB at most".format(Locale.ROOT, keys, micros[micros.size / 2] / 1e3, micros[micros.size * 95 / 100] / 1e3, most / 1024))
            assertTrue("$keys: $most bytes for a key", most < KEY_BYTES)
        }
    }

    @Test
    fun aWordWalkOverCrowdedFirstCharactersAllocatesLittle() {
        // a real dictionary's common characters start hundreds of words each: the walk's queue long and much polled;
        // a walk takes 1.7-2 MB here, boxed or not (the JIT may elide the boxes), so this bounds a walk gone quadratic, not the boxing
        val first = chars.first { c -> strokes.ordersOf(c.code).any { it.length >= CROWDED_PREFIX } }
        val prefix = strokes.ordersOf(first.code).first { it.length >= CROWDED_PREFIX }.take(CROWDED_PREFIX)
        val firsts = chars.filter { c -> strokes.ordersOf(c.code).any { it.startsWith(prefix) } }
        val crowded = List(WORDS) { String(CharArray(2) { i -> if (i == 0) firsts[random.nextInt(firsts.size)] else chars[random.nextInt(COMMON)] }) }
        val walk = StrokeWords(strokes, crowded.size, crowded::get, { -2f - log10(1f + it) })
        walk.build()
        val parts = listOf(prefix, "zzz")
        var most = 0L
        repeat(TIMES + 1) { n ->
            val bytes = allocated()
            walk.find(parts).take(MAX_FOUND).toList()
            if (n > 0) most = maxOf(most, allocated() - bytes)
        }
        println("${firsts.size} first characters, ${crowded.size} words: ${most / 1024} KB at most")
        assertTrue("$most bytes for a walk", most < WALK_BYTES)
    }

    @Test
    fun aSplitKeyRightAfterANewWordOfTheUsersAllocatesLittle() {
        var most = 0L
        val micros = ArrayList<Long>()
        repeat(TIMES + 1) { n ->
            session.apply(Action.Reset)
            // a word remembered: the user's words are read anew at the next split. A rebuild of all of them is estimated
            // under this bound too: it catches a gross regression, not the order kept by length
            val w = String(CharArray(2) { chars[random.nextInt(COMMON)] })
            learner.model.own(UserModel.Entry(w, syl("a", "a")))
            session.apply(Action.Key(typed('h')))
            val bytes = allocated()
            val start = System.nanoTime()
            session.apply(Action.Key(typed(StrokeKeys.SEPARATOR)))
            if (n > 0) {
                micros += (System.nanoTime() - start) / NANOS_PER_MICRO
                most = maxOf(most, allocated() - bytes)
            }
        }
        micros.sort()
        println("h' after a new word: p50 %.2f ms  p95 %.2f ms  %d KB at most".format(Locale.ROOT, micros[micros.size / 2] / 1e3, micros[micros.size * 95 / 100] / 1e3, most / 1024))
        assertTrue("$most bytes for the split key", most < KEY_BYTES)
    }

    private companion object {
        const val SEED = 7
        const val FIRST = 0x4E00
        const val CHARS = 20_000
        const val COMMON = 3_000
        const val WORDS = 60_000
        const val MAX_STROKES = 20
        const val TIMES = 20
        const val NANOS_PER_MICRO = 1000L
        const val OWN = 10_000
        const val KEY_BYTES = 2L * 1024 * 1024
        const val BUILD_BYTES = 20L * 1024 * 1024
        const val WALK_BYTES = 8L * 1024 * 1024
        const val CROWDED_PREFIX = 3
        const val MAX_FOUND = 300
    }
}
