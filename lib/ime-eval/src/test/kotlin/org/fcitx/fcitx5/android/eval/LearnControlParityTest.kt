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
import org.fcitx.fcitx5.android.engine.learn.LearnRecord.EnCommit
import org.fcitx.fcitx5.android.engine.learn.LearnRecord.Forget
import org.fcitx.fcitx5.android.engine.learn.LearnRecord.ImportBatch
import org.fcitx.fcitx5.android.engine.learn.LearnRecord.Imported
import org.fcitx.fcitx5.android.engine.learn.LearnRecord.MineRow
import org.fcitx.fcitx5.android.engine.learn.LearnRecord.NoPredict
import org.fcitx.fcitx5.android.engine.learn.LearnRecord.Pin
import org.fcitx.fcitx5.android.engine.learn.LearnRecord.TableBlock
import org.fcitx.fcitx5.android.engine.learn.LearnRecord.TableWordRow
import org.fcitx.fcitx5.android.engine.learn.LearnRecord.WordUseRow
import org.fcitx.fcitx5.android.engine.learn.LearnRecords
import org.fcitx.fcitx5.android.engine.learn.Mine
import org.fcitx.fcitx5.android.engine.learn.Row
import org.fcitx.fcitx5.android.engine.learn.Take
import org.fcitx.fcitx5.android.engine.learn.Word
import org.fcitx.fcitx5.android.engine.learn.Words
import org.fcitx.fcitx5.android.engine.learn.control.LearningControl
import org.fcitx.fcitx5.android.engine.learn.control.LearningOp
import org.fcitx.fcitx5.android.engine.platform.jvm.JvmFile
import org.fcitx.fcitx5.android.engine.platform.jvm.JvmFiles
import org.junit.Assert.assertEquals
import org.junit.Test
import java.io.ByteArrayInputStream
import java.io.DataInputStream
import java.io.File
import java.nio.file.Files
import java.util.zip.CRC32
import kotlin.random.Random

/**
 * The Rust engine's golden files for the user's controls over the learning record (lib/engine-rs/parity/learn-control):
 * sessions of typing on a [LearnLog] under a made-up clock with a [LearningControl] attached (`session-<n>.txt`, each
 * act's arguments carried as a record's bytes): acts made undoable and taken back, 清掉最近 over each span,
 * 清空学到的 in part and whole, the older builds' files made, set aside by a killed clear and dropped; after each act
 * the file's length and CRC, the state's snapshot and versions, and which of those files are there
 * (`session-<n>.tsv`). `-Pparity.record=true` writes them anew.
 */
class LearnControlParityTest {

    @Test
    fun kotlinControlsItsLogAsTheGoldenFilesSay() {
        val dir = File(System.getProperty("parity.dir") ?: "../engine-rs/parity", "learn-control")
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

    /** A user's typing over some days, with the long-press acts, 撤销 and the clears among it. */
    private class Session(private val random: Random) {
        private val out = ArrayList<String>()
        private var batch = 0

        private val chars = listOf(
            "你" to "ni", "好" to "hao", "我" to "wo", "们" to "men", "是" to "shi", "中" to "zhong", "国" to "guo",
            "大" to "da", "家" to "jia", "小" to "xiao", "明" to "ming", Character.toString(0x2070e) to "zi",
        )
        private val kinds = listOf(Kinds.FULL, Kinds.FULL, Kinds.shuangpin("ziranma"), Kinds.table("wbx"), Kinds.table("wbx"), Kinds.HANDWRITING)
        private val english = listOf("the", "hello", "world", "Paris", "naïve")
        private val prevs = listOf("", "", "我", "你好")

        private fun word(): Word {
            val picked = List(1 + random.nextInt(3)) { chars[random.nextInt(chars.size)] }
            return Word(picked.joinToString("") { it.first }, picked.joinToString(" ") { it.second })
        }

        private val pool: List<Pair<Code, List<Words>>> = List(10) {
            val kind = kinds[random.nextInt(kinds.size)]
            val words = List(1 + random.nextInt(3)) { Words(List(1 + random.nextInt(2)) { word() }) }
            Code(kind, words[0].reading.split(' ').joinToString("") { it.take(2) }) to words
        }

        private fun line(name: String, vararg records: LearnRecord) =
            (listOf(name) + records.map { hex(LearnRecords.encode(it)) }).joinToString(" ")

        fun script(): List<String> {
            repeat(400 + random.nextInt(200)) { step() }
            return out
        }

        private fun step() {
            out += clock()
            when (random.nextInt(100)) {
                in 0..54 -> out += typed()
                in 55..69 -> {
                    val acts = List(random.nextInt(4)) { if (random.nextInt(3) == 0) typed() else act() }
                    out += "act ${acts.size}"
                    out += acts
                    // the chip's 撤销 at once: taken back by opposites, by a rewrite, or in the state alone
                    if (random.nextBoolean()) out += "take_back 1"
                }
                in 70..79 -> out += "take_back ${1 + random.nextInt(2)}"
                in 80..84 -> out += "clear_recent ${LearningOp.Span.entries.random(random)}"
                85 -> out += "clear_learned ${random.nextInt(3) == 0}"
                in 86..88 -> out += "files ${random.nextInt(64)}"
                89 -> out += "aside ${random.nextInt(64)}"
                90 -> out += "resume"
                91 -> out += "reopen"
                92 -> out += "restored"
                else -> out += "undo ${1 + random.nextInt(3)}"
            }
        }

        private fun clock() = when (random.nextInt(200)) {
            in 0..139 -> "clock ${MINUTE * (1 + random.nextInt(8))}"
            in 140..189 -> "clock ${MINUTE * (30 + random.nextInt(300))}"
            in 190..195 -> "clock ${DAY * (1 + random.nextInt(2))}"
            196 -> "zone ${HOUR * (random.nextInt(25) - 12)}"
            else -> "clock ${-MINUTE * random.nextInt(30)}"
        }

        // what a long-press writes: an opposite exists for the first three
        private fun act(): String {
            val (code, words) = pool[random.nextInt(pool.size)]
            val picked = words[random.nextInt(words.size)]
            return when (random.nextInt(6)) {
                0, 1 -> line("pin", Pin(0, 0, code, picked.text, picked.reading, random.nextInt(3) > 0))
                2 -> line("no_predict", NoPredict(0, prevs[random.nextInt(prevs.size)], picked.text, random.nextBoolean()))
                3 -> line("block", TableBlock(0, "wbx", code.keys, picked.text, random.nextInt(3) > 0))
                4 -> line("forget", Forget(0, 0, picked.text))
                else -> line("table_word", TableWordRow("wbx", code.keys, picked.text, 0))
            }
        }

        private fun typed(): String = when (random.nextInt(20)) {
            in 0..10 -> line("commit", commit())
            in 11..13 -> line("en", EnCommit(0, 0, 0, 0, 0, if (random.nextBoolean()) "" else english.random(random), english.random(random), "teh", random.nextInt(4)))
            14 -> imports()
            15 -> line("absorb", *Array(1 + random.nextInt(3)) { absorbedRow() })
            else -> act()
        }

        private fun commit(): Commit {
            val rows = List(1 + random.nextInt(3)) {
                val (code, words) = pool[random.nextInt(pool.size)]
                var flags = listOf(Row.PICK, Row.WHOLE, Row.WORD, Row.WHOLE or Row.WORD)[random.nextInt(4)]
                if (random.nextInt(10) < 3) flags = flags or Row.CORRECTED
                val origin = listOf(Row.DICTIONARY, Row.ADDED, Row.NONE)[random.nextInt(3)]
                val picked = words[random.nextInt(words.size)]
                Row(flags, code, prevs[random.nextInt(prevs.size)], picked, if (random.nextBoolean()) Row.HOW_FIRST else Row.HOW_PICKED, origin, "")
            }
            val takes = List(random.nextInt(2)) { Take("std", "${2 + random.nextInt(8)}${2 + random.nextInt(8)}", chars.random(random).second) }
            return Commit(0, 0, 0, 0, 0, rows, takes, "")
        }

        private fun imports(): String {
            val id = ++batch
            val words = List(1 + random.nextInt(3)) { word() }
            val records = listOf<LearnRecord>(ImportBatch(id, "list-$id.txt", 20_000, words.size)) +
                words.mapIndexed { i, w -> Imported(id, i, w.text, w.reading) }
            return line("imports", *records.toTypedArray())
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

    private class Runner(private val dir: File) {
        private val clock = Clock()
        private val files = JvmFiles(dir)
        private val file = File(dir, LearnLog.FILE)
        private var errors = 0
        private var inverses = 0
        private val seqs = ArrayList<Long>()
        private val tokens = ArrayList<Long>()
        private val out = StringBuilder()
        private var log = open()
        private val tables = listOf(files.file("wbx.log"))
        private val control = LearningControl(
            { log }, clock,
            legacy = { all -> LearningControl.retired(files, if (all) tables else emptyList()) },
            copies = { COPIES.map(files::file) },
            onError = { errors++ },
        ).also { it.attach(log) }

        private fun open() = LearnLog(JvmFile(file), clock, { errors++ }, compactAt = COMPACT_AT).also { it.open() }

        fun run(script: List<String>): String {
            var at = 0
            while (at < script.size) {
                val parts = script[at].split(' ')
                at++
                val result = if (parts[0] == "act") {
                    val acts = script.subList(at, at + parts[1].toInt())
                    at += acts.size
                    control.undoable({ inverses++ }) { acts.forEach { typed(it) } }.also { tokens += it }
                } else {
                    plain(parts[0], parts.getOrElse(1) { "" }) ?: typed(script[at - 1])
                }
                state(parts[0], result)
            }
            return out.toString()
        }

        private fun state(name: String, result: Any?) {
            val snapshot = CRC32()
            val w = LearnRecords.SnapshotWriter({ snapshot.update(it) })
            val state = log.state
            for (row in state.snapshot(state.cut)) w.write(row)
            val bytes = if (file.exists()) file.readBytes() else ByteArray(0)
            val there = NAMES.joinToString("") { n -> if (File(dir, n).exists()) "1" else if (File(dir, n + ".cleared").exists()) "c" else "0" }
            out.append(seqs.size).append('\t').append(name).append('\t').append(result ?: "-")
                .append('\t').append(bytes.size).append('\t').append(crc(bytes))
                .append('\t').append("%08x".format(snapshot.value))
                .append('\t').append(listOf(state.version, state.englishVersion, state.tableBlocksVersion, state.tableWordsVersion, state.day, state.cut, state.restoredMinute).joinToString(","))
                .append('\t').append(errors).append(',').append(inverses).append(',').append(there)
                .append('\n')
        }

        private fun plain(name: String, arg: String): Any? = when (name) {
            "clock" -> clock.at += arg.toLong()
            "zone" -> clock.zone = arg.toLong().toInt()
            "undo" -> log.undo(seqs.getOrNull(seqs.size - arg.toInt()) ?: -1L)
            "take_back" -> control.takeBack(tokens.getOrNull(tokens.size - arg.toInt()) ?: -1L)
            "clear_recent" -> {
                var told: Int? = null
                "${control.clearRecent(LearningOp.Span.valueOf(arg)) { told = it }}/$told"
            }
            "clear_learned" -> {
                var told: Int? = null
                "${control.clearLearned(arg.toBoolean()) { told = it }}/$told"
            }
            "files" -> NAMES.filterIndexed { i, _ -> arg.toInt() shr i and 1 == 1 }.count { File(dir, it).createNewFile() }
            "aside" -> NAMES.filterIndexed { i, _ -> arg.toInt() shr i and 1 == 1 }.count { File(dir, it).renameTo(File(dir, "$it.cleared")) }
            "resume" -> control.resumeDrop().also { control.finishDrop() }
            "reopen" -> {
                log.close()
                log = open()
                control.attach(log)
            }
            "restored" -> log.event { minute, _ -> LearnRecord.Restored(minute) }
            else -> NONE
        }.let { if (it === NONE) null else if (it == null || it is Unit) "-" else it }

        private fun typed(line: String): Any? {
            val parts = line.split(' ')
            val records = parts.drop(1).map(::decode)
            return (typers[parts[0]] ?: error("no act ${parts[0]}"))(records).let { if (it is Unit) null else it }
        }

        private val typers: Map<String, (List<LearnRecord>) -> Any?> = mapOf(
            "commit" to { records -> (records[0] as Commit).let { c -> log.record(c.rows, c.takes, c.continued)?.seq?.also { seqs += it } } },
            "en" to { records -> (records[0] as EnCommit).let { c -> log.recordEnglish(c.prev, c.word, c.typed, c.how)?.seq?.also { seqs += it } } },
            "pin" to { records -> (records[0] as Pin).let { log.pin(it.code, it.text, it.reading, it.on) } },
            "no_predict" to { records -> (records[0] as NoPredict).let { log.noPredict(it.prev, it.text, it.on) } },
            "block" to { records -> (records[0] as TableBlock).let { r -> log.event { minute, _ -> r.copy(minute = minute) } } },
            "forget" to { records -> log.forget((records[0] as Forget).text) },
            "table_word" to { records -> (records[0] as TableWordRow).let { log.rememberTableWord(it.im, it.code, it.text) } },
            "imports" to { records -> log.imports(records) },
            "absorb" to { records -> log.absorb(records) },
        )
    }

    companion object {
        private const val SEED = 20261204
        private const val SESSIONS = 3
        private const val MINUTE = 60_000L
        private const val HOUR = 3_600_000L
        private const val DAY = 86_400_000L
        private const val COMPACT_AT = 1500L
        private val NONE = Any()
        private val COPIES = listOf("learn.log.unreadable", "learn.log.unreadable.1")
        private val NAMES = listOf("pinyin.user", "english.user", "wbx.log", "wbx.log.told") + COPIES

        private fun hex(bytes: ByteArray) = bytes.joinToString("") { "%02x".format(it) }

        private fun crc(bytes: ByteArray) = "%08x".format(CRC32().apply { update(bytes) }.value)

        private fun decode(hex: String): LearnRecord {
            val bytes = ByteArray(hex.length / 2) { hex.substring(2 * it, 2 * it + 2).toInt(16).toByte() }
            return LearnRecords.Reader().decode(bytes[4], DataInputStream(ByteArrayInputStream(bytes, 5, bytes.size - 9)))!!
        }

        fun run(script: List<String>): String {
            val dir = Files.createTempDirectory("learn-control-parity").toFile()
            try {
                return Runner(dir).run(script)
            } finally {
                dir.deleteRecursively()
            }
        }
    }
}
