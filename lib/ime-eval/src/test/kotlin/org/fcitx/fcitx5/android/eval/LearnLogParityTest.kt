/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.eval

import org.fcitx.fcitx5.android.engine.learn.Code
import org.fcitx.fcitx5.android.engine.learn.DayCounts
import org.fcitx.fcitx5.android.engine.learn.Kinds
import org.fcitx.fcitx5.android.engine.learn.LearnClock
import org.fcitx.fcitx5.android.engine.learn.LearnLog
import org.fcitx.fcitx5.android.engine.learn.LearnRecord
import org.fcitx.fcitx5.android.engine.learn.LearnRecord.Absorbed
import org.fcitx.fcitx5.android.engine.learn.LearnRecord.Commit
import org.fcitx.fcitx5.android.engine.learn.LearnRecord.EnAdd
import org.fcitx.fcitx5.android.engine.learn.LearnRecord.EnCommit
import org.fcitx.fcitx5.android.engine.learn.LearnRecord.EnCorrect
import org.fcitx.fcitx5.android.engine.learn.LearnRecord.EnForget
import org.fcitx.fcitx5.android.engine.learn.LearnRecord.Forget
import org.fcitx.fcitx5.android.engine.learn.LearnRecord.ImportBatch
import org.fcitx.fcitx5.android.engine.learn.LearnRecord.ImportUndo
import org.fcitx.fcitx5.android.engine.learn.LearnRecord.Imported
import org.fcitx.fcitx5.android.engine.learn.LearnRecord.MineRow
import org.fcitx.fcitx5.android.engine.learn.LearnRecord.NoPredict
import org.fcitx.fcitx5.android.engine.learn.LearnRecord.PhraseForget
import org.fcitx.fcitx5.android.engine.learn.LearnRecord.Pin
import org.fcitx.fcitx5.android.engine.learn.LearnRecord.TableBlock
import org.fcitx.fcitx5.android.engine.learn.LearnRecord.TableForget
import org.fcitx.fcitx5.android.engine.learn.LearnRecord.TableOrderReset
import org.fcitx.fcitx5.android.engine.learn.LearnRecord.TableWordRow
import org.fcitx.fcitx5.android.engine.learn.LearnRecord.WordUseRow
import org.fcitx.fcitx5.android.engine.learn.LearnRecords
import org.fcitx.fcitx5.android.engine.learn.Mine
import org.fcitx.fcitx5.android.engine.learn.Row
import org.fcitx.fcitx5.android.engine.learn.Take
import org.fcitx.fcitx5.android.engine.learn.Word
import org.fcitx.fcitx5.android.engine.learn.Words
import org.fcitx.fcitx5.android.engine.platform.jvm.JvmFile
import org.junit.Assert.assertEquals
import org.junit.Test
import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import java.io.DataInputStream
import java.io.File
import java.nio.file.Files
import java.util.zip.CRC32
import kotlin.random.Random

/**
 * The Rust engine's golden files for the learning record's file (lib/engine-rs/parity/learn-log): sessions of
 * user acts on a [LearnLog] under a made-up clock (`session-<n>.txt`, each act's arguments carried as a record's
 * bytes), and after each act the file's length and CRC, the state's snapshot and versions (`session-<n>.tsv`),
 * then what folds at a range of cuts make of the last file. `-Pparity.record=true` writes them anew.
 */
class LearnLogParityTest {

    @Test
    fun kotlinKeepsItsLogAsTheGoldenFilesSay() {
        val dir = File(System.getProperty("parity.dir") ?: "../engine-rs/parity", "learn-log")
        if (System.getProperty("parity.record") == "true") record(dir)
        for (n in 0 until SESSIONS) {
            val expected = File(dir, "session-$n.tsv").readText()
            val actual = run(File(dir, "session-$n.txt").readLines().filter { it.isNotEmpty() })
            val (e, a) = expected.lines() to actual.lines()
            val at = (0 until maxOf(e.size, a.size)).firstOrNull { e.getOrNull(it) != a.getOrNull(it) }
            assertEquals("session-$n line ${at?.plus(1)}", e.getOrNull(at ?: 0), a.getOrNull(at ?: 0))
        }
    }

    private fun record(dir: File) {
        dir.mkdirs()
        for (n in 0 until SESSIONS) {
            val script = Session(Random(SEED + n)).script()
            File(dir, "session-$n.txt").writeText(script.joinToString("\n", postfix = "\n"))
            File(dir, "session-$n.tsv").writeText(run(script))
        }
    }

    /** A user's acts over a few weeks: commits, takings back, pins and forgets, English, imports, the clock set wrong and right. */
    private class Session(private val random: Random) {
        private val out = ArrayList<String>()
        private var batch = 0

        private val chars = listOf(
            "你" to "ni", "好" to "hao", "我" to "wo", "们" to "men", "是" to "shi", "中" to "zhong", "国" to "guo", "人" to "ren",
            "大" to "da", "家" to "jia", "小" to "xiao", "明" to "ming", "天" to "tian", "气" to "qi", Character.toString(0x2070e) to "zi",
        )
        private val kinds = listOf(Kinds.FULL, Kinds.FULL, Kinds.shuangpin("ziranma"), Kinds.nineKeys("std"), Kinds.table("wbx"), Kinds.HANDWRITING)
        private val english = listOf("the", "hello", "world", "cat", "Paris", "don't", "naïve")
        private val prevs = listOf("", "", "我", "你好", "中国")

        private fun word(): Word {
            val picked = List(1 + random.nextInt(3)) { chars[random.nextInt(chars.size)] }
            return Word(picked.joinToString("") { it.first }, picked.joinToString(" ") { it.second })
        }

        private val pool: List<Pair<Code, List<Words>>> = List(12) {
            val kind = kinds[random.nextInt(kinds.size)]
            val words = List(1 + random.nextInt(3)) { Words(List(1 + random.nextInt(2)) { word() }) }
            Code(kind, words[0].reading.split(' ').joinToString("") { it.take(2) }) to words
        }

        private fun act(name: String, vararg records: LearnRecord) {
            out += (listOf(name) + records.map { hex(LearnRecords.encode(it)) }).joinToString(" ")
        }

        fun script(): List<String> {
            repeat(500 + random.nextInt(200)) { step() }
            return out
        }

        private fun step() {
            clock()
            val (code, words) = pool[random.nextInt(pool.size)]
            val picked = words[random.nextInt(words.size)]
            when (val n = random.nextInt(100)) {
                in 0..49 -> act("commit", commit())
                in 50..69 -> typed(n, code, picked)
                else -> other(n)
            }
        }

        private fun clock() {
            out += when (random.nextInt(200)) {
                in 0..149 -> "clock ${MINUTE * (1 + random.nextInt(20))}"
                in 150..189 -> "clock ${MINUTE * (60 + random.nextInt(600))}"
                in 190..195 -> "clock ${DAY * (1 + random.nextInt(3))}"
                196 -> "clock ${-DAY * (1 + random.nextInt(3))}"
                197 -> "zone ${HOUR * (random.nextInt(25) - 12)}"
                else -> "clock ${-MINUTE * random.nextInt(30)}"
            }
        }

        private fun typed(n: Int, code: Code, picked: Words) = when (n) {
            in 50..55 -> out += "undo ${1 + random.nextInt(3)}"
            56 -> out += "undo_recent ${1 + random.nextInt(2)}"
            in 57..59 -> act("pin", Pin(0, 0, code, picked.text, picked.reading, random.nextInt(3) > 0))
            in 60..61 -> act("forget", Forget(0, 0, picked.text))
            62 -> act("forget_phrase", PhraseForget(0, picked.text))
            63 -> act("no_predict", NoPredict(0, prevs[random.nextInt(prevs.size)], picked.text, random.nextBoolean()))
            64 -> act("event", TableBlock(0, "wbx", code.keys, picked.text, random.nextInt(3) > 0))
            65 -> act("event", TableOrderReset(0, "wbx"))
            66 -> act("event", TableForget(0, "wbx", code.keys, picked.text))
            67 -> act("table_word", TableWordRow("wbx", code.keys, picked.text, 0))
            68 -> act("drop_table_words", TableWordRow("wbx", code.keys, picked.text, 0))
            // a commit too long for a record: its rows of words alone dropped
            else -> act("commit_long", commit())
        }

        private fun other(n: Int) = when (n) {
            in 70..79 -> act("en", EnCommit(0, 0, 0, 0, 0, if (random.nextBoolean()) "" else english.random(random), english.random(random), "teh", random.nextInt(4)))
            80 -> act("en_add", EnAdd(0, english.random(random), random.nextBoolean()))
            81 -> act("en_correct", EnCorrect(0, english.random(random)))
            82 -> act("en_forget", EnForget(0, english.random(random)))
            in 83..85 -> imports()
            86 -> act("imports", ImportUndo(1 + random.nextInt(batch + 1)))
            in 87..89 -> act("absorb", *Array(1 + random.nextInt(3)) { absorbedRow() })
            90 -> out += "reopen"
            91 -> out += if (random.nextInt(4) == 0) "clear" else "rewrite_same"
            92 -> out += "drop_unwritten"
            93 -> out += "forget_long"
            else -> act("commit", commit())
        }

        private fun commit(): Commit {
            val rows = List(1 + random.nextInt(3)) {
                val (code, words) = pool[random.nextInt(pool.size)]
                var flags = listOf(Row.PICK, Row.WHOLE, Row.WHOLE, Row.WORD, Row.WHOLE or Row.WORD)[random.nextInt(5)]
                if (random.nextInt(10) < 3) flags = flags or Row.CORRECTED
                if (random.nextInt(7) == 0) flags = flags or Row.OWN_FIRST
                val origin = listOf(Row.DICTIONARY, Row.ADDED, Row.NONE)[random.nextInt(3)]
                val picked = words[random.nextInt(words.size)]
                Row(flags, code, prevs[random.nextInt(prevs.size)], picked, if (random.nextBoolean()) Row.HOW_FIRST else Row.HOW_PICKED, origin, "")
            }
            val takes = List(random.nextInt(3)) { Take("std", "${2 + random.nextInt(8)}${2 + random.nextInt(8)}", chars.random(random).second) }
            return Commit(0, 0, 0, 0, 0, rows, takes, if (random.nextInt(5) == 0) "你好" else "")
        }

        private fun imports() {
            val id = ++batch
            val words = List(1 + random.nextInt(4)) { if (random.nextInt(6) == 0) Word("坏", "huai xx") else word() }
            val records = listOf<LearnRecord>(ImportBatch(id, "list-$id.txt", 20_000, words.size)) +
                words.mapIndexed { i, w -> Imported(id, i, w.text, w.reading) }
            act("imports", *records.toTypedArray())
        }

        private fun absorbedRow(): LearnRecord {
            val w = pool.random(random).second.random(random)
            return when (random.nextInt(3)) {
                0 -> MineRow(w.text, Mine(w.reading, Mine.CONVERTED, 3, 5, 3, 20_000, 5))
                1 -> WordUseRow(w.text, w.reading, DayCounts.of(3 to 1 + random.nextInt(3)))
                else -> TableWordRow("wbx", "abc", w.text, 20_000)
            }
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
        private const val SEED = 20261203
        private const val SESSIONS = 4
        private const val MINUTE = 60_000L
        private const val HOUR = 3_600_000L
        private const val DAY = 86_400_000L
        private const val COMPACT_AT = 1500L

        private fun hex(bytes: ByteArray) = bytes.joinToString("") { "%02x".format(it) }

        private fun record(hex: String): LearnRecord {
            val bytes = ByteArray(hex.length / 2) { hex.substring(2 * it, 2 * it + 2).toInt(16).toByte() }
            return LearnRecords.Reader().decode(bytes[4], DataInputStream(ByteArrayInputStream(bytes, 5, bytes.size - 9)))!!
        }

        /** What a [LearnLog] makes of [script], a line an act, then folds of the last file. */
        fun run(script: List<String>): String {
            val dir = Files.createTempDirectory("learn-log-parity").toFile()
            try {
                return Runner(File(dir, LearnLog.FILE)).apply { script.forEach(::act) }.finish()
            } finally {
                dir.deleteRecursively()
            }
        }
    }

    private class Runner(private val file: File) {
        private val clock = Clock()
        private var errors = 0
        private var unkept = 0
        private val seqs = ArrayList<Long>()
        private val out = StringBuilder()
        private var log = open()

        private fun open() = LearnLog(JvmFile(file), clock, { errors++ }, compactAt = COMPACT_AT, unkept = { unkept++ }).also { it.open() }

        fun act(line: String) {
            val parts = line.split(' ')
            val args = parts.drop(1)
            val result = (if (parts[0] in RECORDED) recorded(parts[0], args.map(::record)) else plain(parts[0], args)) ?: "-"
            val snapshot = CRC32()
            val w = LearnRecords.SnapshotWriter({ snapshot.update(it) })
            val state = log.state
            for (row in state.snapshot(state.cut)) w.write(row)
            val bytes = if (file.exists()) file.readBytes() else ByteArray(0)
            out.append(seqs.size).append('\t').append(parts[0]).append('\t').append(result)
                .append('\t').append(bytes.size).append('\t').append(crc(bytes))
                .append('\t').append("%08x".format(snapshot.value))
                .append('\t').append(listOf(state.version, state.englishVersion, state.tableBlocksVersion, state.tableWordsVersion, state.day, state.localDay, state.lastMinute).joinToString(","))
                .append('\t').append(errors).append(',').append(unkept)
                .append('\n')
        }

        private fun last(n: String) = seqs.getOrNull(seqs.size - n.toInt()) ?: -1L

        private fun plain(name: String, args: List<String>): Any? = when (name) {
            "clock" -> clock.at += args[0].toLong()
            "zone" -> clock.zone = args[0].toLong().toInt()
            "undo" -> log.undo(last(args[0]))
            "undo_recent" -> log.undoRecent(last(args[0]))
            "reopen" -> {
                log.close()
                log = open()
                null
            }
            "clear" -> log.rewrite { _, to -> to.write(LearnRecords.FORMAT.header()); true }
            "rewrite_same" -> log.rewrite { bytes, to -> to.write(bytes); true }
            "drop_unwritten" -> log.dropUnwritten()
            // past a record's 64 KB
            "forget_long" -> log.forget("长".repeat(21_843))
            else -> error("no act $name")
        }.let { if (it is Unit) null else it }

        private fun recorded(name: String, records: List<LearnRecord>): Any? =
            (recorders[name] ?: error("no act $name"))(records).let { if (it is Unit) null else it }

        private val recorders: Map<String, (List<LearnRecord>) -> Any?> = mapOf(
            "commit" to { records -> (records[0] as Commit).let { c -> log.record(c.rows, c.takes, c.continued)?.seq?.also { seqs += it } } },
            "commit_long" to { records -> (records[0] as Commit).let { c -> log.record(c.rows + LONG, c.takes, c.continued)?.seq?.also { seqs += it } } },
            "pin" to { records -> (records[0] as Pin).let { log.pin(it.code, it.text, it.reading, it.on) } },
            "forget" to { records -> log.forget((records[0] as Forget).text) },
            "forget_phrase" to { records -> log.forgetPhrase((records[0] as PhraseForget).text) },
            "no_predict" to { records -> (records[0] as NoPredict).let { log.noPredict(it.prev, it.text, it.on) } },
            "event" to { records -> log.event { minute, _ -> stamped(records[0], minute) } },
            "table_word" to { records -> (records[0] as TableWordRow).let { log.rememberTableWord(it.im, it.code, it.text) } },
            "drop_table_words" to { records -> log.dropTableWords(records.map { it as TableWordRow }) },
            "en" to { records -> (records[0] as EnCommit).let { c -> log.recordEnglish(c.prev, c.word, c.typed, c.how)?.seq?.also { seqs += it } } },
            "en_add" to { records -> (records[0] as EnAdd).let { log.addEnglish(it.word, it.on) } },
            "en_correct" to { records -> log.correctEnglish((records[0] as EnCorrect).word) },
            "en_forget" to { records -> log.forgetEnglish((records[0] as EnForget).word) },
            "imports" to { records -> log.imports(records) },
            "absorb" to { records -> log.absorb(records) },
        )

        private fun stamped(r: LearnRecord, minute: Int) = when (r) {
            is TableBlock -> r.copy(minute = minute)
            is TableOrderReset -> r.copy(minute = minute)
            is TableForget -> r.copy(minute = minute)
            else -> error("no event $r")
        }

        fun finish(): String {
            log.close()
            val bytes = file.readBytes()
            val last = LearnLog.replay(bytes).lastMinute
            for (cut in (last - 2 * LearnClock.DAY_MINUTES)..(last + 1) step 37) {
                val folded = ByteArrayOutputStream()
                val did = LearnLog.fold(bytes, cut, folded)
                out.append("fold\t").append(cut).append('\t').append(did).append('\t').append(crc(folded.toByteArray())).append('\n')
            }
            return out.toString()
        }

        private fun crc(bytes: ByteArray) = "%08x".format(CRC32().apply { update(bytes) }.value)

        companion object {
            private val LONG = List(3) { Row(Row.WORD, Code(Kinds.FULL, "x"), "", Words.of("字".repeat(10_000), ""), Row.HOW_FIRST, Row.NONE, "") }
            private val RECORDED = setOf(
                "commit", "commit_long", "pin", "forget", "forget_phrase", "no_predict", "event", "table_word", "drop_table_words",
                "en", "en_add", "en_correct", "en_forget", "imports", "absorb",
            )
        }
    }
}
