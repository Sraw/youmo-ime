/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.eval

import org.fcitx.fcitx5.android.engine.data.CodeTable
import org.fcitx.fcitx5.android.engine.data.PinyinData
import org.fcitx.fcitx5.android.engine.data.PinyinDataBuilder
import org.fcitx.fcitx5.android.engine.data.ReadingSource
import org.fcitx.fcitx5.android.engine.data.ToneSources
import org.fcitx.fcitx5.android.engine.phrase.CharInfo
import org.fcitx.fcitx5.android.engine.phrase.CharInfoBuilder
import org.fcitx.fcitx5.android.engine.pinyin.Syllables
import org.fcitx.fcitx5.android.engine.reading.Reading
import org.fcitx.fcitx5.android.engine.reading.Zhuyin
import org.fcitx.fcitx5.android.engine.stroke.StrokeShape
import org.fcitx.fcitx5.android.engine.stroke.Strokes
import org.junit.Rule
import org.junit.Test
import java.io.File
import java.nio.ByteBuffer
import java.util.Locale
import kotlin.random.Random

/**
 * The Rust engine's golden files for `engine/reading` (lib/engine-rs/parity/reading): a made-up `pinyin.data` with
 * tones and readings (some characters and words as Unihan and phrase-pinyin-data have them, the rest random), a
 * `charinfo.data` and a `stroke.data`, and the Kotlin engine's answers over them ([ReadingDump]), which `cargo test`
 * holds the Rust port to. This test holds the Kotlin engine to them. `-Pparity.record=true` writes them anew.
 * contract: lib/engine-rs/parity/reading, read by lib/engine-rs/core/tests/reading_parity.rs; mutation cannot see it.
 */
class ReadingParityTest {
    @get:Rule
    val golden = SameLines()

    @Test
    fun kotlinAnswersAsTheGoldenFilesSay() {
        val dir = File(System.getProperty("parity.dir") ?: "../engine-rs/parity", "reading")
        if (System.getProperty("parity.record") == "true") record(dir)
        // the made-up data as its generator and the builders make it now: either changed and not recorded fails here
        val made = Made(Random(SEED))
        golden.checkBytes(PINYIN, File(dir, PINYIN).readBytes(), made.data())
        golden.checkBytes(CHAR_INFO, File(dir, CHAR_INFO).readBytes(), made.charInfo())
        golden.checkBytes(STROKES, File(dir, STROKES).readBytes(), made.strokes())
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

    private fun dump(dir: File) = ReadingDump(
        PinyinData.load(ByteBuffer.wrap(File(dir, PINYIN).readBytes())),
        CharInfo.load(ByteBuffer.wrap(File(dir, CHAR_INFO).readBytes())),
        Strokes(CodeTable.load(ByteBuffer.wrap(File(dir, STROKES).readBytes()))) { 0f },
    )

    private fun record(dir: File) {
        val made = Made(Random(SEED))
        dir.mkdirs()
        File(dir, PINYIN).writeBytes(made.data())
        File(dir, CHAR_INFO).writeBytes(made.charInfo())
        File(dir, STROKES).writeBytes(made.strokes())
        val scripts = scriptsOf(made)
        for (name in DUMPS) File(dir, name).bufferedWriter().use { dump(dir).run(scripts.getValue(name).asSequence(), it) }
    }

    // after the files: the generator's draws go on from them
    private fun scriptsOf(made: Made) = mapOf(READINGS to made.readingScript(), CARDS to made.cardScript(), TONES to made.toneScript())

    /** The fixed characters and words, and random ones from U+5200 with one to three readings, words of them. */
    private class Made(private val random: Random) {
        private val chars = List(CHARS) { Character.toString(0x5200 + it) }
        private val readings = LinkedHashMap<String, List<Reading>>()
        private val words = LinkedHashMap<String, List<Reading>>()
        private val all = FIXED_CHARS + chars

        init {
            for (c in chars) readings[c] = List(1 + random.nextInt(3)) { Reading(Syllables.id(SYLLABLES.random(random)), 1 + random.nextInt(5)) }.distinct()
            repeat(WORDS) {
                val cs = List(2 + random.nextInt(3)) { chars.random(random) }
                words[cs.joinToString("")] = cs.map { c -> if (random.nextInt(10) == 0) Reading(Syllables.id(SYLLABLES.random(random)), 1 + random.nextInt(5)) else readings.getValue(c).random(random) }
            }
        }

        fun data(): ByteArray {
            val b = PinyinDataBuilder().unigram(PinyinDataBuilder.UNKNOWN, -7f, 0f)
            FIXED_WORDS.forEach { (w, r, p) -> b.unigram(w, p, 0f).entry(w, syl(r)) }
            b.bigram("行", "江", -1f, 0f).bigram("银行", "江", -1f, 0f).bigram("江", "行", -1f, 0f)
            b.entry("了", syl("liao"), -3f).entry("能", syl("nai"), -5f)
            b.entry("行", syl("hang"), -1f).entry("行", syl("heng"), -3f).entry("银行", syl("yin xing"), -2f)
            for ((c, r) in FIXED_ALONE) b.entry(c, syl(r))
            for ((source, text) in SOURCES) {
                ToneSources.chars(text.trimIndent().lineSequence(), source.field) { cp, s, t -> b.charTone(cp, s, t).charReading(source, cp, s, t) }
            }
            ToneSources.phrases(PHRASES.trimIndent().lineSequence(), "phrases", b::wordTones)
            for ((c, rs) in readings) {
                if (random.nextInt(8) != 0) b.unigram(c, -(2 + random.nextInt(40) * 0.125f), 0f)
                rs.forEachIndexed { i, r -> b.entry(c, intArrayOf(r.syllable), -i.toFloat()) }
                // some unknown to the tone table, some read by no source
                if (random.nextInt(6) == 0) continue
                for (r in rs) {
                    b.charTone(c.codePointAt(0), r.syllable, r.tone)
                    val sources = ReadingSource.entries.filter { random.nextInt(3) == 0 }
                    for (s in sources) b.charReading(s, c.codePointAt(0), r.syllable, r.tone)
                }
            }
            for ((w, rs) in words) {
                b.unigram(w, -(2 + random.nextInt(32) * 0.125f), 0f).entry(w, IntArray(rs.size) { rs[it].syllable })
                if (random.nextBoolean()) b.wordTones(w, IntArray(rs.size) { rs[it].syllable }, ByteArray(rs.size) { rs[it].tone.toByte() })
            }
            val listed = words.keys.toList()
            List(WORDS / 2) { listed.random(random) to listed.random(random) }.distinct().forEach { (p, w) -> b.bigram(p, w, -1f, 0f) }
            return b.build().toByteArray()
        }

        fun charInfo(): ByteArray {
            val b = CharInfoBuilder().radicals(sequenceOf("1; 2F00; 4E00", "85; 2F54; 6C34", "9; 2F08; 4EBA", "60; 2F3B; 5F73", "30; 2F1D; 53E3"), "radicals")
            val shown = all.filter { random.nextInt(8) != 0 }
            val radicals = listOf("1", "85", "9", "60", "30", "85'")
            b.unihan(shown.asSequence().map { "U+%X\tkRSUnicode\t%s.%d".format(Locale.ROOT, it.codePointAt(0), radicals.random(random), random.nextInt(12)) }, "unihan")
            val ordered = shown.filter { random.nextInt(3) == 0 }.toSet()
            b.unihan((shown - ordered).filter { random.nextBoolean() }.asSequence().map { "U+%X\tkTotalStrokes\t%d".format(Locale.ROOT, it.codePointAt(0), 1 + random.nextInt(16)) }, "total")
            b.chaizi(shown.filter { random.nextInt(3) != 0 }.asSequence().map { c -> "$c\t" + List(1 + random.nextInt(2)) { List(2 + random.nextInt(2)) { PARTS.random(random) }.joinToString(" ") }.joinToString("\t") })
            val shapes = StrokeShape.entries.filter { it.code.isNotEmpty() }
            return b.orders(ordered.asSequence().map { c -> "$c\t" + List(1 + random.nextInt(14)) { shapes.random(random).code }.joinToString(" ") }, "orders").build().toByteArray()
        }

        fun strokes(): ByteArray {
            val text = buildString {
                append("# made\n---\n...\n\n")
                for (c in all.filter { random.nextInt(4) != 0 }) {
                    repeat(1 + random.nextInt(2)) { append("$c\t${List(1 + random.nextInt(16)) { Strokes.KEYS.random(random) }.joinToString("")}\n") }
                }
            }
            return Strokes.read(text.reader().buffered(), "made").build().toByteArray()
        }

        private fun text(): String = List(1 + random.nextInt(5)) { if (random.nextInt(3) == 0) FIXED_CHARS.random(random) else chars.random(random) }.joinToString("")

        private fun texts(): List<String> = FIXED_TEXTS + words.keys.shuffled(random).take(60) + List(60) { text() }

        private fun singles(): List<String> = FIXED_CHARS + TRADITIONAL + chars.shuffled(random).take(60) + listOf("𠀀", "a", "😀")

        // a hint as typed: each character's spelling, a wrong one, several, or marked
        private fun hint(text: String): String {
            val cps = text.codePoints().toArray()
            if (random.nextInt(12) == 0) return SYLLABLES.random(random)
            return cps.joinToString(" ") { cp ->
                val rs = readings[Character.toString(cp)] ?: listOf(Reading(Syllables.id(SYLLABLES.random(random)), 1 + random.nextInt(5)))
                val r = rs.random(random)
                when (random.nextInt(5)) {
                    0 -> SYLLABLES.random(random)
                    1 -> r.pinyin
                    2 -> if (cps.size == 1) (rs.map { Syllables.spelling(it.syllable) } + SYLLABLES.random(random)).shuffled(random).take(3).joinToString("/") else Syllables.spelling(r.syllable)
                    else -> Syllables.spelling(r.syllable)
                }
            }
        }

        private fun spec(w: String, rs: List<Reading>): String = when (random.nextInt(4)) {
            0 -> "!$w=" + rs.joinToString(".") { Syllables.spelling(it.syllable) }
            1 -> w.substring(0, 1) + "=" + Syllables.spelling(rs[0].syllable) + " " + w.substring(1) + "=" + rs.drop(1).joinToString(".") { Syllables.spelling(it.syllable) }
            else -> "$w=" + rs.joinToString(".") { Syllables.spelling(it.syllable) }
        }

        fun readingScript(): List<String> {
            val out = mutableListOf<String>()
            val texts = texts()
            val singles = singles()
            for (style in listOf("pinyin", "zhuyin", "off")) {
                out += "@style $style"
                out += "@before -"
                for (t in texts) out += "O\t$t"
                out += FIXED_WORD_SPECS.map { "W\t$it" }
                for ((w, rs) in words.entries.shuffled(random).take(40)) out += "W\t$w\t${spec(w, rs)}"
                for (c in singles) out += listOf("A\t$c", "R\t$c", "N\t$c", "L\t$c\t${firstShown(c)}")
                for (t in texts.shuffled(random).take(60)) out += "H\t$t\t${hint(t)}"
                out += FIXED_HINTS.map { "H\t$it" }
                for (before in BEFORES + List(6) { text() }) {
                    out += "@before $before"
                    for (c in singles.shuffled(random).take(30) + FIXED_CHARS) out += listOf("A\t$c", "R\t$c", "N\t$c\t${hint(c)}", "H\t$c\t${hint(c)}")
                }
            }
            return out
        }

        private fun firstShown(c: String): String = when (random.nextInt(4)) {
            0 -> ""
            1 -> SYLLABLES.random(random)
            else -> (readings[c] ?: listOf(Reading(Syllables.id("xing"), 2))).random(random).let { if (random.nextBoolean()) it.pinyin else it.zhuyin }
        }

        private fun cardSpec(c: String): String {
            val r = (readings[c] ?: listOf(Reading(Syllables.id(SYLLABLES.random(random)), 2))).random(random)
            val other = Syllables.spelling(Syllables.id(SYLLABLES.random(random)))
            return when (random.nextInt(4)) {
                0 -> Syllables.spelling(r.syllable) + "?"
                1 -> other + (1 + random.nextInt(5))
                else -> Syllables.spelling(r.syllable) + r.tone
            }
        }

        fun cardScript(): List<String> {
            val out = mutableListOf("@style pinyin")
            val singles = singles()
            for (before in listOf("-") + BEFORES) {
                out += "@before $before"
                for (c in singles) out += listOf("C\t$c", "C\t$c\t${cardSpec(c)}")
            }
            for (t in texts() + listOf("行行行行行行行行行行行行行行行行行行行行行行行行行行", "OK", "行a江")) out += listOf("K\t$t", "F\t$t\t${random.nextInt(6)}")
            for (rs in readings.values.shuffled(random).take(80)) {
                val r = rs.random(random)
                out += "G\t${r.pinyin}\t${if (random.nextInt(3) == 0) "" else r.zhuyin}"
            }
            out += FIXED_CARD_READINGS.map { "G\t$it" }
            for (m in MARKED + readings.values.flatten().shuffled(random).take(60).map(Reading::pinyin)) out += "M\t$m"
            for (s in SYLLABLES + listOf("lue", "nue", "yu", "xiong", "hm", "hng", "ei", "o", "yo")) out += "T\t$s\t${random.nextInt(6)}"
            for (s in SYLLABLES) Zhuyin.of(s)?.let { out += "Y\t$it" }
            out += listOf("Y\tㄅ", "Y\tㄏㄤˊ", "Y\txing", "Y\tㄦ", "Y\tㄇ")
            return out
        }

        fun toneScript(): List<String> {
            val out = mutableListOf<String>()
            for (c in singles()) {
                out += "E\t$c"
                for (s in (readings[c]?.map { Syllables.spelling(it.syllable) } ?: emptyList()) + SYLLABLES.random(random)) out += "V\t$c\t$s"
            }
            for (c in FIXED_CHARS) out += listOf("V\t$c\txing", "V\t$c\thang")
            for ((w, rs) in words.entries.toList() + FIXED_WORDS.map { (w, r, _) -> w to r.split(' ').map { Reading(Syllables.id(it), 0) } }.toMap().entries) {
                val dotted = rs.joinToString(".") { Syllables.spelling(it.syllable) }
                out += listOf("U\t$w\t$dotted", "U\t$w\t$dotted\tword", "U\t$w\t${rs.drop(1).joinToString(".") { Syllables.spelling(it.syllable) }}")
            }
            out += listOf("U\t行a\txing.a", "U\t𠀀\the", "U\t银行\tyin.xing\tword", "U\t银行\tyin.hang\tword", "U\t道行\tdao.xing\tword")
            return out
        }
    }

    private companion object {
        const val SEED = 20261202
        const val CHARS = 240
        const val WORDS = 300

        const val PINYIN = "pinyin.data"
        const val CHAR_INFO = "charinfo.data"
        const val STROKES = "stroke.data"
        const val READINGS = "readings.tsv"
        const val CARDS = "cards.tsv"
        const val TONES = "tones.tsv"
        val DUMPS = listOf(READINGS, CARDS, TONES)

        val SYLLABLES = listOf(
            "xing", "hang", "heng", "he", "huo", "hu", "le", "liao", "zi", "de", "di", "shi", "er", "r", "m", "ng", "n",
            "lv", "lve", "nv", "jiong", "zhuang", "yi", "a", "o", "e", "ai", "ou", "wang", "men", "chun", "ri", "hao",
        )

        fun syl(r: String): IntArray = r.split(' ').map(Syllables::id).toIntArray()

        val FIXED_WORDS = listOf(
            Triple("进行", "jin xing", -2.5f), Triple("银行", "yin hang", -2.8f), Triple("行走", "xing zou", -3f),
            Triple("道行", "dao heng", -4f), Triple("树行子", "shu hang zi", -5f), Triple("爱好", "ai hao", -3f),
            Triple("好人", "hao ren", -3.5f), Triple("和平", "he ping", -3f), Triple("行", "xing", -2f), Triple("和", "he", -2f),
            Triple("银", "yin", -3f), Triple("江", "jiang", -3f), Triple("还是", "hai shi", -3f), Triple("荣和", "rong he", -2f),
            Triple("好了", "hao le", -2.6f), Triple("了解", "liao jie", -3f), Triple("了", "le", -1.5f), Triple("能", "neng", -2f),
            Triple("长大", "zhang da", -2f), Triple("哪儿", "na r", -3f), Triple("女儿", "nv er", -3f), Triple("儿", "er", -3f),
        )

        val FIXED_ALONE = listOf(
            "大" to "da", "荣" to "rong", "道" to "dao", "树" to "shu", "子" to "zi", "进" to "jin", "走" to "zou",
            "爱" to "ai", "人" to "ren", "平" to "ping", "好" to "hao", "解" to "jie", "哪" to "na", "女" to "nv",
        )

        val FIXED_CHARS = listOf("行", "和", "子", "了", "能", "好", "的", "一", "头", "还", "们", "乾", "长", "银", "江", "工", "亻", "氵", "彳", "儿")
        val TRADITIONAL = listOf("還", "長", "銀", "們", "麼", "說", "龍")
        val PARTS = listOf("氵", "亻", "工", "彳", "亍", "人", "口", "木", "子", "了")
        val BEFORES = listOf("银", "进", "好", "道", "树", "江", "銀", "𠀀")

        val FIXED_TEXTS = listOf(
            "进行", "银行", "行走", "道行", "树行子", "爱好", "好人", "和平", "还是", "荣和", "好了", "了解", "长大", "银行江",
            "銀行", "還是", "長大", "樹行子", "進行", "麼", "說話", "哪儿", "女儿", "行儿", "银行儿", "𠀀", "行𠀀", "a行", "😀",
            "OK行", "你", "行，江", "一一一", "了了", "能能能能",
        )

        val FIXED_WORD_SPECS = listOf(
            "银行\t银行=yin.hang", "银行\t银行=yin.xing", "银行\t!银行=yin.hang", "银行\t银=yin 行=xing", "银行江\t银行=yin.hang 江=jiang",
            "哪儿\t哪儿=na.r", "女儿\t女儿=nv.er", "行儿\t!行儿=xing.er", "银行\t银行=yin", "银行\t银=yin", "行\t行=hang",
        )

        val FIXED_HINTS = listOf(
            "行\thang", "行\txing", "𠀀\the", "你\thm", "行\tjué", "银行\tyín háng", "行𠀀\txing he", "了\tle/liao", "能\tneng/nai",
            "行\txing/hang/heng", "行\tzou/mou", "行\txing/~", "银行\tyin/hang", "你\t", "😀\tsmile", "你A\tni a", "银行\tyinhang",
            "你\t~ni", "银行\tyin hang", "长大\tzhang da", "了\tle/liao/lao/lou", "行\tháng/xíng",
        )

        val FIXED_CARD_READINGS = listOf("chun\t", "men\t˙ㄇㄣ", "lüè\tㄌㄩㄝˋ", "lü\t", "lǜ\tㄌㄩˋ", "r\tㄦ", "\t", "OK\t", "háng\tㄏㄤˊ", "hm\t", "ńg\t")

        val MARKED = listOf(
            "háng", "lüè", "lǜ", "Hǎo", "HAO", "hao3", "zi", "ḿ", "ńg", "ǹg", "hm̀", "ê̄", "lüè", "ái", "K", "İ",
            "ǖ", "Ǘ", "x", "", "1", "ü", "ńǵ", "nü3", "lüe4", "ẍ", "ẍ", "ǟ", "h̤",
        )

        val SOURCES = listOf(
            ReadingSource.MANDARIN to """
                U+884C: xíng  # 行
                U+597D: hǎo  # 好
                U+662F: shì  # 是
                U+5B50: zǐ  # 子
                U+7684: de  # 的
                U+4E00: yī  # 一
                U+548C: hé  # 和
                U+8363: róng  # 荣
                U+94F6: yín  # 银
                U+8D70: zǒu  # 走
                U+9053: dào  # 道
                U+6811: shù  # 树
                U+8FDB: jìn  # 进
                U+4EBB: rén  # 亻
                U+5934: tóu  # 头
                U+8FD8: hái  # 还
                U+6C5F: jiāng  # 江
                U+5DE5: gōng  # 工
                U+6C35: shuǐ  # 氵
                U+5F73: chì  # 彳
                U+4E8D: chù  # 亍
                U+4EEC: men  # 们
                U+7231: ài  # 爱
                U+4EBA: rén  # 人
                U+5E73: píng  # 平
                U+4E7E: qián  # 乾
                U+957F: cháng  # 长
                U+5927: dà  # 大
                U+4E86: le  # 了
                U+80FD: néng  # 能
                U+89E3: jiě  # 解
                U+513F: ér  # 儿
                U+54EA: nǎ  # 哪
                U+5973: nǚ  # 女
            """,
            ReadingSource.PINLU to """
                U+884C: xíng,háng  # 行
                U+597D: hǎo,hāo,hào  # 好
                U+5B50: zi,zǐ  # 子
                U+7684: de,dì,dí  # 的
                U+4E00: yī  # 一
                U+548C: hé,huo,he,hè  # 和
                U+5934: tóu,tou  # 头
                U+8FD8: hái,huán  # 还
                U+4EEC: men  # 们
                U+5DE5: gōng  # 工
                U+4E86: le,liǎo  # 了
                U+80FD: néng  # 能
                U+513F: ér,r  # 儿
            """,
            ReadingSource.XHC to """
                U+884C: háng,hàng,héng,xíng  # 行
                U+4E00: yī,yí,yì  # 一
                U+548C: hé,hè,hú,huó,huò  # 和
                U+5934: tóu,tou  # 头
                U+4E7E: gān,qián  # 乾
                U+957F: cháng,zhǎng  # 长
                U+4E86: le,liǎo,liào  # 了
                U+80FD: nài,néng  # 能
                U+54EA: nǎ,na,né,něi  # 哪
            """,
            ReadingSource.TGHZ to """
                U+884C: háng,héng,xíng  # 行
                U+597D: hǎo,hào  # 好
                U+5B50: zǐ  # 子
                U+7684: de,dī,dí,dì  # 的
                U+548C: hé,hè,hú,huó,huò,huo  # 和
                U+94F6: yín  # 银
                U+5934: tóu  # 头
                U+8FD8: hái,huán  # 还
                U+4EEC: mén,men  # 们
                U+4E7E: gān,qián  # 乾
            """,
            ReadingSource.HANYU_PINYIN to """
                U+884C: háng,xìng,xíng,hàng,héng  # 行
                U+4EBB: rén  # 亻
                U+8FD8: fú,huán,hái  # 还
                U+20000: hē  # 𠀀
            """,
        )

        const val PHRASES = """
            树行子: shù hàng zi
            爱好: ài hào
            进行: jìn xíng
            行走: xíng zǒu
            银行: yín háng
            银行: yín xíng
            道行: dào héng
            和平: hé píng
            还是: hái shì
            了解: liǎo jiě
            好了: hǎo le
            哪儿: nǎ r
            女儿: nǚ ér
        """
    }
}
