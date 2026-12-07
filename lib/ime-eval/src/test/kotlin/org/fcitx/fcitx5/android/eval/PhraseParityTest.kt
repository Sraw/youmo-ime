/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.eval

import org.fcitx.fcitx5.android.engine.data.PinyinData
import org.fcitx.fcitx5.android.engine.data.PinyinDataBuilder
import org.fcitx.fcitx5.android.engine.phrase.CharInfo
import org.fcitx.fcitx5.android.engine.phrase.CharInfoBuilder
import org.fcitx.fcitx5.android.engine.pinyin.NineKeyLetters
import org.fcitx.fcitx5.android.engine.pinyin.ShuangpinScheme
import org.fcitx.fcitx5.android.engine.pinyin.Syllables
import org.fcitx.fcitx5.android.engine.stroke.StrokeShape
import org.junit.Rule
import org.junit.Test
import java.io.File
import java.nio.ByteBuffer
import java.util.Locale
import kotlin.random.Random

/**
 * The Rust engine's golden files for `engine/phrase` (lib/engine-rs/parity/phrase): made-up 拆字, emoji, custom
 * phrases, common words, `charinfo.data` and a small `pinyin.data` to weigh characters by, and the Kotlin engine's
 * answers over them ([PhraseDump]), which `cargo test` holds the Rust port to. This test holds the Kotlin engine to
 * them. `-Pparity.record=true` writes them anew.
 * contract: lib/engine-rs/parity/phrase, read by lib/engine-rs/core/tests/phrase_parity.rs; mutation cannot see it.
 */
class PhraseParityTest {
    @get:Rule
    val golden = SameLines()

    @Test
    fun kotlinAnswersAsTheGoldenFilesSay() {
        val dir = File(System.getProperty("parity.dir") ?: "../engine-rs/parity", "phrase")
        if (System.getProperty("parity.record") == "true") record(dir)
        // the made-up data as its generator and the builders make it now: either changed and not recorded fails here
        val made = Made(Random(SEED))
        golden.checkBytes(CHAR_INFO, File(dir, CHAR_INFO).readBytes(), made.charInfo())
        golden.checkBytes(PINYIN, File(dir, PINYIN).readBytes(), made.data())
        for ((name, text) in textsOf(made)) golden.check(name, File(dir, name).readText().lines(), text.lines())
        val scripts = scriptsOf(made)
        for (name in DUMPS) {
            val expected = File(dir, name).readText()
            // the script back: inputs and the settings between them
            val script = expected.lineSequence().filter { it.startsWith('#') || it.startsWith('@') }.map { if (it[0] == '#') it.substring(1) else it }
            golden.checkScript(name, script.toList(), scripts.getValue(name))
            val actual = StringBuilder().also { dump(dir).run(script, it) }.toString()
            golden.check(name, expected.lines(), actual.lines())
        }
    }

    private fun dump(dir: File) = PhraseDump(
        PhraseFiles.texts(
            dir,
            CharInfo.load(ByteBuffer.wrap(File(dir, CHAR_INFO).readBytes())),
            PinyinData.load(ByteBuffer.wrap(File(dir, PINYIN).readBytes())),
        )
    )

    private fun record(dir: File) {
        val made = Made(Random(SEED))
        dir.mkdirs()
        File(dir, CHAR_INFO).writeBytes(made.charInfo())
        File(dir, PINYIN).writeBytes(made.data())
        for ((name, text) in textsOf(made)) File(dir, name).writeText(text)
        val scripts = scriptsOf(made)
        for (name in DUMPS) File(dir, name).bufferedWriter().use { dump(dir).run(scripts.getValue(name).asSequence(), it) }
    }

    // after the data, in this order: the generator's draws go on from one to the next
    private fun textsOf(made: Made) = listOf(
        "chaizi.txt" to made.chaizi(), "emoji.txt" to made.emoji(), "phrases.txt" to PHRASES, "common.txt" to made.common(), "guesses.tsv" to made.guesses(),
    )

    private fun scriptsOf(made: Made) = mapOf(
        CHARS_DUMP to made.charScript(), PARTS to made.partsScript(), KEYED to made.keyedScript(),
        PHRASES_DUMP to made.phraseScript(), COMMON to made.commonScript(), EMOJI_DUMP to made.emojiScript(),
    )

    /** Characters from U+4E00 and spellings of two or three syllables, most spelling several, some a character twice. */
    private class Made(private val random: Random) {
        private val chars = List(CHARS) { Character.toString(0x4e00 + it) }
        private val spellings = LinkedHashMap<String, List<String>>()
        private val words = LinkedHashMap<String, List<String>>()
        private val common = ArrayList<Pair<String, List<String>>>()

        init {
            repeat(SPELLINGS) {
                val s = List(2 + random.nextInt(2)) { SYLLABLES.random(random) }
                spellings.getOrPut(s.joinToString("")) { List(1 + random.nextInt(11)) { chars.random(random) } }
            }
            repeat(EMOJI_WORDS) {
                val s = List(1 + random.nextInt(3)) { SYLLABLES.random(random) }
                words[s.joinToString("") { chars.random(random) }] = s
            }
            repeat(COMMON_WORDS) {
                val s = List(2 + random.nextInt(4)) { SYLLABLES.random(random) }
                common += s.joinToString("") { chars.random(random) } to s
            }
        }

        fun chaizi() = buildString {
            append("# 拆字\n\n")
            for ((s, c) in spellings) append("$s\t${c.joinToString(" ")}\n")
            append("Bad\t丁\nnone\t\nab\n")
        }

        fun emoji() = buildString {
            append("# emoji\n@smileys\t😀 😁 😂\n@people\t👍\n日期\t📅 🗓\n时间\t⏰ 🕐 ⌚\n")
            for ((w, s) in words) {
                val e = List(1 + random.nextInt(12)) { EMOJI.random(random) }.joinToString(" ")
                append(if (random.nextInt(6) == 0) "$w\t$e\n" else "$w\t$e\t${s.joinToString(" ")}\n")
            }
            append("太长太长太长太长太长\t😀\tchang\n空\t\n")
        }

        fun common() = buildString {
            append("# youmo-common-words 1\n# mine\n")
            for ((i, p) in common.withIndex()) {
                val (w, s) = p
                val r = List(1 + random.nextInt(4)) { chars.random(random) + if (random.nextBoolean()) chars.random(random) else "" }.joinToString(" ")
                append(if (i % 5 == 0) "$w $r\n" else "$w[${s.joinToString("'")}] $r\n")
            }
            append("略[lve] 略略\n坏[xx] 好\n空[kong]\n没有\n")
        }

        fun guesses() = buildString { for ((i, p) in common.withIndex()) if (i % 10 == 0) append("${p.first}\t${p.second.joinToString(" ")}\n") }

        fun charInfo(): ByteArray {
            val b = CharInfoBuilder().radicals(sequenceOf("1; 2F00; 4E00", "85; 2F54; 6C34", "9; 2F08; 4EBA"), "radicals")
            val radicals = listOf("1", "85", "9", "85'")
            val shown = chars.take(CHARS - NO_INFO)
            b.unihan(shown.asSequence().map { "U+%X\tkRSUnicode\t%s.%d".format(Locale.ROOT, it.codePointAt(0), radicals.random(random), random.nextInt(9)) }, "unihan")
            val ordered = shown.filter { random.nextInt(3) != 0 }.toSet()
            b.unihan((shown - ordered).filter { random.nextBoolean() }.asSequence().map { "U+%X\tkTotalStrokes\t%d".format(Locale.ROOT, it.codePointAt(0), 1 + random.nextInt(20)) }, "total")
            val parts = listOf("氵", "亻", "一", "工", "口", "木")
            b.chaizi(shown.filter { random.nextInt(4) != 0 }.asSequence().map { c -> "$c\t" + List(1 + random.nextInt(2)) { List(2 + random.nextInt(2)) { parts.random(random) }.joinToString(" ") }.joinToString("\t") })
            val shapes = StrokeShape.entries.filter { it.code.isNotEmpty() }
            return b.orders(ordered.asSequence().map { c -> "$c\t" + List(1 + random.nextInt(14)) { shapes.random(random).code }.joinToString(" ") }, "orders").build().toByteArray()
        }

        fun data(): ByteArray {
            val b = PinyinDataBuilder().unigram("<unk>", -8f, 0f)
            for (c in chars) {
                // some unscored: the lowest weight
                if (random.nextInt(8) != 0) b.unigram(c, -(1 + random.nextInt(40) * 0.125f), 0f)
                b.entry(c, IntArray(1) { Syllables.id(SYLLABLES.random(random)) })
            }
            return b.build().toByteArray()
        }

        fun charScript(): List<String> =
            listOf("@mode charinfo") + List(80) { List(1 + random.nextInt(6)) { chars.random(random) }.joinToString("") } + listOf("a丁b", "😀", "氵亻", "一")

        private fun encode(scheme: ShuangpinScheme, s: String) = SpellingCuts.cut(s).joinToString("") { scheme.encode(Syllables.id(it)).orEmpty() }

        fun partsScript(): List<String> {
            val out = mutableListOf("@mode chaizi")
            repeat(60) { out += spellings.keys.random(random) }
            out += listOf("zzz", "a", "shuishui")
            for (name in SCHEMES) {
                val scheme = PhraseDump.scheme(name)
                out += "@mode sp $name"
                repeat(40) {
                    val s = spellings.keys.random(random)
                    out += listOf(encode(scheme, s), s, encode(scheme, s).dropLast(1))
                }
                repeat(10) { out += String(CharArray(2 + random.nextInt(5)) { "abcdefghijklmnopqrstuvwxyz;".random(random) }) }
            }
            return out
        }

        fun keyedScript(): List<String> {
            val out = ArrayList<String>()
            for ((keyboard, scheme) in listOf("nine" to "-", "g14" to "-", "g18" to "-", "nine" to "ZIRANMA", "ninesp" to "XIAOHE", "g14" to "MICROSOFT")) {
                val letters = PhraseDump.keyboard(keyboard)
                val sp = scheme.takeIf { it != "-" }?.let(PhraseDump::scheme)
                out += "@mode keyed $keyboard $scheme"
                repeat(50) {
                    val s = spellings.keys.random(random)
                    val typed = typings(letters, if (sp == null) s else encode(sp, s))
                    out += typed.take(2)
                    typed.firstOrNull()?.let { t -> out += t.dropLast(1); out += t.substring(0, 1 + random.nextInt(t.length)) + s.last() }
                }
                out += listOf("a", "", "1", "zz")
            }
            return out
        }

        private fun typings(letters: NineKeyLetters, spelling: String) = letters.typings(spelling).shuffled(random)

        fun phraseScript(): List<String> {
            val out = mutableListOf("@mode phrases", "@now 2026-03-07 09:04:05")
            out += listOf("O\trq", "O\tsj", "O\txq", "O\thi", "O\thi,rq", "O\tab", "O\tmulti", "O\tnone", "O\txq,sj,rq", "O\tnihao")
            out += listOf("L\tr", "L\tn", "L\tnih", "L\tz", "L\t", "L\tmult", "L\tmultii")
            out += listOf("K\trq", "K\thi", "K\tnone", "K\tnihao")
            out += listOf("P\trq\t0\t日 人^ 如~", "P\thi\t1\t你好 嗨 你好~", "P\thi,rq\t0\t今天 你好^ 好", "P\tnone\t0\ta b", "P\tnh\t2\t你 你好 呢~ 你好^", "P\trq\t5\t日")
            out += listOf("A", "F", "B\t日期", "B\t时间", "B\t星期", "B\t其他")
            out += TEMPLATES.map { "X\t$it" }
            out += FILES.map { "R\t$it" }
            out += listOf("@letters nine", "K\t74", "K\t44", "K\t64426", "K\t7", "@letters g14", "K\t" + NineKeyLetters.G14.typings("rq").first(), "@letters zhuyin", "K\t74")
            out += listOf("@letters -", "@builtins off", "K\trq", "@builtins on", "@now 2027-12-31 23:59:58", "O\trq,sj,xq", "B\t日期", "@now 2024-02-29 00:00:00", "O\txq,rq")
            out += listOf("pin\trq\t新的", "O\trq", "remove\trq\t#\$year-\$month_mm-\$day_dd", "O\trq", "A", "F", "remove\thi\t你好", "pin\tzz\t在", "O\tzz", "B\t日期")
            out += listOf("@refuse on", "pin\tsj\t不存", "O\tsj", "remove\tzz\t在", "O\tzz", "@refuse off", "remove\tzz\t在", "O\tzz", "F")
            return out
        }

        fun commonScript(): List<String> {
            val out = mutableListOf("@mode common", "F")
            fun typed(s: List<String>) = listOf(s.joinToString(""), s.joinToString("'"), s.take(3).joinToString(""), s.joinToString("") { it.take(1) }, s.joinToString("").dropLast(1))
            repeat(40) { out += typed(common.random(random).second).map { "T\t$it" } }
            out += listOf("T\tlve", "T\tlue", "T\tl", "T\t'", "T\txian", "T\txi'an")
            repeat(10) { out += "Y\t${common.random(random).first}" }
            out += "Y\t略"
            out += "@letters nine"
            repeat(25) { common.random(random).second.let { s -> NineKeyLetters.STANDARD.typings(s.joinToString("")).take(2).forEach { out += "T\t$it" }; out += "Y\t${common.random(random).first}" } }
            out += listOf("@letters -", "@spelling ZIRANMA")
            val zrm = PhraseDump.scheme("ZIRANMA")
            repeat(25) { common.random(random).second.let { s -> out += "T\t" + s.joinToString("") { zrm.encode(Syllables.id(it)).orEmpty() } } }
            out += listOf("Y\t${common[1].first}", "@letters ninesp")
            repeat(10) { common.random(random).second.let { s -> NineKeyLetters.NINE_SP.typings(s.joinToString("") { zrm.encode(Syllables.id(it)).orEmpty() }).take(1).forEach { out += "T\t$it" } } }
            out += listOf("@letters -", "@spelling -")
            val (w, s) = common[2]
            out += listOf("T\t${s.joinToString("")}", "R\t${common[2].first} ${common[3].first}\tx", "R\t$w\t${"x"}", "F", "@refuse on", "R\t${common[4].first}\ty", "F", "@refuse off")
            out += COMMON_FILES.map { "I\t$it" }
            return out
        }

        fun emojiScript(): List<String> {
            val out = mutableListOf("@mode emoji")
            for ((w, s) in words.entries.shuffled(random).take(40)) out += listOf("S\t${s.joinToString("")}", "S\t${s.joinToString("").take(1 + random.nextInt(3))}", "E\t$w")
            out += listOf("S\t", "S\tA", "S\tzhong guo", "S\txx", "E\t日期", "E\t没有")
            fun cands() = List(random.nextInt(7)) { (if (random.nextInt(3) == 0) words.keys.random(random) else chars.random(random)) + listOf("", "", "~", "^").random(random) }.joinToString(" ")
            repeat(40) { out += "P\t${words.keys.random(random)}${listOf("", "~").random(random)} ${cands()}" }
            out += listOf("P\t日期 今天 📅", "P\t时间 a^ b^ c^", "P\t", "P\t日期~ x")
            for (parts in listOf("none", "chaizi", "ZIRANMA", "MICROSOFT")) {
                out += "@mode emoji $parts"
                val key = if (parts == "chaizi" || parts == "none") "u" else "U"
                val scheme = if (key == "U") PhraseDump.scheme(parts) else null
                repeat(25) {
                    val s = spellings.keys.random(random)
                    out += "A\t$key${if (scheme == null) s else encode(scheme, s)}\t${cands()}"
                    out += "A\t${words.keys.random(random)}\t${words.keys.random(random)} ${cands()}"
                }
                out += listOf("A\tua\t啊 a~", "A\tuao\t凹 奥^", "A\tu\t", "A\tU\tx", "A\t日期\t日期 今天")
            }
            return out
        }
    }

    // a spelling's syllables, longest first: as [Made]'s spellings were joined
    private object SpellingCuts {
        fun cut(s: String): List<String> {
            fun from(at: Int): List<String>? {
                if (at == s.length) return emptyList()
                for (to in minOf(s.length, at + 6) downTo at + 1) {
                    val y = s.substring(at, to)
                    if (Syllables.id(y) >= 0) from(to)?.let { return listOf(y) + it }
                }
                return null
            }
            return from(0).orEmpty()
        }
    }

    private companion object {
        const val SEED = 20261202
        const val CHARS = 600
        const val NO_INFO = 40
        const val SPELLINGS = 300
        const val EMOJI_WORDS = 160
        const val COMMON_WORDS = 80

        val SYLLABLES = listOf("shui", "gong", "mu", "ren", "kou", "nv", "lv", "yue", "zhang", "xian", "er", "ai", "ou", "ang", "a", "e", "o", "shuang", "zhuang", "lve", "jiong", "ri", "wang", "men", "xi", "an", "chong", "qing", "ni", "hao")
        val EMOJI = listOf("😀", "😁", "😂", "🙂", "👍", "❤️", "🔥", "🎉", "🐱", "🍎", "⭐", "🌙", "🚗", "📅")
        val SCHEMES = listOf("ZIRANMA", "MICROSOFT", "XIAOHE", "SHOUDAO", "LUAN17")

        val PHRASES = """
            ; a comment
            # another
            rq,1=今天
            rq,0=关了
            hi,1=你好
            hi,2=#${'$'}year年
            hi,3=#${'$'}yaer and ${'$'}{month}
            ab,1=
            ab,2=""
            ab,3="a\nb"
            multi,1=
            line one
            line two
            xq,5=周${'$'}weekday
            nihao,1=你好呀
            nh,1=你好
            nh,1=呢
            Bad key,1=x
            zz
        """.trimIndent() + "\n"

        val TEMPLATES = listOf(
            "\$year-\$month_mm-\$day_dd", "\${year}年\${month}月", "\$\$ and \$", "\$5 \$ \${", "\${lua:x} \$yaer", "\$weekday_cn \$weekday",
            "\$fullhour:\$minute:\$second \$halfhour \$ampm \$ampm_cn", "\$year_yy \$year_cn \$year_yy_cn \$month_cn \$day_cn", "\$fullhour_cn \$halfhour_cn \$minute_cn \$second_cn",
            "plain", "", "\$_x \$a1b2", "价\$\$100", "\${}", "\${day", "\$年",
        )

        val FILES = listOf("a,1=x\\nb,2=y", "a,1=\\nl1\\nl2\\nb,1=z", "a,1=\"q\\\\n\"", ";c\\n#d\\nk,3=v\\nk,1=w", "k,x=1", "=v\\n,1=v", "a,1=x\\r\\nb,1=y\\n\\n")

        val COMMON_FILES = listOf(
            "# youmo-common-words 1\\n略[lve] 略略\\n新词[xin ci] 新",
            "# youmo-common-words 2\\nx[a] y",
            "﻿# youmo-common-words 1\\n# c\\n坏[xx] 好\\n空[kong]\\n好[hao] a b c d e f g h i j k",
            "长长长长长长长长长长长长长长长长长[chang] x\\n词[ci] 有 空格\\n词[ci] 多",
            "",
        )

        const val PINYIN = "pinyin.data"
        const val CHAR_INFO = "charinfo.data"

        const val CHARS_DUMP = "charinfo.tsv"
        const val PARTS = "parts.tsv"
        const val KEYED = "keyed.tsv"
        const val PHRASES_DUMP = "phrases.tsv"
        const val COMMON = "common.tsv"
        const val EMOJI_DUMP = "emoji.tsv"
        val DUMPS = listOf(CHARS_DUMP, PARTS, KEYED, PHRASES_DUMP, COMMON, EMOJI_DUMP)
    }
}
