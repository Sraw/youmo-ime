/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.eval

import org.fcitx.fcitx5.android.engine.data.CodeTable
import org.fcitx.fcitx5.android.engine.data.PinyinData
import org.fcitx.fcitx5.android.engine.lattice.TextWords
import org.fcitx.fcitx5.android.engine.table.TableDictionary
import org.junit.Rule
import org.junit.Test
import java.io.File
import java.nio.ByteBuffer
import kotlin.random.Random

/**
 * The Rust table lookup's golden files (lib/engine-rs/parity/table): small made-up tables of each kind and the
 * Kotlin table session's candidates and slips over them ([TableDump]), with the decoder's fixture as the word model.
 * `cargo test` holds the Rust lookup to them, this test the Kotlin one; `-Pparity.record=true` writes them anew.
 * contract: lib/engine-rs/parity/table, read by lib/engine-rs/core/tests/table_parity.rs; mutation cannot see it.
 */
class TableParityTest {
    @get:Rule
    val golden = SameLines()

    @Test
    fun kotlinRanksAsTheGoldenFilesSay() {
        val parity = File(System.getProperty("parity.dir") ?: "../engine-rs/parity")
        val dir = File(parity, "table")
        val pinyin = PinyinData.load(ByteBuffer.wrap(File(parity, FIXTURE).readBytes()))
        val words = TextWords(pinyin.model, pinyin.wordIndex)
        if (System.getProperty("parity.record") == "true") record(dir, pinyin, words)
        for (kind in KINDS) {
            // the made-up table as its generator and CodeTable.Builder make it now: either changed and not recorded fails here
            val made = Made(kind, vocabulary(pinyin), Random(SEED + kind.name.hashCode()))
            golden.checkBytes("${kind.name}.data", File(dir, "${kind.name}.data").readBytes(), made.data())
            val table = TableDictionary(CodeTable.load(ByteBuffer.wrap(File(dir, "${kind.name}.data").readBytes())))
            val expected = File(dir, "${kind.name}.tsv").readText()
            val script = expected.lineSequence().filter { it.startsWith('#') || it.startsWith('@') }.map { if (it[0] == '#') it.substring(1) else it }
            golden.checkScript(kind.name, script.toList(), made.script(table))
            val actual = StringBuilder().also { TableDump.run(table, words, script, it) }.toString()
            golden.check(kind.name, expected.lines(), actual.lines())
        }
    }

    private fun vocabulary(pinyin: PinyinData) = (0 until pinyin.vocabulary.size).map(pinyin.vocabulary::word).filter { '<' !in it }

    private fun record(dir: File, pinyin: PinyinData, words: TextWords) {
        dir.mkdirs()
        val vocabulary = vocabulary(pinyin)
        for (kind in KINDS) {
            val made = Made(kind, vocabulary, Random(SEED + kind.name.hashCode()))
            File(dir, "${kind.name}.data").writeBytes(made.data())
            val table = TableDictionary(CodeTable.load(ByteBuffer.wrap(File(dir, "${kind.name}.data").readBytes())))
            File(dir, "${kind.name}.tsv").bufferedWriter().use { TableDump.run(table, words, made.script(table).asSequence(), it) }
        }
    }

    /** A table kind as the shipped ones are: its keys, code length, 组词规则, and the header keys that change reading. */
    private class Kind(
        val name: String,
        val keys: String,
        val maxLength: Int,
        val preset: String,
        val wildcard: Char?,
        val header: List<Pair<String, String>>,
        val rules: List<Pair<String, String>>,
        val construct: Char? = null,
        val pinyin: Boolean = false,
    )

    /** One table of [kind]: characters from the fixture's words with full, short and shared codes, phrases coded by the rules, and a script over them. */
    private class Made(private val kind: Kind, vocabulary: List<String>, private val random: Random) {
        private val chars = vocabulary.filter { it.codePointCount(0, it.length) == 1 } + List(40) { Character.toString(0x9f80 + it) }
        private val phrases = vocabulary.filter { it.codePointCount(0, it.length) > 1 } +
            List(60) { List(2 + random.nextInt(4)) { chars.random(random) }.joinToString("") }
        private val pool = kind.keys.toList().shuffled(random)
        val entries = ArrayList<Pair<String, String>>()

        // codes crowd on a few first keys, as real tables' do, so prefixes reach many and 重码 are common
        private fun code(length: Int) = buildString { repeat(length) { append(pool[random.nextInt(minOf(pool.size, if (it == 0) 6 else 12 + 6 * it))]) } }

        fun data(): ByteArray {
            val full = LinkedHashMap<String, String>()
            for (c in chars) {
                val code = if (full.isNotEmpty() && random.nextInt(6) == 0) full.values.random(random) else code(kind.maxLength - random.nextInt(if (kind.rules.isEmpty()) 3 else 1))
                full[c] = code
                entries += code to c
                if (random.nextInt(3) == 0) entries += code.take(1 + random.nextInt(code.length)) to c
                kind.construct?.let { entries += "$it${code(kind.maxLength)}" to c }
                if (kind.pinyin && random.nextInt(5) < 3) entries += "@" + List(1 + random.nextInt(2)) { SYLLABLES.random(random) }.joinToString("") to c
            }
            val chars = TableDictionary(CodeTable.load(ByteBuffer.wrap(build(entries))))
            for (p in phrases) {
                val ruled = chars.encode(p)?.takeIf { random.nextInt(8) != 0 }
                entries += (ruled ?: code(2 + random.nextInt(kind.maxLength - 1))) to p
            }
            repeat(5) { entries += entries.random(random) }
            return build(entries)
        }

        private fun build(entries: List<Pair<String, String>>): ByteArray {
            val b = CodeTable.Builder().header("键码", kind.keys).header("码长", kind.maxLength.toString())
            kind.header.forEach { (k, v) -> b.header(k, v) }
            kind.rules.forEach { (k, v) -> b.rule(k, v) }
            entries.forEach { (code, text) -> b.entry(code, text) }
            return b.build().toByteArray()
        }

        private val typed get() = entries.filter { it.first[0] != kind.construct && it.first[0] != '@' }

        fun script(table: TableDictionary): List<String> {
            val out = ArrayList<String>()
            out += listOf("@preset DEFAULT", "@language off")
            codes(out, 40, wildcard = null)
            out += "@preset ${kind.preset}"
            codes(out, 40, kind.wildcard)
            out += listOf("@language on", "@before -")
            codes(out, 60, kind.wildcard)
            out += "@before ${phrases.random(random)}"
            codes(out, 30, kind.wildcard)
            out += "@before ${chars.takeLast(3).joinToString("")}"
            codes(out, 10, kind.wildcard)
            out += "@before -"
            options(out)
            user(out, table)
            if (kind.pinyin) pinyin(out)
            slips(out)
            return out
        }

        // every prefix of some entries' codes, some with wildcards, and codes that lead nowhere
        private fun codes(out: MutableList<String>, n: Int, wildcard: Char?) {
            repeat(n) {
                val code = typed.random(random).first
                (1..code.length).forEach { out += code.substring(0, it) }
                if (wildcard != null) out += code.toCharArray().also { a -> repeat(1 + random.nextInt(2)) { a[random.nextInt(a.size)] = wildcard } }.concatToString()
            }
            repeat(n / 5) { out += code(1 + random.nextInt(kind.maxLength)) }
            if (wildcard != null) out += listOf("$wildcard", "$wildcard$wildcard", "${pool[0]}$wildcard${pool[1]}")
            out += listOf("1", "${pool[0]}1", "${pool[0]}-")
        }

        private fun options(out: MutableList<String>) {
            val sets = listOf(
                listOf("@opt sortByCodeLength=off"), listOf("@opt noSortInputLength=2"), listOf("@opt noSortInputLength=3", "@opt sortByCodeLength=on"),
                listOf("@opt orderByUse=off"), listOf("@opt orderByUse=on", "@opt hint=off"), listOf("@opt hint=on", "@opt noSortInputLength=0"),
                listOf("@limit 5"), listOf("@limit 60", "@language off"), listOf("@opt matchingKey=${pool.last()}"), listOf("@opt matchingKey=-"),
            )
            for (set in sets) {
                out += set
                codes(out, 12, kind.wildcard.takeUnless { set[0].startsWith("@opt matchingKey") })
            }
            out += listOf("@preset ${kind.preset}", "@limit 20", "@language on")
        }

        // a user's words: shared and their own, blocked, merged dictionaries' longer codes, hidden and held texts
        private fun user(out: MutableList<String>, table: TableDictionary) {
            val known = typed.filter { it.second.codePointCount(0, it.second.length) > 1 }
            repeat(4) { round ->
                val shared = List(6) { known.random(random).second } + List(4) { List(2 + random.nextInt(3)) { chars.random(random) }.joinToString("") }
                val marked = shared.mapIndexed { i, t -> when (i % 4) { 1 -> "*$t"; 3 -> if (round % 2 == 0) "!$t" else t; else -> t } }
                val merged = List(8) { List(2 + random.nextInt(3)) { chars.random(random) }.joinToString("") }
                val hidden = List(3) { typed.random(random) }
                out += "@shared ${marked.joinToString(",")}"
                out += "@merged ${merged.joinToString(",")}"
                out += "@hidden ${hidden.joinToString(",") { (c, t) -> "$c:$t" }}"
                out += "@held ${List(3) { typed.random(random).second }.joinToString(",")}"
                if (round == 2) out += "@language off"
                (shared + merged + hidden.map { it.second }).forEach { t -> table.encode(t)?.let { c -> (1..c.length).forEach { out += c.substring(0, it) } } }
                hidden.forEach { out += it.first }
                codes(out, 10, kind.wildcard)
                if (round == 2) out += "@language on"
            }
            out += listOf("@shared -", "@merged -", "@hidden -", "@held -")
        }

        private fun pinyin(out: MutableList<String>) {
            val spelt = entries.filter { it.first[0] == '@' }.map { it.first.substring(1) }
            for (preset in listOf("WUBI_PINYIN", kind.preset)) {
                out += "@preset $preset"
                repeat(25) { spelt.random(random).let { s -> (1..s.length).forEach { out += s.substring(0, it) } } }
            }
        }

        private fun slips(out: MutableList<String>) {
            val settings = listOf(
                listOf("@slips -"), listOf("@slips -4,-3"), listOf("@opt autoSelect=off"), listOf("@opt autoSelect=on", "@opt noMatchAutoSelectLength=2"),
                listOf("@opt noMatchAutoSelectLength=0", "@slips -6,-6"), listOf("@language off", "@opt noMatchAutoSelectLength=-1"),
                listOf("@language on", "@opt endKeys=${pool[2]}${pool[3]}", "@before ${phrases.random(random)}"),
            )
            out += "@preset ${kind.preset}"
            for (set in settings) {
                out += set
                val ends = set.firstOrNull { it.startsWith("@opt endKeys=") }?.substringAfter('=').orEmpty()
                repeat(40) { slipped(ends)?.let { out += it } }
            }
            out += listOf("@opt endKeys=-", "@slips -", "@before -")
        }

        // an entry's code with a key tapped as its neighbour, touches leaning toward the key meant; some taps not placed
        // an end key short of a code's end would have committed it: such codes are not typed
        private fun slipped(ends: String): String? {
            val code = typed.random(random).first.filter { it in NEIGHBOURS }
            if (code.length < 2 || code.dropLast(1).any { it in ends }) return null
            val at = 1 + random.nextInt(code.length - 1)
            val near = NEIGHBOURS.getValue(code[at]).filter { it.first in kind.keys }
            val hit = if (near.isEmpty() || random.nextInt(5) == 0) null else near.random(random)
            val keys = code.toCharArray().also { if (hit != null && (at == code.length - 1 || hit.first !in ends)) it[at] = hit.first }.concatToString()
            val touches = keys.indices.map { i ->
                when {
                    random.nextInt(12) == 0 -> "-"
                    i == at && hit != null -> touch(keys[i], -hit.second, -hit.third)
                    else -> touch(keys[i], 0f, 0f)
                }
            }
            return keys + "\t" + touches.joinToString(" ")
        }

        private fun touch(c: Char, towardX: Float, towardY: Float): String {
            fun place(toward: Float) = ((toward * random.nextInt(20, 60) + random.nextInt(-25, 26)).toInt() / 100f).coerceIn(-0.6f, 0.6f)
            val near = NEIGHBOURS[c].orEmpty().joinToString("") { (n, x, y) -> "|$n,$x,$y,1.0,1.0" }
            return "${place(towardX)},${place(towardY)},36.0,48.0$near"
        }
    }

    private companion object {
        const val SEED = 20261202
        const val FIXTURE = "fixture.data"
        val SYLLABLES = listOf("ni", "hao", "wo", "men", "shi", "zhong", "guo", "ren", "da", "jia", "a", "e", "xiang", "zi")

        val KINDS = listOf(
            Kind(
                "wubi", "abcdefghijklmnopqrstuvwxy", 4, "WUBI", 'z', listOf("拼音" to "@", "拼音长度" to "12"),
                listOf("e2" to "p11+p12+p21+p22", "e3" to "p11+p21+p31+p32", "a4" to "p11+p21+p31+n11"), pinyin = true,
            ),
            Kind("cangjie", "abcdefghijklmnopqrstuvwxyz", 5, "CANGJIE", '*', emptyList(), emptyList()),
            Kind(
                "erbi", "abcdefghijklmnopqrstuvwxyz;',./", 4, "ERBI", '*', listOf("规避字符" to ";iuv", "构词" to "^"),
                listOf("e2" to "p11+p1y+p21+p2z", "E3" to "p11+p21+P31+p3z", "a4" to "p11+p21+p31+N11+p00"), construct = '^',
            ),
            Kind(
                "zrm", "abcdefghijklmnopqrstuvwxyz'", 4, "ZIRANMA", null, listOf("拼音" to "@"),
                listOf("e2" to "p11+p12+p21+p22", "e3" to "p11+p21+p31+p32", "a4" to "p11+p21+p31+n11"),
            ),
        )

        // each key's neighbours on a QWERTY layout with its punctuation, and where they are from it in key widths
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
