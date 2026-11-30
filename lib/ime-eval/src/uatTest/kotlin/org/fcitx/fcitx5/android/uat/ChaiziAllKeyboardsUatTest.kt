/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.phrase.Chaizi
import org.fcitx.fcitx5.android.engine.phrase.KeyedParts
import org.fcitx.fcitx5.android.engine.phrase.PartsLookup
import org.fcitx.fcitx5.android.engine.phrase.ShuangpinParts
import org.fcitx.fcitx5.android.engine.pinyin.NineKeyLetters
import org.fcitx.fcitx5.android.engine.pinyin.ShuangpinScheme
import org.fcitx.fcitx5.android.engine.pinyin.Syllables
import org.fcitx.fcitx5.android.engine.runtime.EngineSettings
import org.fcitx.fcitx5.android.engine.runtime.Keyboard
import org.junit.Assert.assertTrue
import org.junit.Test

/** 拆字 on every grouped keyboard and 乱序17 on the app's data: the cases' characters, and how often a spelling's first character is first and in the first three. */
class ChaiziAllKeyboardsUatTest {

    private class Board(val name: String, val im: String, val shuangpin: String, val session: String, val keys: (String) -> String)

    private fun code(c: Int) = String(Character.toChars(c))

    // 双拼's taught keys of [spelling], whole syllables longest first
    private fun sp(scheme: ShuangpinScheme, spelling: String) = cut(spelling)?.joinToString("") { checkNotNull(scheme.encode(Syllables.id(it))) }

    private val boards = listOf(
        Board("九键", InputMethodCatalog.PINYIN, EngineSettings.ZIRANMA, InputMethodCatalog.T9) { s -> NineKeyLetters.STANDARD.typings(s).first().map(Keyboard::pinyinNineKey).joinToString("", transform = ::code) },
        Board("14 键", InputMethodCatalog.PINYIN, EngineSettings.ZIRANMA, InputMethodCatalog.PINYIN_KEYS) { s -> NineKeyLetters.G14.typings(s).first() },
        Board("18 键", InputMethodCatalog.PINYIN, EngineSettings.ZIRANMA, InputMethodCatalog.PINYIN_KEYS18) { s -> NineKeyLetters.G18.typings(s).first().map(Keyboard::pinyin18Key).joinToString("", transform = ::code) },
        Board("小鹤 18 键", InputMethodCatalog.SHUANGPIN, EngineSettings.XIAOHE, InputMethodCatalog.SHUANGPIN_KEYS18) { s -> NineKeyLetters.G18.typings(checkNotNull(sp(ShuangpinScheme.XIAOHE, s))).first() },
        Board("小鹤 14 键", InputMethodCatalog.SHUANGPIN, EngineSettings.XIAOHE, InputMethodCatalog.SHUANGPIN_KEYS14) { s -> NineKeyLetters.G14.typings(checkNotNull(sp(ShuangpinScheme.XIAOHE, s))).first().map(Keyboard::shuangpin14Key).joinToString("", transform = ::code) },
        Board("小鹤九键", InputMethodCatalog.SHUANGPIN, EngineSettings.XIAOHE, InputMethodCatalog.SHUANGPIN_NINE) { s -> NineKeyLetters.NINE_SP.typings(checkNotNull(sp(ShuangpinScheme.XIAOHE, s))).first() },
    )

    @Test
    @Uat("PY-176", "PY-177", "SP-87", "SP-88")
    fun niuniuniuAndShuishuishuiOnEveryGroupedKeyboard() {
        for (b in boards) {
            with(EngineReplay(settings(EngineSettings(shuangpin = b.shuangpin)), im = b.im)) {
                for ((spelling, char) in listOf("niuniuniu" to "犇", "shuishuishui" to "淼")) {
                    type(code(Keyboard.chaiziU(b.session)) + b.keys(spelling))
                    // full pinyin's first; 双拼 on fewer keys shares them with another spelling (小鹤 14 键: 贝贝贝 赑)
                    assertTrue("${b.name} $spelling: ${candidates.take(5)}", if (b.im == InputMethodCatalog.PINYIN) candidates.firstOrNull() == char else char in candidates.take(3))
                    pick(char)
                }
            }
        }
    }

    @Test
    @Uat("SP-89")
    fun luan17sDTypesUThenItsPartsKeys() = with(EngineReplay(settings(EngineSettings(shuangpin = EngineSettings.LUAN17)), im = InputMethodCatalog.SHUANGPIN)) {
        for ((spelling, char) in listOf("niuniuniu" to "犇", "shuishuishui" to "淼")) {
            type("U" + checkNotNull(sp(ShuangpinScheme.LUAN17, spelling)))
            assertTrue("$spelling: ${candidates.take(5)}", char in candidates.take(3))
            pick(char)
        }
    }

    // a key's time after U against the same key with 拆字 off, the median of many
    private fun perKey(settings: EngineSettings, im: String, u: String, keys: String): Double = with(EngineReplay(settings(settings), im = im)) {
        val times = ArrayList<Long>()
        repeat(REPEATS) { round ->
            type(u)
            for (k in keys.codePoints().toArray()) {
                val t0 = System.nanoTime()
                type(String(Character.toChars(k)))
                if (round >= WARM_UP) times += System.nanoTime() - t0
            }
            enter()
        }
        times.sort()
        times[times.size / 2] / 1e6
    }

    @Test
    fun aKeyAfterUTakesNextToNoLongerThanWithChaiziOff() {
        val nine = code(Keyboard.chaiziU(InputMethodCatalog.T9))
        val sp18 = code(Keyboard.chaiziU(InputMethodCatalog.SHUANGPIN_KEYS18))
        val cases = listOf(
            Triple("全拼 九键", EngineSettings(), Triple(InputMethodCatalog.PINYIN, nine, boards[0].keys("niuniu"))),
            Triple("小鹤 18 键", EngineSettings(shuangpin = EngineSettings.XIAOHE), Triple(InputMethodCatalog.SHUANGPIN, sp18, boards[3].keys("niuniuniu"))),
            Triple("乱序17", EngineSettings(shuangpin = EngineSettings.LUAN17), Triple(InputMethodCatalog.SHUANGPIN, "U", checkNotNull(sp(ShuangpinScheme.LUAN17, "niuniuniu")))),
        )
        for ((name, s, typed) in cases) {
            val (im, u, keys) = typed
            val on = perKey(s, im, u, keys)
            val off = perKey(s.copy(chaizi = false), im, u, keys)
            println("CHAIZI per key $name: %.3f ms on, %.3f ms off, %+.3f ms".format(on, off, on - off))
            assertTrue("$name: %.3f ms more a key".format(on - off), on - off < MOST_MORE_A_KEY)
        }
    }

    // the app's table as spellings and their characters, commonest first
    private val table: Map<String, List<String>> by lazy {
        val text = Charsets.UTF_8.decode(UatEngines.data(InputMethodCatalog.CHAIZI_DATA)).toString()
        text.lineSequence().filter { '\t' in it && !it.startsWith("#") }.associate { it.substringBefore('\t') to it.substringAfter('\t').split(' ') }
    }

    private val chaizi by lazy { Chaizi.read(Chaizi.format(table)) }

    // a single character's best dictionary weight, as the engine orders characters otherwise alike
    private val weights: (String) -> Float by lazy {
        val data = UatEngines.pinyinData
        val d = data.dictionary
        val w = HashMap<String, Float>()
        val first = d.firstChild(d.root)
        for (node in first until first + d.childCount(d.root)) {
            for (i in 0 until d.wordCount(node)) {
                val word = d.word(node, i)
                if (data.vocabulary.length(word) == 1) w.merge(data.vocabulary.word(word), d.weight(node, i)) { a, b -> maxOf(a, b) }
            }
        }
        val f: (String) -> Float = { w[it] ?: Float.NEGATIVE_INFINITY }
        f
    }

    private class Score(var spellings: Int = 0, var first: Int = 0, var top3: Int = 0, var pairs: Int = 0, var pairFirst: Int = 0, var pairTop3: Int = 0, var nanos: Long = 0) {
        fun add(own: List<String>, got: List<String>) {
            for ((i, c) in own.withIndex()) {
                val at = got.indexOf(c)
                pairs++
                if (at == 0) pairFirst++
                if (at in 0..2) pairTop3++
                if (i == 0) {
                    spellings++
                    if (at == 0) first++
                    if (at in 0..2) top3++
                }
            }
        }

        fun pct(n: Int, of: Int) = 100.0 * n / of

        val firstPct get() = pct(first, spellings)
        val top3Pct get() = pct(top3, spellings)

        override fun toString() = "first %.1f top3 %.1f (n=%d) | all characters first %.1f top3 %.1f | %.2f µs a lookup"
            .format(firstPct, top3Pct, spellings, pct(pairFirst, pairs), pct(pairTop3, pairs), nanos / 1e3 / spellings)
    }

    // each spelling typed as a user would: full pinyin's letters, 双拼's taught keys; those not cut into two to four syllables skipped
    private fun measure(keys: (String) -> String?, lookup: (String) -> List<String>): Score {
        val s = Score()
        for ((spelling, own) in table) {
            val typed = cut(spelling)?.let { keys(spelling) } ?: continue
            val t0 = System.nanoTime()
            val got = lookup(typed)
            s.nanos += System.nanoTime() - t0
            s.add(own, got)
        }
        return s
    }

    /** First and first three per keyboard on the app's table; the floors are those measured less a point. */
    @Test
    fun howOftenTheSpelledCharacterComesFirstOnEachKeyboard() {
        val results = LinkedHashMap<String, Score>()
        for ((name, letters) in listOf("九键" to NineKeyLetters.STANDARD, "14 键" to NineKeyLetters.G14, "18 键" to NineKeyLetters.G18)) {
            val t0 = System.nanoTime()
            val parts = KeyedParts.of(chaizi, letters, null, weights)
            val built = (System.nanoTime() - t0) / 1e6
            results["全拼 $name (table ${parts.size} keys, ${parts.bytes / KB} KB, ${parts.truncated} spellings cut, %.1f ms)".format(built)] = measure({ letters.typings(it).first() }) { parts.of(it) }
        }
        for ((sName, scheme) in listOf("自然码" to ShuangpinScheme.ZIRANMA, "微软" to ShuangpinScheme.MICROSOFT, "小鹤" to ShuangpinScheme.XIAOHE, "首道" to ShuangpinScheme.SHOUDAO)) {
            val keyboards = listOf("18 键" to NineKeyLetters.G18, "14 键" to NineKeyLetters.G14, "九键" to NineKeyLetters.NINE_SP)
                .filterNot { scheme == ShuangpinScheme.MICROSOFT && it.second == NineKeyLetters.G14 }
            for ((name, letters) in keyboards) {
                val t0 = System.nanoTime()
                val parts = KeyedParts.of(chaizi, letters, scheme, weights)
                val built = (System.nanoTime() - t0) / 1e6
                results["双拼 $sName $name (table ${parts.size} keys, ${parts.bytes / KB} KB, ${parts.truncated} spellings cut, %.1f ms)".format(built)] = measure({ sp(scheme, it)?.let { k -> letters.typings(k).first() } }) { parts.of(it) }
            }
        }
        val base = object : PartsLookup {
            override fun of(letters: String) = chaizi.of(letters).map { it to "" }
        }
        for ((name, scheme) in listOf("乱序17" to ShuangpinScheme.LUAN17, "自然码 26 键" to ShuangpinScheme.ZIRANMA, "小鹤 26 键" to ShuangpinScheme.XIAOHE)) {
            val parts = ShuangpinParts(scheme, base)
            results["双拼 $name"] = measure({ sp(scheme, it) }) { parts.of(it).map { p -> p.first } }
        }
        for ((name, s) in results) println("CHAIZI $name: $s")
        // a point under what was measured; 26 keys' 双拼 reads the taught keys alone, so its first is always first
        val floors = mapOf(
            "全拼 九键" to (70.6 to 94.1),
            "全拼 14 键" to (79.2 to 97.1),
            "全拼 18 键" to (88.2 to 98.6),
            "双拼 自然码 18 键" to (82.4 to 98.2),
            "双拼 自然码 14 键" to (65.8 to 93.4),
            "双拼 自然码 九键" to (36.9 to 65.4),
            "双拼 微软 18 键" to (81.0 to 98.1),
            "双拼 微软 九键" to (40.5 to 69.2),
            "双拼 小鹤 18 键" to (84.6 to 98.7),
            "双拼 小鹤 14 键" to (66.1 to 94.0),
            "双拼 小鹤 九键" to (38.5 to 68.4),
            "双拼 首道 18 键" to (83.2 to 98.3),
            "双拼 首道 14 键" to (65.7 to 92.8),
            "双拼 首道 九键" to (37.5 to 67.2),
            "双拼 乱序17" to (92.1 to 98.9),
            "双拼 自然码 26 键" to (100.0 to 100.0),
            "双拼 小鹤 26 键" to (100.0 to 100.0),
        )
        for ((name, s) in results) {
            val (first, top3) = floors.getValue(name.substringBefore(" ("))
            assertTrue("$name: $s", s.firstPct >= first && s.top3Pct >= top3)
        }
    }

    private companion object {
        const val KB = 1024
        const val REPEATS = 60
        const val WARM_UP = 10

        // what a key may cost more in milliseconds on this machine; a phone is several times slower
        const val MOST_MORE_A_KEY = 0.05

        // as the engine's cuts: no initial and final to them
        val NOT_SPLIT = setOf("m", "n", "ng", "r")

        // whole syllables longest first (xian, not xi an), two to four; null if the spelling does not cut so
        fun cut(spelling: String): List<String>? {
            fun from(at: Int, so: List<String>): List<String>? {
                if (at == spelling.length) return so.takeIf { it.size >= 2 }
                if (so.size >= 4) return null
                for (to in minOf(spelling.length, at + 6) downTo at + 1) {
                    val s = spelling.substring(at, to)
                    if (Syllables.id(s) >= 0 && s !in NOT_SPLIT && s[0].isLowerCase()) from(to, so + s)?.let { return it }
                }
                return null
            }
            return from(0, emptyList())
        }
    }
}
