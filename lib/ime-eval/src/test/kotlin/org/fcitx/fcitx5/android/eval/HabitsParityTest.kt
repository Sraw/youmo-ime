/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.eval

import org.fcitx.fcitx5.android.engine.learn.Code
import org.fcitx.fcitx5.android.engine.learn.CommitRows
import org.fcitx.fcitx5.android.engine.learn.HabitRanker
import org.fcitx.fcitx5.android.engine.learn.Habits
import org.fcitx.fcitx5.android.engine.learn.KeyedRows
import org.fcitx.fcitx5.android.engine.learn.Kinds
import org.fcitx.fcitx5.android.engine.learn.LastWord
import org.fcitx.fcitx5.android.engine.learn.LearnClock
import org.fcitx.fcitx5.android.engine.learn.LearnLog
import org.fcitx.fcitx5.android.engine.learn.LearnRecord
import org.fcitx.fcitx5.android.engine.learn.LearnRecord.Commit
import org.fcitx.fcitx5.android.engine.learn.LogHabits
import org.fcitx.fcitx5.android.engine.learn.Row
import org.fcitx.fcitx5.android.engine.learn.Simplifier
import org.fcitx.fcitx5.android.engine.learn.SpelledForm
import org.fcitx.fcitx5.android.engine.learn.Take
import org.fcitx.fcitx5.android.engine.learn.Word
import org.fcitx.fcitx5.android.engine.learn.Words
import org.fcitx.fcitx5.android.engine.learn.rankView
import org.junit.Assert.assertEquals
import org.junit.Test
import java.io.File
import java.nio.charset.Charset
import java.util.Calendar
import java.util.zip.CRC32
import kotlin.random.Random

/**
 * The Rust engine's golden files for the habits sessions read and learn by (lib/engine-rs/parity/habits): sessions
 * of acts through a [LogHabits] over an in-memory [LearnLog] under a made-up clock (`session-<n>.txt`: commits made
 * by [CommitRows] and [KeyedRows], pins, forgets, blocks, undos, imports, the clock moved, and [HabitRanker] asked),
 * and after each act every query of a sample of codes and words (`session-<n>.tsv`); [LastWord] over made-up texts
 * (`last-word.*`); [Simplifier] over the app's OpenCC tables (`simplifier.*`). `-Pparity.record=true` writes them anew.
 */
class HabitsParityTest {

    @Test
    fun kotlinKeepsItsHabitsAsTheGoldenFilesSay() {
        val parity = File(System.getProperty("parity.dir") ?: "../engine-rs/parity").canonicalFile
        val dir = File(parity, "habits")
        val assets = File(parity.parentFile.parentFile.parentFile, "app/src/main/assets/learn")
        val simplifier = Simplifier.read(File(assets, "TSCharacters.txt").readBytes(), File(assets, "STCharacters.txt").readBytes())
        if (System.getProperty("parity.record") == "true") record(dir, simplifier, assets)
        for (n in 0 until SESSIONS) same("session-$n", File(dir, "session-$n.tsv").readText(), Runner().run(lines(File(dir, "session-$n.txt"))))
        same("last-word", File(dir, "last-word.tsv").readText(), lastWords(lines(File(dir, "last-word.txt")), simplifier))
        same("simplifier", File(dir, "simplifier.tsv").readText(), simplified(lines(File(dir, "simplifier.txt")), simplifier, assets))
    }

    private fun same(name: String, expected: String, actual: String) {
        val (e, a) = expected.lines() to actual.lines()
        val at = (0 until maxOf(e.size, a.size)).firstOrNull { e.getOrNull(it) != a.getOrNull(it) }
        assertEquals("$name line ${at?.plus(1)}", e.getOrNull(at ?: 0), a.getOrNull(at ?: 0))
    }

    private fun lines(file: File) = file.readLines().filter { it.isNotEmpty() }

    private fun record(dir: File, simplifier: Simplifier, assets: File) {
        dir.mkdirs()
        for (n in 0 until SESSIONS) {
            val script = Session(Random(SEED + n), fails = n == SESSIONS - 1).script()
            File(dir, "session-$n.txt").writeText(script.joinToString("\n", postfix = "\n"))
            File(dir, "session-$n.tsv").writeText(Runner().run(script))
        }
        val texts = Texts(Random(SEED)).script()
        File(dir, "last-word.txt").writeText(texts.joinToString("\n", postfix = "\n"))
        File(dir, "last-word.tsv").writeText(lastWords(texts, simplifier))
        val mixed = Mixed(Random(SEED), tableChars(assets)).script()
        File(dir, "simplifier.txt").writeText(mixed.joinToString("\n", postfix = "\n"))
        File(dir, "simplifier.tsv").writeText(simplified(mixed, simplifier, assets))
    }

    /** A user's acts over some weeks, the codes and words they come back to listed first. */
    private class Session(private val random: Random, private val fails: Boolean) {
        private val out = ArrayList<String>()

        // a code with its keys a syllable each, and its candidates
        private class Spot(val kind: String, val keys: List<String>, val words: List<List<Word>>)

        private val spots = ArrayList<Spot>()
        private val takes = LinkedHashSet<Pair<String, String>>()

        private fun homophones(reading: List<String>) =
            List(2 + random.nextInt(3)) { reading.map { s -> Word(SYLLABLES.getValue(s).let { it[random.nextInt(it.size)] }, s) } }
                .distinctBy { w -> w.joinToString("") { it.text } }

        // each syllable's keys under [kind]: 0 full, 1 initials, 2 the first in full
        private fun keys(kind: String, reading: List<String>, form: Int): List<String> = reading.mapIndexed { i, s ->
            val full = form == 0 || form == 2 && i == 0
            val letters = when {
                Kinds.isShuangpin(kind) -> if (full) "${s.first()}${s.last()}" else s.take(1)
                else -> if (full) s else s.take(1)
            }
            val typed = letters.map { typedAs(kind, it) }.joinToString("")
            val between = kind == Kinds.FULL && full && i < reading.size - 1
            if (between && random.nextInt(4) == 0) "$typed'" else typed
        }

        private fun typedAs(kind: String, c: Char): Char = when {
            kind.startsWith("t9:") -> '2' + NINE.indexOfFirst { c in it }
            kind == G14_KIND -> G14.first { c in it }.let { (0xF8DA + (it[0] - 'a')).toChar() }
            kind == OWN_KIND -> (0xF840 + NINE.indexOfFirst { c in it }).toChar()
            else -> c
        }

        private fun pool() {
            val readings = List(7) { List(2 + random.nextInt(2)) { SYLLABLES.keys.random(random) } } + listOf(listOf("shi"), listOf("zi"))
            for (reading in readings) {
                val words = homophones(reading)
                for (kind in PINYIN_KINDS.shuffled(random).take(2)) for (form in 0..2) {
                    if (reading.size == 1 && form > 0) continue
                    spots += Spot(kind, keys(kind, reading, form), words.shuffled(random).take(2 + random.nextInt(2)))
                }
            }
            for (k in TABLE_KEYS) spots += Spot(Kinds.table("wbx"), listOf(k), TABLE_WORDS.shuffled(random).take(3).map { listOf(Word(it, "")) })
            repeat(2) {
                val keys = KeyedRows.handwriting(List(3) { HAN.random(random).toString() })
                spots += Spot(Kinds.HANDWRITING, listOf(keys), TABLE_WORDS.shuffled(random).take(2).map { listOf(Word(it, "")) })
            }
            out += "prevs " + PREVS.joinToString(" ") { esc(it) }
            for (s in spots) out += "code ${esc(s.kind)} ${esc(s.keys.joinToString(""))} " + s.words.joinToString(" ") { w -> "${esc(text(w))} ${esc(reading(w))}" }
            val froms = LinkedHashSet<Pair<String, Char>>()
            for (s in spots) if (s.words[0][0].reading.isNotEmpty()) froms += s.kind to s.keys.joinToString("").first { it != '\'' }
            for ((kind, first) in froms) out += "from ${esc(kind)} ${esc(first.toString())}"
            for (kind in PINYIN_KINDS + Kinds.table("wbx") + Kinds.HANDWRITING) out += "kind ${esc(kind)}"
        }

        fun script(): List<String> {
            pool()
            val steps = 360 + random.nextInt(80)
            repeat(steps) { i ->
                if (fails && i == steps * 4 / 5) out += "fail" else step()
            }
            for ((layout, digits) in takes) out += "bar ${esc(layout)} ${esc(digits)}"
            return out.let { listOf(it.filter { l -> l.startsWith("bar ") }, it.filter { l -> !l.startsWith("bar ") }).flatten() }
        }

        private fun step() {
            when (random.nextInt(100)) {
                in 0..9 -> clock()
                in 10..44 -> commit()
                in 45..52 -> keyed()
                in 53..72 -> rank()
                else -> other()
            }
        }

        private fun clock() {
            out += when (random.nextInt(20)) {
                in 0..9 -> "clock ${MINUTE * (1 + random.nextInt(600))}"
                in 10..16 -> "clock ${DAY * (1 + random.nextInt(2))}"
                17 -> "clock ${-DAY * (1 + random.nextInt(2))}"
                18 -> "zone ${HOUR * (random.nextInt(25) - 12)}"
                else -> "clock ${DAY * 12}"
            }
        }

        private fun other() {
            val spot = spots.random(random)
            val c = spots.indexOf(spot)
            val w = spot.words.random(random)
            out += when (random.nextInt(14)) {
                in 0..3 -> "pin $c ${esc(text(w))} ${esc(if (random.nextInt(10) == 0) "" else reading(w))} ${random.nextInt(3) > 0}"
                4 -> "forget ${esc(text(w))}"
                5 -> "forget_phrase ${esc(text(w))}"
                6 -> "block ${tableSpot()} ${esc(TABLE_WORDS.random(random))} ${random.nextInt(3) > 0}"
                7 -> "reset wbx"
                8 -> "forget_under ${tableSpot()} ${esc(TABLE_WORDS.random(random))}"
                in 9..11 -> "undo ${1 + random.nextInt(3)}"
                else -> imports()
            }
        }

        private fun tableSpot() = spots.indices.filter { spots[it].kind == Kinds.table("wbx") }.random(random)

        private var batch = 0

        private fun imports(): String {
            val words = List(1 + random.nextInt(4)) { spots.random(random).words.random(random) }
            return "imports ${++batch} " + words.joinToString(" ") { "${esc(text(it))} ${esc(reading(it))}" }
        }

        // a pinyin commit: one to three picks of the codes listed, now and then the same code twice
        private val typed = ArrayList<String>()
        private val recent = ArrayList<Pair<Int, String>>()

        private fun commit() {
            // the user types what they typed before: firsts form, uses tie
            if (typed.isNotEmpty() && random.nextInt(10) < 3) {
                out += typed[maxOf(0, typed.size - 1 - random.nextInt(6))]
                return
            }
            val first = spots.filter { it.kind in PINYIN_KINDS }.random(random)
            val picks = ArrayList(listOf(first))
            if (random.nextInt(5) < 2) repeat(1 + random.nextInt(2)) { picks += if (random.nextInt(3) == 0) first else spots.filter { it.kind == first.kind }.random(random) }
            val input = picks.joinToString("") { it.keys.joinToString("") }
            val prev = PREVS.random(random)
            recent += spots.indexOf(first) to prev
            val continued = if (random.nextInt(8) == 0) "你好中国" else ""
            val line = StringBuilder("commit ${esc(prev)} ${esc(input)} ${esc(first.kind)} ${esc(continued)}")
            if (first.kind.startsWith("t9:") && random.nextBoolean()) {
                val digits = first.keys[0].filter { it != '\'' }
                val take = Take(first.kind.removePrefix("t9:"), digits, first.words[0][0].reading.split(' ')[0])
                takes += take.layout to take.digits
                line.append(" | take ${esc(take.layout)} ${esc(take.digits)} ${esc(take.syllable)}")
            }
            var from = 0
            for (spot in picks) {
                line.append(pick(spot, from, input.length))
                from += spot.keys.sumOf { it.length }
            }
            out += line.toString()
            typed += line.toString()
        }

        private fun pick(spot: Spot, from: Int, length: Int): String {
            val chosen = spot.words.random(random)
            // the words of the pick: the candidate whole, or a syllable a word
            val ends = ArrayList<Int>()
            var at = from
            spot.keys.forEach { at += it.length; ends += at }
            val split = chosen.size > 1 && random.nextBoolean()
            val words = if (split) chosen.indices.map { listOf(chosen[it]) } else listOf(chosen)
            val wordEnds = if (split) ends else listOf(ends.last())
            val reference = when (random.nextInt(10)) {
                in 0..4 -> text(chosen)
                in 5..7 -> text(spot.words.random(random))
                else -> ""
            }
            val how = "AABBBH"[random.nextInt(6)]
            val sb = StringBuilder(" | pick $from $how ${esc(reference)} ${random.nextInt(5) == 0}")
            words.forEachIndexed { k, w -> sb.append(" ${esc(text(w))} ${esc(reading(w))} ${wordEnds[k]}") }
            if (random.nextInt(10) < 6) sb.append(shown(from, ends, words, wordEnds, length))
            return sb.toString()
        }

        // the first sentence shown: cut at some of the syllable ends after [from], to the input's end
        private fun shown(from: Int, ends: List<Int>, words: List<List<Word>>, wordEnds: List<Int>, length: Int): String {
            val cuts = (ends.filter { random.nextBoolean() } + length).distinct().sorted()
            val sb = StringBuilder(" | shown $from")
            var start = from
            for (end in cuts) {
                val k = wordEnds.indexOf(end)
                val wordStart = if (k == 0) from else wordEnds.getOrElse(k - 1) { -1 }
                val text = if (k >= 0 && wordStart == start && random.nextInt(10) < 6) text(words[k]) else List(1 + random.nextInt(2)) { HAN.random(random) }.joinToString("")
                sb.append(" ${esc(text)} $end")
                start = end
            }
            return sb.toString()
        }

        // a table or handwriting commit
        private fun keyed() {
            val hw = random.nextInt(4) == 0
            val kind = if (hw) Kinds.HANDWRITING else Kinds.table("wbx")
            val mine = spots.filter { it.kind == kind }
            val line = StringBuilder("keyed ${esc(kind)} ${esc(PREVS.random(random))} ${listOf(Row.DICTIONARY, Row.ADDED, Row.IMPORTED)[random.nextInt(3)]}")
            val texts = ArrayList<String>()
            repeat(random.nextInt(4)) {
                val spot = mine.random(random)
                val text = text(spot.words.random(random))
                texts += text
                val shown = when (random.nextInt(3)) {
                    0 -> ""
                    1 -> text
                    else -> text(spot.words.random(random))
                }
                line.append(" | pick ${esc(spot.keys[0])} ${esc(text)} ${"AB"[random.nextInt(2)]} ${esc(shown)} ${random.nextBoolean()}")
            }
            if (random.nextInt(10) < 7 && texts.isNotEmpty()) line.append(" | whole " + texts.joinToString(" ") { "${esc(it)} ~" })
            out += line.toString()
        }

        // HabitRanker over a code's candidates and some others, under every flag
        private fun rank() {
            val (c, prev) = if (recent.isNotEmpty() && random.nextBoolean()) recent[maxOf(0, recent.size - 1 - random.nextInt(8))] else spots.indices.random(random) to PREVS.random(random)
            val words = (spots[c].words + List(2 + random.nextInt(3)) { spots.random(random).words.random(random) } +
                if (random.nextBoolean()) listOf(listOf(Word(HAN.random(random).toString(), "shi"))) else emptyList()).shuffled(random)
            val items = words.toMutableList().apply { if (random.nextInt(20) == 0) add(random.nextInt(size), this[0]) }
            val flags = listOf(random.nextBoolean(), random.nextBoolean(), random.nextInt(4) > 0, random.nextInt(4) > 0, random.nextInt(4) > 0)
            val line = StringBuilder("rank $c ${esc(prev)} " + flags.joinToString(" "))
            for (w in items) {
                val single = text(w).codePointCount(0, text(w).length) == 1
                val f = listOf(
                    if (random.nextInt(20) == 0) !single else single, random.nextInt(12) == 0, random.nextInt(7) == 0,
                    random.nextInt(8) == 0, random.nextInt(5) < 2, random.nextInt(4) == 0,
                )
                line.append(" | ${esc(text(w))} ${esc(reading(w))} ${f.joinToString("") { if (it) "1" else "0" }}")
            }
            out += line.toString()
        }
    }

    /** What a [LogHabits] over an in-memory log makes of a session script, act by act. */
    private class Runner {
        private val clock = Clock()
        private val log = LearnLog(null, clock)
        private var errors = 0
        private val habits = LogHabits({ log }, { errors++ })
        private val out = StringBuilder()
        private val codes = ArrayList<Pair<Code, List<Words>>>()
        private val words = LinkedHashSet<Words>()
        private val prevs = ArrayList<String>()
        private val froms = ArrayList<Pair<String, Char>>()
        private val kinds = ArrayList<String>()
        private val bars = ArrayList<Pair<String, String>>()
        private val commits = ArrayList<Commit>()
        private var step = 0

        fun run(script: List<String>): String {
            for (line in script) {
                val parts = line.split(' ').map(::unesc)
                when (parts[0]) {
                    "prevs" -> prevs += parts.drop(1)
                    "code" -> code(parts)
                    "from" -> froms += parts[1] to parts[2][0]
                    "kind" -> kinds += parts[1]
                    "bar" -> bars += parts[1] to parts[2]
                    else -> act(line)
                }
            }
            return out.toString()
        }

        private fun code(parts: List<String>) {
            val candidates = parts.drop(3).chunked(2).map { (t, r) -> Words.of(t, r) }
            codes += Code(parts[1], parts[2]) to candidates
            words += candidates
        }

        private fun act(line: String) {
            val subs = line.split(" | ").map { s -> s.split(' ').map(::unesc) }
            val head = subs[0]
            val result = (acts[head[0]] ?: error("no act ${head[0]}"))(head, subs)
            out.append(step).append('\t').append(head[0]).append('\t').append(result).append('\n')
            queries()
            step++
        }

        private val acts: Map<String, (List<String>, List<List<String>>) -> String> = mapOf(
            "clock" to { head, _ -> calendar { clock.at += head[1].toLong() } },
            "zone" to { head, _ -> calendar { clock.zone = head[1].toInt() } },
            "commit" to { head, subs -> commit(head, subs.drop(1)) },
            "keyed" to { head, subs -> keyed(head, subs.drop(1)) },
            "pin" to { head, _ -> codes[head[1].toInt()].first.let { habits.pin(it, head[2], head[3], head[4].toBoolean()); "-" } },
            "forget" to { head, _ -> habits.forget(head[1]).let { "-" } },
            "forget_phrase" to { head, _ -> habits.forgetPhrase(head[1]).let { "-" } },
            "block" to { head, _ -> habits.blockUnder(codes[head[1].toInt()].first, head[2], head[3].toBoolean()).let { "-" } },
            "reset" to { head, _ -> habits.resetTableOrder(head[1]).let { "-" } },
            "forget_under" to { head, _ -> habits.forgetUnder(codes[head[1].toInt()].first, head[2]).let { "-" } },
            "undo" to { head, _ -> commits.getOrNull(commits.size - head[1].toInt())?.let { habits.undo(it).toString() } ?: "-" },
            "imports" to { head, _ -> imports(head) },
            "fail" to { _, _ -> habits.failed(IllegalStateException("a test")).let { "-" } },
            "rank" to { head, subs -> rank(head, subs.drop(1)) },
        )

        private fun calendar(move: () -> Unit): String {
            move()
            val c = clock.calendar()
            return listOf(Calendar.YEAR, Calendar.MONTH, Calendar.DAY_OF_MONTH, Calendar.DAY_OF_WEEK, Calendar.HOUR_OF_DAY, Calendar.MINUTE, Calendar.SECOND)
                .joinToString(",") { c.get(it).toString() }
        }

        private fun commit(head: List<String>, subs: List<List<String>>): String {
            val (prev, input, kind) = head.drop(1)
            val continued = head[4]
            val takes = subs.filter { it[0] == "take" }.map { Take(it[1], it[2], it[3]) }
            val picks = ArrayList<CommitRows.Pick>()
            for (s in subs) when (s[0]) {
                "pick" -> picks += pick(s)
                "shown" -> picks[picks.size - 1] = picks.last().let { p ->
                    val cuts = s.drop(2).chunked(2)
                    CommitRows.Pick(p.from, p.words, p.ends, p.how, p.reference, CommitRows.Shown(s[1].toInt(), cuts.map { it[0] }, cuts.map { it[1].toInt() }.toIntArray()), p.own)
                }
            }
            val rows = CommitRows.build(prev, picks, { from, to, _ -> Code(kind, input.substring(from, to)) }, ::origin)
            rows.forEach(::row)
            val commit = if (continued.isEmpty()) habits.record(rows, takes) else habits.recordContinued(rows, continued)
            commit?.let { commits += it }
            return commit?.seq?.toString() ?: "-"
        }

        private fun pick(s: List<String>): CommitRows.Pick {
            val ws = s.drop(5).chunked(3)
            return CommitRows.Pick(s[1].toInt(), ws.map { Word(it[0], it[1]) }, ws.map { it[2].toInt() }.toIntArray(), s[2][0], s[3], null, s[4].toBoolean())
        }

        private fun keyed(head: List<String>, subs: List<List<String>>): String {
            val picks = subs.filter { it[0] == "pick" }.map { KeyedRows.Pick(it[1], it[2], it[3][0], it[4], it[5].toBoolean()) }
            val whole = subs.filter { it[0] == "whole" }.flatMap { it.drop(1).chunked(2).map { (t, r) -> Word(t, r) } }
            val rows = KeyedRows.of(head[1], picks, whole, head[2], head[3].toInt())
            rows.forEach(::row)
            return habits.record(rows)?.also { commits += it }?.seq?.toString() ?: "-"
        }

        private fun imports(head: List<String>): String {
            val id = head[1].toInt()
            val ws = head.drop(2).chunked(2)
            log.imports(listOf<LearnRecord>(LearnRecord.ImportBatch(id, "list-$id.txt", 20_000, ws.size)) + ws.mapIndexed { i, (t, r) -> LearnRecord.Imported(id, i, t, r) })
            return "-"
        }

        private fun rank(head: List<String>, subs: List<List<String>>): String {
            val code = codes[head[1].toInt()].first
            val flags = head.drop(3).map { it.toBoolean() }
            val (readsWhole, gate, pins) = flags
            val (mine, imports) = flags.drop(3)
            val items = subs.mapIndexed { i, s ->
                val f = s[2].map { it == '1' }
                HabitRanker.Item(i, Words.of(s[0], s[1]), single = f[0], letters = f[1], imported = f[2], injected = f[3], exact = f[4], alone = f[5])
            }
            val view = habits.rankView(pins, mine, imports)
            val ranked = HabitRanker.rank(items, code, head[2], view, readsWhole, gate)
            val rest = HabitRanker.rest(items, code, view)
            fun shown(r: HabitRanker.Ranked<Int>) = "${r.value}/${esc(r.item.words.text)}:${r.tier}:${r.uses}:${if (r.original) 1 else 0}"
            out.append("ranked\t").append(ranked.joinToString(" ") { shown(it) }).append('\n')
            out.append("rest\t").append(rest.joinToString(" ") { shown(it) }).append('\n')
            return "-"
        }

        private fun row(r: Row) {
            out.append("row\t").append(r.flags).append('\t').append(esc(r.code.kind)).append('\t').append(esc(r.code.keys))
                .append('\t').append(esc(r.prev)).append('\t').append(r.words.list.joinToString(" ") { "${esc(it.text)}/${esc(it.reading)}" })
                .append('\t').append(r.how).append('\t').append(r.origin).append('\t').append(esc(r.shown)).append('\n')
        }

        private fun queries() {
            out.append("state\t").append(habits.learns).append('\t').append(habits.today).append('\t').append(errors).append('\n')
            val all = words.toList()
            for (j in 0 until 2) {
                val c = (step * 7 + j * 11) % codes.size
                val (code, own) = codes[c]
                val ws = own + List(3) { all[(step * 5 + it * 13 + j) % all.size] }
                code(c, code, ws)
            }
            val texts = (List(6) { all[(step * 3 + it * 7) % all.size].text } + prevs).distinct()
            out.append("mineOrder\t").append(texts.joinToString(",") { habits.mineOrder(it).toString() }).append('\n')
            out.append("knows\t").append(texts.joinToString(",") { bit(habits.knows(it)) }).append('\n')
            out.append("isWord\t").append(texts.joinToString(",") { bit(habits.isWord(it)) }).append('\n')
            out.append("importOrder\t").append(texts.joinToString(",") { habits.importOrder(it).toString() }).append('\n')
            out.append("pending\t").append(texts.joinToString(",") { habits.pendingReading(it)?.let(::esc) ?: "-" }).append('\n')
            for (j in 0 until 2) {
                val (kind, first) = froms[(step * 3 + j * 5) % froms.size]
                val list = habits.spelledFrom(kind, first).joinToString(" ") { "${words(it.words)}=${it.spelled.fullUses}/${it.spelled.initialsCorrections}/${it.letters}" }
                out.append("from\t").append(esc(kind)).append('\t').append(esc(first.toString())).append('\t').append(list).append('\n')
            }
            for ((layout, digits) in bars) {
                val bar = habits.bar(layout, digits).entries.sortedBy { it.key }.joinToString(" ") { "${esc(it.key)}=${it.value}" }
                out.append("bar\t").append(esc(digits)).append('\t').append(bar).append('\n')
            }
            val kind = kinds[step % kinds.size]
            val kept = habits.kept(kind).joinToString(" ") { "${esc(it.code.keys)}/${it.prev?.let(::esc) ?: "-"}/${words(it.words)}" }
            out.append("kept\t").append(esc(kind)).append('\t').append(kept).append('\n')
        }

        private fun code(c: Int, code: Code, ws: List<Words>) {
            out.append('c').append(c)
            out.append("\tu=").append(ws.joinToString(",") { habits.uses(code, it).toString() })
            out.append(" k=").append(ws.joinToString(",") { habits.corrections(code, it).toString() })
            out.append(" f=").append(ws.joinToString(",") { habits.firstUse(code, it).toString() })
            out.append(" n=").append(ws.joinToString(",") { bit(habits.knowsUnder(code, it.text)) })
            out.append(" s=").append(ws.joinToString(",") { habits.spelled(code.kind, it).let { s -> "${s.fullUses}/${s.initialsCorrections}" } })
            out.append(" sp=").append(ws.joinToString(",") { bit(SpelledForm.spells(Kinds.keyboard(code.kind), code.keys, it.reading)) })
            out.append(" first=").append(prevs.joinToString(",") { p -> habits.first(code, p)?.let(::words) ?: "-" })
            out.append(" pin=").append(habits.pinned(code)?.let(::words) ?: "-")
            out.append(" used=").append(habits.used(code).joinToString(",") { words(it) })
            out.append(" blocked=").append(habits.blockedUnder(code).sorted().joinToString(",") { esc(it) })
            out.append('\n')
        }

        private fun words(w: Words) = "${esc(w.text)}/${esc(w.reading)}"

        private fun bit(b: Boolean) = if (b) "1" else "0"
    }

    /** Texts to read the last word of, and the words and splits they are read with. */
    private class Texts(private val random: Random) {
        private val pieces = listOf(
            "汪小明", "小明", "明", "他点了他", "你好", "中国人", "點了", "後來", "乾淨", "覆蓋", Character.toString(0x2070E), "𠀀𠀁",
            "hello", "World", "x2", "42", "3.14", " ", "  ", "\t", "\n", "\u00A0", "\u3000", "\u2028", "\u001C", "\u0085",
            "，", "。", ",", ".", "!", "😀", "http://a.b/c", "https://x.y", "www.Example.com", "WWW.x", "wWw.", "a@b.c", "me@",
            "abc.de", "a-b.c/x?y", "x.", ".x", "a..b", "1.2", "a.b.", "-.-", "ab.c!", "ü", "é", "_", "\uD800", "\uDC00", "a\uD800", "中a",
        )

        fun script(): List<String> {
            val out = ArrayList<String>()
            out += "dict " + listOf("你好", "中国", "中国人", "小明", "点了", "他点", "后来", "干净").joinToString(" ") { esc(it) }
            out += "words " + listOf("汪小明", "你好", "中国人", "后来", "明").joinToString(" ") { esc(it) }
            out += "mine " + listOf("汪小明", "点了他", "国人", "𠀀𠀁").joinToString(" ") { esc(it) }
            repeat(1500) {
                val text = List(1 + random.nextInt(5)) { pieces.random(random) }.joinToString("") + if (random.nextInt(5) == 0) " " else ""
                out += "of ${random.nextInt(8)} ${esc(text)}"
            }
            return out
        }
    }

    /** Texts mixing the tables' characters with others, and readings to add traditional ones to. */
    private class Mixed(private val random: Random, private val chars: List<Int>) {
        fun script(): List<String> {
            val out = ArrayList<String>()
            val others = listOf("a", " ", "1", "😀", "\uD800", "，", "中", "国")
            repeat(1500) {
                val text = List(1 + random.nextInt(6)) { if (random.nextInt(3) == 0) others.random(random) else Character.toString(chars.random(random)) }.joinToString("")
                out += "text ${esc(text)}"
            }
            repeat(800) {
                val ids = List(1 + random.nextInt(3)) { random.nextInt(6) }
                out += "reading ${Integer.toHexString(chars.random(random))} ${ids.joinToString(",")}"
            }
            return out
        }
    }

    /** A clock the session sets: at an epoch millisecond, in a fixed offset. */
    private class Clock : LearnClock {
        var at = 1_765_000_000_000L
        var zone = 8 * HOUR.toInt()

        override fun now() = at

        override fun offset(at: Long) = zone
    }

    companion object {
        private const val SEED = 20261202
        private const val SESSIONS = 3
        private const val MINUTE = 60_000L
        private const val HOUR = 3_600_000L
        private const val DAY = 86_400_000L

        private val SYLLABLES = mapOf(
            "zhong" to "中钟种", "guo" to "国过果", "shi" to "是事市", "ni" to "你泥", "hao" to "好号", "ren" to "人任", "da" to "大打",
            "jia" to "家加价", "xiao" to "小笑", "ming" to "明名", "tian" to "天田", "qi" to "气起其", "zi" to "字子",
        ).mapValues { (_, v) -> v.map { it.toString() } + if (v == "字子") listOf(Character.toString(0x2070E)) else emptyList() }
        private const val HAN = "中国是你好人大家小明天气字工式地在要"
        private val NINE = listOf("abc", "def", "ghi", "jkl", "mno", "pqrs", "tuv", "wxyz")
        private val G14 = listOf("qw", "er", "ty", "ui", "op", "as", "df", "gh", "jk", "l", "zx", "cv", "bn", "m")
        private val G14_KIND = Kinds.keys(G14.joinToString(","))
        private val OWN_KIND = Kinds.keys(NINE.joinToString(","))
        private val PINYIN_KINDS = listOf(
            Kinds.FULL, Kinds.shuangpin("ziranma"), Kinds.nineKeys(NINE.joinToString(",")), Kinds.nineKeysMultiTap(NINE.joinToString(",")),
            G14_KIND, OWN_KIND, Kinds.shuangpinKeys("ziranma", "abc,def,ghi,jkl;,mno,pqrs,tuv,wxyz"), Kinds.ZHUYIN_NINE,
        )
        private val TABLE_KEYS = listOf("a", "ab", "abc", "g", "gg", "wq")
        private val TABLE_WORDS = listOf("工", "式", "地", "在", "要", "工作", "地方", "在家")
        private val PREVS = listOf("", "我", "你好", "中国", "是")

        private fun text(w: List<Word>) = w.joinToString("") { it.text }
        private fun reading(w: List<Word>) = Words(w).reading

        private fun origin(words: Words) = when (words.text.sumOf { it.code } % 7) {
            0 -> Row.ADDED
            1 -> Row.NONE
            2 -> Row.IMPORTED
            else -> Row.DICTIONARY
        }

        private fun escaped(c: Char) = c in "\\~|,/=" || c.code <= 0x20 || c.code in 0x7F..0xA0 || c.isSurrogate() || c.isWhitespace()

        /** A text as one token: `~` for empty; `\`, `~`, `|`, `,`, `/`, `=`, controls, spaces, surrogates and non-ASCII whitespace as `\uXXXX`. */
        fun esc(s: String): String = if (s.isEmpty()) "~" else buildString {
            for (c in s) {
                if (escaped(c)) append("\\u%04x".format(c.code)) else append(c)
            }
        }

        fun unesc(s: String): String = if (s == "~") "" else buildString {
            var i = 0
            while (i < s.length) {
                if (s[i] == '\\') {
                    append(s.substring(i + 2, i + 6).toInt(16).toChar())
                    i += 6
                } else {
                    append(s[i++])
                }
            }
        }

        // the greedy split the test reads Han runs with: the longest of [dict] at each place, else one character
        private fun split(dict: List<String>): (String) -> IntArray = { run ->
            val ends = arrayListOf(0)
            var at = 0
            while (at < run.length) {
                val word = dict.filter { run.startsWith(it, at) }.maxByOrNull { it.length }
                at += word?.length ?: Character.charCount(run.codePointAt(at))
                ends += at
            }
            ends.toIntArray()
        }

        fun lastWords(script: List<String>, simplifier: Simplifier): String {
            val out = StringBuilder()
            out.append("whitespace\t").append((0..0xFFFF).filter { it.toChar().isWhitespace() }.joinToString(",") { Integer.toHexString(it) }).append('\n')
            out.append("digits\t").append(crcOf { Character.isDigit(it) }).append('\n')
            out.append("letterOrDigit\t").append(crcOf { Character.isLetterOrDigit(it) }).append('\n')
            val sets = HashMap<String, List<String>>()
            for (line in script) {
                val parts = line.split(' ').map(::unesc)
                if (parts[0] != "of") {
                    sets[parts[0]] = parts.drop(1)
                    continue
                }
                val how = parts[1].toInt()
                val isWord = { t: String -> t in sets.getValue("words") }
                val mine = { t: String -> t in sets.getValue("mine") }
                val simplify: (String) -> String = if (how and 4 != 0) simplifier::simplify else { t -> t }
                val split = if (how and 1 != 0) split(sets.getValue("dict")) else null
                val last = if (how and 2 != 0) LastWord(isWord, simplify, split, mine) else LastWord(isWord, simplify, split)
                out.append(how).append('\t').append(esc(parts[2])).append('\t').append(esc(last.of(parts[2]))).append('\n')
            }
            return out.toString()
        }

        private fun crcOf(test: (Int) -> Boolean): String {
            val crc = CRC32()
            val bits = ByteArray(0x110000 / 8)
            for (c in 0 until 0x110000) if (test(c)) bits[c / 8] = (bits[c / 8].toInt() or (1 shl (c % 8))).toByte()
            crc.update(bits)
            return "%08x".format(crc.value)
        }

        // every character of the two tables, in order of first appearance
        fun tableChars(assets: File): List<Int> {
            val seen = LinkedHashSet<Int>()
            for (name in listOf("TSCharacters.txt", "STCharacters.txt")) {
                for (line in File(assets, name).readLines()) {
                    if (line.startsWith("#")) continue
                    line.codePoints().forEach { if (it > 0x7F) seen += it }
                }
            }
            return seen.toList()
        }

        fun simplified(script: List<String>, simplifier: Simplifier, assets: File): String {
            val out = StringBuilder()
            val encoder = Charset.forName("GB2312").newEncoder()
            val bits = ByteArray(0x10000 / 8)
            for (c in 0 until 0x10000) if (!c.toChar().isSurrogate() && encoder.canEncode(c.toChar().toString())) bits[c / 8] = (bits[c / 8].toInt() or (1 shl (c % 8))).toByte()
            out.append("gb2312\t").append("%08x".format(CRC32().apply { update(bits) }.value)).append('\n')
            val chars = tableChars(assets)
            out.append("chars\t").append(chars.size).append('\n')
            for (c in chars) {
                val s = Character.toString(c)
                val t = simplifier.simplify(s)
                if (t != s) out.append(Integer.toHexString(c)).append('\t').append(t.codePoints().toArray().joinToString(",") { Integer.toHexString(it) }).append('\n')
            }
            val byChar = LinkedHashMap<Int, IntArray>()
            for (line in script) {
                val parts = line.split(' ')
                when (parts[0]) {
                    "text" -> unesc(parts[1]).let { out.append("text\t").append(esc(it)).append('\t').append(esc(simplifier.simplify(it))).append('\n') }
                    "reading" -> byChar[parts[1].toInt(16)] = parts[2].split(',').map { it.toInt() }.toIntArray()
                }
            }
            val with = simplifier.withTraditional(byChar)
            for ((c, ids) in with.entries.sortedBy { it.key }) out.append("with\t").append(Integer.toHexString(c)).append('\t').append(ids.joinToString(",")).append('\n')
            return out.toString()
        }
    }
}
