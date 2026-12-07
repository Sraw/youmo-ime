/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.eval

import org.fcitx.fcitx5.android.engine.platform.jvm.JvmFiles
import org.fcitx.fcitx5.android.engine.user.DictionaryFormat
import org.fcitx.fcitx5.android.engine.user.DictionaryFormat.Detected
import org.fcitx.fcitx5.android.engine.user.DictionaryFormat.Refused
import org.fcitx.fcitx5.android.engine.user.UserModel.Entry
import org.fcitx.fcitx5.android.engine.user.WordListFiles
import org.fcitx.fcitx5.android.engine.user.WordLists
import org.junit.Rule
import org.junit.Test
import java.io.ByteArrayOutputStream
import java.io.File
import java.io.IOException
import java.nio.charset.Charset
import java.nio.file.Files
import java.util.concurrent.CancellationException
import java.util.zip.CRC32
import kotlin.random.Random

/**
 * The Rust engine's golden file for word lists (lib/engine-rs/parity/user-imports/lists.tsv): files of every layout,
 * charset and flaw (`lists-in.txt`, written anew with the file) through DictionaryFormat.analyse, its progress and
 * guesses, WordListFiles' charset, export marks and base lines, WordLists' line, entry and blocked entry, and the
 * lists' files changed op by op (`lists-ops.txt`). `-Pparity.record=true` writes them anew.
 * contract: lib/engine-rs/parity/user-imports/lists.tsv, read by lib/engine-rs/core/tests/user_word_list_parity.rs; mutation cannot see it.
 */
class UserWordListParityTest {
    @get:Rule
    val golden = SameLines()

    @Test
    fun wordListsReadAsTheGoldenFileSays() {
        val dir = File(System.getProperty("parity.dir") ?: "../engine-rs/parity", "user-imports")
        val root = File(System.getProperty("uat.root") ?: dir.canonicalFile.parentFile.parentFile.parentFile.parentFile.path)
        if (System.getProperty("parity.record") == "true") {
            dir.mkdirs()
            File(dir, INPUT).writeText(ListCases.generate())
            File(dir, OPS).writeText(ListOps.generate())
        }
        val actual = ListDump.run(File(dir, INPUT).readText(), root) + ListOps.run(File(dir, OPS).readText())
        if (System.getProperty("parity.record") == "true") File(dir, OUTPUT).writeText(actual)
        golden.check(OUTPUT, File(dir, OUTPUT).readText().lines(), actual.lines())
    }

    companion object {
        const val INPUT = "lists-in.txt"
        const val OPS = "lists-ops.txt"
        const val OUTPUT = "lists.tsv"
    }
}

/** Escapes a line onto one line of a tab-separated file: `\\`, and any char below a space as `\uXXXX`. */
internal fun listEscape(s: String) = buildString {
    for (c in s) if (c == '\\') append("\\\\") else if (c < ' ') append("\\u%04x".format(c.code)) else append(c)
}

internal fun listUnescape(s: String) = buildString {
    var i = 0
    while (i < s.length) {
        val c = s[i]
        if (c == '\\' && s[i + 1] == '\\') {
            append('\\')
            i += 2
        } else if (c == '\\' && s[i + 1] == 'u') {
            append(s.substring(i + 2, i + 6).toInt(16).toChar())
            i += 6
        } else {
            append(c)
            i++
        }
    }
}

private fun hex(b: ByteArray) = b.joinToString("") { "%02x".format(it) }

private fun unhex(s: String) = ByteArray(s.length / 2) { s.substring(2 * it, 2 * it + 2).toInt(16).toByte() }

/** Random word list files, each a block: `C name enc sep guess knows size cancel`, then L/P/X/R/U lines, then `E`. */
internal object ListCases {
    val WORDS = listOf(
        "你好" to "ni hao", "幽默" to "you mo", "输入法" to "shu ru fa", "词库" to "ci ku", "拼音" to "pin yin",
        "测试" to "ce shi", "西安" to "xi an", "绿" to "lv", "略" to "lve", "忽略" to "hu lve", "啊" to "a", "的" to "de",
        "中国" to "zhong guo", "女儿" to "nv er", "长城" to "chang cheng", "重庆" to "chong qing", "电脑" to "dian nao",
        "你" to "ni", "好" to "hao", "方案" to "fang an", "黑渐层" to "hei jian ceng", "一" to "yi", "银行" to "yin hang",
        "𠀀" to "ha", "A股" to "A gu",
    )
    val TRADITIONAL = listOf(
        "輸入法" to "shu ru fa", "詞庫" to "ci ku", "電腦" to "dian nao", "資訊" to "zi xun", "網際網路" to "wang ji wang lu",
        "你好" to "ni hao", "幽默" to "you mo",
    )
    private val ENCODINGS = listOf("utf8" to 55, "utf8bom" to 5, "gb18030" to 15, "utf16le" to 8, "utf16be" to 4, "big5" to 5, "utf16raw" to 3, "garbage" to 5)
    private val SEPS = listOf("lf" to 70, "crlf" to 20, "cr" to 5, "open" to 5)
    private val GUESSES = listOf("-" to 50, "dict" to 25, "none" to 8, "throw" to 6, "allA" to 6, "cancel" to 2, "late" to 3)
    private val KNOWS = listOf("-" to 60, "dict" to 25, "false" to 10, "true" to 5)

    private fun <T> Random.weighted(options: List<Pair<T, Int>>): T {
        var n = nextInt(options.sumOf { it.second })
        for ((o, w) in options) if (n < w) return o else n -= w
        error("weights")
    }

    private fun Random.weight(kind: Int): String = when (kind) {
        0 -> ""
        1 -> listOf("3.398253139827843e-05", "0.0013", "0.5", "1.2e-07", "0.25", "1E-3")[nextInt(6)]
        2 -> (2 + nextInt(2000)).toString()
        3 -> "-" + nextInt(20) + "." + nextInt(100)
        else -> listOf("1", "0", "0.0", "-0", "1.0", "NaN", "Infinity", "12.5", "-3", "300")[nextInt(10)]
    }

    // the case's way of writing pinyin, now and then another
    private var style = 0

    private fun Random.pinyin(p: String): String = when (if (nextInt(10) == 0) nextInt(8) else style) {
        0, 1, 2 -> p.replace(' ', '\'')
        3 -> p
        4 -> p.replace(" ", "")
        5 -> "'" + p.replace(' ', '\'')
        6 -> p.split(' ').joinToString("'") { s -> s.replaceFirstChar { it.uppercase() } }
        else -> p.replace("v", "ü").replace(' ', '\'')
    }

    private fun Random.line(kind: Int, weight: Int, words: List<Pair<String, String>>): String {
        val (t, p) = words[nextInt(words.size)]
        val w = weight(if (nextInt(10) == 0) 4 else weight)
        val sp = if (w.isEmpty()) "" else " $w"
        return when (kind) {
            0 -> "$t ${pinyin(p)}$sp"
            1 -> "$t\t$p" + if (w.isEmpty()) "" else "\t$w"
            2 -> "$t ${p.replace(" ", "")}$sp"
            3 -> "${pinyin(p)} $t$sp"
            4 -> t + sp
            5 -> listOf("!$t ${pinyin(p)}", "!!$t", "! $t", "!" + "!".repeat(nextInt(40)) + t, "!# x", "!", "!$t(ni)")[nextInt(7)]
            6 -> "$t " + p.split(' ').joinToString("") { it.take(1) }
            7 -> listOf("$t(${p.replace(' ', '|')}) 2", "乱码 ??? x y", "hello", "$t $t", "12 34", "$t ${p}zz", "a b c d 你 好", "${p.replace(' ', '\'')}")[nextInt(8)]
            8 -> "$t\t$p\t${nextInt(100)}%"
            9 -> "\"$t\" ${p.replace(' ', '\'')}$sp"
            10 -> listOf("# a comment", "", "   ", "\t", "#", "﻿$t ${p.replace(' ', '\'')}", "  $t  ${p.replace(' ', '\'')}  ")[nextInt(7)]
            else -> listOf(WordListFiles.EXPORT_MARK, "~ $t ${p.replace(' ', '\'')} 3.0", "!@en the", "# 幽默输入法用户词库：一行一个词，词后面是拼音；! 开头的是屏蔽的词")[nextInt(4)]
        }
    }

    private fun encode(lines: List<String>, enc: String, sep: String): ByteArray {
        val s = separator(sep)
        val text = lines.joinToString(s) + if (sep == "open") "" else s
        return when (enc) {
            "utf8" -> text.toByteArray()
            "utf8bom" -> byteArrayOf(0xEF.toByte(), 0xBB.toByte(), 0xBF.toByte()) + text.toByteArray()
            "gb18030" -> text.toByteArray(Charset.forName("GB18030"))
            "utf16le" -> byteArrayOf(0xFF.toByte(), 0xFE.toByte()) + text.toByteArray(Charsets.UTF_16LE)
            "utf16be" -> byteArrayOf(0xFE.toByte(), 0xFF.toByte()) + text.toByteArray(Charsets.UTF_16BE)
            "big5" -> text.toByteArray(Charset.forName("Big5"))
            else -> text.toByteArray(Charsets.UTF_16LE)
        }
    }

    fun separator(sep: String) = when (sep) {
        "crlf" -> "\r\n"
        "cr" -> "\r"
        else -> "\n"
    }

    private fun options(random: Random, name: String, enc: String, sep: String) = buildString {
        append("C\t").append(name).append('\t').append(enc).append('\t').append(sep).append('\t')
        append(random.weighted(GUESSES)).append('\t').append(random.weighted(KNOWS)).append('\t')
        append(if (random.nextInt(3) == 0) "S" else "0").append('\t')
        append(if (random.nextInt(40) == 0) "0.${random.nextInt(9)}" else "-").append('\n')
    }

    fun generate(): String = buildString {
        val random = Random(20261202)
        append(fixed())
        repeat(260) { n ->
            val big = n % 65 == 64
            val enc = if (big) "utf8" else random.weighted(ENCODINGS)
            val sep = random.weighted(SEPS)
            val words = if (enc == "big5" || random.nextInt(8) == 0) TRADITIONAL else WORDS
            val dominant = listOf(0, 0, 1, 2, 3, 4, 9, 0, 1)[random.nextInt(9)]
            val weight = random.nextInt(4)
            style = listOf(0, 0, 0, 3, 4, 5, 6, 7)[random.nextInt(8)]
            val count = if (big) 2500 + random.nextInt(600) else 1 + random.nextInt(if (random.nextBoolean()) 12 else 120)
            val noise = listOf(0.0, 0.0, 0.005, 0.01, 0.02, 0.03, 0.1)[random.nextInt(7)]
            val lines = ArrayList<String>()
            if (random.nextInt(7) == 0) lines += listOf("# Rime dictionary", "---", "name: x", "version: \"1\"", "...", "")
            repeat(count) {
                val kind = if (random.nextDouble() < noise) random.nextInt(12) else dominant
                lines += random.line(kind, weight, words)
            }
            if (random.nextInt(25) == 0) lines.add(random.nextInt(lines.size + 1), "x".repeat(4090 + random.nextInt(10)) + "😀你好 ni'hao")
            var bytes = encode(lines, if (enc == "garbage") "utf8" else enc, sep)
            if (enc == "garbage") {
                val at = random.nextInt(bytes.size + 1)
                val junk = if (random.nextInt(3) == 0) byteArrayOf(0) else random.nextBytes(1 + random.nextInt(4))
                bytes = bytes.copyOf(at) + junk + bytes.copyOfRange(at, bytes.size)
            }
            append(options(random, "random-$n", enc, sep))
            if (enc in setOf("utf8", "utf16le", "utf16be", "utf8bom")) {
                // as lines Rust encodes the same; a BOM ahead as bytes
                if (enc == "utf8bom") append("X\tefbbbf\n")
                if (enc == "utf16le") append("X\tfffe\n")
                if (enc == "utf16be") append("X\tfeff\n")
                lines.forEachIndexed { i, l -> append(if (sep == "open" && i == lines.size - 1) "P\t" else "L\t").append(listEscape(l)).append('\n') }
            } else {
                for (chunk in hex(bytes).chunked(128)) append("X\t").append(chunk).append('\n')
            }
            append("E\n")
        }
    }

    private fun fixed(): String = buildString {
        fun case(name: String, enc: String, guess: String = "-", knows: String = "-", size: String = "0", cancel: String = "-", sep: String = "lf", body: String) {
            append("C\t").append(name).append('\t').append(enc).append('\t').append(sep).append('\t').append(guess).append('\t').append(knows)
                .append('\t').append(size).append('\t').append(cancel).append('\n').append(body).append("E\n")
        }
        for (f in listOf(
            "big-words.txt", "binary-words.bin", "common-words-mixed.txt", "common-words.txt", "dict-words.txt", "extra.dict", "gbk-words.txt",
            "initials-words.txt", "log-words.txt", "mixed-words.txt", "no-pinyin-most.txt", "no-pinyin-some.txt", "phrases.txt", "pinyin-first.txt",
            "rime-percent.dict.yaml", "rime-words.dict.yaml", "trad-big5.txt", "trad-words.txt", "userwords.txt", "voice-import.txt",
            "voice-writing.txt", "words.csv", "fields.html",
        )) {
            for (g in listOf("-", "dict")) case("uat-$f-$g", "raw", guess = g, knows = if (g == "-") "dict" else "-", size = "S", body = "U\tuat/fixtures/$f\n")
        }
        // a little over 1 MiB each: one count told mid-pass
        case("progress", "utf8", size = "S", body = "R\t65000\t你好 ni'hao {i}\n")
        case("progress-cancel", "utf8", size = "S", cancel = "0.2", body = "R\t65000\t你好 ni'hao {i}\n")
        case("late-gb", "utf8", size = "S", body = "R\t80000\t你好 ni'hao\nX\tc4e3bac3206e692768616f0a\n")
        case("late-gb-cancel", "utf8", size = "S", cancel = "0.45", body = "R\t95000\tni hao {i}\nX\tc4e3bac3206e692768616f0a\n")
        case("batch-distinct", "utf8", guess = "allA", body = "R\t4106\t{h}\n")
        case("batch-same", "utf8", guess = "dict", body = "R\t4106\t你好\n")
        case("batch-throw-late", "utf8", guess = "late", body = "R\t9000\t{h}\n")
        case("long-line", "utf8", body = "P\t${"x".repeat(9000)}\nL\t\nR\t30\t你好 ni'hao {i}\n")
        case("long-emoji", "utf8", body = "P\t${"x".repeat(4095)}😀 hao\nL\t\nR\t30\t你好 ni'hao\n")
        case("marks", "utf8", body = "L\t你好 ni'hao\nL\t${"!".repeat(4000)}你好 ni'hao\n")
        // a malformed byte about the readers' 64 KiB chars, after a NUL: binary when its window reads first
        for ((n, at) in listOf(1638 to "ff", 1640 to "ff", 3270 to "e4b8", 3277 to "c341")) {
            case("window-$n-$at", "utf8", body = "L\t你好 ni'hao\nX\t00\nR\t$n\tabcdefghij abcdefghij abcdefghi {i}\nX\t$at\nR\t5\t幽默 you'mo\n")
        }
        case("window-utf16", "utf16le", body = "X\tfffe\nL\t你好 ni'hao\nX\t0000\nR\t1700\tabcdefghij abcdefghij abcdefghi {i}\nX\t00dc\nR\t5\t幽默 you'mo\n")
        case("empty", "raw", body = "")
        case("bom-only", "raw", body = "X\tefbbbf\n")
        case("utf16-odd", "raw", body = "X\tfffe600f7d5920006e0069002700680061006f000a00\n")
        case("lone-low", "raw", body = "X\tfffe00dc0a00\n")
    }
}

/** Analyses each case of [ListCases]: its result, lines written, progress and guesses, and WordListFiles' answers. */
internal object ListDump {
    private val GUESS_DICT = mapOf(
        "你好" to "ni hao", "幽默" to "you mo", "輸入法" to "shu ru fa", "詞庫" to "ci ku", "電腦" to "dian nao", "資訊" to "zi xun",
        "網際網路" to "wang ji wang lu", "测试" to "ce shi", "蓝鲸" to "lan", "银行" to "yin hang", "啊" to "a",
    )
    private val KNOWN = HashSet<Pair<String, Int>>().also { known ->
        for ((t, p) in ListCases.WORDS + ListCases.TRADITIONAL) {
            val e = WordLists.entry(t, p) ?: continue
            val points = e.text.codePoints().toArray()
            if (points.size == e.syllables.size) points.forEachIndexed { i, c -> known += String(Character.toChars(c)) to e.syllables[i] }
        }
    }

    fun bytes(body: List<String>, enc: String, sep: String, root: File): ByteArray {
        val out = ByteArrayOutputStream()
        val cs = when (enc) {
            "utf16le", "utf16raw" -> Charsets.UTF_16LE
            "utf16be" -> Charsets.UTF_16BE
            else -> Charsets.UTF_8
        }
        val s = ListCases.separator(sep)
        for (line in body) {
            val (kind, rest) = line.substringBefore('\t') to line.substringAfter('\t', "")
            when (kind) {
                "L" -> out.write((listUnescape(rest) + s).toByteArray(cs))
                "P" -> out.write(listUnescape(rest).toByteArray(cs))
                "X" -> out.write(unhex(rest))
                "U" -> out.write(File(root, rest).readBytes())
                "R" -> {
                    val n = rest.substringBefore('\t').toInt()
                    val template = listUnescape(rest.substringAfter('\t'))
                    for (i in 0 until n) {
                        val l = template.replace("{i}", i.toString()).replace("{h}", String(Character.toChars(0x4E00 + i % 20902)))
                        out.write((l + s).toByteArray(cs))
                    }
                }
            }
        }
        return out.toByteArray()
    }

    private fun crc(lines: List<String>): String {
        val c = CRC32()
        for (l in lines) c.update((l + "\n").toByteArray())
        return java.lang.Long.toHexString(c.value)
    }

    private fun StringBuilder.lines(tag: String, lines: List<String>) {
        append(tag.uppercase()).append('\t').append(lines.size).append('\t').append(crc(lines)).append('\n')
        val shown = if (lines.size <= 8) lines else lines.take(4) + lines.takeLast(4)
        for (l in shown) append(tag).append('\t').append(listEscape(l)).append('\n')
    }

    fun run(input: String, root: File): String = buildString {
        val blocks = ArrayList<List<String>>()
        var current: ArrayList<String>? = null
        for (line in input.lines()) when {
            line.startsWith("C\t") -> current = arrayListOf(line)
            line == "E" -> blocks += current!!.also { current = null }
            current != null -> current!! += line
        }
        for (block in blocks) case(block, root)
    }

    private fun StringBuilder.case(block: List<String>, root: File) {
        val c = block[0].split('\t')
        val (name, enc, sep) = c.drop(1)
        val (guessKind, knowsKind) = c.drop(4)
        val bytes = bytes(block.drop(1), enc, sep, root)
        append("C\t").append(name).append('\t').append(bytes.size).append('\n')
        val written = ArrayList<String>()
        val progress = ArrayList<Float>()
        val batches = ArrayList<Int>()
        val cancel = c[7].takeIf { it != "-" }?.toFloat()
        val knows = knows(knowsKind)
        val guess = guess(guessKind, batches)
        val result = try {
            DictionaryFormat.analyse(
                { bytes.inputStream() },
                if (c[6] == "S") bytes.size.toLong() else 0L,
                { written += it },
                knows,
                guess,
            ) {
                progress += it
                if (cancel != null && it > cancel) throw CancellationException()
            }.let { a ->
                when (a) {
                    is Refused -> "Refused\t${a.reason}"
                    is Detected -> listOf(
                        "Detected", a.charset.name(), a.source, a.order ?: "-", a.reading, a.weight, a.words, a.textOnly, a.unread, a.guessed,
                        a.unguessed, a.refusedForBase ?: "-",
                    ).joinToString("\t")
                }
            }
        } catch (_: CancellationException) {
            "Cancelled"
        } catch (_: IOException) {
            "Error"
        }
        append("A\t").append(result).append('\n')
        lines("w", written)
        append("P\t").append(progress.joinToString(" ")).append('\n')
        append("G\t").append(batches.joinToString(" ")).append('\n')
        decodings(bytes)
    }

    private fun knows(kind: String): ((String, IntArray) -> Boolean)? = when (kind) {
        "dict" -> { t, s -> (t to s.single()) in KNOWN }
        "false" -> { _, _ -> false }
        "true" -> { _, _ -> true }
        else -> null
    }

    private fun guess(guessKind: String, batches: MutableList<Int>): ((List<String>) -> Map<String, String?>)? =
        when (guessKind) {
            "-" -> null
            else -> { texts ->
                batches += texts.size
                when (guessKind) {
                    "dict" -> texts.associateWith { GUESS_DICT[it] }
                    "none" -> texts.associateWith { null }
                    "allA" -> texts.associateWith { "a" }
                    "throw" -> error("the engine is gone")
                    "late" -> if (batches.size == 2) error("gone") else texts.associateWith { "a" }
                    else -> throw CancellationException("cancelled")
                }
            }
        }

    private fun StringBuilder.decodings(bytes: ByteArray) {
        val charset = WordListFiles.charset { bytes.inputStream() }
        append("F\t").append(charset.name())
        for (n in listOf(4096, 37, 3)) {
            val head = bytes.copyOf(minOf(n, bytes.size))
            append('\t').append(WordListFiles.isOwnExport(head)).append('\t').append(WordListFiles.isUserExport(head))
        }
        append('\n')
        val decoded = String(bytes, charset).let { s -> java.io.BufferedReader(java.io.StringReader(s)).readLines() }
        lines("b", WordListFiles.baseLines(decoded.asSequence()).toList())
        lines("d", WordLists.decode(bytes).lines())
        if (bytes.size < 20000) {
            for (l in decoded.take(15)) {
                val read = WordLists.line(l)
                append("q\t").append(listEscape(l)).append('\t')
                append(read?.let { "${listEscape(it.text)}\t${it.pinyin ?: "-"}\t${it.blocked}" } ?: "-").append('\t')
                val pinyin = read?.pinyin
                if (read != null && pinyin != null) {
                    append(entry(WordLists.entry(read.text, pinyin))).append('\t').append(entry(WordLists.blockedEntry(read.text, pinyin)))
                } else {
                    append("-\t-")
                }
                append('\t').append(read?.let { WordLists.isWordly(it.text) } ?: "-").append('\n')
            }
        }
    }

    fun entry(e: Entry?) = e?.let { "${listEscape(it.text)} ${it.apostrophed()}" } ?: "-"
}

/** WordLists' files op by op in a directory of its own: `pre`, `dir`, `open`, `add` and the rest (see [run]). */
internal object ListOps {
    private val PAIRS = listOf(
        "你好|ni'hao", "幽默|you'mo", "你|ni", "好|hao", "吗|ma", "拟|ni", "测试|ce'shi", "攻势|gong'shi", "A股|A'gu", "\"你 好\"|ni'hao",
        "👍|hao", "hello|H'E'L'L'O", "绿|lv",
    )

    fun generate(): String = buildString {
        val random = Random(20261203)
        repeat(30) { n ->
            append("N\tscript-$n\n")
            when (random.nextInt(6)) {
                0 -> append("pre\twords.added\t").append(listEscape("你好 ni'hao\n未知 的 行\n\n幽默 you'mo 3\n你好 ni'hao\n")).append('\n')
                1 -> append("pre\twords.blocked\t").append(listEscape("👍🏻 hao\n你好 ni'hao 1.5\n吗 ma x\n!? x\n")).append('\n')
                2 -> append("pre\twords.voice-always\t").append(listEscape("  你好 \n幽默\n\n别的\n")).append('\n')
                3 -> append("dir\twords.added\n")
                4 -> append("dir\twords.voice-always\n")
                else -> {}
            }
            append("open\n")
            repeat(4 + random.nextInt(14)) {
                val some = List(1 + random.nextInt(4)) { PAIRS[random.nextInt(PAIRS.size)] }.joinToString(",")
                when (random.nextInt(11)) {
                    0, 1 -> append("add\t").append(some)
                    2 -> append("remove\t").append(some)
                    3 -> append("block\t").append(some)
                    4 -> append("unblock\t").append(some)
                    5 -> append("putBack\t").append(some.split(',').joinToString(",") { "${random.nextInt(6)}:$it" })
                    6 -> append("setVoice\t").append(PAIRS[random.nextInt(PAIRS.size)].substringBefore('|')).append('\t').append(random.nextBoolean())
                    7 -> append("putVoice\t").append(random.nextBoolean()).append('\t').append(some.split(',').joinToString(",") { it.substringBefore('|') })
                    8 -> append("clear")
                    9 -> append("open")
                    else -> append("add\t").append(some)
                }
                append('\n')
            }
            append("open\n")
        }
    }

    private fun entries(s: String) = s.split(',').mapNotNull { p -> WordLists.entry(p.substringBefore('|'), p.substringAfter('|')) }

    private fun show(es: List<Entry>) = es.joinToString(",") { ListDump.entry(it) }

    fun run(script: String): String = Ops().run(script)

    private class Ops {
        private var dir: File? = null
        private var lists: WordLists? = null
        private var errors = 0

        private val ops: Map<String, (List<String>) -> Any?> = mapOf(
            "N" to { _ ->
                dir?.deleteRecursively()
                dir = Files.createTempDirectory("lists").toFile()
                errors = 0
                null
            },
            "pre" to { f -> File(dir, f[1]).writeText(listUnescape(f[2])).let { null } },
            "dir" to { f -> File(dir, f[1]).mkdirs().let { null } },
            "open" to { _ -> WordLists(JvmFiles(dir!!)) { errors++ }.also { lists = it }.let { null } },
            "add" to { f -> show(lists!!.addAll(entries(f[1]))) },
            "remove" to { f -> show(lists!!.removeAll(entries(f[1]))) },
            "block" to { f -> show(lists!!.blockAll(entries(f[1]))) },
            "unblock" to { f -> show(lists!!.unblockAll(entries(f[1]))) },
            "putBack" to { f -> show(lists!!.putBack(f[1].split(',').mapNotNull { p -> entries(p.substringAfter(':')).firstOrNull()?.let { IndexedValue(p.substringBefore(':').toInt(), it) } })) },
            "setVoice" to { f -> lists!!.setVoiceAlways(f[1], f[2].toBoolean()) },
            "putVoice" to { f -> lists!!.putVoiceAlways(f[2].split(','), f[1].toBoolean()) },
            "clear" to { _ -> lists!!.clear() },
        )

        fun run(script: String): String = try {
            replay(script)
        } finally {
            dir?.deleteRecursively()
        }

        private fun replay(script: String): String = buildString {
            for (line in script.lines().filter { it.isNotEmpty() }) {
                val f = line.split('\t')
                append(">\t").append(listEscape(line)).append('\n')
                val result = (ops[f[0]] ?: error(line))(f)
                if (result != null && result != Unit) append("r\t").append(result).append('\n')
                val l = lists
                if (l != null && f[0] != "N") {
                    append("s\t").append(show(l.addedWords)).append('\t').append(show(l.blockedWords)).append('\t')
                        .append(l.voiceAlways.joinToString(",")).append('\t').append(l.addedChanges).append('\t').append(errors).append('\n')
                }
                if (f[0] == "N") lists = null
                for (name in listOf(WordLists.ADDED, WordLists.BLOCKED, WordLists.ALWAYS)) {
                    val file = File(dir, name)
                    append("f\t").append(name).append('\t')
                    append(if (file.isFile) listEscape(file.readText()) else if (file.isDirectory) "<dir>" else "-").append('\n')
                }
            }
        }
    }
}
