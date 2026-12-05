/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.eval

import org.fcitx.fcitx5.android.engine.learn.Code
import org.fcitx.fcitx5.android.engine.learn.DayCounts
import org.fcitx.fcitx5.android.engine.learn.HabitRanker
import org.fcitx.fcitx5.android.engine.learn.Kinds
import org.fcitx.fcitx5.android.engine.learn.LearnClock
import org.fcitx.fcitx5.android.engine.learn.LearnLog
import org.fcitx.fcitx5.android.engine.learn.LearnRecord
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
import org.fcitx.fcitx5.android.engine.learn.backup.AddressData
import org.fcitx.fcitx5.android.engine.learn.backup.BackupControl
import org.fcitx.fcitx5.android.engine.learn.backup.BackupHead
import org.fcitx.fcitx5.android.engine.learn.backup.Backups
import org.fcitx.fcitx5.android.engine.learn.backup.LearnBackup
import org.fcitx.fcitx5.android.engine.learn.backup.ListedWord
import org.fcitx.fcitx5.android.engine.learn.backup.RestoreStash
import org.fcitx.fcitx5.android.engine.learn.control.BackupOp
import org.fcitx.fcitx5.android.engine.learn.control.BackupResult
import org.fcitx.fcitx5.android.engine.learn.control.LearningControl
import org.fcitx.fcitx5.android.engine.learn.control.LearningMenu
import org.fcitx.fcitx5.android.engine.learn.control.LearningOp
import org.fcitx.fcitx5.android.engine.learn.control.LearningResult
import org.fcitx.fcitx5.android.engine.learn.control.LexiconView
import org.fcitx.fcitx5.android.engine.learn.control.MenuItem
import org.fcitx.fcitx5.android.engine.learn.control.BlockScope
import org.fcitx.fcitx5.android.engine.learn.control.Why
import org.fcitx.fcitx5.android.engine.learn.control.WordKind
import org.fcitx.fcitx5.android.engine.platform.jvm.JvmFile
import org.fcitx.fcitx5.android.engine.platform.jvm.JvmFiles
import org.fcitx.fcitx5.android.engine.runtime.UserWord
import org.junit.Assert.assertEquals
import org.junit.Test
import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import java.io.DataInputStream
import java.io.File
import java.io.IOException
import java.nio.file.Files
import java.util.zip.CRC32
import kotlin.random.Random

/**
 * The Rust engine's golden files for learning's backups and the user's controls around them (lib/engine-rs/parity/learn-backup):
 * `menu.txt`, long-press menus' rows, each row's op (paged or not), ops moved to another index, and 为什么排在这's reason
 * over every tier and kind of why (`menu.tsv`); sessions of typing on a [LearnLog] file under a made-up clock with a
 * [BackupControl] over it (`session-<n>.txt`): automatic backups as the typing days pass, copies, every [BackupOp], restores of
 * this install's backups and of other installs' (an older build's, a later build's, a bare log, an export, garbled
 * and torn ones), 退回恢复前, the clears invalidating backups, backups copied in and deleted, restore stashes left and
 * taken (one resumed after a restore killed midway), install ids and the lexicon page's lists; after each act the
 * result, the log's length and CRC, the state's snapshot and versions, the lists and the files (`session-<n>.tsv`).
 * `-Pparity.record=true` writes them anew.
 */
class LearnBackupParityTest {

    @Test
    fun kotlinBacksUpItsLearningAsTheGoldenFilesSay() {
        val dir = File(System.getProperty("parity.dir") ?: "../engine-rs/parity", "learn-backup")
        if (System.getProperty("parity.record") == "true") record(dir)
        same(File(dir, "menu.tsv").readText(), menus(File(dir, "menu.txt").readLines().filter { it.isNotEmpty() }), "menu")
        for (n in 0 until SESSIONS) {
            val actual = run(File(dir, "session-$n.txt").readLines().filter { it.isNotEmpty() }, n)
            same(File(dir, "session-$n.tsv").readText(), actual, "session-$n")
        }
    }

    private fun same(expected: String, actual: String, name: String) {
        val (e, a) = expected.lines() to actual.lines()
        val at = (0 until maxOf(e.size, a.size)).firstOrNull { e.getOrNull(it) != a.getOrNull(it) }
        assertEquals("$name line ${at?.plus(1)}", e.getOrNull(at ?: 0), a.getOrNull(at ?: 0))
    }

    private fun record(dir: File) {
        dir.mkdirs()
        val menu = menuScript(Random(SEED))
        File(dir, "menu.txt").writeText(menu.joinToString("\n", postfix = "\n"))
        File(dir, "menu.tsv").writeText(menus(menu))
        for (n in 0 until SESSIONS) {
            val script = Session(Random(SEED + 1 + n)).script()
            File(dir, "session-$n.txt").writeText(script.joinToString("\n", postfix = "\n"))
            File(dir, "session-$n.tsv").writeText(run(script, n))
        }
    }

    private fun menuScript(random: Random): List<String> {
        val out = ArrayList<String>()
        for (kind in WordKind.entries) {
            repeat(6) {
                val items = MenuItem.entries.filter { random.nextInt(3) > 0 }.shuffled(random)
                out += "menu $kind ${items.joinToString(",").ifEmpty { "-" }}"
            }
        }
        for (row in LearningMenu.Row.entries) for (paged in listOf(false, true)) out += "op $row ${random.nextInt(-1, 12)} ${TEXTS.random(random)} $paged"
        for (act in ACTS) out += "at $act ${random.nextInt(10)} ${TEXTS.random(random)} ${random.nextInt(-3, 20)} ${if (random.nextBoolean()) TEXTS.random(random) else "-"}"
        val tiers = listOf("-") + HabitRanker.Tier.entries.map { it.name }
        for (tier in tiers) for (whole in listOf("-", "你好")) for (remembered in listOf(false, true)) for (long in listOf(false, true)) {
            out += whys(random, tier, whole, remembered, long)
        }
        return out
    }

    private fun whys(random: Random, tier: String, whole: String, remembered: Boolean, long: Boolean) =
        listOf("-", "none", Kinds.FULL, Kinds.PREDICTION, Kinds.table("wbx")).flatMap { code ->
            listOf(false, true).map { demoted -> "why $tier ${random.nextInt(5)} $code $whole $remembered $long $demoted" }
        }

    /** The menus' answers: rows, ops and reasons, as text both engines write alike. */
    private fun menus(script: List<String>): String {
        val out = StringBuilder()
        for (line in script) {
            val p = line.split(' ')
            val answer = when (p[0]) {
                "menu" -> {
                    val items = if (p[2] == "-") emptyList() else p[2].split(',').map(MenuItem::valueOf)
                    val menu = LearningResult.Menu("字", WordKind.valueOf(p[1]), items, null, BlockScope.EVERYWHERE)
                    LearningMenu.rows(menu).joinToString(",") { "$it/${LearningMenu.confirms(it)}" }
                }
                "op" -> LearningMenu.op(LearningMenu.Row.valueOf(p[1]), p[2].toInt(), p[3], p[4].toBoolean())?.let(::shown) ?: "null"
                "at" -> {
                    val op = act(p[1], p[2].toInt(), p[3])
                    val moved = if (p[5] == "-") op.at(p[4].toInt()) else op.at(p[4].toInt(), p[5])
                    "${shown(moved)} ${shown(LearningMenu.onCandidate(moved, true))}"
                }
                "why" -> {
                    val why = if (p[3] == "none") {
                        null
                    } else {
                        Why(
                            if (p[1] == "-") null else HabitRanker.Tier.valueOf(p[1]), p[2].toInt(),
                            if (p[3] == "-") null else Code(p[3], "ab"), if (p[4] == "-") "" else p[4], p[5].toBoolean(), p[6].toBoolean(),
                            p[7].toBoolean(),
                        )
                    }
                    LearningMenu.reason(why).name
                }
                else -> error("no menu line ${p[0]}")
            }
            out.append(line).append('\t').append(answer).append('\n')
        }
        return out.toString()
    }

    private fun act(name: String, index: Int, text: String): LearningOp.OnCandidate = when (name) {
        "Menu" -> LearningOp.Menu(index, text)
        "Delete" -> LearningOp.Delete(index, text)
        "Block" -> LearningOp.Block(index, text)
        "Pin" -> LearningOp.Pin(index, text)
        "Unpin" -> LearningOp.Unpin(index, text)
        "NoPredict" -> LearningOp.NoPredict(index, text)
        else -> LearningOp.Report(index, text)
    }

    private fun shown(op: LearningOp): String = when (op) {
        is LearningOp.OnPage -> "OnPage(${shown(op.op)})"
        is LearningOp.OnCandidate -> "${op::class.simpleName}:${op.index}:${op.text}"
        else -> error("not a candidate's op: $op")
    }

    /** A user's typing over some weeks, with what the settings do to the backups among it. */
    private class Session(private val random: Random) {
        private val out = ArrayList<String>()
        private val typing = Typing(random)
        private var at = START
        private var slots = 0

        // the slots of records, not text: torn or garbled text would be read as GB18030, which the Rust harness has not
        private val records = ArrayList<Int>()

        fun script(): List<String> {
            repeat(400 + random.nextInt(150)) { step() }
            return out
        }

        private fun slot(bytes: ByteArray, recorded: Boolean = true) {
            out += "slot ${hex(bytes)}"
            if (recorded) records += slots
            slots++
        }

        private fun anySlot() = if (slots == 0) 0 else random.nextInt(slots)

        // one draw picks the step: the ranges are its odds, which split up would no longer read as one table
        @Suppress("CyclomaticComplexMethod")
        private fun step() {
            out += clock()
            when (random.nextInt(200)) {
                in 0..99 -> out += typing.typed()
                in 100..109 -> out += listOp()
                in 110..114 -> {
                    out += "copy"
                    records += slots++
                }
                in 115..119 -> slot(otherBackup())
                120 -> slot(olderBackup())
                121 -> slot(laterBackup())
                122 -> slot(bareLog())
                123, 124 -> {
                    // text, restored as an export's import or refused, at once or later
                    slot(if (random.nextInt(4) == 0) "not a backup at all\n".toByteArray() else export(), false)
                    if (random.nextInt(3) > 0) out += "${if (random.nextInt(3) == 0) "peek" else "restore"} ${slots - 1}"
                }
                in 125..127 -> if (records.isNotEmpty()) {
                    out += "torn ${records.random(random)} ${random.nextInt(40)}"
                    records += slots++
                }
                in 128..130 -> if (records.isNotEmpty()) {
                    out += "garbled ${records.random(random)} ${random.nextInt(1 shl 20)} ${1 + random.nextInt(255)}"
                    records += slots++
                }
                in 131..133 -> if (slots > 0) out += "peek ${anySlot()}"
                in 134..143 -> if (slots > 0) out += "restore ${anySlot()}"
                in 144..147 -> out += "kept"
                in 148..150 -> out += "restore_kept ${random.nextInt(-3, 4)}"
                in 151..153 -> out += "delete ${random.nextInt(-3, 4)}"
                in 154..157 -> out += "revert"
                158 -> out += "auto ${random.nextInt(4) > 0}"
                in 159..162 -> out += "clear_recent ${LearningOp.Span.entries.random(random)}"
                163 -> out += "clear_learned ${random.nextInt(3) == 0}"
                164 -> out += "claim"
                165 -> out += "reopen"
                in 166..167 -> if (slots > 0) out += "put_kept ${anySlot()} ${listOf("copied-${random.nextInt(4)}.fxlb", "notes.fxlb", "x.txt").random(random)}"
                in 168..171 -> stash()
                in 172..174 -> out += "take_stashes"
                175 -> out += "half_restore"
                in 176..180 -> out += "lexicon"
                181 -> out += "install ${listOf("missing", "valid", "garbled", "padded").random(random)}"
                else -> out += typing.typed()
            }
        }

        private fun clock(): String {
            val step = when (random.nextInt(200)) {
                in 0..119 -> MINUTE * (1 + random.nextInt(8))
                in 120..169 -> MINUTE * (30 + random.nextInt(300))
                in 170..193 -> DAY * (1 + random.nextInt(2))
                in 194..195 -> return "zone ${HOUR * (random.nextInt(25) - 12)}"
                else -> -MINUTE * random.nextInt(30)
            }
            at += step
            return "clock $step"
        }

        private fun listOp(): String {
            val w = typing.word()
            return when (random.nextInt(6)) {
                0, 1 -> "list_add ${w.text} ${w.reading.replace(' ', '\'')}"
                2 -> "list_block ${w.text} ${w.reading.replace(' ', '\'')}"
                3 -> "list_drop ${random.nextInt(5)}"
                4 -> "voice ${random.nextInt(5)}"
                else -> "book c${random.nextInt(100)} a${random.nextInt(100)}"
            }
        }

        // another install's learning: typed on a log in memory under its own clock
        private fun learned(): LearnLog {
            val clock = Clock().also { it.at = START - random.nextLong(0, 40 * DAY) }
            val log = LearnLog(null, clock)
            repeat(10 + random.nextInt(40)) {
                clock.at += if (random.nextInt(6) == 0) DAY else MINUTE * (1 + random.nextInt(40))
                typed(log, typing.typed(), ArrayList())
            }
            return log
        }

        private fun words() = List(random.nextInt(4)) { typing.word().let { ListedWord(it.text, it.reading.replace(' ', '\'')) } }

        private fun otherBackup(): ByteArray {
            val log = learned()
            val added = words()
            val book = if (random.nextBoolean()) AddressData("c${random.nextInt(9)}", "a${random.nextInt(9)}") else null
            val voice = added.filter { random.nextBoolean() }.map { it.text }
            val head = BackupHead(at - random.nextLong(0, DAY), log.state.day, OTHERS.random(random), BackupHead.SAVED, "0.6.${random.nextInt(3)}")
            return LearnBackup.bytes(head, log.state, added, words(), book, voice)
        }

        private fun olderBackup(): ByteArray {
            val log = learned()
            return LearnBackup.bytes(BackupHead(at - DAY, log.state.day, if (random.nextBoolean()) 0L else OTHERS[0], BackupHead.SAVED, "0.4.0"), log.state, words(), words())
        }

        // a later build's: a type of the backup's range this one drops and a log type it keeps, before END
        private fun laterBackup(): ByteArray {
            val whole = otherBackup()
            val body = ByteArrayOutputStream().apply {
                write(whole, 0, whole.size - END_SIZE)
                write(LearnBackup.FORMAT.record(78.toByte()) { writeUTF("later") })
                write(LearnBackup.FORMAT.record(99.toByte()) { writeInt(random.nextInt()) })
            }
            body.write(LearnBackup.FORMAT.record(LearnBackup.END) { writeInt(body.size() + END_SIZE) })
            return body.toByteArray()
        }

        private fun bareLog(): ByteArray {
            val log = learned()
            val out = ByteArrayOutputStream()
            LearnBackup.writeLog(out, log.state)
            // commits after the snapshot, as a log has them
            val s = log.state
            repeat(random.nextInt(3)) { out.write(LearnRecords.encode(Commit(s.nextSeq + it, s.lastMinute + it, s.day, 20_400, 0, listOf(typing.row()), emptyList(), ""))) }
            return out.toByteArray()
        }

        private fun export(): ByteArray {
            val lines = ArrayList<String>()
            if (random.nextBoolean()) lines += "# youmo-words 1"
            repeat(1 + random.nextInt(4)) {
                val w = typing.word()
                lines += "${if (random.nextInt(3) == 0) "!" else ""}${w.text} ${w.reading.replace(' ', '\'')}"
            }
            if (lines.none { it.startsWith("!") || it.startsWith("#") }) lines += "!坏 huai"
            if (random.nextInt(3) == 0) lines.add(random.nextInt(lines.size + 1), "FAIL")
            return lines.joinToString("") { "$it\n" }.toByteArray()
        }

        private fun stash() {
            val time = at - MINUTE * random.nextInt(60 * 24)
            val name = if (random.nextInt(8) == 0) "x$time" else "$time"
            when (random.nextInt(4)) {
                0 -> if (slots > 0) out += "stash_backup $name ${anySlot()}" else return
                1 -> out += "stash_file $name pinyin.user ${hex(byteArrayOf(1, 2, 3))}"
                else -> {
                    val log = learned()
                    val bytes = ByteArrayOutputStream().also { LearnBackup.writeLog(it, log.state) }.toByteArray()
                    out += "stash_file $name learn.log ${hex(bytes)}"
                    val added = words()
                    out += "stash_file $name words.added ${hex(added.joinToString("") { "${it.text} ${it.code}\n" }.toByteArray())}"
                    out += "stash_file $name words.blocked ${hex(words().joinToString("") { "${it.text} ${it.code}\n" }.toByteArray())}"
                    out += "stash_file $name words.voice-always ${hex(added.filter { random.nextBoolean() }.joinToString("") { "${it.text}\n" }.toByteArray())}"
                    if (random.nextBoolean()) out += "stash_file $name words.en.blocked ${hex(listOf("the", "teh", "wrold").filter { random.nextBoolean() }.joinToString("") { "$it\n" }.toByteArray())}"
                }
            }
        }
    }

    /** What typing writes, as script lines carrying each act's arguments as a record's bytes. */
    private class Typing(private val random: Random) {
        private var batch = 0
        private val chars = listOf(
            "你" to "ni", "好" to "hao", "我" to "wo", "们" to "men", "是" to "shi", "中" to "zhong", "国" to "guo",
            "大" to "da", "家" to "jia", "小" to "xiao", "明" to "ming", Character.toString(0x2070e) to "zi",
        )
        private val kinds = listOf(Kinds.FULL, Kinds.FULL, Kinds.shuangpin("ziranma"), Kinds.table("wbx"), Kinds.table("wbx"), Kinds.HANDWRITING)
        private val english = listOf("the", "hello", "world", "Paris", "naïve")
        private val prevs = listOf("", "", "我", "你好")

        fun word(): Word {
            val picked = List(1 + random.nextInt(3)) { chars[random.nextInt(chars.size)] }
            return Word(picked.joinToString("") { it.first }, picked.joinToString(" ") { it.second })
        }

        private val pool: List<Pair<Code, List<Words>>> = List(10) {
            val kind = kinds[random.nextInt(kinds.size)]
            val words = List(1 + random.nextInt(3)) { Words(List(1 + random.nextInt(2)) { word() }) }
            Code(kind, words[0].reading.split(' ').joinToString("") { it.take(2) }) to words
        }

        private fun line(name: String, vararg records: LearnRecord) = (listOf(name) + records.map { hex(LearnRecords.encode(it)) }).joinToString(" ")

        fun typed(): String = when (random.nextInt(20)) {
            in 0..11 -> line("commit", commit())
            in 12..13 -> line("en", EnCommit(0, 0, 0, 0, 0, if (random.nextBoolean()) "" else english.random(random), english.random(random), "teh", random.nextInt(4)))
            14 -> imports()
            15 -> line("absorb", *Array(1 + random.nextInt(3)) { absorbedRow() })
            else -> act()
        }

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

        fun row(): Row {
            val (code, words) = pool[random.nextInt(pool.size)]
            var flags = listOf(Row.PICK, Row.WHOLE, Row.WORD, Row.WHOLE or Row.WORD)[random.nextInt(4)]
            if (random.nextInt(10) < 3) flags = flags or Row.CORRECTED
            val origin = listOf(Row.DICTIONARY, Row.ADDED, Row.NONE)[random.nextInt(3)]
            val picked = words[random.nextInt(words.size)]
            return Row(flags, code, prevs[random.nextInt(prevs.size)], picked, if (random.nextBoolean()) Row.HOW_FIRST else Row.HOW_PICKED, origin, "")
        }

        private fun commit(): Commit {
            val rows = List(1 + random.nextInt(3)) { row() }
            val takes = List(random.nextInt(2)) { Take("std", "${2 + random.nextInt(8)}${2 + random.nextInt(8)}", chars.random(random).second) }
            return Commit(0, 0, 0, 0, 0, rows, takes, "")
        }

        private fun imports(): String {
            val id = ++batch
            val words = List(1 + random.nextInt(3)) { word() }
            val records = listOf<LearnRecord>(ImportBatch(id, "list-$id.txt", 20_000 + random.nextInt(3), words.size)) +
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
        var at = START
        var zone = 8 * HOUR.toInt()

        override fun now() = at

        override fun offset(at: Long) = zone
    }

    private class Runner(private val root: File, session: Int) {
        private val clock = Clock()
        private val user = File(root, "user").apply { mkdirs() }
        private val files = JvmFiles(user)
        private val file = File(user, LearnLog.FILE)
        private var errors = 0
        private val seqs = ArrayList<Long>()
        private val out = StringBuilder()
        private val slots = ArrayList<ByteArray>()
        private val added = ArrayList<ListedWord>()
        private val blocked = ArrayList<ListedWord>()
        private val voice = ArrayList<String>()
        private var book: AddressData? = null
        private var installs = 0
        private var log = open()
        private val control = LearningControl({ log }, clock, onError = { errors++ }).also { it.attach(log) }
        private val backups = BackupControl(
            Backups(files.dir(Backups.DIR), INSTALL, { errors++ }, null, clock),
            clock,
            "0.7.0",
            state = { log.state },
            lists = { added.toList() to blocked.toList() },
            rewrite = { t -> log.rewrite(t) },
            addLists = { a, b ->
                a.filterTo(added) { it !in added }
                b.filterTo(blocked) { it !in blocked }
            },
            removeLists = { a, b ->
                added.removeAll(a.toSet())
                blocked.removeAll(b.toSet())
            },
            importLines = { lines -> import(lines) },
            logBytes = if (session % 2 == 0) ({ file.takeIf { it.exists() }?.readBytes() }) else null,
            addresses = { book },
            putAddresses = { data, merge -> book = book?.takeIf { merge }?.let { AddressData(it.counts + "+" + data.counts, it.addresses + "+" + data.addresses) } ?: data },
            voiceAlways = { voice.filterTo(LinkedHashSet()) { t -> added.any { it.text == t } } },
            putVoiceAlways = { texts, merge ->
                val next = LinkedHashSet<String>()
                if (merge) next += voice
                texts.filterTo(next) { t -> added.any { it.text == t } }
                voice.clear()
                voice += next
            },
        ).also { it.claim(log) }

        private fun open() = LearnLog(JvmFile(file), clock, { errors++ }, compactAt = COMPACT_AT).also { it.open() }

        private fun import(lines: Sequence<String>) {
            for (raw in lines) {
                val line = raw.trim()
                if (line.isEmpty() || line.startsWith("#")) continue
                if (line == "FAIL") throw IOException("import failed")
                val blocks = line.startsWith("!")
                val fields = line.removePrefix("!").split(' ')
                if (fields.size != 2) throw IOException("an unreadable line")
                val w = ListedWord(fields[0], fields[1])
                if (blocks) { if (w !in blocked) blocked += w } else if (w !in added) added += w
            }
        }

        fun run(script: List<String>): String {
            for (line in script) {
                val parts = line.split(' ')
                val result = plain(parts) ?: typed(log, line, seqs).also { if (parts[0] == "commit" && it != "-") backups.afterCommit() }
                state(parts[0], result)
            }
            return out.toString()
        }

        private fun state(name: String, result: String) {
            val snapshot = CRC32()
            val w = LearnRecords.SnapshotWriter({ snapshot.update(it) })
            val state = log.state
            for (row in state.snapshot(state.cut)) w.write(row)
            val bytes = if (file.exists()) file.readBytes() else ByteArray(0)
            val lists = listOf(added.joinToString(",") { it.line(false) }, blocked.joinToString(",") { it.line(true) }, voice.joinToString(","), book?.let { "${it.counts}/${it.addresses}" } ?: "-")
            out.append(seqs.size).append('\t').append(name).append('\t').append(result)
                .append('\t').append(bytes.size).append('\t').append(crc(bytes))
                .append('\t').append("%08x".format(snapshot.value))
                .append('\t').append(listOf(state.version, state.englishVersion, state.tableBlocksVersion, state.tableWordsVersion, state.day, state.cut, state.restoredMinute, state.lastMinute, state.nextSeq).joinToString(","))
                .append('\t').append(lists.joinToString("|"))
                .append('\t').append(tree(user, ""))
                .append('\t').append(errors)
                .append('\n')
        }

        // every file under [dir] but the log, with its length and CRC
        private fun tree(dir: File, prefix: String): String = (dir.list()?.sorted() ?: emptyList()).filter { prefix.isNotEmpty() || it != LearnLog.FILE }.joinToString(";") { name ->
            val f = File(dir, name)
            if (f.isDirectory) "$prefix$name/[${tree(f, "")}]" else "$prefix$name:${f.length()}:${crc(f.readBytes())}"
        }

        private fun kept(i: Int): String = when (i) {
            -1 -> Backups.BEFORE_RESTORE
            -2 -> "a/b.fxlb"
            -3 -> "nope.fxlb"
            else -> backups.backups.list().let { if (it.isEmpty()) "none.fxlb" else it[i % it.size].name }
        }

        private fun plain(p: List<String>): String? = plains[p[0]]?.invoke(p)

        private val plains: Map<String, (List<String>) -> String> = mapOf(
            "clock" to { p -> "-".also { clock.at += p[1].toLong() } },
            "zone" to { p -> "-".also { clock.zone = p[1].toLong().toInt() } },
            "slot" to { p -> "${slots.size}".also { slots += unhex(p[1]) } },
            "copy" to { _ -> backups.run(BackupOp.Copy).let { r -> slots += r.bytes ?: ByteArray(0); shown(r) } },
            "torn" to { p -> slots[p[1].toInt()].let { b -> slots += b.copyOf(maxOf(0, b.size - 1 - p[2].toInt() * maxOf(1, b.size / 40))); "${slots.last().size}" } },
            "garbled" to { p ->
                slots[p[1].toInt()].copyOf().let { b ->
                    if (b.size > 8) {
                        val at = 8 + p[2].toInt() % (b.size - 8)
                        b[at] = (b[at].toInt() xor p[3].toInt()).toByte()
                    }
                    slots += b
                    "${b.size}"
                }
            },
            "peek" to { p -> shown(backups.run(BackupOp.Peek(slots[p[1].toInt()]))) },
            "restore" to { p -> shown(backups.run(BackupOp.Restore(slots[p[1].toInt()]))) },
            "kept" to { _ -> shown(backups.run(BackupOp.Kept)) },
            "restore_kept" to { p -> shown(backups.run(BackupOp.RestoreKept(kept(p[1].toInt())))) },
            "delete" to { p -> shown(backups.run(BackupOp.Delete(kept(p[1].toInt())))) },
            "revert" to { _ -> shown(backups.run(BackupOp.Revert)) },
            "auto" to { p -> shown(backups.run(BackupOp.SetAuto(p[1].toBoolean()))) },
            "clear_recent" to { p ->
                var told: Int? = null
                val cut = try {
                    control.clearRecent(LearningOp.Span.valueOf(p[1])) { told = it; backups.invalidate(it) }?.toString()
                } catch (_: IOException) {
                    errors++
                    "failed"
                }
                if (cut != null) backups.saveIfOn()
                "$cut/$told"
            },
            "clear_learned" to { p ->
                var told: Int? = null
                val all = p[1].toBoolean()
                val done = try {
                    control.clearLearned(all) { told = it; backups.invalidate(it) }.toString()
                } catch (_: IOException) {
                    errors++
                    "failed"
                }
                if (done == "true" && all) {
                    added.clear()
                    blocked.clear()
                    voice.clear()
                }
                if (done != "false") backups.saveIfOn()
                "$done/$told"
            },
            "claim" to { _ -> "-".also { backups.claim(log) } },
            "reopen" to { _ ->
                log.close()
                log = open()
                control.attach(log)
                backups.claim(log)
                "-"
            },
            "list_add" to { p -> ListedWord(p[1], p[2]).let { w -> (w !in added && added.add(w)).toString() } },
            "list_block" to { p -> ListedWord(p[1], p[2]).let { w -> (w !in blocked && blocked.add(w)).toString() } },
            "list_drop" to { p -> if (added.isEmpty()) "-" else added.removeAt(p[1].toInt() % added.size).line(false) },
            "voice" to { p -> if (added.isEmpty()) "-" else added[p[1].toInt() % added.size].text.let { t -> if (voice.remove(t)) "off" else "on".also { voice += t } } },
            "book" to { p -> "-".also { book = AddressData(p[1], p[2]) } },
            "put_kept" to { p -> "-".also { File(user, "${Backups.DIR}/${p[2]}").apply { parentFile.mkdirs() }.writeBytes(slots[p[1].toInt()]) } },
            "stash_backup" to { p -> "-".also { File(user, "${RestoreStash.DIR}/${p[1]}/${RestoreStash.BACKUP}").apply { parentFile.mkdirs() }.writeBytes(slots[p[2].toInt()]) } },
            "stash_file" to { p -> "-".also { File(user, "${RestoreStash.DIR}/${p[1]}/${p[2]}").apply { parentFile.mkdirs() }.writeBytes(unhex(p[3])) } },
            "take_stashes" to { _ -> takeStashes() },
            "half_restore" to { _ ->
                try {
                    // a restore killed once its copy for 退回恢复前 was saved
                    backups.backups.saveBeforeRestore(backups.bytes(BackupHead.BEFORE_RESTORE))
                    "-"
                } catch (_: IOException) {
                    "failed"
                }
            },
            "lexicon" to { _ -> lexicon() },
            "install" to { p -> install(p[1]) },
        )

        // StashIntake.takeAll, as the engine's start runs it
        private fun takeStashes(): String {
            val root = files.dir(RestoreStash.DIR).takeIf { it.exists() } ?: return "none"
            val done = ArrayList<String>()
            for ((dir, time) in RestoreStash.pending(root)) {
                val backup = try {
                    RestoreStash.read(dir) { errors++ }
                } catch (_: IOException) {
                    errors++
                    RestoreStash.setAside(files, dir)
                    done += "$time:aside"
                    continue
                }
                try {
                    backups.restore(backup, since = time)
                } catch (_: IOException) {
                    // it and later ones wait for the next start, in order
                    errors++
                    done += "$time:wait"
                    return done.joinToString(",")
                }
                dir.deleteAll()
                done += "$time:merged"
            }
            if (root.files().isEmpty() && root.dirs().isEmpty()) root.delete()
            return done.joinToString(",").ifEmpty { "-" }
        }

        private fun lexicon(): String {
            val state = log.state
            val words = ArrayList<UserWord>()
            added.mapTo(words) { UserWord(it.text, it.code, UserWord.Kind.ADDED) }
            blocked.mapTo(words) { UserWord(it.text, it.code, UserWord.Kind.BLOCKED) }
            state.mine.keys.sorted().mapTo(words) { UserWord(it, state.mine.getValue(it).reading, UserWord.Kind.LEARNED) }
            state.tableWords.keys.mapTo(words) { (im, code, text) -> UserWord(text, code, UserWord.Kind.LEARNED, table = im) }
            words += UserWord("无名", "wu ming", UserWord.Kind.LEARNED)
            val dated = LexiconView.dated(state, words)
            val shown = dated.joinToString(",") { "${it.text}:${it.kind}:${it.lastUsed}:${it.idle}:${it.order}" }
            val arranged = listOf(false to false, true to false, false to true, true to true).joinToString(";") { (recent, unused) ->
                LexiconView.arrange(dated, recent, unused).joinToString(",") { it.text }
            }
            return "$shown;;$arranged"
        }

        private fun install(variant: String): String {
            val f = File(root, "install-${installs++}")
            when (variant) {
                "valid" -> f.writeText("1234567890123")
                "padded" -> f.writeText("  -42\n")
                "garbled" -> f.writeText("12ab")
            }
            val id = Backups.installId(JvmFile(f)) { errors++ }
            if (variant == "valid" || variant == "padded") return "$id"
            return "new:${id != 0L}:${f.readText().trim().toLongOrNull() == id}"
        }
    }

    companion object {
        private const val SEED = 20261206
        private const val SESSIONS = 3
        private const val MINUTE = 60_000L
        private const val HOUR = 3_600_000L
        private const val DAY = 86_400_000L
        private const val START = 1_765_000_000_000L
        private const val COMPACT_AT = 4000L
        private const val INSTALL = 4_242_424_242L
        private const val END_SIZE = 4 + 1 + 4 + 4
        private val OTHERS = listOf(777L, 31_337L, INSTALL)
        private val TEXTS = listOf("你好", "我们", "中国", "x", Character.toString(0x2070e))
        private val ACTS = listOf("Menu", "Delete", "Block", "Pin", "Unpin", "NoPredict", "Report")

        private fun hex(bytes: ByteArray) = bytes.joinToString("") { "%02x".format(it) }

        private fun unhex(hex: String) = ByteArray(hex.length / 2) { hex.substring(2 * it, 2 * it + 2).toInt(16).toByte() }

        private fun crc(bytes: ByteArray) = "%08x".format(CRC32().apply { update(bytes) }.value)

        private fun decode(hex: String): LearnRecord {
            val bytes = unhex(hex)
            return LearnRecords.Reader().decode(bytes[4], DataInputStream(ByteArrayInputStream(bytes, 5, bytes.size - 9)))!!
        }

        private fun head(h: BackupHead?) = h?.let { "${it.time}/${it.day}/${it.installId}/${it.kind}/${it.version}" } ?: "-"

        fun shown(r: BackupResult): String {
            val kept = r.backups.joinToString(";") { "${it.name},${head(it.head)},${it.own},${it.size}" }
            val bytes = r.bytes?.let { "${it.size}/${crc(it)}" } ?: "-"
            return "ok=${r.ok} kept=[$kept] revert=${r.canRevert} head=${head(r.head)} own=${r.own} bytes=$bytes error=${r.error}"
        }

        /** Does a typed act's line on [log]: its seq, or "-". */
        fun typed(log: LearnLog, line: String, seqs: MutableList<Long>): String {
            val parts = line.split(' ')
            val records = parts.drop(1).map(::decode)
            val result = (TYPED[parts[0]] ?: error("no act ${parts[0]}"))(log, records, seqs)
            return if (result == null || result is Unit) "-" else result.toString()
        }

        private val TYPED: Map<String, (LearnLog, List<LearnRecord>, MutableList<Long>) -> Any?> = mapOf(
            "commit" to { log, records, seqs -> (records[0] as Commit).let { c -> log.record(c.rows, c.takes, c.continued)?.seq?.also { seqs += it } } },
            "en" to { log, records, seqs -> (records[0] as EnCommit).let { c -> log.recordEnglish(c.prev, c.word, c.typed, c.how)?.seq?.also { seqs += it } } },
            "pin" to { log, records, _ -> (records[0] as Pin).let { log.pin(it.code, it.text, it.reading, it.on) } },
            "no_predict" to { log, records, _ -> (records[0] as NoPredict).let { log.noPredict(it.prev, it.text, it.on) } },
            "block" to { log, records, _ -> (records[0] as TableBlock).let { r -> log.event { minute, _ -> r.copy(minute = minute) } } },
            "forget" to { log, records, _ -> log.forget((records[0] as Forget).text) },
            "table_word" to { log, records, _ -> (records[0] as TableWordRow).let { log.rememberTableWord(it.im, it.code, it.text) } },
            "imports" to { log, records, _ -> log.imports(records) },
            "absorb" to { log, records, _ -> log.absorb(records) },
        )

        fun run(script: List<String>, session: Int): String {
            val dir = Files.createTempDirectory("learn-backup-parity").toFile()
            try {
                return Runner(dir, session).run(script)
            } finally {
                dir.deleteRecursively()
            }
        }
    }
}
