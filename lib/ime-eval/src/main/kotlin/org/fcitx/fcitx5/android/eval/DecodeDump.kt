/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.eval

import org.fcitx.fcitx5.android.engine.data.NgramModel
import org.fcitx.fcitx5.android.engine.data.NgramModel.Companion.NO_WORD
import org.fcitx.fcitx5.android.engine.data.PinyinData
import org.fcitx.fcitx5.android.engine.lattice.Candidate
import org.fcitx.fcitx5.android.engine.lattice.CoarseWords
import org.fcitx.fcitx5.android.engine.lattice.Decoding
import org.fcitx.fcitx5.android.engine.lattice.PinyinDecoder
import org.fcitx.fcitx5.android.engine.lattice.StartWords
import org.fcitx.fcitx5.android.engine.lattice.UserWords
import org.fcitx.fcitx5.android.engine.lattice.WordScorer
import org.fcitx.fcitx5.android.engine.pinyin.Fuzzy
import org.fcitx.fcitx5.android.engine.pinyin.LatinWords
import org.fcitx.fcitx5.android.engine.pinyin.PinyinSegmenter
import org.fcitx.fcitx5.android.engine.pinyin.Segmenter
import org.fcitx.fcitx5.android.engine.pinyin.ShuangpinScheme
import org.fcitx.fcitx5.android.engine.pinyin.ShuangpinSegmenter
import org.fcitx.fcitx5.android.engine.pinyin.Syllables
import org.fcitx.fcitx5.android.engine.pinyin.Touch

/**
 * Candidates for each input of a script, in the lines lib/engine-rs's `youmo-engine dump` writes:
 * the Rust engine is held to this byte for byte (specs/rust-engine.md). Scores as their float bits.
 *
 * A line is an input: `input`, then optionally a tab and the words before (`prev2,prev` as ids), a tab and a
 * touch per key ([Touch.text], `-` for none, space-separated), a tab and further asks of the same decode (`w<n>`
 * more words, `m<n>` more sentences, `a<from>,<to>` words between, `s<to>` start words). A line starting with
 * `@` sets how what follows is decoded, and is echoed: `@typos`, `@neighbours`, `@latin`, `@incremental`,
 * `@whole`, `@tones`, `@abbreviations` with `on` or `off`; `@fuzzy` and `@coarse` with a comma-separated list or
 * `-`; `@shuangpin` with a scheme's name or `-` for full pinyin;
 * `@user <text> <syllables joined by '> <count> <flags>` (flags `c` chosen, `b` blocked, `s` start only, `m`
 * merged, `-` none), `@count <id> <count>`, `@chosen <id>`, `@block <id>` and `@user -` to clear them all.
 */
internal object DecodeDump {
    fun run(data: PinyinData, script: Sequence<String>, typos: Boolean, out: Appendable) {
        var config = Config(typos = typos)
        val inputs = ArrayList<String>()
        for (line in script.map(String::trim).filter(String::isNotEmpty)) {
            if (line.startsWith('@')) {
                decode(data, config, inputs, out)
                inputs.clear()
                config = config.set(line.substring(1))
                out.append(line).append('\n')
            } else {
                inputs += line
            }
        }
        decode(data, config, inputs, out)
    }

    fun write(out: Appendable, input: String, decoding: Decoding) {
        out.append('#').append(input).append('\n')
        decoding.sentences.forEachIndexed { i, c ->
            out.append("S\t$i\t${c.text}\t${bits(c)}\t${c.words.joinToString(",")}\t${c.ends.joinToString(",")}\n")
        }
        writeWords(out, 'W', decoding.words)
    }

    private fun writeWords(out: Appendable, tag: Char, words: List<Candidate>) {
        words.forEachIndexed { i, c -> out.append("$tag\t$i\t${c.text}\t${c.end}\t${bits(c)}\t${c.words.joinToString(",")}\n") }
    }

    private fun bits(c: Candidate) = "%08x".format(java.lang.Float.floatToRawIntBits(c.score))

    private class Entry(val text: String, val syllables: IntArray, val count: Float, val flags: String)

    private data class Config(
        val typos: Boolean,
        val neighbours: Boolean = false,
        val latin: Boolean = false,
        val incremental: Boolean = false,
        val whole: Boolean = false,
        val tones: Boolean = false,
        val abbreviations: Boolean = true,
        val shuangpin: String? = null,
        val fuzzy: Set<Fuzzy> = emptySet(),
        val coarse: List<String> = emptyList(),
        val users: List<Entry> = emptyList(),
        val counts: Map<Int, Float> = emptyMap(),
        val chosen: Set<Int> = emptySet(),
        val blocked: Set<Int> = emptySet(),
    ) {
        fun set(directive: String): Config {
            val parts = directive.split(' ')
            val args = parts.drop(1)
            val on = args.firstOrNull() == "on"
            fun list() = args.firstOrNull().let { if (it == null || it == "-") emptyList() else it.split(',') }
            return when (parts[0]) {
                "typos" -> copy(typos = on)
                "neighbours" -> copy(neighbours = on)
                "latin" -> copy(latin = on)
                "incremental" -> copy(incremental = on)
                "whole" -> copy(whole = on)
                "tones" -> copy(tones = on)
                "abbreviations" -> copy(abbreviations = on)
                "shuangpin" -> copy(shuangpin = args.firstOrNull()?.takeIf { it != "-" })
                "fuzzy" -> copy(fuzzy = list().map(Fuzzy::valueOf).toSet())
                "coarse" -> copy(coarse = list())
                "user" -> if (args.firstOrNull() == "-") {
                    copy(users = emptyList(), counts = emptyMap(), chosen = emptySet(), blocked = emptySet())
                } else {
                    copy(users = users + Entry(args[0], args[1].split('\'').map(Syllables::id).toIntArray(), args[2].toFloat(), args[3]))
                }
                "count" -> copy(counts = counts + (args[0].toInt() to args[1].toFloat()))
                "chosen" -> copy(chosen = chosen + args[0].toInt())
                "block" -> copy(blocked = blocked + args[0].toInt())
                else -> error("no setting @${parts[0]}")
            }
        }
    }

    /** [base] made lower by [by]: a stand-in for the whole-input and uncounted scorers, which score without user counts. */
    private class Shifted(private val base: WordScorer, private val by: Float) : WordScorer {
        override fun score(prev2: Int, prev: Int, word: Int) = minOf(0f, base.score(prev2, prev, word) + by)
        override fun context(prev2: Int, prev: Int) = base.context(prev2, prev)
        override fun scoreAfter(context: Long, word: Int) = minOf(0f, base.scoreAfter(context, word) + by)
        override fun trigrams(context: Long) = base.trigrams(context)
        override fun scoreAfter(context: Long, trigrams: NgramModel.Trigrams, word: Int) = minOf(0f, base.scoreAfter(context, trigrams, word) + by)
    }

    private fun scheme(name: String) = when (name) {
        "ZIRANMA" -> ShuangpinScheme.ZIRANMA
        "MICROSOFT" -> ShuangpinScheme.MICROSOFT
        "XIAOHE" -> ShuangpinScheme.XIAOHE
        "SHOUDAO" -> ShuangpinScheme.SHOUDAO
        "LUAN17" -> ShuangpinScheme.LUAN17
        else -> error("no 双拼 scheme $name")
    }

    // a made-up rule both engines' dumps share, as the zhuyin keyboards' readings would answer
    private fun toneAllows(codePoint: Int, syllable: Int, tone: Int) = (codePoint.toLong() + syllable + tone) % 3 != 0L

    private fun decode(data: PinyinData, config: Config, inputs: List<String>, out: Appendable) {
        if (inputs.isEmpty()) return
        val latin = if (config.latin) LatinWords.of(data.dictionary) else null
        val segmenter: Segmenter = when (val name = config.shuangpin) {
            null -> PinyinSegmenter(fuzzy = config.fuzzy, typos = config.typos, neighbours = config.neighbours, latin = latin)
            else -> ShuangpinSegmenter(
                scheme(name),
                fuzzy = config.fuzzy,
                typos = config.typos,
                abbreviations = config.abbreviations,
                neighbours = config.neighbours,
                latin = latin,
            )
        }
        val scorer = WordScorer.of(data.model)
        val vocabulary = data.vocabulary
        val user = ListUserWords(config, vocabulary.size)
        val hasUser = config.users.isNotEmpty() || config.counts.isNotEmpty() || config.chosen.isNotEmpty()
        val decoder = PinyinDecoder(
            data.dictionary,
            vocabulary,
            scorer,
            user = if (hasUser || config.blocked.isNotEmpty()) user else null,
            coarse = if (config.coarse.isEmpty()) CoarseWords.NONE else CoarseWords.of({ w -> (0 until vocabulary.size).firstOrNull { vocabulary.word(it) == w } ?: -1 }, config.coarse),
            whole = if (config.whole) Shifted(scorer, -0.25f) else null,
            uncounted = if (config.whole) Shifted(scorer, -0.5f) else null,
            toneAllows = if (config.tones) ::toneAllows else null,
        )
        for (line in inputs) {
            val fields = line.split('\t')
            val context = fields.getOrNull(1)?.takeIf { it.isNotEmpty() }?.split(',')
            val prev2 = context?.get(0)?.toInt() ?: NO_WORD
            val prev = context?.get(1)?.toInt() ?: NO_WORD
            val typed = if (!config.tones) fields[0] else fields[0].map { if (it in '1'..'5') (0xF8B0 + (it - '1')).toChar() else it }.joinToString("")
            val touches = fields.getOrNull(2)?.takeIf { it.isNotEmpty() }?.split(' ')?.map { if (it == "-") null else requireNotNull(Touch.parse(it)) }?.toTypedArray()
            if (!config.incremental) decoder.reset()
            val graph = segmenter.segment(typed, null, touches)
            write(out, line, decoder.decode(graph, prev2, prev))
            if (config.incremental) decoder.work.let { out.append("K\t${it.arcs}\t${it.steps}\t${it.scored}\t${it.firstScored}\n") }
            for (ask in fields.getOrNull(3)?.split(' ').orEmpty().filter(String::isNotEmpty)) {
                val arg = ask.substring(1)
                when (ask[0]) {
                    'w' -> writeWords(out, 'X', decoder.words(graph, prev2, prev, arg.toInt()))
                    'm' -> writeWords(out, 'M', decoder.moreSentences(graph, arg.toInt()))
                    'a' -> arg.split(',').let { (f, t) -> writeWords(out, 'A', decoder.arcsBetween(graph, f.toInt(), t.toInt())) }
                    's' -> writeWords(out, 'T', decoder.startWords(graph, arg.toInt(), { it % 2 == 0 }))
                    else -> error("no ask $ask")
                }
            }
        }
    }

    /** A trie laid out breadth first, children in syllable order and together, as the app's tries are. */
    private class ListTrie(entries: List<Pair<IntArray, Int>>) : StartWords {
        val syllables = ArrayList<Int>()
        val firstChildren = ArrayList<Int>()
        val childCounts = ArrayList<Int>()
        val words = ArrayList<ArrayList<Int>>()

        init {
            fun node(syllable: Int) {
                syllables += syllable
                firstChildren += 0
                childCounts += 0
                words += ArrayList<Int>()
            }
            node(-1)
            var level = listOf(IntArray(0))
            var first = 0
            while (level.isNotEmpty()) {
                val next = ArrayList<IntArray>()
                level.forEachIndexed { k, path ->
                    val n = first + k
                    for ((s, w) in entries) if (s.contentEquals(path)) words[n] += w
                    val children = entries.map { it.first }
                        .filter { it.size > path.size && it.copyOf(path.size).contentEquals(path) }
                        .map { it[path.size] }.distinct().sorted()
                    firstChildren[n] = first + level.size + next.size
                    childCounts[n] = children.size
                    for (c in children) next += path + c
                }
                first += level.size
                for (p in next) node(p.last())
                level = next
            }
        }

        override fun child(node: Int, syllable: Int): Int =
            (firstChildren[node] until firstChildren[node] + childCounts[node]).firstOrNull { syllables[it] == syllable } ?: -1

        override fun firstChild(node: Int) = firstChildren[node]
        override fun childCount(node: Int) = childCounts[node]
        override fun syllable(node: Int) = syllables[node]
        override fun wordCount(node: Int) = words[node].size
        override fun word(node: Int, index: Int) = words[node][index]
    }

    /** The user's words as a list (`@user`), ids from the vocabulary's size on: the dumps' stand-in for the learned store, the same in both engines'. */
    private class ListUserWords(private val config: Config, private val first: Int) : UserWords {
        private fun with(flag: Char?): List<Pair<IntArray, Int>> = config.users.withIndex()
            .filter { (_, e) -> if (flag != null) flag in e.flags else 's' !in e.flags && 'm' !in e.flags }
            .map { (i, e) -> e.syllables to first + i }

        private val own = ListTrie(with(null))
        override val startWords: StartWords? = with('s').takeIf { it.isNotEmpty() }?.let(::ListTrie)
        override val mergedWords: StartWords? = with('m').takeIf { it.isNotEmpty() }?.let(::ListTrie)

        private fun entry(word: Int) = if (word < first) null else config.users.getOrNull(word - first)

        private fun flagged(word: Int, flag: Char) = entry(word)?.let { flag in it.flags } == true

        override fun child(node: Int, syllable: Int) = own.child(node, syllable)
        override fun childCount(node: Int) = own.childCount(node)
        override fun wordCount(node: Int) = own.wordCount(node)
        override fun word(node: Int, index: Int) = own.word(node, index)
        override fun text(word: Int) = entry(word)?.text ?: ""
        override fun blocked(word: Int, node: Int) = word in config.blocked || flagged(word, 'b')
        override fun startOnly(word: Int) = flagged(word, 's')
        override fun isMerged(word: Int) = flagged(word, 'm')
        override fun anyMergedChosen() = config.users.any { 'm' in it.flags && 'c' in it.flags }
        override fun chosen(word: Int) = word in config.chosen || flagged(word, 'c')
        override fun count(word: Int) = entry(word)?.count ?: config.counts[word] ?: 0f
    }
}
