/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.eval

import org.fcitx.fcitx5.android.engine.data.PinyinData
import org.fcitx.fcitx5.android.engine.stroke.StrokeKeys
import org.fcitx.fcitx5.android.engine.stroke.Strokes
import kotlin.random.Random

/**
 * Scripts for [StrokeSessionDump], made by typing into it: each step is chosen from what the last one showed (its
 * candidates, a 联想 list, a word offer), so picks, pages and learning acts land on real candidates, and the text
 * typed so far is the field's, the context the app would send. [scripts] makes the parity's files by name.
 */
internal class StrokeSessionScript(private val dump: StrokeSessionDump, data: PinyinData, private val strokes: Strokes, seed: Int) {
    private val random = Random(seed)
    private val lines = ArrayList<String>()
    private val chars: List<String>
    private val words: List<String>
    private val long: List<String>

    // what the last action showed
    private var commit = ""
    private var preedit = ""
    private var predicting = false
    private var shown = emptyList<String>()
    private var offer: Pair<Int, List<Pair<String, String>>>? = null
    private var remembered: Pair<String, String>? = null
    private var before = ""
    private var pattern = ""

    init {
        val model = data.model
        val vocabulary = data.vocabulary
        fun ranked(ok: (String) -> Boolean, n: Int) =
            (0 until model.vocabularySize).filter { ok(vocabulary.word(it)) }.sortedByDescending { model.score(it) }.take(n).map(vocabulary::word)
        fun hasStrokes(c: Char) = strokes.ordersOf(c).isNotEmpty()
        chars = ranked({ it.length == 1 && hasStrokes(it[0]) }, CHARS)
        words = ranked({ it.length in 2..4 && it.all(::hasStrokes) }, WORDS)
        long = ranked({ it.length in 5..12 && it.all(::hasStrokes) }, WORDS)
    }

    fun script(): List<String> = lines

    private fun line(raw: String) {
        lines += raw
        val out = StringBuilder()
        dump.line(raw, out)
        if (raw.startsWith('@') || raw.startsWith('?')) return
        read(out.lines())
    }

    private fun read(out: List<String>) {
        offer = null
        remembered = null
        shown = emptyList()
        for (l in out) {
            val f = l.split('\t')
            when (f[0]) {
                "=" -> {
                    commit = SessionDump.unesc(f[1])
                    preedit = SessionDump.unesc(f[2])
                    predicting = f[7] == "1"
                    val deleted = f[13].toInt()
                    before = before.dropLast(deleted) + commit
                    if (f[6] == "0" && pattern.isEmpty() && preedit.isEmpty()) unhandled()
                }
                "c" -> shown = f.drop(1).map(SessionDump::unesc)
                "wo" -> offer = f[1].toInt() to f.drop(2).chunked(2).map { SessionDump.unesc(it[0]) to SessionDump.unesc(it[1]) }
                "rm" -> remembered = SessionDump.unesc(f[1]) to SessionDump.unesc(f[2])
            }
        }
    }

    private var lastKey: String? = null

    // a key or Backspace the session left to the app: the field's
    private fun unhandled() {
        val k = lastKey ?: return
        before = if (k == "\b") before.dropLast(1) else before + k
    }

    private fun key(c: Char) {
        lastKey = c.toString()
        line("key\t" + SessionDump.esc(c.toString()))
        lastKey = null
    }

    private fun act(raw: String) {
        lastKey = if (raw == "bs") "\b" else null
        line(raw)
        lastKey = null
    }

    private fun pick() = random.nextInt(maxOf(1, shown.size + 1))

    // a character's strokes as typed: its order, all or the first few, now and then a stroke as `*`
    private fun charPattern(): String {
        val c = chars[if (random.nextBoolean()) random.nextInt(minOf(FREQUENT, chars.size)) else random.nextInt(chars.size)]
        val o = strokes.ordersOf(c[0]).random(random)
        val p = if (random.nextInt(3) == 0) o.take(1 + random.nextInt(o.length)) else o
        return wild(p)
    }

    private fun wild(p: String) = if (p.length < 2 || random.nextInt(5) != 0) p else p.toCharArray().also { it[1 + random.nextInt(p.length - 1)] = StrokeKeys.WILDCARD }.concatToString()

    // 分词: a word's characters' first strokes
    private fun wordPattern(): String {
        val w = words.random(random)
        val k = 1 + random.nextInt(3)
        return w.map { strokes.ordersOf(it).first().take(k) }.joinToString(StrokeKeys.SEPARATOR.toString()).let(::wild)
    }

    private fun type(p: String, screen: Boolean) {
        pattern = p
        for (c in p) key(if (screen) screenKey(c) else c)
    }

    private fun screenKey(c: Char) = when (c) {
        StrokeKeys.WILDCARD -> StrokeKeys.ANY
        StrokeKeys.SEPARATOR -> StrokeKeys.SPLIT
        else -> StrokeKeys.CHARS[Strokes.KEYS.indexOf(c)]
    }

    private fun ask() {
        val i = pick()
        when (random.nextInt(12)) {
            0 -> line("?cand\t0\t${1 + random.nextInt(12)}")
            1 -> line("?why\t$i")
            2 -> line("?offers\t$i")
            3 -> line("?reading\t$i")
            4 -> line("?lookedup\t$i")
            5 -> line("?scope\t$i")
            6 -> shown.getOrNull(i)?.let { line("?habit\t${SessionDump.esc(pattern)}\t${SessionDump.esc(it)}") }
            7 -> line("?last")
            8 -> line("?reread")
            9 -> line("?props")
            10 -> line("?reads\t" + SessionDump.esc(listOf("h", "*", "'", " ", "1", "a").random(random)))
            else -> line("?ends\t" + SessionDump.esc(listOf("h", "*", "'", " ", "，", "a").random(random)))
        }
    }

    // a pin, forget or block on what is shown, sometimes taken back
    private fun learn() {
        val i = pick()
        val text = shown.getOrNull(i)
        when (random.nextInt(5)) {
            0 -> act("pin\t$i")
            1 -> act("unpin\t$i")
            2 -> act("forget\t$i")
            else -> act("block\t$i")
        }
        if (text != null && random.nextInt(3) == 0) line("?habit\t${SessionDump.esc(pattern)}\t${SessionDump.esc(text)}")
        if (text != null && random.nextInt(4) == 0) line("?unblock\t${SessionDump.esc(pattern)}\t${SessionDump.esc(text)}")
    }

    // while typing: pages, questions, learning, a stroke taken back
    private fun composing() {
        if (random.nextBoolean()) ask()
        repeat(random.nextInt(4)) {
            when (random.nextInt(10)) {
                0, 1 -> act("next")
                2 -> act("prev")
                3, 4 -> ask()
                5, 6 -> learn()
                7 -> act("bs")
                8 -> act(if (random.nextBoolean()) "step\t${random.nextInt(3) - 1}" else "cursor\t${random.nextInt(4)}")
                else -> act("drop")
            }
        }
    }

    // how the typing ends
    private fun end() {
        when (random.nextInt(16)) {
            in 0..4 -> act("select\t${if (random.nextInt(8) == 0) shown.size else random.nextInt(maxOf(1, minOf(shown.size, 3)))}")
            5, 6 -> act("pick\t${pick()}")
            7 -> key(' ')
            8 -> key("123456".random(random))
            9 -> act("raw")
            10 -> key(listOf('，', '。', 'a', '?').random(random))
            11 -> key(StrokeKeys.CLEAR)
            12 -> act("reset")
            else -> repeat(pattern.length + 1) { act("bs") }
        }
        pattern = ""
    }

    // after a commit: the 联想 list picked from, paged, learned on; a word offer taken
    private fun after() {
        offer?.let { (id, offered) ->
            if (random.nextInt(3) != 0) act("shown\t$id")
            if (random.nextInt(2) == 0) act("remember\t$id\t${random.nextInt(offered.size + 1)}\t${SessionDump.esc(before)}")
            remembered?.let { (t, c) -> if (random.nextInt(3) == 0) act("unremember\t${SessionDump.esc(t)}\t${SessionDump.esc(c)}") }
        }
        if (!predicting) return
        repeat(random.nextInt(3)) {
            when (random.nextInt(9)) {
                0 -> act("next")
                1 -> ask()
                2 -> learn()
                3 -> act("drop")
                4 -> line("@uptime\t${uptime.also { uptime += listOf(100L, 400L).random(random) }}")
                5 -> key(' ')
                else -> act("select\t${random.nextInt(5)}")
            }
            if (!predicting) return
        }
    }

    private var uptime = 1_000L
    private var at = 1_765_000_000_000L

    // what the app tells a session between keys
    private fun now() {
        when (random.nextInt(16)) {
            0 -> act("context\t${SessionDump.esc(before.takeLast(20))}\th")
            1 -> { before = ""; act("context\t\ts") }
            2 -> act("context\t${SessionDump.esc(before.takeLast(10))}\t-\tab")
            3 -> line("?last")
            4 -> line("?handback")
            5 -> line("?passedon")
            6 -> line("@at\t${at.also { at += 86_400_000L * (1 + random.nextInt(3)) }}")
            7 -> line("?typed\t" + SessionDump.esc(chars.random(random)))
            8 -> if (random.nextInt(4) == 0) line("@learning\t" + if (random.nextBoolean()) "off" else "on")
            9 -> key(StrokeKeys.WILDCARD)
            10 -> key(StrokeKeys.SEPARATOR)
            11 -> act("bs")
            else -> Unit
        }
    }

    // patterns typed before, typed again so what was learned shows
    private val typedBefore = ArrayList<String>()

    private fun episode(screen: Boolean) {
        now()
        val p = when {
            typedBefore.isNotEmpty() && random.nextInt(3) == 0 -> typedBefore.random(random)
            random.nextInt(4) == 0 -> wordPattern()
            else -> charPattern()
        }
        typedBefore += p
        if (typedBefore.size > RECENT) typedBefore.removeAt(0)
        type(p, screen)
        composing()
        end()
        after()
    }

    private fun block(settings: List<String>, episodes: Int) {
        settings.forEach(::line)
        line("@new")
        before = ""
        act("context\t\ts")
        val screen = random.nextInt(3) == 0
        repeat(episodes) { episode(screen) }
    }

    /** The plain 笔画 session under each setting. */
    fun session() {
        block(listOf("@page\t5"), 160)
        block(listOf("@page\t3", "@order\toff", "@offer\toff"), 60)
        block(listOf("@page\t5", "@order\ton", "@offer\ton", "@spacepicks\ton"), 70)
        block(listOf("@spacepicks\toff", "@prediction\toff", "@user\toff"), 50)
        val held = chars.take(FREQUENT).shuffled(random).take(12)
        val coarse = words.take(200).shuffled(random).take(6)
        block(listOf("@prediction\ton", "@user\ton", "@mainland\toff", "@held\t" + held.joinToString(",", transform = SessionDump::esc), "@coarse\t" + coarse.joinToString(",", transform = SessionDump::esc)), 60)
        block(listOf("@mainland\ton", "@held\t-", "@coarse\t-", "@block\toff"), 40)
        block(listOf("@block\ton", "@strokes\toff"), 15)
        block(listOf("@strokes\ton", "@page\t7"), 60)
        longAndAdded()
    }

    // words past four characters and those added by hand, by 分词 with a stroke or more each, typed again so what was
    // put in whole shows however many strokes each character has the next time
    private fun longAndAdded() {
        val made = List(4) { List(3 + random.nextInt(4)) { chars[random.nextInt(minOf(FREQUENT, chars.size))] }.joinToString("") }
        val added = made + words.shuffled(random).take(2) + long.shuffled(random).take(2)
        block(listOf("@page\t5", "@added\t" + added.joinToString(",", transform = SessionDump::esc)), 0)
        repeat(70) { typedWord(if (long.isEmpty() || random.nextBoolean()) added.random(random) else long.random(random)) }
        line("@added\t-")
        repeat(15) { typedWord(added.random(random)) }
    }

    private fun typedWord(w: String) {
        now()
        val k = 1 + random.nextInt(3)
        type(w.map { strokes.ordersOf(it).first().take(k) }.joinToString(StrokeKeys.SEPARATOR.toString()), screen = random.nextInt(3) == 0)
        composing()
        end()
        after()
    }

    /** 笔画筛选 over the 笔画 session: strokes drawn on what it shows. */
    fun filter() {
        for ((i, s) in listOf(2 to 40, 0 to 2000, 3 to 33, 1 to 0).withIndex()) {
            listOf("@wrap\tfilter", "@singles\t${s.first}", "@lookahead\t${s.second}", "@mainland\t${if (i == 2) "off" else "on"}", "@strokes\t${if (i == 3) "off" else "on"}").forEach(::line)
            line("@new")
            before = ""
            act("context\t\ts")
            repeat(if (i == 3) 10 else 45) { filtered() }
        }
    }

    private fun filtered() {
        now()
        type(if (random.nextInt(5) == 0) wordPattern() else charPattern().take(1 + random.nextInt(2)), screen = false)
        repeat(1 + random.nextInt(4)) {
            when (random.nextInt(12)) {
                in 0..4 -> act("stroke\t" + Strokes.KEYS.random(random))
                5 -> act("bs")
                6 -> act("next")
                7 -> act("prev")
                8 -> ask()
                9 -> learn()
                10 -> act("stroke\tx")
                else -> key(Strokes.KEYS.random(random))
            }
        }
        end()
        after()
    }

    /** 笔画查字 over a made-up pinyin: its key, strokes, then a pick, a letter or another key. */
    fun lookup() {
        for ((i, k) in listOf("u", "v", "u").withIndex()) {
            listOf("@wrap\tlookup", "@key\t$k", "@lookupblock\t${if (i == 1) "off" else "on"}", "@strokes\t${if (i == 2) "off" else "on"}", "@page\t${5 + i}").forEach(::line)
            line("@new")
            repeat(if (i == 2) 15 else 60) { lookedUp(k[0]) }
        }
    }

    private fun lookedUp(k: Char) {
        if (random.nextInt(5) == 0) act("context\t${SessionDump.esc(chars.random(random))}\t-")
        if (random.nextInt(4) == 0) repeat(1 + random.nextInt(3)) { key("nihao".random(random)) }
        key(k)
        pattern = charPattern().filter { it in Strokes.KEYS }.take(1 + random.nextInt(5))
        for (c in pattern) key(c)
        repeat(random.nextInt(4)) { lookAround() }
        when (random.nextInt(9)) {
            in 0..2 -> act("select\t${random.nextInt(5)}")
            3 -> act("pick\t${pick()}")
            4 -> key("abc".random(random))
            5 -> key(' ')
            6 -> key(';')
            7 -> act("raw")
            else -> act("reset")
        }
        if (random.nextInt(3) == 0) line("?handback")
        pattern = ""
    }

    private fun lookAround() {
        when (random.nextInt(9)) {
            0 -> act("next")
            1 -> act("prev")
            2 -> act("bs")
            3 -> act(if (random.nextBoolean()) "step\t-1" else "cursor\t${random.nextInt(3)}")
            4 -> act("block\t${pick()}")
            5 -> line("?unblock\t${SessionDump.esc(pattern)}\t${SessionDump.esc(shown.firstOrNull() ?: "")}")
            else -> ask()
        }
    }

    companion object {
        private const val CHARS = 3000
        private const val WORDS = 3000
        private const val FREQUENT = 300
        private const val RECENT = 12

        /** The parity's scripts by file name, each made by a dump of its own over the same data. */
        fun scripts(make: () -> StrokeSessionDump, data: PinyinData, seed: Int): Map<String, List<String>> = mapOf(
            "session.tsv" to make().let { StrokeSessionScript(it, data, it.strokes, seed).apply { session() }.script() },
            "filter.tsv" to make().let { StrokeSessionScript(it, data, it.strokes, seed + 1).apply { filter() }.script() },
            "lookup.tsv" to make().let { StrokeSessionScript(it, data, it.strokes, seed + 2).apply { lookup() }.script() },
        )

        /** One script of the three parts, made on [dump]. */
        fun all(dump: StrokeSessionDump, data: PinyinData, seed: Int): List<String> =
            StrokeSessionScript(dump, data, dump.strokes, seed).apply { session(); filter(); lookup() }.script()
    }
}
