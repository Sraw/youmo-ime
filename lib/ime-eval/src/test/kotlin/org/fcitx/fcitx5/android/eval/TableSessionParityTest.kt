/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.eval

import org.fcitx.fcitx5.android.engine.data.CodeTable
import org.fcitx.fcitx5.android.engine.data.PinyinData
import org.fcitx.fcitx5.android.engine.session.Snapshot
import org.fcitx.fcitx5.android.engine.table.TableDictionary
import org.junit.Rule
import org.junit.Test
import java.io.File
import java.nio.ByteBuffer
import kotlin.random.Random

/**
 * The Rust table session's golden files (lib/engine-rs/parity/table-session): scripts of a typist on TableParityTest's
 * made-up tables (五笔, 仓颉, 二笔, 自然码 layouts) with the decoder's fixture as the word model and pinyin, and the
 * Kotlin session's every snapshot and answer over them ([TableSessionDump]). The scripts are made by driving the
 * session itself, so word offers are taken by their ids and the field is as the session wrote it. `cargo test`
 * holds the Rust session to them, this test the Kotlin one; `-Pparity.record=true` writes them anew.
 * contract: lib/engine-rs/parity/table-session, read by lib/engine-rs/core/tests/table_session_parity.rs; mutation cannot see it.
 */
class TableSessionParityTest {
    @get:Rule
    val golden = SameLines()

    @Test
    fun kotlinTableSessionsAnswerAsTheGoldenFilesSay() {
        val parity = File(System.getProperty("parity.dir") ?: "../engine-rs/parity")
        val dir = File(parity, "table-session")
        val data = PinyinData.load(ByteBuffer.wrap(File(parity, "fixture.data").readBytes()))
        if (System.getProperty("parity.record") == "true") record(parity, dir, data)
        for (kind in KINDS) {
            val table = table(parity, kind.name)
            val expected = File(dir, "${kind.name}.tsv").readText()
            val script = expected.lineSequence().filter { it.startsWith('@') || it.startsWith('>') || it.startsWith('?') }
                .map { if (it[0] == '>') it.substring(1) else it }
            val actual = StringBuilder().also { TableSessionDump.run(table, data, script, it) }.toString()
            golden.check("${kind.name}", expected.lines(), actual.lines())
        }
    }

    private fun table(parity: File, name: String) = TableDictionary(CodeTable.load(ByteBuffer.wrap(File(parity, "table/$name.data").readBytes())))

    private fun record(parity: File, dir: File, data: PinyinData) {
        dir.mkdirs()
        for (kind in KINDS) {
            val table = table(parity, kind.name)
            val script = Typist(kind, table, data, Random(SEED + kind.name.hashCode())).script()
            File(dir, "${kind.name}.tsv").bufferedWriter().use { TableSessionDump.run(table, data, script.asSequence(), it) }
        }
    }

    private class Kind(val name: String, val preset: String, val wildcard: Char?, val pinyinKey: Char?)

    /** A typist driving a live session: what it types next depends on what the session shows. */
    private class Typist(private val kind: Kind, private val table: TableDictionary, data: PinyinData, private val random: Random) {
        private val runner = TableSessionDump.Runner(table, data, StringBuilder())
        private val out = ArrayList<String>()
        private val field = StringBuilder()
        private var uptime = 10_000L
        private var at = 1_765_000_000_000L
        private val typed = (0 until table.size).filter { table.code(it)[0] in table.keys }
        private val texts = (0 until table.size).map(table::text)
        private val words = texts.filter { it.codePointCount(0, it.length) > 1 }.distinct()
        private val chars = texts.filter { it.codePointCount(0, it.length) == 1 }.distinct()
        private val keys = (0 until table.size).flatMap { table.code(it).toList() }.filter { it in table.keys }.distinct().sorted()

        fun script(): List<String> {
            val scenes = listOf(
                listOf("@slips off"),
                listOf("@slips -", "@opt pageSize=3"),
                listOf("@opt spacePicks=on", "@opt selectionKeys=;'", "@slips off"),
                listOf("@habits off", "@opt spacePicks=off", "@opt selectionKeys=-", "@picker on"),
                listOf("@habits on", "@opt orderByUse=on", "@phrases " + phrases(), "@emoji " + emoji(), "@wphrases " + wphrases()),
                listOf("@language off", "@opt orderByUse=off", "@opt endKeys=" + keys.take(2).joinToString("")),
                listOf("@language on", "@predictor off", "@opt endKeys=-", "@shared " + shared(), "@merged " + merged(), "@held " + chars.shuffled(random).take(4).joinToString(",")),
                listOf("@predictor on", "@saved off", "@opt autoSelect=off", "@opt topOnNext=off", "@opt hint=off", "@opt noSortInputLength=2", "@slips -4,-3"),
                listOf("@saved on", "@opt autoSelect=on", "@opt topOnNext=on", "@opt hint=on", "@opt autoSelectLength=2", "@opt noMatchAutoSelectLength=3", "@opt keyLabels=ROOTS", "@slips off"),
                listOf("@opt autoSelectLength=-1", "@opt noMatchAutoSelectLength=-1", "@lookup off", "@opt lookUpKey=off", "@shared -", "@merged -", "@held -"),
                listOf("@lookup on", "@opt lookUpKey=on", "@opt offerWords=off", "@opt matchingKey=-", "@opt sortByCodeLength=off"),
                listOf("@opt autoSelect=off", "@opt matchingKey=" + (kind.wildcard ?: "-"), "@opt sortByCodeLength=on", "@slips -4,-3"),
            )
            set("@preset ${kind.preset}")
            set("@im ${kind.name}")
            if (kind.pinyinKey != null) set("@opt pinyinKey=${kind.pinyinKey}")
            for ((n, scene) in scenes.withIndex()) {
                scene.forEach(::set)
                if (n == 3 || n == 7) set("@opt offerWords=on")
                newSession()
                repeat(STEPS) { step() }
                ask("?saved")
                ask("?state")
                ask("?told")
            }
            return out
        }

        // a setting's name and value are tab-separated, as every script line's fields
        private fun set(setting: String) {
            val line = if ('\t' in setting) setting else setting.replaceFirst(' ', '\t')
            out += line
            runner.line(line)
        }

        private fun ask(line: String) {
            out += line
            runner.line(line)
        }

        private fun newSession() {
            set("@new")
            field.setLength(0)
            act("context\t\thsy")
        }

        private fun tick() {
            uptime += listOf(40, 120, 250, 350, 900, 1200, 4000).random(random)
            set("@uptime\t$uptime")
            if (random.nextInt(6) == 0) {
                at += random.nextLong(1_000, 40_000_000)
                set("@at\t$at")
            }
        }

        private val last: Snapshot? get() = runner.last

        private fun act(line: String) {
            out += line
            runner.line(line)
            val s = runner.last ?: return
            val f = line.split('\t')
            if (s.deleteBefore > 0) drop(s.deleteBefore)
            field.append(s.commit)
            if (!s.handled) {
                when (f[0]) {
                    "key" -> field.append(SessionDump.unesc(f[1]))
                    "bs" -> drop(1)
                    "select" -> field.append(' ')
                }
            }
        }

        private fun drop(n: Int) {
            repeat(n) {
                if (field.isEmpty()) return
                val cut = if (field.length >= 2 && Character.isLowSurrogate(field.last())) 2 else 1
                field.setLength(field.length - cut)
            }
        }

        private fun composing() = last?.let { it.preedit.isNotEmpty() || it.lookingUp } == true

        private fun shown() = last?.candidates?.size ?: 0

        private fun step() {
            tick()
            val s = last
            s?.wordOffer?.let { o ->
                if (random.nextInt(4) != 0) act("shown\t${o.id}")
                if (random.nextInt(3) != 0) {
                    act("remember\t${o.id}\t${random.nextInt(o.words.size + 1)}\t${SessionDump.esc(field.toString())}")
                    last?.remembered?.let { r -> if (random.nextInt(3) == 0) act("unremember\t${SessionDump.esc(r.text)}\t${SessionDump.esc(r.code)}") }
                    return
                }
            }
            when {
                composing() -> whileComposing()
                s?.predicting == true && shown() > 0 -> whilePredicting()
                else -> idle()
            }
        }

        // one draw picks the step: the ranges are its odds, which split up would no longer read as one table
        @Suppress("CyclomaticComplexMethod")
        private fun idle() {
            when (random.nextInt(40)) {
                in 0..17 -> typeCode()
                in 18..19 -> typeKeys(randomCode())
                20 -> act("key\t${listOf("1", ",", ".", "-", "A").random(random)}")
                21 -> act("bs")
                22 -> act("bs")
                23 -> lookUpKey()
                24 -> act("lookup")
                25 -> act("context\t${SessionDump.esc(field.toString())}\th")
                26 -> act("context\t${SessionDump.esc(field.toString())}\t${listOf("h", "hc", "hx", "", "hy").random(random)}")
                27 -> act("select\t0")
                28 -> act("raw")
                29 -> { ask("?passedon"); act("key\t\\n") }
                30 -> act("reset")
                31 -> ask("?reads\t${listOf(" ", "a", "z", "1", ";", "[").random(random)}")
                32 -> ask("?props")
                33 -> act("key\t ")
                34 -> if (chars.isNotEmpty()) ask("?heldback\t${chars.random(random)}${chars.random(random)}")
                35 -> { set("@learning\t${if (random.nextBoolean()) "off" else "on"}") }
                36 -> act("drop")
                else -> typeCode()
            }
        }

        private fun whilePredicting() {
            val n = shown()
            when (random.nextInt(16)) {
                0, 1 -> act("select\t${random.nextInt(n + 1)}")
                2 -> act("pick\t${random.nextInt(n)}")
                3 -> act("next")
                4 -> act("prev")
                5 -> ask("?offers\t${random.nextInt(n)}")
                6 -> act("forget\t${random.nextInt(n)}")
                7 -> act("block\t${random.nextInt(n)}")
                8 -> ask("?why\t${random.nextInt(n)}")
                9 -> act("key\t ")
                10 -> act("bs")
                11 -> ask("?reread")
                12 -> act("pin\t0")
                else -> typeCode()
            }
        }

        // one draw picks the step: the ranges are its odds, which split up would no longer read as one table
        @Suppress("CyclomaticComplexMethod")
        private fun whileComposing() {
            val s = last ?: return
            val n = shown()
            val looking = s.lookingUp
            when (random.nextInt(30)) {
                in 0..4 -> if (looking) act("key\t${listOf("a", "i", "n", "g", "o", "u", "e", "'").random(random)}") else typeOne()
                in 5..7 -> act("select\t${if (n == 0) 0 else random.nextInt(n + 1)}")
                8 -> act("select\t0")
                9 -> if (n > 0) act("pick\t${random.nextInt(n)}") else act("bs")
                10 -> act("next")
                11 -> act("prev")
                12 -> act("bs")
                13 -> act("raw")
                14 -> if (n > 0) act("pin\t${random.nextInt(n)}") else act("bs")
                15 -> if (n > 0) act("unpin\t${random.nextInt(n)}") else act("bs")
                16 -> if (n > 0) act("block\t${random.nextInt(n)}") else act("bs")
                17 -> if (n > 0) act("forget\t${random.nextInt(n)}") else act("bs")
                18 -> if (n > 0) ask("?offers\t${random.nextInt(n)}") else ask("?offers\t0")
                19 -> if (n > 0) ask("?why\t${random.nextInt(n)}") else ask("?cand\t0\t3")
                20 -> ask("?cand\t${random.nextInt(4)}\t${1 + random.nextInt(8)}")
                21 -> act(listOf("cursor\t${random.nextInt(4)}", "step\t-1", "step\t1", "step\tmin", "step\tmax").random(random))
                22 -> act("lookup")
                23 -> ask("?handback")
                24 -> act("key\t${listOf(" ", "1", "2", ";", "'", ",", ".").random(random)}")
                25 -> act("context\t${SessionDump.esc(field.toString())}\th")
                26 -> if (looking) ask("?reading\t0") else ask("?scope\t0")
                27 -> ask("?reread")
                28 -> ask("?ends\t${listOf(" ", "a", "1").random(random)}")
                else -> typeOne()
            }
        }

        private fun typeOne() {
            val k = keys.random(random)
            key(k)
        }

        private fun key(k: Char) {
            val touch = if (random.nextInt(3) == 0) "" else touch(k)
            act(if (touch.isEmpty()) "key\t${SessionDump.esc(k.toString())}" else "key\t${SessionDump.esc(k.toString())}\t0\t-\t$touch")
        }

        private fun randomCode() = buildString { repeat(1 + random.nextInt(table.maxLength)) { append(keys.random(random)) } }

        private fun typeCode() {
            val code = table.code(typed.random(random))
            val keys = when {
                kind.wildcard != null && random.nextInt(8) == 0 -> code.toCharArray().also { it[random.nextInt(it.size)] = kind.wildcard }.concatToString()
                random.nextInt(4) == 0 -> code.take(1 + random.nextInt(code.length))
                else -> code
            }
            typeKeys(keys)
        }

        private fun typeKeys(keys: String) {
            for (k in keys) {
                key(k)
                if (random.nextInt(5) == 0) tick()
            }
        }

        private fun lookUpKey() {
            val k = kind.pinyinKey
            if (k == null) {
                act("lookup")
            } else {
                act("key\t${SessionDump.esc(k.toString())}")
            }
            val syllables = List(1 + random.nextInt(2)) { SYLLABLES.random(random) }.joinToString(if (random.nextInt(4) == 0) "'" else "")
            for (c in syllables) act("key\t$c")
        }

        // a tap's place and its neighbours, as TableParityTest makes them
        private fun touch(c: Char): String {
            val near = NEIGHBOURS[c] ?: return ""
            fun place() = (random.nextInt(-55, 56) / 100f)
            return "${place()},${place()},36.0,48.0" + near.joinToString("") { (n, x, y) -> "|$n,$x,$y,1.0,1.0" }
        }

        private fun phrases(): String {
            val lines = ArrayList<String>()
            repeat(8) {
                val code = table.code(typed.random(random)).let { it.take(1 + random.nextInt(it.length)) }
                lines += "$code,${1 + random.nextInt(4)}=${listOf("短语", "你好呀", "#\$year年", "测试").random(random)}"
            }
            lines += "${keys[0]}${keys[1]},1=开头"
            lines += "${keys[0]},-2=关掉"
            return SessionDump.esc(lines.joinToString("\n"))
        }

        private fun emoji(): String = chars.shuffled(random).take(6).joinToString(";") { "$it=😀,😁" } + ";" + words.take(2).joinToString(";") { "$it=🎉" }

        private fun wphrases(): String = chars.shuffled(random).take(3).joinToString(";") { "$it=${it}们,$it$it" }

        private fun shared(): String = (words.shuffled(random).take(6) + List(4) { chars.random(random) + chars.random(random) })
            .mapIndexed { i, t -> when (i % 4) { 1 -> "*$t"; 3 -> "!$t"; else -> t } }.joinToString(",")

        private fun merged(): String = List(8) { List(2 + random.nextInt(3)) { chars.random(random) }.joinToString("") }.joinToString(",")
    }

    private companion object {
        const val SEED = 20261203
        const val STEPS = 160
        val SYLLABLES = listOf("ni", "hao", "wo", "men", "shi", "zhong", "guo", "ren", "da", "jia", "xiang", "zi")

        val KINDS = listOf(
            Kind("wubi", "WUBI", 'z', 'z'),
            Kind("cangjie", "CANGJIE", '*', '`'),
            Kind("erbi", "ERBI", '*', '['),
            Kind("zrm", "ZIRANMA", null, null),
        )

        val NEIGHBOURS: Map<Char, List<Triple<Char, Float, Float>>> = listOf("qwertyuiop[", "asdfghjkl;'", "zxcvbnm,./").let { rows ->
            val offset = floatArrayOf(0f, 0.25f, 0.75f)
            rows.flatMapIndexed { r, row ->
                row.mapIndexed { i, c ->
                    c to rows.flatMapIndexed { r2, row2 ->
                        row2.mapIndexedNotNull { j, d ->
                            val dx = offset[r2] + j - offset[r] - i
                            if (d != c && kotlin.math.abs(r2 - r) <= 1 && kotlin.math.abs(dx) <= 1f) Triple(d, dx, (r2 - r).toFloat()) else null
                        }
                    }
                }
            }.toMap()
        }
    }
}
