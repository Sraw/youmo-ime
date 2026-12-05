/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.eval

import org.fcitx.fcitx5.android.engine.learn.Before
import org.fcitx.fcitx5.android.engine.learn.Code
import org.fcitx.fcitx5.android.engine.learn.DayCounts
import org.fcitx.fcitx5.android.engine.learn.Kinds
import org.fcitx.fcitx5.android.engine.learn.LearnRecord
import org.fcitx.fcitx5.android.engine.learn.LearnRecord.Absorbed
import org.fcitx.fcitx5.android.engine.learn.LearnRecord.Commit
import org.fcitx.fcitx5.android.engine.learn.LearnRecord.Demote
import org.fcitx.fcitx5.android.engine.learn.LearnRecord.Cut
import org.fcitx.fcitx5.android.engine.learn.LearnRecord.EnAdd
import org.fcitx.fcitx5.android.engine.learn.LearnRecord.EnCommit
import org.fcitx.fcitx5.android.engine.learn.LearnRecord.EnCorrect
import org.fcitx.fcitx5.android.engine.learn.LearnRecord.EnForget
import org.fcitx.fcitx5.android.engine.learn.LearnRecord.EnWordRow
import org.fcitx.fcitx5.android.engine.learn.LearnRecord.Forget
import org.fcitx.fcitx5.android.engine.learn.LearnRecord.ImportBatch
import org.fcitx.fcitx5.android.engine.learn.LearnRecord.ImportUndo
import org.fcitx.fcitx5.android.engine.learn.LearnRecord.Imported
import org.fcitx.fcitx5.android.engine.learn.LearnRecord.MineRow
import org.fcitx.fcitx5.android.engine.learn.LearnRecord.NoPredict
import org.fcitx.fcitx5.android.engine.learn.LearnRecord.PhraseForget
import org.fcitx.fcitx5.android.engine.learn.LearnRecord.Pin
import org.fcitx.fcitx5.android.engine.learn.LearnRecord.Restored
import org.fcitx.fcitx5.android.engine.learn.LearnRecord.TableBlock
import org.fcitx.fcitx5.android.engine.learn.LearnRecord.TableForget
import org.fcitx.fcitx5.android.engine.learn.LearnRecord.TableOrderReset
import org.fcitx.fcitx5.android.engine.learn.LearnRecord.TableWordRow
import org.fcitx.fcitx5.android.engine.learn.LearnRecord.Undo
import org.fcitx.fcitx5.android.engine.learn.LearnRecord.WordUseRow
import org.fcitx.fcitx5.android.engine.learn.LearnRecords
import org.fcitx.fcitx5.android.engine.learn.LearnState
import org.fcitx.fcitx5.android.engine.learn.Mine
import org.fcitx.fcitx5.android.engine.learn.Row
import org.fcitx.fcitx5.android.engine.learn.Take
import org.fcitx.fcitx5.android.engine.learn.Word
import org.fcitx.fcitx5.android.engine.learn.Words
import org.junit.Assert.assertEquals
import org.junit.Test
import java.io.ByteArrayOutputStream
import java.io.File
import java.util.zip.CRC32
import kotlin.random.Random

/**
 * The Rust engine's golden files for learning (lib/engine-rs/parity/learn): made-up `learn.log`s of every record,
 * and what the Kotlin [LearnState] makes of each record as it replays them (its snapshot's bytes, what changed, the
 * rows an undo would restore), which `cargo test` holds the Rust state to. `-Pparity.record=true` writes them anew.
 */
class LearnParityTest {

    @Test
    fun kotlinLearnsAsTheGoldenFilesSay() {
        val dir = File(System.getProperty("parity.dir") ?: "../engine-rs/parity", "learn")
        if (System.getProperty("parity.record") == "true") record(dir)
        for (n in 0 until LOGS) {
            val expected = File(dir, "log-$n.tsv").readText()
            val actual = replay(File(dir, "log-$n.fxlr").readBytes())
            val (e, a) = expected.lines() to actual.lines()
            val at = (0 until maxOf(e.size, a.size)).firstOrNull { e.getOrNull(it) != a.getOrNull(it) }
            assertEquals("log-$n line ${at?.plus(1)}", e.getOrNull(at ?: 0), a.getOrNull(at ?: 0))
        }
    }

    private fun record(dir: File) {
        dir.mkdirs()
        for (n in 0 until LOGS) {
            val log = Made(Random(SEED + n), snapshot = n % 2 == 1).log()
            File(dir, "log-$n.fxlr").writeBytes(log)
            File(dir, "log-$n.tsv").writeText(replay(log))
        }
    }

    /** A log's records over [Words] of a few syllables, codes they repeat under, and the days moving on past the window. */
    private class Made(private val random: Random, private val snapshot: Boolean) {
        private val state = LearnState()
        private val out = ByteArrayOutputStream().apply { write(LearnRecords.FORMAT.header()) }
        private var seq = 1L
        private var minute = 29_000_000
        private var day = 100 + random.nextInt(20)
        private var batch = 0
        private var writing = false
        private val undoable = ArrayList<Pair<LearnRecord, List<Before>>>()

        private val chars = listOf(
            "你" to "ni", "好" to "hao", "我" to "wo", "们" to "men", "是" to "shi", "中" to "zhong", "国" to "guo", "人" to "ren",
            "大" to "da", "家" to "jia", "小" to "xiao", "明" to "ming", "天" to "tian", "气" to "qi", "汪" to "wang",
            Character.toString(0x2070e) to "zi", "一" to "yi", "二" to "er", "三" to "san", "十" to "shi",
        )
        private val kinds = listOf(
            Kinds.FULL, Kinds.FULL, Kinds.FULL, Kinds.shuangpin("ziranma"), Kinds.nineKeys("std"), Kinds.nineKeysMultiTap("std"),
            Kinds.keys("g18"), Kinds.shuangpinKeys("xiaohe", "g18"), Kinds.table("wbx"), Kinds.HANDWRITING, Kinds.PREDICTION, Kinds.ZHUYIN_NINE,
        )
        private val english = listOf("the", "hello", "world", "cat", "cats", "Paris", "don't", "naïve")

        private fun word(): Word {
            val n = 1 + random.nextInt(if (random.nextInt(4) == 0) 4 else 2)
            val picked = List(n) { chars[random.nextInt(chars.size)] }
            val text = picked.joinToString("") { it.first }
            return when (random.nextInt(12)) {
                0 -> Word("ok", "")
                1 -> Word(text, "")
                else -> Word(text, picked.joinToString(" ") { it.second })
            }
        }

        private fun keysOf(kind: String, words: Words): String {
            val syllables = words.reading.split(' ').filter { it.isNotEmpty() }
            return when {
                kind == Kinds.FULL -> when (random.nextInt(4)) {
                    0 -> syllables.joinToString("") { it.take(1) }
                    1 -> syllables.joinToString("'")
                    else -> syllables.joinToString("")
                }
                Kinds.isShuangpin(kind) -> syllables.joinToString("") { s -> s.take(1) + s.last() }
                Kinds.byText(kind) -> if (random.nextInt(3) == 0) "" else words.text.take(2).map { 'a' + it.code % 26 }.joinToString("")
                else -> syllables.joinToString("") { s -> s.map { '2' + it.code % 8 }.joinToString("") }
            }
        }

        // codes with a few words each: picks under one code repeat, and correct each other
        private val pool: List<Pair<Code, List<Words>>> = List(14) {
            val kind = kinds[random.nextInt(kinds.size)]
            val first = Words(List(1 + random.nextInt(2)) { word() })
            val code = Code(kind, keysOf(kind, first))
            code to listOf(first) + List(1 + random.nextInt(2)) { Words(List(1 + random.nextInt(2)) { word() }) }
        }
        private val prevs = listOf("", "", "我", "你好", "中国")
        private val phrases = listOf("一二三", "你好中国人", "大家好", "我是中国人", "三十")

        fun log(): ByteArray {
            val events = 220 + random.nextInt(80)
            val head = if (snapshot) events / 3 else 0
            repeat(head) { event()?.let { state.apply(it) } }
            if (snapshot) {
                val w = LearnRecords.SnapshotWriter({ out.write(it) })
                for (r in state.snapshot(minute)) {
                    // a later build's row, kept as it is
                    if (r === Cut) out.write(LearnRecords.FORMAT.record(90) { writeUTF("later") })
                    w.write(r)
                }
            }
            writing = true
            repeat(events - head) {
                val r = event()
                if (r == null) {
                    // a later build's event
                    out.write(LearnRecords.FORMAT.record(20) { writeInt(random.nextInt()) })
                    return@repeat
                }
                val befores = state.apply(r)
                if (r is Commit || r is EnCommit) undoable += r to befores
                out.write(LearnRecords.encode(r))
            }
            return out.toByteArray()
        }

        private fun event(): LearnRecord? {
            minute += 1 + random.nextInt(90)
            day += when (random.nextInt(100)) {
                in 0..69 -> 0
                in 70..94 -> 1
                in 95..98 -> 3 + random.nextInt(8)
                else -> 31 + random.nextInt(10)
            }
            val local = day + 20_000
            val (code, words) = pool[random.nextInt(pool.size)]
            val picked = words[random.nextInt(words.size)]
            val n = random.nextInt(100)
            return if (n < 68) typed(n, local, code, picked) else other(n, local)
        }

        private fun typed(n: Int, local: Int, code: Code, picked: Words): LearnRecord = when (n) {
            in 0..44 -> commit(local)
            in 45..51 -> undoable.takeLast(3).randomOrNull(random)?.let { (r, befores) ->
                undoable.remove(r to befores)
                val seq = if (r is Commit) r.seq else (r as EnCommit).seq
                Undo(seq, minute, day, local, r, befores)
            } ?: commit(local)
            in 52..53 -> Pin(minute, day, code, picked.text, picked.reading, random.nextInt(3) > 0)
            in 54..55 -> Demote(minute, day, code, picked.text, picked.reading, random.nextInt(3) > 0)
            in 56..58 -> Forget(minute, day, picked.text, older = random.nextBoolean())
            in 59..60 -> PhraseForget(minute, phrases[random.nextInt(phrases.size)])
            61 -> NoPredict(minute, prevs[random.nextInt(prevs.size)], picked.text, random.nextBoolean())
            62 -> TableOrderReset(minute, "wbx")
            in 63..64 -> TableForget(minute, "wbx", code.keys, picked.text)
            else -> TableBlock(minute, "wbx", code.keys, picked.text, random.nextInt(3) > 0)
        }

        // English, imports and the rest; null for a later build's event
        private fun other(n: Int, local: Int): LearnRecord? = when (n) {
            in 68..79 -> EnCommit(seq++, minute, day, local, 0, if (random.nextBoolean()) "" else english.random(random), english.random(random), "teh", random.nextInt(4))
            80 -> EnForget(minute, english.random(random))
            in 81..83 -> EnAdd(minute, english.random(random), random.nextInt(3) > 0)
            84 -> EnCorrect(minute, english.random(random))
            85 -> Restored(minute)
            in 86..89 -> imports(local)
            in 90..91 -> ImportUndo(1 + random.nextInt(batch + 1))
            in 92..94 -> absorbed(local)
            95 -> null
            else -> commit(local)
        }

        private fun commit(local: Int): Commit {
            val rows = List(1 + random.nextInt(3)) {
                val (code, words) = pool[random.nextInt(pool.size)]
                var flags = listOf(Row.PICK, Row.WHOLE, Row.WHOLE, Row.WORD, Row.WHOLE or Row.WORD)[random.nextInt(5)]
                if (random.nextInt(10) < 3) flags = flags or Row.CORRECTED
                if (random.nextInt(10) == 0) flags = flags or Row.RETYPED
                if (random.nextInt(7) == 0) flags = flags or Row.OWN_FIRST
                val origin = listOf(Row.DICTIONARY, Row.ADDED, Row.IMPORTED, Row.NONE, Row.NONE)[random.nextInt(5)]
                Row(flags, code, prevs[random.nextInt(prevs.size)], words[random.nextInt(words.size)], if (random.nextBoolean()) Row.HOW_FIRST else Row.HOW_PICKED, origin, "")
            }
            val takes = List(random.nextInt(3)) { Take("std", "${2 + random.nextInt(8)}${2 + random.nextInt(8)}", chars.random(random).second) }
            val continued = if (random.nextInt(5) == 0) phrases.random(random) else ""
            return Commit(seq++, minute, day, local, 0, rows, takes, continued)
        }

        private fun imports(local: Int): LearnRecord {
            // one batch's words written as records of their own, each applied as it comes
            val id = ++batch
            val words = List(1 + random.nextInt(4)) { (if (random.nextInt(6) == 0) Word("坏", "huai xx") else word()) }
            val records = listOf(ImportBatch(id, "list-$id.txt", local, words.size)) +
                words.mapIndexed { i, w -> Imported(if (random.nextInt(15) == 0) id + 7 else id, i, w.text, w.reading) }
            for (r in records.dropLast(1)) {
                state.apply(r)
                if (writing) out.write(LearnRecords.encode(r))
            }
            return records.last()
        }

        private fun absorbed(local: Int): Absorbed {
            fun row(): LearnRecord {
                val w = pool.random(random).second.random(random)
                return when (random.nextInt(4)) {
                    0 -> MineRow(w.text, Mine(w.reading, Mine.CONVERTED, day, seq + 3, day, local, seq + 3))
                    1 -> WordUseRow(w.text, w.reading, DayCounts.of(day to 1 + random.nextInt(3)))
                    2 -> TableWordRow("wbx", "abc", w.text, local)
                    else -> EnWordRow(english.random(random), 1 + random.nextInt(7), DayCounts())
                }
            }
            return Absorbed(minute, List(random.nextInt(4)) { row() }, List(random.nextInt(3)) { row() }, random.nextBoolean())
        }
    }

    companion object {
        private const val SEED = 20261202
        private const val LOGS = 8

        /** What [LearnState] makes of each record of [log] as it replays it, a line a record. */
        fun replay(log: ByteArray): String {
            val state = LearnState()
            val reader = LearnRecords.Reader()
            val out = StringBuilder()
            var i = 0
            LearnRecords.FORMAT.read(log) { type, input ->
                val r = reader.decode(type, input) ?: return@read
                val befores = state.apply(r)
                val snapshot = CRC32()
                val w = LearnRecords.SnapshotWriter({ snapshot.update(it) }, reader.kinds)
                for (row in state.snapshot(state.cut)) w.write(row)
                val c = state.takeChanges()
                val undo = if (r is Commit) crc(LearnRecords.encode(Undo(r.seq, 0, 0, 0, r, befores))) else "-"
                out.append(i++).append('\t').append(r::class.simpleName)
                    .append('\t').append(hex(snapshot.value))
                    .append('\t').append(undo)
                    .append("\tf=").append(c.formed.entries.joinToString(",") { "${it.key}:${it.value}" })
                    .append(" r=").append(c.removed.entries.joinToString(",") { "${it.key}:${it.value}" })
                    .append(" g=").append(c.forgotten.joinToString(","))
                    .append(" c=").append(c.commits.joinToString(",") { it.seq.toString() })
                    .append(" ").append(listOf(c.recount, c.window, c.imports, c.pins).joinToString("") { if (it) "1" else "0" })
                    .append('\t').append(listOf(state.version, state.englishVersion, state.tableBlocksVersion, state.tableWordsVersion).joinToString(","))
                    .append(if (state.isEmpty()) "\tempty" else "\t-")
                    .append('\n')
            }
            return out.toString()
        }

        private fun crc(bytes: ByteArray) = hex(CRC32().apply { update(bytes) }.value)

        private fun hex(v: Long) = "%08x".format(v)
    }
}
