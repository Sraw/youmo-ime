/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.eval

import org.fcitx.fcitx5.android.engine.data.CodeTable
import org.fcitx.fcitx5.android.engine.data.PinyinData
import org.fcitx.fcitx5.android.engine.glide.GlideLayout
import org.fcitx.fcitx5.android.engine.table.TableDictionary
import org.junit.Assert.assertEquals
import org.junit.Test
import java.io.File
import java.nio.ByteBuffer
import kotlin.random.Random

/**
 * The Rust engine's golden files for glide on a Chinese input method (lib/engine-rs/parity/glide-session): the
 * Kotlin [GlideSessionDump]'s steps over the decoder's fixture, pinyin and 双拼 glides read by PinyinGlide, 五笔 and
 * 仓颉 ones by TableGlide over the table goldens' tables, which `cargo test` holds the Rust port to. This test holds
 * the Kotlin engine to them; `-Pparity.record=true` writes them anew.
 */
class GlideSessionParityTest {

    @Test
    fun kotlinGlidesAsTheGoldenFilesSay() {
        val parity = File(System.getProperty("parity.dir") ?: "../engine-rs/parity")
        val dir = File(parity, "glide-session")
        val data = PinyinData.load(ByteBuffer.wrap(File(parity, FIXTURE).readBytes()))
        if (System.getProperty("parity.record") == "true") record(dir, parity, data)
        for ((name, table) in DUMPS) {
            val dictionary = table?.let { load(parity, it) }
            val expected = File(dir, "$name.tsv").readText()
            val actual = StringBuilder().also { GlideSessionDump.run(data, dictionary, table.orEmpty(), script(expected), it) }.toString()
            val (e, a) = expected.lines() to actual.lines()
            val at = (0 until maxOf(e.size, a.size)).firstOrNull { e.getOrNull(it) != a.getOrNull(it) }
            assertEquals("$name line ${at?.plus(1)}", e.getOrNull(at ?: 0), a.getOrNull(at ?: 0))
        }
    }

    private fun load(parity: File, table: String) = TableDictionary(CodeTable.load(ByteBuffer.wrap(File(parity, "table/$table.data").readBytes())))

    private fun record(dir: File, parity: File, data: PinyinData) {
        dir.mkdirs()
        for ((name, table) in DUMPS) {
            val dictionary = table?.let { load(parity, it) }
            val made = Made(Random(SEED + name.hashCode()), data, dictionary)
            val lines = when (name) {
                "pinyin" -> made.pinyin(null)
                "shuangpin" -> made.pinyin("ZIRANMA")
                else -> made.table()
            }
            File(dir, "$name.tsv").bufferedWriter().use { GlideSessionDump.run(data, dictionary, table.orEmpty(), lines.asSequence(), it) }
        }
    }

    /** Glides over the fixture's words (a table's codes), wobbled, then what a user does next; settings in turn. */
    private class Made(private val random: Random, data: PinyinData, private val table: TableDictionary?) {
        private val spelled = StandInSession.spelled(data).entries.filter { it.key.length in 2..12 }.toList()
        private val coded = table?.let { t -> (0 until t.size).map { t.code(it) to t.text(it) }.filter { it.first.length >= 2 && it.first.all { c -> c in 'a'..'z' } } }.orEmpty()

        private fun f(v: Float) = v.toString().also { check(it.toFloat() == v) }

        // every fifth point to two places, the goldens kept small: the decoders resample a path anyway
        private fun path(keys: String): String {
            val wobble = listOf(0f, 0.1f, 0.25f, 0.4f).random(random)
            val p = GlideRun.path(keys, wobble, random, GlideLayout.QWERTY)
            val n = p.size / 2
            return (0 until n).filter { it % 5 == 0 || it == n - 1 }.flatMap { listOf(p[2 * it], p[2 * it + 1]) }
                .joinToString(",") { f(Math.round(it * 100) / 100f) }
        }

        private fun target(scheme: String?): Pair<String, String> = if (table != null) coded.random(random) else spelled.random(random).let { e ->
            val keys = if (scheme == null) e.key else e.value[0].second.split(' ').joinToString("") { s -> SessionDump.scheme(scheme).encode(org.fcitx.fcitx5.android.engine.pinyin.Syllables.id(s)) ?: s }
            keys to e.value[0].first
        }

        private fun glide(out: MutableList<String>, scheme: String?) {
            val (keys, _) = target(scheme)
            out += "glide\t${path(keys)}\t@\t0\t0\t-"
        }

        // made-up readings: the target's word first or not, a withheld one, one twice
        private fun readings(scheme: String?): String {
            val n = 1 + random.nextInt(5)
            val list = List(n) { target(scheme) }.toMutableList()
            if (random.nextInt(4) == 0) list += list[0]
            var score = -random.nextInt(8).toFloat()
            return list.joinToString(";") { (keys, word) ->
                val pinyin = if (table == null) spelled.firstOrNull { it.value.any { w -> w.first == word } }?.value?.first { w -> w.first == word }?.second.orEmpty() else ""
                "${SessionDump.esc(keys)}|${SessionDump.esc(word)}|${f(score)}|${SessionDump.esc(pinyin)}".also { score -= listOf(0f, 0.5f, 1.25f).random(random) }
            }
        }

        private fun next(out: MutableList<String>, scheme: String?) {
            when (random.nextInt(22)) {
                0, 1 -> out += "pick\t${random.nextInt(4)}"
                2 -> out += "select\t${random.nextInt(4)}"
                3, 4 -> out += "key\t "
                5 -> out += listOf("next", "prev").random(random)
                6, 7 -> out += "bs"
                8 -> out += "block\t${random.nextInt(4)}"
                9 -> out += listOf("forget\t1", "pin\t1", "unpin\t2", "forget\t0").random(random)
                10 -> out += "raw"
                11, 12, 13 -> glide(out, scheme)
                14 -> out += "glide\t${path(target(scheme).first)}\t@\t0\t0\t${readings(scheme)}"
                15 -> out += "context\t${SessionDump.esc(target(scheme).second)}\t-\t-"
                16 -> out += "key\t${"abcdefg'".random(random)}"
                17 -> out += listOf("?cand\t0\t8", "?cand\t1\t3", "?cand\t2\t20", "?offers\t1", "?offers\t0", "?why\t1", "?reading\t1", "?lookedup\t1", "?scope\t1", "?scope\t0").random(random)
                18 -> out += listOf("?reread", "?passedon", "?props", "?typed\tx", "?reads\ta", "?ends\t,").random(random)
                19 -> out += "?read\t${path(target(scheme).first)}\t@\t0\t0"
                20 -> out += "glide\t-\t-\t0\t0\t${readings(scheme)}"
                else -> out += listOf("drop", "reset", "cursor\t1").random(random)
            }
        }

        private fun run(out: MutableList<String>, scheme: String?, steps: Int) {
            repeat(steps) {
                if (random.nextInt(3) == 0) glide(out, scheme) else next(out, scheme)
                // mostly a glide's word is put in before the next
                if (random.nextInt(3) == 0) out += listOf("key\t ", "pick\t0", "pick\t1", "select\t2").random(random)
                if (random.nextInt(9) == 0) out += "?cand\t0\t10"
            }
        }

        private fun settings(out: MutableList<String>, scheme: String?) {
            val words = if (table != null) coded.shuffled(random).take(3).map { it.first } else spelled.shuffled(random).take(3).map { it.key }
            val every = listOf(
                listOf("@page\t3"), listOf("@hints\ton", "@labels\ton"), listOf("@total\toff"), listOf("@readings\t1"), listOf("@readings\t7"),
                listOf("@typed\tletter"), listOf("@between\tpick\t0"), listOf("@between\tkey\t'"),
                listOf("@withheld\t${List(4) { target(scheme).second }.joinToString(",") { SessionDump.esc(it) }}"),
                listOf("@blockother\toff"), listOf("@user\toff"),
                listOf("@predict\t${List(3) { target(scheme).second }.joinToString(",") { SessionDump.esc(it) }}"),
                // a code whose candidates lack the glide's word, or none at all (空码)
                listOf("@words\t${words[0]}\t-", "@words\t${words[1]}\t${SessionDump.esc(target(scheme).second)}"),
            )
            for (s in every) {
                out += s
                out += "@new"
                run(out, scheme, 30)
                out += listOf("@page\t5", "@hints\toff", "@labels\toff", "@total\ton", "@readings\t3", "@typed\tkey", "@withheld\t-", "@blockother\ton", "@user\ton", "@predict\t-")
                if (s[0].startsWith("@between")) out += if (table != null) "@between\tpick\t0" else "@between\tkey\t'"
            }
        }

        // learning: picks counted move the next glide's readings, an undo takes them back; blocks hide words
        private fun learning(out: MutableList<String>, scheme: String?) {
            out += "@new"
            repeat(25) {
                val (keys, _) = target(scheme)
                val p = path(keys)
                out += "?read\t$p\t@\t0\t0"
                out += "glide\t$p\t@\t0\t0\t-"
                out += "pick\t${random.nextInt(3)}"
                if (random.nextInt(3) == 0) out += "@undo"
                if (random.nextInt(4) == 0 && table == null) spelled.random(random).let { e -> out += "@block\t${SessionDump.esc(e.value[0].first)}\t${e.value[0].second.replace(' ', '\'')}" }
                out += "?read\t$p\t@\t0\t0"
                out += "@at\t${1_765_000_000_000L + it * 3_600_000L}"
            }
            out += "@learning\toff"
            run(out, scheme, 20)
            out += "@learning\ton"
        }

        fun pinyin(scheme: String?): List<String> {
            val out = ArrayList<String>()
            out += "@mode\tpinyin"
            out += "@spelling\t${scheme ?: "full"}"
            out += "@new"
            run(out, scheme, if (scheme == null) 300 else 150)
            settings(out, scheme)
            learning(out, scheme)
            return out
        }

        fun table(): List<String> {
            val out = ArrayList<String>()
            out += "@mode\ttable"
            out += "@between\tpick\t0"
            out += "@new"
            run(out, null, 200)
            settings(out, null)
            learning(out, null)
            return out
        }
    }

    companion object {
        const val SEED = 20261203
        const val FIXTURE = "fixture.data"
        val DUMPS = listOf("pinyin" to null, "shuangpin" to null, "wubi" to "wubi", "cangjie" to "cangjie")

        /** The script back from a dump: settings and questions as they are, actions without their `>`. */
        fun script(dump: String): Sequence<String> = dump.lineSequence().filter { it.startsWith('@') || it.startsWith('?') || it.startsWith('>') }
            .map { if (it[0] == '>') it.substring(1) else it }
    }
}
