/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.eval

import org.fcitx.fcitx5.android.engine.user.ImportFiles
import org.fcitx.fcitx5.android.engine.user.imports.LibimeFiles
import org.fcitx.fcitx5.android.engine.user.imports.Zstd
import org.junit.Assert.assertEquals
import org.junit.Test
import java.io.ByteArrayOutputStream
import java.io.DataOutputStream
import java.io.File
import java.io.IOException
import java.util.TreeMap
import java.util.zip.CRC32
import kotlin.random.Random

/**
 * The Rust engine's golden file for other input methods' files (lib/engine-rs/parity/user-imports/imports.tsv):
 * zstd frames (ime-core's fixtures and libime's 电报码 table, whole, cut and with bytes set), libime pinyin
 * dictionaries (the fixtures and generated tries, [TrieCases], kept in tries.bin), Sogou .scel files (uat's fixtures,
 * cut and set) and list lines' counts. The cases are imports-in.txt; `-Pparity.record=true` writes all three anew.
 */
class UserImportParityTest {

    @Test
    fun theKotlinImportsReadAsTheGoldenFileSays() {
        val dir = File(System.getProperty("parity.dir") ?: "../engine-rs/parity", "user-imports")
        val root = File(System.getProperty("uat.root") ?: dir.canonicalFile.parentFile.parentFile.parentFile.parentFile.path)
        if (System.getProperty("parity.record") == "true") {
            dir.mkdirs()
            File(dir, TRIES).writeBytes(TrieCases.generate())
            File(dir, INPUT).writeText(ImportCases.generate(root, TrieCases.split(File(dir, TRIES).readBytes())))
        }
        val actual = ImportDump.run(File(dir, INPUT).readText(), root, TrieCases.split(File(dir, TRIES).readBytes()))
        if (System.getProperty("parity.record") == "true") File(dir, OUTPUT).writeText(actual)
        val (e, a) = File(dir, OUTPUT).readText().lines() to actual.lines()
        val at = (0 until maxOf(e.size, a.size)).firstOrNull { e.getOrNull(it) != a.getOrNull(it) }
        assertEquals("$OUTPUT line ${at?.plus(1)}", e.getOrNull(at ?: 0), a.getOrNull(at ?: 0))
    }

    companion object {
        const val INPUT = "imports-in.txt"
        const val TRIES = "tries.bin"
        const val OUTPUT = "imports.tsv"
    }
}

/** libime pinyin dictionaries (version 1, uncompressed) of generated keys, as cedar lays its double array out. */
internal object TrieCases {
    private const val PINYIN = 0x000fc613

    /** The files, each its length (4 bytes, big-endian) then its bytes. */
    fun generate(): ByteArray {
        val random = Random(20261204)
        val out = ByteArrayOutputStream()
        val sizes = listOf(1, 2, 5, 20, 60, 150, 400, 900, 30, 80, 10, 3)
        for ((n, size) in sizes.withIndex()) {
            val keys = LinkedHashMap<String, Pair<ByteArray, Int>>()
            val long = n == 8
            while (keys.size < size) {
                val k = key(random, long)
                keys.putIfAbsent(k.joinToString(",") { it.toString() }, k to value(random))
            }
            if (n == 9) {
                // past the walk's depth: a reading of 1100 bytes
                val deep = ByteArray(1100) { (0x41 + it % 20).toByte() } + "!深".toByteArray()
                keys["deep"] = deep to 0
            }
            val file = file(keys.values.toList(), random, tails = n % 3 != 0)
            out.write(byteArrayOf((file.size ushr 24).toByte(), (file.size ushr 16).toByte(), (file.size ushr 8).toByte(), file.size.toByte()))
            out.write(file)
        }
        return out.toByteArray()
    }

    fun split(bytes: ByteArray): List<ByteArray> {
        val out = ArrayList<ByteArray>()
        var p = 0
        while (p < bytes.size) {
            val n = (0 until 4).fold(0) { v, i -> (v shl 8) or (bytes[p + i].toInt() and 0xFF) }
            out += bytes.copyOfRange(p + 4, p + 4 + n)
            p += 4 + n
        }
        return out
    }

    private val TEXTS = listOf("你", "好", "中", "文", "输", "入", "法", "词", "库", "😀", "a", "B", " ", "\"", "\\", "\t", "é")

    private fun key(random: Random, long: Boolean): ByteArray {
        val out = ByteArrayOutputStream()
        val syllables = if (long) 20 + random.nextInt(80) else 1 + random.nextInt(4)
        repeat(syllables) {
            out.write(initial(random))
            out.write(final(random))
        }
        when (random.nextInt(20)) {
            0 -> out.write(0x41 + random.nextInt(24)) // an odd reading
            1 -> return out.toByteArray() // no text
            else -> {}
        }
        out.write('!'.code)
        repeat(1 + random.nextInt(4)) {
            when (random.nextInt(30)) {
                0 -> out.write(0xFF) // malformed UTF-8
                1 -> out.write(0xC3)
                else -> out.write(TEXTS[random.nextInt(if (random.nextInt(4) == 0) TEXTS.size else 9)].toByteArray())
            }
        }
        return out.toByteArray()
    }

    private fun initial(random: Random): Int = when (random.nextInt(25)) {
        0 -> 0x21 + random.nextInt(0xDE) // outside the table, high bytes too
        else -> 0x41 + random.nextInt(24)
    }

    private fun final(random: Random): Int = when (random.nextInt(25)) {
        0 -> 0x41 + 36 + random.nextInt(30) // 'A' to 'Z' themselves, and past them
        1 -> 0x80 + random.nextInt(0x80)
        else -> 0x41 + random.nextInt(36)
    }

    private fun value(random: Random): Int = when (random.nextInt(30)) {
        0 -> intArrayOf(-1, -2, 0x7fc00001, 0x7fc00002)[random.nextInt(4)]
        1 -> listOf(Float.NaN, Float.POSITIVE_INFINITY, Float.NEGATIVE_INFINITY, -0.0f, Float.MIN_VALUE, 1e-40f, 3.4e38f)[random.nextInt(7)].toRawBits()
        2 -> random.nextInt()
        else -> (-(random.nextInt(100000)) / 10000f).toRawBits()
    }

    private class Node {
        val children = TreeMap<Int, Node>()
        var value: Int? = null
        var keys = 0
    }

    private fun file(keys: List<Pair<ByteArray, Int>>, random: Random, tails: Boolean): ByteArray {
        val root = Node()
        for ((key, value) in keys) {
            var n = root
            n.keys++
            for (b in key) {
                n = n.children.getOrPut(b.toInt() and 0xFF) { Node() }
                n.keys++
            }
            n.value = value
        }
        return Cedar(random, tails).bytes(root)
    }

    private class Cedar(private val random: Random, private val tails: Boolean) {
        private val base = ArrayList<Int>()
        private val check = ArrayList<Int>()
        private val sibling = ArrayList<Int>()
        private val child = ArrayList<Int>()
        private val used = HashSet<Int>()
        private val tail = ByteArrayOutputStream().apply { write(0) } // cedar's tail starts past a byte: no key points at 0

        private fun grow(to: Int) {
            while (base.size <= to) {
                base += 0
                check += -1
                sibling += 0
                child += 0
            }
        }

        private fun labels(n: Node): List<Int> = (if (n.value != null) listOf(0) else emptyList()) + n.children.keys

        private fun place(labels: List<Int>, from: Int, root: Boolean): Int {
            var b = if (root) 1 else 1 + random.nextInt(64)
            while (true) {
                val free = (!root || labels.none { it == b } && b < 256) &&
                    labels.all { l -> (b xor l) != 0 && (b xor l) !in used }
                if (free) break
                b++
            }
            for (l in labels) {
                used += b xor l
                grow(b xor l)
                check[b xor l] = from
            }
            return b
        }

        private fun lay(n: Node, at: Int, path: ArrayList<Int>) {
            val ls = labels(n)
            val alone = at != 0 && tails && n.keys == 1
            if (alone && random.nextInt(10) < 7) {
                // the one key below: its rest in the tail, then 0 and its value, little-endian
                base[at] = -tail.size()
                var m = n
                while (m.value == null) {
                    val (l, c) = m.children.firstEntry().let { it.key to it.value }
                    tail.write(l)
                    m = c
                }
                tail.write(0)
                val v = m.value!!
                for (i in 0 until 4) tail.write(v ushr (8 * i))
                return
            }
            val b = place(ls, at, at == 0)
            base[at] = b
            if (at == 0) {
                child[0] = b
                sibling[0] = ls.first()
            } else {
                child[at] = ls.first()
            }
            for ((i, l) in ls.withIndex()) {
                val to = b xor l
                sibling[to] = ls.getOrNull(i + 1) ?: 0
                if (l == 0) {
                    base[to] = n.value!!
                } else {
                    path += l
                    lay(n.children[l]!!, to, path)
                    path.removeAt(path.size - 1)
                }
            }
        }

        fun bytes(root: Node): ByteArray {
            grow(0)
            used += 0
            lay(root, 0, ArrayList())
            val bytes = ByteArrayOutputStream()
            DataOutputStream(bytes).apply {
                writeInt(PINYIN)
                writeInt(1)
                val t = tail.toByteArray()
                writeInt(t.size)
                writeInt(base.size)
                write(t)
                for (i in base.indices) {
                    writeInt(base[i])
                    writeInt(check[i])
                }
                write(ByteArray(12))
                for (i in base.indices) {
                    writeByte(sibling[i])
                    writeByte(child[i])
                }
                write(ByteArray((base.size ushr 8) * 20))
            }
            return bytes.toByteArray()
        }
    }
}

/**
 * The cases: `kind\tname\tsource\tmutations` a line; a source is a file named before (`file\tname\tpath`, under the
 * repository) as `F name`, or a tries.bin entry as `T n`.
 */
internal object ImportCases {
    private const val TEST = "lib/ime-core/src/test/resources/libime"
    private const val FIXTURES = "lib/ime-core/src/testFixtures/resources/libime"
    private const val SCEL = "uat/fixtures/scel"

    fun generate(root: File, tries: List<ByteArray>): String = Cases(root, Random(20261205)).apply { all(tries) }.out.toString()

    private class Cases(private val root: File, private val random: Random) {
        val out = StringBuilder()

        private fun case(kind: String, name: String, source: String, mutation: String) = out.append("$kind\t$name\t$source\t$mutation\n")

        private fun file(name: String, path: String): ByteArray {
            out.append("file\t$name\t$path\n")
            return File(root, path).readBytes()
        }

        private fun mutations(kind: String, name: String, source: String, bytes: ByteArray, cuts: Int, sets: Int, head: Int) {
            case(kind, "$name-whole", source, "-")
            val cutAt = if (cuts >= bytes.size) (0 until bytes.size).toList() else List(cuts) { random.nextInt(bytes.size) }.distinct().sorted()
            for (c in cutAt) case(kind, "$name-cut-$c", source, "cut $c")
            repeat(sets) { i ->
                val at = if (i % 2 == 0) random.nextInt(minOf(head, bytes.size)) else random.nextInt(bytes.size)
                val value = when (random.nextInt(4)) {
                    0 -> 0
                    1 -> 0xFF
                    2 -> (bytes[at].toInt() and 0xFF) xor (1 shl random.nextInt(8))
                    else -> random.nextInt(256)
                }
                val more = if (random.nextInt(6) == 0) random.nextInt(bytes.size).let { b -> ",set $b ${random.nextInt(256)}" } else ""
                case(kind, "$name-set-$i", source, "set $at $value$more")
            }
        }

        fun all(tries: List<ByteArray>) {
            zstd()
            val tableBytes = file("db.main.dict", "$FIXTURES/db.main.dict")
            mutations("zstd8", "table", "F db.main.dict", tableBytes, 30, 100, 700)
            for ((name, dir) in listOf("extra.dict" to FIXTURES, "user.dict" to TEST)) {
                mutations("libime", name, "F $name", file(name, "$dir/$name"), 100, 300, 64)
            }
            mutations("libime", "table", "F db.main.dict", tableBytes, 5, 5, 64)
            for ((n, trie) in tries.withIndex()) {
                val (cuts, sets) = if (trie.size < 3000) 30 to 200 else 10 to 60
                mutations("libime", "trie-$n", "T $n", trie, cuts, sets, 200)
            }
            for ((name, cuts, sets) in listOf(Triple("extra", 100, 300), Triple("sogou-75228", 80, 300), Triple("sogou-15117", 5, 20), Triple("truncated", 20, 20), Triple("not-scel", 16, 10))) {
                val bytes = file(name, "$SCEL/$name.scel")
                mutations("scel", name, "F $name", bytes, cuts, sets, 0x1540 + 800)
            }
            for ((i, line) in (FREQUENCY + List(300) { line(random) }).withIndex()) case("freq", "freq-$i", "-", escape(line))
        }

        private fun zstd() {
            val zstd = listOf("zeros" to 0, "unchecked" to 600, "random" to 600, "two-frames" to 600, "text.19" to 160, "text.fast" to 160, "text.window" to 160)
            for ((name, sets) in zstd) {
                val path = "F $name"
                val bytes = file(name, "$TEST/$name.zst")
                val big = bytes.size > 10000
                mutations("zstd", name, path, bytes, if (big) 50 else if (bytes.size < 600) bytes.size else 300, sets, 700)
                if (name == "zeros") {
                    for (at in bytes.indices) for (v in listOf(0, 0x80, 0xFF, (bytes[at].toInt() and 0xFF) xor 1)) case("zstd", "$name-at-$at-$v", path, "set $at $v")
                }
                val size = Zstd.decompress(bytes).size
                for (limit in listOf(0, 1, size - 1, size)) case("zstd", "$name-limit-$limit", path, "limit $limit")
                for (from in listOf(1, 4, bytes.size, bytes.size - 1, random.nextInt(bytes.size))) case("zstd", "$name-from-$from", path, "from $from")
            }
        }
    }

    private val FREQUENCY = listOf(
        "", "你好", "你好 ni'hao", "你好 ni'hao 3", "520 wu'er'ling", "520 wu'er'ling 7", "a b -1.5", "a b 1.", "a b .5", "a b 3D",
        "a b NaN", "a b 1e5", "a b 12 x", "a\u3000b 4", " a b 5 ", "a\u000Bb\u000C6", "a b 007", "a b 99999999999999999999",
        "a b --1", "a b -0", "a b 1.2.3", "a\u001Cb 2\u001C", "\u00A0a b 9\u00A0", "a b ８",
    )

    private const val ALPHABET = "0123456789-.aeND+x你"
    private val SEPARATORS = listOf(" ", " ", "  ", "\u3000", "\u000B", "\u001C", "\u00A0", "\u2003", "\u000C")

    // fields of digits, signs, points and letters, apart at spaces of every kind
    private fun line(random: Random): String = (0 until random.nextInt(6)).joinToString("") {
        val field = String(CharArray(1 + random.nextInt(5)) { ALPHABET[random.nextInt(if (random.nextBoolean()) 12 else ALPHABET.length)] })
        SEPARATORS[random.nextInt(SEPARATORS.size)] + field
    }

    fun escape(s: String) = s.replace("\\", "\\\\").replace("\t", "\\t").replace("\n", "\\n").replace("\r", "\\r")

    fun unescape(s: String): String {
        val out = StringBuilder()
        var i = 0
        while (i < s.length) {
            val c = s[i++]
            if (c != '\\') {
                out.append(c)
                continue
            }
            out.append(when (s[i++]) { 't' -> '\t'; 'n' -> '\n'; 'r' -> '\r'; else -> '\\' })
        }
        return out.toString()
    }
}

internal object ImportDump {
    // whole lines kept for a case read whole, past which only the count and CRC say
    private const val WHOLE = 40

    fun run(cases: String, root: File, tries: List<ByteArray>): String {
        val out = StringBuilder()
        val files = HashMap<String, ByteArray>()
        for (line in cases.lineSequence().filter { it.isNotEmpty() }) {
            if (line.startsWith("file\t")) {
                val (_, name, path) = line.split('\t')
                files[name] = File(root, path).readBytes()
            } else {
                case(out, line, files, tries)
            }
        }
        return out.toString()
    }

    private fun case(out: StringBuilder, line: String, files: Map<String, ByteArray>, tries: List<ByteArray>) {
        val parts = line.split('\t', limit = 4)
        val (kind, name, source) = parts
        val mutation = parts[3]
        out.append(name).append('\t')
        if (kind == "freq") {
            out.append(ImportFiles.frequency(ImportCases.unescape(mutation)).toString()).append('\n')
            return
        }
        var bytes = when (source[0]) {
            'F' -> files.getValue(source.substring(2))
            else -> tries[source.substring(2).toInt()]
        }
        var limit: Int? = null
        var from = if (kind == "zstd8") 8 else 0
        for (m in mutation.split(',').filter { it != "-" }) {
            val f = m.split(' ')
            when (f[0]) {
                "cut" -> bytes = bytes.copyOf(f[1].toInt())
                "set" -> bytes = bytes.copyOf().also { it[f[1].toInt()] = f[2].toInt().toByte() }
                "limit" -> limit = f[1].toInt()
                "from" -> from = f[1].toInt()
            }
        }
        val whole = mutation == "-"
        try {
            when (kind) {
                "zstd", "zstd8" -> {
                    val unpacked = if (limit == null) Zstd.decompress(bytes, from) else Zstd.decompress(bytes, from, limit)
                    out.append("ok ").append(unpacked.size).append(' ').append(crc(unpacked))
                }
                "libime" -> lines(out, LibimeFiles.pinyinDictionary(bytes), whole)
                else -> {
                    val words = ArrayList<String>()
                    ImportFiles.Scel.read(bytes) { words += it.line() }
                    val text = StringBuilder()
                    ImportFiles.Scel.writeTextDictionary(bytes, text)
                    lines(out, words, whole)
                    out.append(' ').append(crc(text.toString().toByteArray()))
                }
            }
        } catch (e: Exception) {
            val known = e.javaClass.simpleName == "DataFormatException" || e is IOException
            out.append(if (known) "error " else "throws ${e.javaClass.name}: ").append(e.message)
        }
        out.append('\n')
    }

    private fun lines(out: StringBuilder, lines: List<String>, whole: Boolean) {
        out.append("ok ").append(lines.size).append(' ').append(crc(lines.joinToString("") { "$it\n" }.toByteArray()))
        if (whole) for (l in lines.take(WHOLE)) out.append("\n\t").append(ImportCases.escape(l))
    }

    private fun crc(bytes: ByteArray) = CRC32().apply { update(bytes) }.value.toString(16)
}
