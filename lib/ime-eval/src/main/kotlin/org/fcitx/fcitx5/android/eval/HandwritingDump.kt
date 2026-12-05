/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.eval

import org.fcitx.fcitx5.android.engine.data.NgramModel.Companion.NO_WORD
import org.fcitx.fcitx5.android.engine.data.PinyinData
import org.fcitx.fcitx5.android.engine.handwriting.HandwritingDecoder
import org.fcitx.fcitx5.android.engine.handwriting.InkFeatures
import org.fcitx.fcitx5.android.engine.handwriting.InkReading
import org.fcitx.fcitx5.android.engine.lattice.CoarseWords
import org.fcitx.fcitx5.android.engine.lattice.Predictor
import org.fcitx.fcitx5.android.engine.lattice.StartWords
import org.fcitx.fcitx5.android.engine.lattice.UserWords
import org.fcitx.fcitx5.android.engine.lattice.WordScorer
import org.fcitx.fcitx5.android.engine.user.UserModel.Entry
import java.util.Locale

/**
 * Handwriting's decoder and the recognizers' inputs for each line of a script, in the lines lib/engine-rs's
 * `handwriting::dump` writes: the Rust engine is held to this byte for byte (specs/rust-engine.md). The module doc
 * there gives the format. One decoder lives from one setting to the next, so a line builds on the searches before it.
 */
internal class HandwritingDump(private val data: PinyinData) {
    private class UserEntry(val text: String, val syllables: IntArray, val count: Float, val flags: String)

    private val readings = Predictor.charReadingsOf(data.dictionary, data.vocabulary)
    private val scorer = WordScorer.of(data.model)

    private var userOn = false
    private val users = ArrayList<UserEntry>()
    private val dictReadings = HashMap<Int, IntArray>()
    private val counts = HashMap<Int, Float>()
    private var coarse = emptyList<String>()
    private var held = emptySet<String>()
    private var ink = HandwritingDecoder.INK_WEIGHT
    private var alternatives = HandwritingDecoder.ALTERNATIVES
    private var beam = HandwritingDecoder.BEAM
    private val blocked = HashSet<String>()
    private var previous = emptyList<InkReading>()
    private var decoder = make()

    private fun make(): HandwritingDecoder {
        val user = if (userOn) ListUser(users.toList(), data.vocabulary.size) else null
        val heldNow = held
        return HandwritingDecoder(
            data.dictionary, data.vocabulary, data.wordIndex, scorer, { readings }, user,
            CoarseWords.of({ data.wordIndex.find(it) }, coarse), { it in heldNow }, ink, alternatives, beam,
        )
    }

    fun run(script: Sequence<String>, out: Appendable) {
        for (line in script.map(String::trim).filter(String::isNotEmpty)) {
            if (line.startsWith('@')) {
                out.append(line).append('\n')
                set(line.substring(1))
                continue
            }
            out.append('#').append(line).append('\n')
            when (line[0]) {
                '?' -> alone(line.substring(1), out)
                '~' -> features(line.substring(1), out)
                else -> decode(line, out)
            }
        }
    }

    private fun set(directive: String) {
        val name = directive.substringBefore(' ')
        val arg = directive.substringAfter(' ', "")
        when (name) {
            "block" -> if (arg == "-") blocked.clear() else blocked += arg
            "forget" -> decoder.forgetSearch()
            else -> {
                (remakes[name] ?: error("no setting @$name"))(arg)
                decoder = make()
            }
        }
    }

    private fun id(text: String) = data.wordIndex.find(text)

    // the settings the decoder is made anew after
    private val remakes: Map<String, (String) -> Unit> = mapOf(
        "user" to { arg ->
            when (arg) {
                "-" -> users.clear()
                "off" -> userOn = false
                "on" -> userOn = true
                else -> {
                    val p = arg.split(' ')
                    users += UserEntry(p[0], syllables(p[1]), p[2].toFloat(), if (p[3] == "-") "" else p[3])
                    userOn = true
                }
            }
        },
        "reading" to { arg -> if (arg == "-") dictReadings.clear() else arg.split(' ').let { (t, s) -> dictReadings[id(t)] = syllables(s) } },
        "count" to { arg -> if (arg == "-") counts.clear() else arg.split(' ').let { (t, c) -> counts[id(t)] = c.toFloat() } },
        "coarse" to { arg -> coarse = list(arg) },
        "held" to { arg -> held = list(arg).toSet() },
        "ink" to { arg -> ink = arg.toDouble() },
        "alternatives" to { arg -> alternatives = arg.toInt() },
        "beam" to { arg -> beam = arg.toInt() },
        "new" to { _ -> },
    )

    private fun list(arg: String) = if (arg == "-") emptyList() else arg.split(',')

    private fun syllables(s: String) = s.split('\'').map(String::toInt).toIntArray()

    private fun syllablesText(s: IntArray) = s.joinToString("'")

    private fun alone(c: String, out: Appendable) {
        val e = decoder.alone(c)
        if (e == null) out.append("A\t$c\t-\t-\n") else out.append("A\t$c\t${syllablesText(e.syllables)}\t${if (decoder.sure(e)) 1 else 0}\n")
    }

    private fun position(token: String): InkReading = when {
        token == "_" -> InkReading.NONE
        token.startsWith('=') -> previous[token.substring(1).toInt()]
        else -> token.split(',').let { rs -> InkReading(rs.map { it.substringBeforeLast('/') }, DoubleArray(rs.size) { rs[it].substringAfterLast('/').toDouble() }) }
    }

    private fun decode(line: String, out: Appendable) {
        val positions = line.substringBefore('\t').split(' ').map(::position)
        val context = line.substringAfter('\t', "")
        val (prev2, prev) = if (',' in context) context.split(',').let { (a, b) -> a.toInt() to b.toInt() } else NO_WORD to NO_WORD
        val decoding = decoder.decode(positions, prev2, prev)
        out.append("K\t${decoder.keptTo}\n")
        for ((tag, sentences) in listOf('E' to decoding.endings, 'T' to decoding.top)) {
            sentences.forEachIndexed { i, s ->
                val words = s.words?.joinToString(" ") { word(it) } ?: "-"
                out.append("$tag\t$i\t${s.text}\t${"%08x".format(Locale.ROOT, java.lang.Float.floatToRawIntBits(s.score))}\t$words\n")
            }
        }
        previous = positions
    }

    private fun word(w: Entry) = "${w.text}:${syllablesText(w.syllables)}:${if (decoder.sure(w)) 1 else 0}"

    private fun features(line: String, out: Appendable) {
        val name = line.substringBefore(' ')
        val arg = line.substringAfter(' ', "")
        val a = arg.split(' ')
        when (name) {
            "ink" -> {
                val strokes = arg.split(';').map(::floats)
                for (size in listOf(InkFeatures.RASTER, 40)) {
                    failing(out) { InkFeatures.rasterize(strokes, size).let { r -> "R\t$size\t${r.count { it }}\t${hex(fnv(r))}" } }
                }
                failing(out) { "I\t${hex(fnv(InkFeatures.charImage(strokes)))}" }
                failing(out) { InkFeatures.charPath(strokes).let { "P\t${it.size}\t${hex(fnv(it))}" } }
            }
            "thin" -> out.append("H\t${bits(InkFeatures.thin(flags(a[2]), a[0].toInt(), a[1].toInt()))}\n")
            "planes" -> out.append("L\t${hex(fnv(InkFeatures.planes(flags(a[2]), a[0].toInt(), a[1].toInt())))}\n")
            "resample" -> {
                val v = InkFeatures.resample(floats(a.getOrElse(1) { "" }), a[0].toDouble())
                out.append("S\t${v.joinToString(" ") { "%08x".format(Locale.ROOT, java.lang.Float.floatToRawIntBits(it)) }}\n")
            }
            "atan2", "hypot" -> {
                val (x, y) = a[0].toDouble() to a[1].toDouble()
                val v = if (name == "atan2") Math.atan2(x, y) else Math.hypot(x, y)
                out.append("M\t${hex(java.lang.Double.doubleToRawLongBits(v))}\n")
            }
            else -> error("no ~$name")
        }
    }

    private inline fun failing(out: Appendable, line: () -> String) {
        val text = try {
            line()
        } catch (e: IllegalArgumentException) {
            "!\t${e.message}"
        }
        out.append(text).append('\n')
    }

    private fun floats(s: String) = if (s.isEmpty()) FloatArray(0) else s.split(',').map(String::toFloat).toFloatArray()

    private fun flags(s: String) = BooleanArray(s.length) { s[it] == '1' }

    private fun bits(v: BooleanArray) = v.joinToString("") { if (it) "1" else "0" }

    private fun hex(v: Long) = "%016x".format(Locale.ROOT, v)

    private fun fnv(v: FloatArray): Long {
        var h = FNV_START
        for (f in v) {
            val b = java.lang.Float.floatToRawIntBits(f)
            for (k in 0 until 4) h = (h xor ((b ushr (8 * k)) and 0xff).toLong()) * FNV_PRIME
        }
        return h
    }

    private fun fnv(v: BooleanArray): Long {
        var h = FNV_START
        for (b in v) h = (h xor (if (b) 1L else 0L)) * FNV_PRIME
        return h
    }

    /** The user's words as a list, ids from the vocabulary's size on, blocks read live. */
    private inner class ListUser(private val entries: List<UserEntry>, private val first: Int) : UserWords {
        private val own = DecodeDump.ListTrie(entries.withIndex().filter { 'm' !in it.value.flags }.map { it.value.syllables to first + it.index })
        override val mergedWords: StartWords? =
            entries.withIndex().filter { 'm' in it.value.flags }.map { it.value.syllables to first + it.index }.takeIf { it.isNotEmpty() }?.let { DecodeDump.ListTrie(it) }

        private fun entry(word: Int) = if (word < first) null else entries.getOrNull(word - first)

        private fun flagged(word: Int, flag: Char) = entry(word)?.let { flag in it.flags } == true

        private fun textOf(word: Int) = entry(word)?.text ?: if (word >= 0 && word < data.vocabulary.size) data.vocabulary.word(word) else ""

        override fun child(node: Int, syllable: Int) = own.child(node, syllable)
        override fun childCount(node: Int) = own.childCount(node)
        override fun wordCount(node: Int) = own.wordCount(node)
        override fun word(node: Int, index: Int) = own.word(node, index)
        override fun text(word: Int) = entry(word)?.text ?: ""
        override fun startOnly(word: Int) = flagged(word, 's')
        override fun isMerged(word: Int) = flagged(word, 'm')
        override fun forEachMergedOfText(text: String, visit: (Int) -> Unit) {
            entries.forEachIndexed { i, e -> if ('m' in e.flags && e.text == text) visit(first + i) }
        }
        override fun blockedAnyhow(word: Int) = flagged(word, 'b') || textOf(word) in blocked
        override fun reading(word: Int): IntArray? = entry(word).let { e -> if (e != null) e.syllables.takeIf { 'r' in e.flags } else dictReadings[word] }
        override fun count(word: Int) = entry(word)?.count ?: counts[word] ?: 0f
    }

    private companion object {
        const val FNV_START = -0x340d631b7bdddcdbL
        const val FNV_PRIME = 0x100000001b3L
    }
}
