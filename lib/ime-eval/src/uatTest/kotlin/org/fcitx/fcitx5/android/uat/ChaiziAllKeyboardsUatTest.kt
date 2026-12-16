/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.phrase.KeyedParts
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

    private companion object {
        const val KB = 1024
        const val REPEATS = 60
        const val WARM_UP = 10

        // what a key may cost more in milliseconds on this machine; a phone is several times slower
        const val MOST_MORE_A_KEY = 0.05

        // the engine's first cut: whole syllables longest first (xian, not xi an), two to four; null if the spelling does not cut so
        fun cut(spelling: String): List<String>? = KeyedParts.cuts(spelling).firstOrNull()
    }
}
