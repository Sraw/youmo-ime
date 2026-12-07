/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.eval

import org.fcitx.fcitx5.android.engine.data.CodeTable
import org.fcitx.fcitx5.android.engine.platform.jvm.JvmFile
import org.fcitx.fcitx5.android.engine.platform.jvm.JvmFiles
import org.fcitx.fcitx5.android.engine.table.CodedIndex
import org.fcitx.fcitx5.android.engine.table.TableDictionary
import org.fcitx.fcitx5.android.engine.user.DictionaryCompiler
import org.fcitx.fcitx5.android.engine.user.DictionaryFile
import org.junit.Rule
import org.junit.Test
import java.io.File
import java.nio.ByteBuffer
import java.nio.file.Files
import java.util.zip.CRC32

/**
 * The Rust engine's golden indexes of a merged dictionary (lib/engine-rs/parity/engine/coded): each table's
 * `CodedIndex` of one made-up merged file, built again here and compared byte for byte, so a change to Kotlin's build
 * shows. The words take codes of every length the rules give, share codes and have more than one reading.
 * `-Pparity.record=true` writes them anew.
 * contract: lib/engine-rs/parity/engine/coded, read by lib/engine-rs/core/src/table/coded_index/tests.rs; mutation cannot see it.
 */
class CodedIndexParityTest {

    @get:Rule
    val golden = SameLines()

    @Test
    fun kotlinBuildsTheIndexesTheGoldenFilesHold() {
        val parity = File(System.getProperty("parity.dir") ?: "../engine-rs/parity")
        val dir = File(parity, "engine/coded")
        val merged = File(dir, "merged.ymd")
        if (System.getProperty("parity.record") == "true") {
            dir.mkdirs()
            File(dir, "short.data").writeBytes(short(table(parity, "wubi")))
            val lines = TABLES.flatMap { lines(table(parity, it)) }.distinct()
            DictionaryCompiler.compile(listOf(lines.asSequence()), merged, stamp = "s1", names = listOf("made-up"))
        }
        val file = DictionaryFile.open(JvmFile(merged))
        val work = Files.createTempDirectory("coded-index").toFile()
        try {
            for (name in TABLES) {
                val key = "${CRC32().apply { update(tableFile(parity, name).readBytes()) }.value}/${file.size}/${file.stamp}"
                val into = if (System.getProperty("parity.record") == "true") dir else work
                CodedIndex.build(table(parity, name), file, JvmFiles(into), "$name.ymc", key)
                golden.checkBytes("$name.ymc", File(dir, "$name.ymc").readBytes(), File(into, "$name.ymc").readBytes())
            }
        } finally {
            work.deleteRecursively()
        }
    }

    companion object {
        val TABLES = listOf("wubi", "erbi", "zrm", "short")

        // the table goldens' tables, and one of characters whose whole codes are one to four keys long
        fun tableFile(parity: File, name: String) = File(parity, if (name == "short") "engine/coded/short.data" else "table/$name.data")

        fun table(parity: File, name: String) = TableDictionary(CodeTable.load(ByteBuffer.wrap(tableFile(parity, name).readBytes())))

        // 五笔's characters, each one's code cut to one to four keys, under 五笔's rules: words coded short
        fun short(wubi: TableDictionary): ByteArray {
            val b = CodeTable.Builder().header("键码", "abcdefghijklmnopqrstuvwxy").header("码长", "4")
            listOf("e2" to "p11+p12+p21+p22", "e3" to "p11+p21+p31+p32", "a4" to "p11+p21+p31+n11").forEach { (k, v) -> b.rule(k, v) }
            (0 until wubi.size).filter { wubi.text(it).length == 1 }.distinctBy(wubi::text).forEachIndexed { i, at ->
                b.entry(wubi.code(at).take(1 + i % 4), wubi.text(at))
            }
            return b.build().toByteArray()
        }

        private fun syllables(text: String, s: String) = List(text.length) { s }.joinToString("'")

        // characters of short codes and long, words of two to four of them, two characters of one code each before
        // the same one, and some words twice with another reading
        fun lines(table: TableDictionary): List<String> {
            val singles = (0 until table.size).filter { table.text(it).length == 1 }.sortedBy { table.codeLength(it) }
            val chars = (singles.take(16) + singles.takeLast(16)).map(table::text).distinct()
            val sameCode = singles.groupBy { table.code(it) }.values.map { g -> g.map(table::text).distinct() }.filter { it.size > 1 }.take(3)
            val words = chars.windowed(2).map { it.joinToString("") } + chars.chunked(3).map { it.joinToString("") } +
                chars.windowed(4, 5).map { it.joinToString("") } + sameCode.flatMap { g -> g.map { it + chars[0] } }
            return words.mapIndexed { i, w -> "$w ${syllables(w, "a")} ${-(i % 7) / 10.0}" } +
                words.filterIndexed { i, _ -> i % 4 == 0 }.map { "$it ${syllables(it, "e")} -0.9" }
        }
    }
}
