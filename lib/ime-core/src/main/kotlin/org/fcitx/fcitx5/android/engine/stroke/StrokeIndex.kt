/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.stroke

import org.fcitx.fcitx5.android.engine.data.NgramModel.Companion.NO_WORD
import org.fcitx.fcitx5.android.engine.data.PinyinData
import org.fcitx.fcitx5.android.engine.data.Vocabulary
import org.fcitx.fcitx5.android.engine.lattice.TextWords
import java.util.PriorityQueue
import java.util.concurrent.CancellationException

/**
 * 笔画's characters by a pattern of [Strokes.KEYS] and [StrokeKeys.WILDCARD]s (one stroke each), a prefix of any
 * order the table has. [mainland] says whether a character's mainland order matches (null: unknown); one matched
 * by another order alone goes after the likelier ones, as most users write the mainland's.
 */
class StrokeIndex(
    private val strokes: Strokes,
    private val mainland: (codePoint: Int, pattern: CharSequence, whole: Boolean) -> Boolean? = { _, _, _ -> null },
) {
    private val table get() = strokes.table

    // synchronized, as the table's own order: made ahead on the warm-up thread
    private val ranks = lazy {
        val order = strokes.order
        IntArray(order.size).also { r -> order.forEachIndexed { i, e -> r[e] = i } }
    }
    private val rankOf: IntArray by ranks

    /** Whether [warm] has run, for the tests. */
    internal val warmed: Boolean get() = ranks.isInitialized()

    /** The characters [pattern] starts, each once: the mainland's likeliest first, those of another order alone held back by [ALT_PENALTY]. */
    fun chars(pattern: String): Sequence<String> {
        if (pattern.isEmpty() || pattern.any { it != StrokeKeys.WILDCARD && it !in Strokes.KEYS }) return emptySequence()
        return sequence {
            val source = ranked(pattern)?.iterator() ?: strokes.order.asSequence().filter { strokes.entryMatches(it, pattern, StrokeKeys.WILDCARD) }.iterator()
            val seen = HashSet<Char>()
            val held = ArrayDeque<Pair<String, Float>>()
            for (e in source) {
                val c = table.textChar(e, 0)
                if (!seen.add(c)) continue
                val text = c.toString()
                if (heldBack(text, pattern)) {
                    held.addLast(text to strokes.scoreOf(text) - ALT_PENALTY)
                } else {
                    if (held.isNotEmpty()) {
                        val score = strokes.scoreOf(text)
                        while (held.isNotEmpty() && held.first().second >= score) yield(held.removeFirst().first)
                    }
                    yield(text)
                }
            }
            for (h in held) yield(h.first)
        }
    }

    /** Makes now what the first key would. */
    fun warm() {
        rankOf
    }

    /** Whether [text], one of [chars] of [pattern], matched only by an order not the mainland's. */
    fun heldBack(text: String, pattern: String): Boolean = text.length == 1 && mainland(text[0].code, pattern, false) == false

    /** Up to [n] characters written in just [pattern]'s strokes (the mainland's order where known), likeliest first. */
    fun whole(pattern: String, n: Int): List<String> {
        if (pattern.isEmpty() || n <= 0) return emptyList()
        fun chars(entries: Sequence<Int>) = entries.map { table.textChar(it, 0) }.distinct()
            .filter { c -> mainland(c.code, pattern, true) ?: true }
            .map { it.toString() }
        val exact = expanded(pattern)?.flatMap { prefix ->
            val range = table.prefixRange(prefix)
            // a code sorts before every longer one it starts: the whole ones lead the range
            range.asSequence().takeWhile { table.codeLength(it) == prefix.length }.toList()
        }
        // too many wildcards to spell out: the table in its likeliest-first order, till [n] are found
        exact ?: return chars(strokes.order.asSequence().filter { strokes.entryMatches(it, pattern, StrokeKeys.WILDCARD, whole = true) }).take(n).toList()
        return chars(exact.asSequence()).sortedByDescending { strokes.scoreOf(it) }.take(n).toList()
    }

    // the entries [pattern] starts in rank order, where few enough to sort; null: walk the ranked table instead
    private fun ranked(pattern: String): IntArray? {
        val ranges = expanded(pattern)?.map { table.prefixRange(it) } ?: return null
        val total = ranges.sumOf { if (it.isEmpty()) 0L else (it.last - it.first + 1).toLong() }
        if (total > SORTED_MAX) return null
        val keys = LongArray(total.toInt())
        var k = 0
        val r = rankOf
        for (range in ranges) for (e in range) keys[k++] = (r[e].toLong() shl Int.SIZE_BITS) or e.toLong()
        keys.sort()
        return IntArray(keys.size) { keys[it].toInt() }
    }

    // [pattern] with each wildcard spelt out as every stroke; null past [EXPANDED_MAX] wildcards
    private fun expanded(pattern: String): List<String>? {
        val wild = pattern.count { it == StrokeKeys.WILDCARD }
        if (wild > EXPANDED_MAX) return null
        var out = listOf("")
        for (p in pattern) out = if (p == StrokeKeys.WILDCARD) out.flatMap { s -> Strokes.KEYS.map { s + it } } else out.map { it + p }
        return out
    }

    companion object {
        /** In the sentence model's log10 units: a character matched by another order alone ranks as one ten times rarer. */
        const val ALT_PENALTY = 1f

        // past this many entries the ranked table is walked instead, stopping once a page is found
        private const val SORTED_MAX = 4096L

        private const val EXPANDED_MAX = 3
    }
}

/**
 * Words of 2 to 12 characters by a pattern a character each (笔画's 分词), from a vocabulary of [count] ids;
 * [score] the likeliest first. Made at the first use: each word of up to [BUCKETED] in the bucket of its characters'
 * first strokes (in several where a character's orders start differently), each bucket likeliest first; and each by
 * its length and first character, for a first part few characters start. Longer ones are one list, likeliest first.
 */
class StrokeWords(
    private val strokes: Strokes,
    private val count: Int,
    private val text: (Int) -> String,
    score: Score,
    private val length: Length = Length { text(it).length },
    private val charAt: CharAt = CharAt { id, at -> text(id)[at] },
) {
    // not function types: a word walk calls these for each word and character it looks at, and those box
    fun interface Score { operator fun invoke(id: Int): Float }

    fun interface Length { operator fun invoke(id: Int): Int }

    fun interface CharAt { operator fun invoke(id: Int, at: Int): Char }

    // [scores] by id, worked out once as the buckets are made: [score] may be dear (a word's split looked for)
    private class Buckets(val start: IntArray, val ids: IntArray, val byFirst: IntArray, val scores: FloatArray, val long: IntArray)

    // let go once the buckets are made: it may hold a sentence model's scorer
    private var score: Score? = score

    private val bucketsMade = lazy { made() }
    private val buckets: Buckets by bucketsMade

    /** Whether [build] has run, for the tests. */
    internal val built: Boolean get() = bucketsMade.isInitialized()

    /** Whether [build] is making the buckets now, for a lookup not to wait behind it. */
    @Volatile
    internal var making = false
        private set

    // makings that threw: past MAX_FAILURES none is started again, characters alone till 笔画 comes up anew. It and
    // [making] change under this object's lock, so a lookup never starts a making beside one under way
    private var failures = 0

    @Volatile
    private var dropped = false

    /** Makes the buckets now (ahead of the first 分词); how many places they hold, 0 once [drop]ped. */
    fun build(): Int {
        synchronized(this) {
            if (dropped) {
                making = false
                return 0
            }
            making = !built
        }
        try {
            return buckets.ids.size
        } catch (_: CancellationException) {
            return 0
        } finally {
            synchronized(this) {
                if (!built && !dropped) failures++
                making = false
            }
        }
    }

    /** Stops a making under way and starts none: 笔画 was left, and seconds of a phone's CPU would make what is let go. */
    fun drop() {
        dropped = true
    }

    /**
     * Whether the buckets are made; if not, and [build] is not at them, they are made on a thread of their own: a
     * lookup on the input thread never waits seconds for them, whether the warm-up is behind, failed or never ran.
     */
    fun ready(): Boolean {
        if (built) return true
        synchronized(this) {
            if (mayStart()) {
                making = true
                try {
                    Thread(::buildAside, "笔画 words").apply {
                        isDaemon = true
                        priority = Thread.NORM_PRIORITY - 1
                    }.start()
                } catch (_: OutOfMemoryError) {
                    // no thread to be had: else [making] would stay set and no later lookup try again
                    making = false
                    failures++
                }
            }
        }
        return false
    }

    // only under the lock: [failures] is not volatile
    private fun mayStart() = !making && !built && !dropped && failures < MAX_FAILURES

    private fun buildAside() {
        try {
            build()
        } catch (_: Throwable) {
            // uncaught on a bare thread, an OOM too, it would end the input method; the next lookup starts it again
        }
    }

    private fun firstStrokes(): ByteArray {
        val t = strokes.table
        val first = ByteArray(Char.MAX_VALUE.code + 1)
        for (e in 0 until t.size) {
            val k = Strokes.KEYS.indexOf(t.codeKey(e, 0))
            if (k >= 0) first[t.textChar(e, 0).code] = (first[t.textChar(e, 0).code].toInt() or (1 shl k)).toByte()
        }
        return first
    }

    // into [out], [id]'s buckets: how many, none for a word out of length or of a character without strokes, [LONG]
    // for one past the buckets' length all of whose characters have strokes
    private fun bucketsOf(id: Int, first: ByteArray, out: IntArray): Int {
        val n = length(id)
        if (n in BUCKETED + 1..MAX_LENGTH) return if ((0 until n).all { first[charAt(id, it).code].toInt() != 0 }) LONG else 0
        if (n !in MIN_LENGTH..BUCKETED) return 0
        out[0] = BASE[n]
        var made = 1
        var unit = 1
        for (i in 0 until n) {
            val mask = first[charAt(id, i).code].toInt()
            if (mask == 0) return 0
            val was = made
            for (k in Strokes.KEYS.indices) {
                if (mask and (1 shl k) != 0) for (j in 0 until was) out[made++] = out[j] + k * unit
            }
            System.arraycopy(out, was, out, 0, made - was)
            made -= was
            unit *= Strokes.KEYS.length
        }
        return made
    }

    // into [counts] (shifted by one), each bucket's words; the words bucketed and those past the buckets' length
    private fun counted(first: ByteArray, out: IntArray, counts: IntArray): Pair<Int, Int> {
        var words = 0
        var longs = 0
        for (id in 0 until count) {
            val made = bucketsOf(id, first, out)
            if (made > 0) words++ else if (made == LONG) longs++
            for (j in 0 until made) counts[out[j] + 1]++
        }
        return words to longs
    }

    // words are counted then placed, no list or text made for one: a vocabulary of a million words is built on a phone
    private fun made(): Buckets {
        val first = firstStrokes()
        val counts = IntArray(BUCKETS + 1)
        val out = IntArray(MOST_BUCKETS * 2)
        val (words, longs) = counted(first, out, counts)
        for (b in 1..BUCKETS) counts[b] += counts[b - 1]
        val keys = LongArray(counts[BUCKETS])
        val next = counts.copyOf()
        val ranked = LongArray(words)
        val long = LongArray(longs)
        val scoreOf = checkNotNull(score)
        val scores = FloatArray(count)
        var w = 0
        var l = 0
        for (id in 0 until count) {
            if (id and DROP_CHECKED == 0 && dropped) throw CancellationException("笔画 was left")
            val made = bucketsOf(id, first, out)
            if (made == 0) continue
            scores[id] = scoreOf(id)
            // scores are log probabilities, at most 0: negated, their bits order as the values
            val key = (java.lang.Float.floatToIntBits(maxOf(0f, -scores[id])).toLong() shl Int.SIZE_BITS) or id.toLong()
            if (made == LONG) {
                long[l++] = key
            } else {
                for (j in 0 until made) keys[next[out[j]]++] = key
                ranked[w++] = key
            }
        }
        if (dropped) throw CancellationException("笔画 was left")
        for (b in 0 until BUCKETS) java.util.Arrays.sort(keys, counts[b], counts[b + 1])
        ranked.sort()
        long.sort()
        // by length, then first character, each run likeliest first: counted, then placed in [ranked]'s order
        val runs = IntArray((BUCKETED - MIN_LENGTH + 1) * CHARS + 1)
        fun run(id: Int) = (length(id) - MIN_LENGTH) * CHARS + charAt(id, 0).code
        for (key in ranked) runs[run(key.toInt()) + 1]++
        for (r in 1 until runs.size) runs[r] += runs[r - 1]
        val byFirst = IntArray(words)
        for (key in ranked) byFirst[runs[run(key.toInt())]++] = key.toInt()
        // a making that throws before this is tried again, and needs it
        return Buckets(counts, IntArray(keys.size) { keys[it].toInt() }, byFirst, scores, IntArray(long.size) { long[it].toInt() }).also { this.score = null }
    }

    /**
     * The words whose i-th character starts with the i-th of [parts] (empty: any), likeliest first, each once;
     * looks at no more than [MAX_LOOKED] words ([MAX_LOOKED_ANY] where a part is empty or starts with `*`), nor [most].
     */
    fun find(parts: List<String>, most: Int = MAX_LOOKED): Sequence<String> {
        val n = parts.size
        if (n !in MIN_LENGTH..MAX_LENGTH) return emptySequence()
        val b = buckets
        // few enough to walk whole, likeliest first
        if (n > BUCKETED) return b.long.asSequence().take(most).filter { matches(it, parts) }.map(text)
        val few = fewFirst(parts[0])
        val ranges = if (few != null) few.map { c -> firstRange(b.byFirst, n, c) } else bucketRanges(b, parts) ?: return emptySequence()
        val ids = if (few != null) b.byFirst else b.ids
        val looks = minOf(most, if (few == null && parts.any { it.isEmpty() || it[0] == StrokeKeys.WILDCARD }) MAX_LOOKED_ANY else MAX_LOOKED)
        return sequence {
            // a cursor is its place, its last and its word's score's bits: compared unboxed, the score worked out once a place
            val queue = PriorityQueue(Comparator<IntArray> { a, b -> Float.fromBits(b[2]).compareTo(Float.fromBits(a[2])) })
            val score = b.scores
            for (r in ranges) if (r.first <= r.last) queue += intArrayOf(r.first, r.last, score[ids[r.first]].toRawBits())
            val seen = HashSet<Int>()
            var looked = 0
            while (queue.isNotEmpty() && looked < looks) {
                val cursor = queue.poll()
                val word = ids[cursor[0]]
                if (++cursor[0] <= cursor[1]) {
                    cursor[2] = score[ids[cursor[0]]].toRawBits()
                    queue += cursor
                }
                looked++
                if (matches(word, parts) && seen.add(word)) yield(text(word))
            }
        }
    }

    // the characters [part] starts where few: each a run of its words, walked alone
    private fun fewFirst(part: String): CharArray? {
        if (part.isEmpty() || StrokeKeys.WILDCARD in part) return null
        val t = strokes.table
        val range = t.prefixRange(part)
        if (range.isEmpty() || range.last - range.first >= FEW_ENTRIES) return null
        return range.mapTo(LinkedHashSet()) { t.textChar(it, 0) }.toCharArray()
    }

    // the words of [n] characters, the first [c]: [byFirst] sorts by length, then first character
    private fun firstRange(byFirst: IntArray, n: Int, c: Char): IntRange {
        fun before(id: Int) = length(id) < n || length(id) == n && charAt(id, 0) < c
        fun atOrBefore(id: Int) = length(id) < n || length(id) == n && charAt(id, 0) <= c
        return lowest(byFirst) { !before(it) } until lowest(byFirst) { !atOrBefore(it) }
    }

    private inline fun lowest(ids: IntArray, past: (Int) -> Boolean): Int {
        var lo = 0
        var hi = ids.size
        while (lo < hi) {
            val mid = (lo + hi) ushr 1
            if (past(ids[mid])) hi = mid else lo = mid + 1
        }
        return lo
    }

    private fun bucketRanges(b: Buckets, parts: List<String>): List<IntRange>? {
        var bucketIds = listOf(BASE[parts.size])
        var unit = 1
        for (p in parts) {
            val f = p.firstOrNull()
            val strokes = if (f == null || f == StrokeKeys.WILDCARD) Strokes.KEYS.indices.toList() else listOf(Strokes.KEYS.indexOf(f).takeIf { it >= 0 } ?: return null)
            bucketIds = bucketIds.flatMap { id -> strokes.map { id + it * unit } }
            unit *= Strokes.KEYS.length
        }
        return bucketIds.map { b.start[it] until b.start[it + 1] }
    }

    private fun matches(id: Int, parts: List<String>): Boolean =
        length(id) == parts.size && parts.indices.all { i -> parts[i].isEmpty() || strokes.matches(charAt(id, i), parts[i], StrokeKeys.WILDCARD) }

    /** Whether [word]'s characters start with [parts] in turn, as [find] has it: for the user's own words. */
    fun matches(word: String, parts: List<String>): Boolean =
        word.length == parts.size && word.indices.all { i -> parts[i].isEmpty() || strokes.matches(word[i], parts[i], StrokeKeys.WILDCARD) }

    companion object {
        const val MIN_LENGTH = 2

        /** Words of up to 12 characters: past [BUCKETED] in one list, walked whole (6 588 words). */
        const val MAX_LENGTH = 12

        /** The longest words in the buckets by first strokes: past it, 5^n buckets would be mostly empty. */
        const val BUCKETED = 4

        private const val LONG = -1

        private const val MAX_FAILURES = 2

        // how often a making looks whether it was dropped: a mask, every 4 096 words (a few ms)
        internal const val DROP_CHECKED = 0xFFF

        // where each length's buckets start: 25 of two characters, 125 of three, 625 of four
        private val BASE = intArrayOf(0, 0, 0, 25, 150)
        private const val BUCKETS = 775

        private const val CHARS = Char.MAX_VALUE.code + 1

        // a word's buckets at most: each of four characters starting all five ways
        private const val MOST_BUCKETS = 625

        // a first part matching fewer table entries than this (a whole character, mostly) walks its characters' words
        private const val FEW_ENTRIES = 512

        /** Past this many words looked at, no more are found: a rare pattern in a big bucket. */
        const val MAX_LOOKED = 40_000

        /** As [MAX_LOOKED] where a part is empty or starts with `*`: five buckets for it, so a pattern matching few walks them all (tens of ms). */
        const val MAX_LOOKED_ANY = 5_000

        /** [data]'s words by [strokes] as 笔画 ranks them: by [splitScore]. */
        fun of(strokes: Strokes, data: PinyinData): StrokeWords {
            val vocabulary = data.vocabulary
            return StrokeWords(strokes, vocabulary.size, vocabulary::word, splitScore(data), vocabulary::length, vocabulary::char)
        }

        /**
         * A word the model mostly splits (是不是) scores low whole, so it scores as split if likelier; whole too, as a
         * word past the model's scores `<unk>` whole and may split worse. Not kept apart from the buckets: worked out anew
         * (half a second off the input thread) each time 笔画 comes back, its 1.6 MB let go with them.
         */
        internal fun splitScore(data: PinyinData): Score {
            val model = data.model
            val split = TextWords(model, data.wordIndex)
            // its own: the buckets are made on the warm-up's thread or aside
            val scratch = TextWords.Scratch()
            val word = VocabularyWord(data.vocabulary)
            return Score { id ->
                word.id = id
                maxOf(model.score(id), split.logProb(word, NO_WORD, NO_WORD, scratch))
            }
        }
    }
}

// a vocabulary word read in place: 笔画's scores read each of 390 000 once, no string made for one
private class VocabularyWord(private val vocabulary: Vocabulary) : CharSequence {
    var id = 0
    override val length: Int get() = vocabulary.length(id)

    override fun get(index: Int): Char = vocabulary.char(id, index)

    override fun subSequence(startIndex: Int, endIndex: Int): CharSequence = vocabulary.word(id).subSequence(startIndex, endIndex)
}
